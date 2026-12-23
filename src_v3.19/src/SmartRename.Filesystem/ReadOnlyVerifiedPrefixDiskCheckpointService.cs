using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5 evidence-only disk checkpoint. Reconstructs the occupancy at a journaled
/// VERIFIED prefix, then performs two observations of EVERY original/target path
/// and of all ancestor directories. Rejects symbolic staging: its real location
/// cannot be reconstructed from an in-memory slot. Does not write or hold handles.
/// Even a matching checkpoint NEVER licenses automatic undo or execution.
/// </summary>
public sealed class ReadOnlyVerifiedPrefixDiskCheckpointService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly IReadOnlyExecutionStateInspector _inspector;
    private readonly IWindowsFileIdentityReader _reader;
    private readonly ReadOnlyInterruptedUndoRehearsalService _rehearsal = new();

    public ReadOnlyVerifiedPrefixDiskCheckpointService(
        IReadOnlyExecutionStateInspector inspector, IWindowsFileIdentityReader reader)
    {
        _inspector = inspector ?? throw new ArgumentNullException(nameof(inspector));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
    }

    public async Task<VerifiedPrefixDiskCheckpointReport> InspectAsync(Guid operationId,
        WorkspaceSnapshot snapshot, ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID required.", nameof(operationId));
        cancellationToken.ThrowIfCancellationRequested();

        VerifiedPrefixDiskCheckpointReport Reject(string code) => new(operationId,
            schedule.ScheduleDigest, 0, null,
            ImmutableArray<VerifiedPrefixDiskCheckpointRow>.Empty,
            ImmutableArray.Create(code), false);

        // The inspector checks journal hash integrity before replay. A caller
        // cannot provide an arbitrary fabricated replay assessment here.
        var evidence = await _inspector.InspectAsync(operationId, cancellationToken).ConfigureAwait(false);
        if (evidence.OperationId != operationId || (evidence.Problems.IsDefault || !evidence.Problems.IsEmpty))
            return Reject("M5_CHECKPOINT_JOURNAL_UNTRUSTED");
        var proof = _rehearsal.Inspect(snapshot, preview, preflight, schedule, evidence);
        if (!proof.IsConsistent || proof.OperationId != operationId)
            return Reject("M5_CHECKPOINT_PREFIX_INVALID");

        // An executed symbolic slot is NOT a physical path. Even if a later step
        // finalized it, a prefix containing staging remains unsupported here.
        if (schedule.Steps.Take(proof.VerifiedForwardSteps).Any(s =>
                s.Kind != LogicalRenameKind.RenameDirect))
            return Reject("M5_CHECKPOINT_PHYSICAL_STAGE_UNBOUND");

        if (preview.Changes.IsDefaultOrEmpty || preview.Changes.Length > 10_000 ||
            snapshot.Files.IsDefaultOrEmpty)
            return Reject("M5_CHECKPOINT_INPUT_INVALID");

        var indexed = snapshot.Files.GroupBy(f => f.Descriptor.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        var expected = new Dictionary<string, Guid>(Paths);
        var baseline = new Dictionary<Guid, FileDescriptor>();
        var monitored = new HashSet<string>(Paths);
        var baselineIds = new HashSet<string>(StringComparer.Ordinal);
        foreach (var change in preview.Changes)
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (!indexed.TryGetValue(change.FileItemId, out var item) ||
                item.Descriptor.IsDirectory || item.IsReparsePoint ||
                !string.Equals(change.OriginalPath, item.Descriptor.FullPath, StringComparison.Ordinal) ||
                !ValidId(item.Descriptor.FileSystemIdentity) ||
                !baselineIds.Add(item.Descriptor.FileSystemIdentity!) ||
                !SafeLocalPath(change.OriginalPath) || !SafeLocalPath(change.EffectiveTargetPath) ||
                !Paths.Equals(Path.GetDirectoryName(change.OriginalPath),
                    Path.GetDirectoryName(change.EffectiveTargetPath)) ||
                // Exact spelling is necessary: a handle ID cannot attest a case-only rename.
                (Paths.Equals(change.OriginalPath, change.EffectiveTargetPath) &&
                 !string.Equals(change.OriginalPath, change.EffectiveTargetPath, StringComparison.Ordinal)) ||
                !expected.TryAdd(change.OriginalPath, change.FileItemId))
                return Reject("M5_CHECKPOINT_SOURCE_UNSAFE_OR_AMBIGUOUS");
            baseline.Add(change.FileItemId, item.Descriptor);
            monitored.Add(change.OriginalPath);
            monitored.Add(change.EffectiveTargetPath);
        }
        foreach (var step in schedule.Steps.Take(proof.VerifiedForwardSteps))
        {
            if (step.Kind != LogicalRenameKind.RenameDirect || step.SourcePath is null ||
                step.TargetPath is null ||
                !expected.TryGetValue(step.SourcePath, out var owner) || owner != step.FileItemId ||
                expected.ContainsKey(step.TargetPath) ||
                Paths.Equals(step.SourcePath, step.TargetPath))
                return Reject("M5_CHECKPOINT_PREFIX_OCCUPANCY_INVALID");
            expected.Remove(step.SourcePath);
            expected.Add(step.TargetPath, owner);
        }
        if (expected.Count != preview.Changes.Length)
            return Reject("M5_CHECKPOINT_FILE_COUNT_CHANGED");

        // Validate every parent through the SAME observer, twice, not just the
        // leaf: otherwise a reparse-point parent could redirect file probes.
        var parents = new HashSet<string>(Paths);
        foreach (var path in monitored)
        {
            var parent = Path.GetDirectoryName(path);
            while (!string.IsNullOrEmpty(parent))
            {
                if (!SafeLocalPath(parent))
                    return Reject("M5_CHECKPOINT_PARENT_PATH_UNSAFE");
                if (!parents.Add(parent)) break;
                var next = Path.GetDirectoryName(parent);
                if (next is null || Paths.Equals(next, parent)) break;
                parent = next;
            }
        }
        var orderedParents = parents.OrderBy(x => x, StringComparer.Ordinal).ToArray();
        var orderedPaths = monitored.OrderBy(x => x, StringComparer.Ordinal).ToArray();
        var firstParents = await ObserveAllAsync(orderedParents, cancellationToken).ConfigureAwait(false);
        var firstFiles = await ObserveAllAsync(orderedPaths, cancellationToken).ConfigureAwait(false);
        var secondParents = await ObserveAllAsync(orderedParents, cancellationToken).ConfigureAwait(false);
        var secondFiles = await ObserveAllAsync(orderedPaths, cancellationToken).ConfigureAwait(false);

        var issues = ImmutableArray.CreateBuilder<string>();
        foreach (var parent in orderedParents)
        {
            var a = firstParents[parent];
            var b = secondParents[parent];
            if (a != b || a.Status != WindowsIdentityStatus.Present || a.Identity is null ||
                !a.IsDirectory || a.IsReparsePoint)
                issues.Add($"M5_CHECKPOINT_PARENT_UNSAFE: {parent}");
        }
        var rows = ImmutableArray.CreateBuilder<VerifiedPrefixDiskCheckpointRow>();
        foreach (var path in orderedPaths)
        {
            var a = firstFiles[path];
            var b = secondFiles[path];
            var hasExpected = expected.TryGetValue(path, out var id);
            var scanned = hasExpected ? baseline[id] : null;
            var wantedId = scanned?.FileSystemIdentity;
            bool matches = a == b && (hasExpected
                ? a.Status == WindowsIdentityStatus.Present && a.Identity is not null &&
                  !a.IsDirectory && !a.IsReparsePoint &&
                  string.Equals(a.Identity.StableDisplay, wantedId, StringComparison.Ordinal) &&
                  (scanned!.SizeBytes is null || a.SizeBytes == scanned.SizeBytes) &&
                  (scanned.LastWriteUtc is null || a.LastWriteUtc == scanned.LastWriteUtc)
                : a.Status == WindowsIdentityStatus.Missing);
            if (!matches) issues.Add($"M5_CHECKPOINT_LOCATION_MISMATCH: {path}");
            rows.Add(new VerifiedPrefixDiskCheckpointRow(path,
                hasExpected ? id : null, wantedId, a, b, matches));
        }
        var result = rows.ToImmutable();
        return new VerifiedPrefixDiskCheckpointReport(operationId, schedule.ScheduleDigest,
            proof.VerifiedForwardSteps,
            issues.Count == 0 ? Digest(operationId, schedule.ScheduleDigest, proof.VerifiedForwardSteps,
                orderedParents, secondParents, result) : null,
            result, issues.ToImmutable(), issues.Count == 0);
    }

    private async Task<Dictionary<string, WindowsIdentityObservation>> ObserveAllAsync(
        IEnumerable<string> paths, CancellationToken ct)
    {
        var result = new Dictionary<string, WindowsIdentityObservation>(Paths);
        foreach (var path in paths)
        {
            ct.ThrowIfCancellationRequested();
            try
            {
                result.Add(path, await _reader.ObserveAsync(path, ct).ConfigureAwait(false));
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or
                ArgumentException or NotSupportedException)
            {
                result.Add(path, new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable,
                    FailureKind: ex.GetType().Name));
            }
        }
        return result;
    }

    private static bool ValidId(string? id) => id is { Length: 49 } && id[16] == ':' &&
        id.Where((ch, i) => i != 16).All(ch => ch is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static bool SafeLocalPath(string? path)
    {
        if (string.IsNullOrWhiteSpace(path) || path.Length < 3 ||
            !char.IsAsciiLetter(path[0]) || path[1] != ':' || path[2] != '\\' ||
            path.Contains('/') || path.IndexOf(':', 2) >= 0 || path.Contains('\0')) return false;
        if (path.Length > 3 && path[3..].Split('\\').Any(c => c.Length == 0 ||
            c is "." or ".." || c.EndsWith(' ') || c.EndsWith('.') || Reserved(c))) return false;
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

    private static string Digest(Guid operationId, string scheduleDigest, int verifiedCount,
        IReadOnlyList<string> parents, IReadOnlyDictionary<string, WindowsIdentityObservation> parentObservations,
        ImmutableArray<VerifiedPrefixDiskCheckpointRow> rows)
    {
        using var memory = new MemoryStream();
        using (var writer = new BinaryWriter(memory, Encoding.UTF8, true))
        {
            writer.Write("SmartRename-VerifiedPrefixDiskCheckpoint-v1");
            writer.Write(operationId.ToByteArray());
            writer.Write(scheduleDigest);
            writer.Write(verifiedCount);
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
        return Convert.ToHexString(SHA256.HashData(memory.ToArray()));
    }
}
