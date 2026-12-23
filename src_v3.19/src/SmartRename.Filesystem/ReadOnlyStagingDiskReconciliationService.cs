using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// v3.19: read-only, CONDITIONAL disk reconciliation for a schedule that uses
/// symbolic staging. An independently sealed intent is required, but it only
/// describes a candidate physical path: there is no execution-time stage-path
/// binding in the v2 journal. A matching report is NOT proof of execution and
/// is NEVER an authorization for Undo, resume or a new rename.
/// </summary>
public sealed class ReadOnlyStagingDiskReconciliationService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly IReadOnlyExecutionStateInspector _inspector;
    private readonly IDurableStagingIntentService _intents;
    private readonly IWindowsFileIdentityReader _reader;
    private readonly ReadOnlyInterruptedUndoRehearsalService _rehearsal = new();

    public ReadOnlyStagingDiskReconciliationService(IReadOnlyExecutionStateInspector inspector,
        IDurableStagingIntentService intents, IWindowsFileIdentityReader reader)
    {
        _inspector = inspector ?? throw new ArgumentNullException(nameof(inspector));
        _intents = intents ?? throw new ArgumentNullException(nameof(intents));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
    }

    public async Task<ReadOnlyStagingDiskReconciliationReport> InspectAsync(Guid operationId,
        Guid stagingIntentId, WorkspaceSnapshot snapshot, ValidatedPreview preview,
        ExecutionPreflightResult preflight, ReadOnlyRenameSchedule schedule,
        ReadOnlyPhysicalStagingPlan candidates, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        ArgumentNullException.ThrowIfNull(candidates);
        cancellationToken.ThrowIfCancellationRequested();

        ReadOnlyStagingDiskReconciliationReport Reject(string issue) => new(
            operationId, stagingIntentId, schedule.ScheduleDigest, candidates.CandidateDigest,
            0, null, ImmutableArray<VerifiedPrefixDiskCheckpointRow>.Empty,
            ImmutableArray.Create(issue), false);

        if (operationId == Guid.Empty || stagingIntentId == Guid.Empty ||
            operationId == stagingIntentId || !candidates.IsValid ||
            candidates.Candidates.IsDefaultOrEmpty || candidates.Candidates.Length > 10_000 ||
            candidates.Issues.IsDefault || !candidates.Issues.IsEmpty ||
            preview.Changes.IsDefaultOrEmpty || preview.Changes.Length > 10_000 ||
            snapshot.Files.IsDefaultOrEmpty ||
            !string.Equals(candidates.PreviewDigest, preview.SnapshotDigest, StringComparison.Ordinal) ||
            !string.Equals(candidates.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal) ||
            !string.Equals(candidates.CandidateDigest, PhysicalStagingCandidateDigest.Calculate(
                candidates.PreviewDigest, candidates.ScheduleDigest, candidates.Candidates), StringComparison.Ordinal))
            return Reject("M5_STAGE_OBSERVATION_INPUT_INVALID");

        var evidence = await _inspector.InspectAsync(operationId, cancellationToken).ConfigureAwait(false);
        if (evidence.OperationId != operationId || evidence.Problems.IsDefault || !evidence.Problems.IsEmpty)
            return Reject("M5_STAGE_OBSERVATION_JOURNAL_UNTRUSTED");
        var proof = _rehearsal.Inspect(snapshot, preview, preflight, schedule, evidence);
        if (!proof.IsConsistent || proof.OperationId != operationId)
            return Reject("M5_STAGE_OBSERVATION_PREFIX_INVALID");

        var intent = await _intents.InspectAsync(stagingIntentId, cancellationToken).ConfigureAwait(false);
        if (intent.IntentId != stagingIntentId || intent.Status != StagingIntentStatus.Sealed ||
            intent.Problems.IsDefault || !intent.Problems.IsEmpty ||
            intent.Entries.IsDefault ||
            !string.Equals(intent.CandidateDigest, candidates.CandidateDigest, StringComparison.Ordinal) ||
            !intent.Entries.SequenceEqual(candidates.Candidates))
            return Reject("M5_STAGE_OBSERVATION_INTENT_UNSEALED_OR_MISMATCHED");

        var stages = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.StageInReservedSlot).ToArray();
        var finishes = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.FinalizeReservedSlot).ToArray();
        if (stages.Length == 0 || stages.Length != finishes.Length ||
            stages.Length != candidates.Candidates.Length)
            return Reject("M5_STAGE_OBSERVATION_SLOT_COUNT_INVALID");

        var bySlot = new Dictionary<Guid, PhysicalStagingCandidate>();
        var monitored = new HashSet<string>(Paths);
        var occupied = new Dictionary<string, Guid>(Paths);
        var baseline = new Dictionary<Guid, FileDescriptor>();
        var distinctIdentities = new HashSet<string>(StringComparer.Ordinal);
        var indexed = snapshot.Files.GroupBy(f => f.Descriptor.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        foreach (var change in preview.Changes)
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (!indexed.TryGetValue(change.FileItemId, out var file) ||
                file.Descriptor.IsDirectory || file.IsReparsePoint ||
                !string.Equals(change.OriginalPath, file.Descriptor.FullPath, StringComparison.Ordinal) ||
                !ValidId(file.Descriptor.FileSystemIdentity) ||
                !distinctIdentities.Add(file.Descriptor.FileSystemIdentity!) ||
                !SafePath(change.OriginalPath) || !SafePath(change.EffectiveTargetPath) ||
                !Paths.Equals(Path.GetDirectoryName(change.OriginalPath),
                    Path.GetDirectoryName(change.EffectiveTargetPath)) ||
                (Paths.Equals(change.OriginalPath, change.EffectiveTargetPath) &&
                 !string.Equals(change.OriginalPath, change.EffectiveTargetPath, StringComparison.Ordinal)) ||
                !occupied.TryAdd(change.OriginalPath, change.FileItemId) ||
                !baseline.TryAdd(change.FileItemId, file.Descriptor))
                return Reject("M5_STAGE_OBSERVATION_BASELINE_AMBIGUOUS");
            monitored.Add(change.OriginalPath);
            monitored.Add(change.EffectiveTargetPath);
        }
        foreach (var c in candidates.Candidates)
        {
            var stage = stages.Where(s => s.TemporarySlotId == c.SlotId).ToArray();
            var finish = finishes.Where(s => s.TemporarySlotId == c.SlotId).ToArray();
            if (c.SlotId == Guid.Empty || c.FileItemId == Guid.Empty || c.SlotId != c.FileItemId ||
                !baseline.TryGetValue(c.FileItemId, out var source) ||
                !string.Equals(source.FullPath, c.SourcePath, StringComparison.Ordinal) ||
                !string.Equals(source.FileSystemIdentity, c.ExpectedSourceIdentity, StringComparison.Ordinal) ||
                stage.Length != 1 || finish.Length != 1 ||
                stage[0].FileItemId != c.FileItemId || finish[0].FileItemId != c.FileItemId ||
                stage[0].Sequence != c.StageStepSequence || finish[0].Sequence != c.FinalizeStepSequence ||
                stage[0].Sequence >= finish[0].Sequence ||
                !string.Equals(stage[0].SourcePath, c.SourcePath, StringComparison.Ordinal) ||
                stage[0].TargetPath is not null || finish[0].SourcePath is not null ||
                finish[0].TargetPath is null ||
                !SafePath(c.ProposedTemporaryPath) || c.ProposedTemporaryPath.Length > 240 ||
                !Paths.Equals(Path.GetDirectoryName(c.SourcePath),
                    Path.GetDirectoryName(c.ProposedTemporaryPath)) ||
                monitored.Contains(c.ProposedTemporaryPath) ||
                !bySlot.TryAdd(c.SlotId, c))
                return Reject("M5_STAGE_OBSERVATION_CANDIDATE_UNSAFE");
            monitored.Add(c.ProposedTemporaryPath);
        }

        // Simulate *only* journal-verified forward steps, including the physical
        // path hypothesis for stage/finalize. No disk modifications occur.
        foreach (var step in schedule.Steps.Take(proof.VerifiedForwardSteps))
        {
            cancellationToken.ThrowIfCancellationRequested();
            string? from = step.Kind switch
            {
                LogicalRenameKind.StageInReservedSlot => step.SourcePath,
                LogicalRenameKind.FinalizeReservedSlot when
                    step.TemporarySlotId is Guid slot && bySlot.TryGetValue(slot, out var c) => c.ProposedTemporaryPath,
                LogicalRenameKind.RenameDirect => step.SourcePath,
                _ => null
            };
            string? to = step.Kind switch
            {
                LogicalRenameKind.StageInReservedSlot when
                    step.TemporarySlotId is Guid slot && bySlot.TryGetValue(slot, out var c) => c.ProposedTemporaryPath,
                LogicalRenameKind.FinalizeReservedSlot => step.TargetPath,
                LogicalRenameKind.RenameDirect => step.TargetPath,
                _ => null
            };
            if (from is null || to is null || Paths.Equals(from, to) ||
                !occupied.TryGetValue(from, out var owner) || owner != step.FileItemId ||
                occupied.ContainsKey(to))
                return Reject("M5_STAGE_OBSERVATION_PREFIX_OCCUPANCY_INVALID");
            occupied.Remove(from);
            occupied.Add(to, owner);
        }
        if (occupied.Count != preview.Changes.Length)
            return Reject("M5_STAGE_OBSERVATION_FILE_COUNT_CHANGED");

        var parents = new HashSet<string>(Paths);
        foreach (var path in monitored)
        {
            var parent = Path.GetDirectoryName(path);
            while (!string.IsNullOrEmpty(parent))
            {
                if (!SafePath(parent)) return Reject("M5_STAGE_OBSERVATION_PARENT_UNSAFE");
                if (!parents.Add(parent)) break;
                var next = Path.GetDirectoryName(parent);
                if (next is null || Paths.Equals(next, parent)) break;
                parent = next;
            }
        }
        var orderedPaths = monitored.OrderBy(p => p, StringComparer.Ordinal).ToArray();
        var orderedParents = parents.OrderBy(p => p, StringComparer.Ordinal).ToArray();
        var p1 = await ObserveAsync(orderedParents, cancellationToken).ConfigureAwait(false);
        var f1 = await ObserveAsync(orderedPaths, cancellationToken).ConfigureAwait(false);
        var p2 = await ObserveAsync(orderedParents, cancellationToken).ConfigureAwait(false);
        var f2 = await ObserveAsync(orderedPaths, cancellationToken).ConfigureAwait(false);
        var issues = ImmutableArray.CreateBuilder<string>();
        foreach (var parent in orderedParents)
        {
            var a = p1[parent]; var b = p2[parent];
            if (a != b || a.Status != WindowsIdentityStatus.Present ||
                a.Identity is null || !a.IsDirectory || a.IsReparsePoint)
                issues.Add("M5_STAGE_OBSERVATION_PARENT_CHANGED: " + parent);
        }
        var rows = ImmutableArray.CreateBuilder<VerifiedPrefixDiskCheckpointRow>();
        foreach (var path in orderedPaths)
        {
            var a = f1[path]; var b = f2[path];
            var exists = occupied.TryGetValue(path, out var owner);
            var source = exists ? baseline[owner] : null;
            var valid = a == b && (exists
                ? a.Status == WindowsIdentityStatus.Present && a.Identity is not null &&
                  !a.IsDirectory && !a.IsReparsePoint &&
                  string.Equals(a.Identity.StableDisplay, source!.FileSystemIdentity, StringComparison.Ordinal) &&
                  (source.SizeBytes is null || a.SizeBytes == source.SizeBytes) &&
                  (source.LastWriteUtc is null || a.LastWriteUtc == source.LastWriteUtc)
                : a.Status == WindowsIdentityStatus.Missing);
            if (!valid) issues.Add("M5_STAGE_OBSERVATION_LOCATION_MISMATCH: " + path);
            rows.Add(new VerifiedPrefixDiskCheckpointRow(path, exists ? owner : null,
                source?.FileSystemIdentity, a, b, valid));
        }
        var checkedRows = rows.ToImmutable();
        var digest = issues.Count == 0 ? Digest(operationId, stagingIntentId,
            schedule.ScheduleDigest, candidates.CandidateDigest, proof.VerifiedForwardSteps,
            orderedParents, p2, checkedRows) : null;
        return new ReadOnlyStagingDiskReconciliationReport(operationId, stagingIntentId,
            schedule.ScheduleDigest, candidates.CandidateDigest, proof.VerifiedForwardSteps,
            digest, checkedRows, issues.ToImmutable(), issues.Count == 0);
    }

    private async Task<Dictionary<string, WindowsIdentityObservation>> ObserveAsync(
        IEnumerable<string> paths, CancellationToken ct)
    {
        var result = new Dictionary<string, WindowsIdentityObservation>(Paths);
        foreach (var path in paths)
        {
            ct.ThrowIfCancellationRequested();
            try { result.Add(path, await _reader.ObserveAsync(path, ct).ConfigureAwait(false)); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or
                ArgumentException or NotSupportedException)
            { result.Add(path, new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable,
                FailureKind: ex.GetType().Name)); }
        }
        return result;
    }

    private static bool ValidId(string? id) => id is { Length: 49 } && id[16] == ':' &&
        id.Where((ch, i) => i != 16).All(ch => ch is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static bool SafePath(string? path)
    {
        if (string.IsNullOrWhiteSpace(path) || path.Length < 3 ||
            !char.IsAsciiLetter(path[0]) || path[1] != ':' || path[2] != '\\' ||
            path.Contains('/') || path.IndexOf(':', 2) >= 0 || path.Contains('\0')) return false;
        if (path.Length > 3 && path[3..].Split('\\').Any(c => c.Length == 0 || c is "." or ".." ||
            c.EndsWith(' ') || c.EndsWith('.') || Reserved(c))) return false;
        try { return Path.IsPathFullyQualified(path) &&
            string.Equals(Path.GetFullPath(path), path, StringComparison.Ordinal); }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }
    private static bool Reserved(string component)
    {
        var stem = component.Split('.')[0].TrimEnd(' ').ToUpperInvariant();
        return stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$" ||
            stem.Length == 4 &&
            (stem.StartsWith("COM", StringComparison.Ordinal) ||
             stem.StartsWith("LPT", StringComparison.Ordinal)) &&
            (stem[3] is >= '1' and <= '9' or '¹' or '²' or '³');
    }
    private static string Digest(Guid operationId, Guid intentId, string scheduleDigest,
        string candidateDigest, int count, IReadOnlyList<string> parents,
        IReadOnlyDictionary<string, WindowsIdentityObservation> parentObservations,
        ImmutableArray<VerifiedPrefixDiskCheckpointRow> rows)
    {
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-StagingDiskHypothesis-v1");
            writer.Write(operationId.ToByteArray());
            writer.Write(intentId.ToByteArray());
            writer.Write(scheduleDigest);
            writer.Write(candidateDigest);
            writer.Write(count);
            foreach (var parent in parents)
            {
                writer.Write(parent);
                writer.Write(parentObservations[parent].Identity?.StableDisplay ?? "");
                writer.Write(parentObservations[parent].LastWriteUtc?.UtcDateTime.Ticks ?? -1L);
            }
            foreach (var row in rows)
            {
                writer.Write(row.Path);
                writer.Write(row.ExpectedFileItemId?.ToByteArray() ?? Guid.Empty.ToByteArray());
                writer.Write(row.ExpectedWindowsFileId ?? "");
                writer.Write(row.Second.Status.ToString());
                writer.Write(row.Second.Identity?.StableDisplay ?? "");
                writer.Write(row.Second.SizeBytes ?? -1L);
                writer.Write(row.Second.LastWriteUtc?.UtcDateTime.Ticks ?? -1L);
            }
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
