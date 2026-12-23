using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// Resolves SYMBOLIC slots to random proposed names, with two read-only absence
/// observations per candidate. Does not create/reserve names, open write handles,
/// append journal events, or authorize rename. A proposed name may be occupied
/// immediately after the last observation: executor must fail closed and retry.
/// </summary>
public sealed class ReadOnlyPhysicalStagingPreparationService : IReadOnlyPhysicalStagingPreparationService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly IReadOnlyRenameScheduleService _scheduler;
    private readonly IWindowsFileIdentityReader _reader;
    private readonly IStagingTokenSource _tokens;

    public ReadOnlyPhysicalStagingPreparationService(IReadOnlyRenameScheduleService scheduler,
        IWindowsFileIdentityReader reader, IStagingTokenSource? tokens = null)
    {
        _scheduler = scheduler ?? throw new ArgumentNullException(nameof(scheduler));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
        _tokens = tokens ?? new CryptographicStagingTokenSource();
    }

    public async Task<ReadOnlyPhysicalStagingPlan> PrepareAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        cancellationToken.ThrowIfCancellationRequested();

        var errors = ImmutableArray.CreateBuilder<AppError>();
        ReadOnlyPhysicalStagingPlan Reject(string code, string message)
        {
            errors.Add(Error(code, message));
            return new ReadOnlyPhysicalStagingPlan(preview.SnapshotDigest,
                schedule.ScheduleDigest, string.Empty,
                ImmutableArray<PhysicalStagingCandidate>.Empty, errors.ToImmutable(), false);
        }

        // Never accept a fabricated schedule with a forged source path, slot, or digest.
        var regenerated = _scheduler.Build(snapshot, preview, preflight);
        if (!schedule.IsValid || !regenerated.IsValid ||
            !string.Equals(schedule.ScheduleDigest, regenerated.ScheduleDigest, StringComparison.Ordinal) ||
            !string.Equals(schedule.PreviewDigest, regenerated.PreviewDigest, StringComparison.Ordinal) ||
            !schedule.Steps.SequenceEqual(regenerated.Steps))
            return Reject("M5_STAGING_STALE_SCHEDULE", "Schedule differs from the regenerated preview/preflight graph.");

        var stageSteps = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.StageInReservedSlot).ToArray();
        var finalizeSteps = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.FinalizeReservedSlot).ToArray();
        if (stageSteps.Length == 0 || stageSteps.Length > 10000)
            return Reject("M5_STAGING_NO_SLOTS", "There are no bounded physical slots to prepare.");
        if (stageSteps.Any(s => s.TemporarySlotId is null || s.FileItemId == Guid.Empty || s.SourcePath is null || s.TargetPath is not null) ||
            finalizeSteps.Any(s => s.TemporarySlotId is null || s.SourcePath is not null || s.TargetPath is null) ||
            stageSteps.Select(s => s.TemporarySlotId).Distinct().Count() != stageSteps.Length ||
            finalizeSteps.Length != stageSteps.Length)
            return Reject("M5_STAGING_INVALID_SLOTS", "Stage/finalize slots are incomplete or duplicated.");

        var byId = snapshot.Files.GroupBy(f => f.Descriptor.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        var byFinish = finalizeSteps.GroupBy(s => s.TemporarySlotId)
            .Where(g => g.Key is not null && g.Count() == 1)
            .ToDictionary(g => g.Key!.Value, g => g.Single());
        var occupied = new HashSet<string>(Paths);
        foreach (var step in schedule.Steps)
        {
            if (step.SourcePath is not null) occupied.Add(step.SourcePath);
            if (step.TargetPath is not null) occupied.Add(step.TargetPath);
        }
        var proposals = ImmutableArray.CreateBuilder<PhysicalStagingCandidate>();
        foreach (var stage in stageSteps.OrderBy(s => s.Sequence))
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (stage.TemporarySlotId is not Guid slot || !byFinish.TryGetValue(slot, out var finish) ||
                finish.FileItemId != stage.FileItemId || finish.Sequence <= stage.Sequence ||
                !byId.TryGetValue(stage.FileItemId, out var file) || file.Descriptor.IsDirectory || file.IsReparsePoint ||
                !string.Equals(stage.SourcePath, file.Descriptor.FullPath, StringComparison.Ordinal) ||
                !ValidBaseline(file.Descriptor.FileSystemIdentity))
                return Reject("M5_STAGING_INVALID_SOURCE", "Slot has no unique, valid source with scanned Windows File ID.");

            var source = stage.SourcePath!;
            var parent = Path.GetDirectoryName(source);
            if (string.IsNullOrWhiteSpace(parent) ||
                !IsCanonical(source) || !IsCanonical(finish.TargetPath!) ||
                !Paths.Equals(parent, Path.GetDirectoryName(finish.TargetPath)))
                return Reject("M5_STAGING_UNSAFE_PATH", "Slot must remain inside one canonical directory.");
            if (!await ParentChainIsSafeAsync(parent, cancellationToken).ConfigureAwait(false))
                return Reject("M5_STAGING_UNSAFE_PARENT", "Parent chain missing, unstable or contains a reparse point.");
            if (!await MatchesSourceTwiceAsync(source, file.Descriptor.FileSystemIdentity!, cancellationToken).ConfigureAwait(false))
                return Reject("M5_STAGING_SOURCE_CHANGED", "Source identity differs from captured scan or is unstable.");

            string? candidate = null;
            for (var attempt = 0; attempt < 8; attempt++)
            {
                cancellationToken.ThrowIfCancellationRequested();
                var token = _tokens.NextToken();
                if (!ValidToken(token))
                    return Reject("M5_STAGING_TOKEN_INVALID", "Temporary-name token must be exactly 32 lowercase hexadecimal characters.");
                var proposed = Path.Combine(parent, ".srs-stage-" + token + ".tmp");
                if (proposed.Length > 240 || !IsCanonical(proposed))
                    return Reject("M5_STAGING_PATH_LENGTH", "Temporary path exceeds the conservative safety limit.");
                if (occupied.Contains(proposed)) continue;
                var first = await _reader.ObserveAsync(proposed, cancellationToken).ConfigureAwait(false);
                var second = await _reader.ObserveAsync(proposed, cancellationToken).ConfigureAwait(false);
                // An unknown/error observation is NOT interpreted as an empty name.
                if (first.Status is WindowsIdentityStatus.Unavailable or WindowsIdentityStatus.Unsupported ||
                    second.Status is WindowsIdentityStatus.Unavailable or WindowsIdentityStatus.Unsupported)
                    return Reject("M5_STAGING_PATH_UNOBSERVABLE", "Temporary path could not be safely inspected.");
                if (first.Status != WindowsIdentityStatus.Missing || second.Status != WindowsIdentityStatus.Missing)
                    continue;
                candidate = proposed;
                occupied.Add(candidate);
                break;
            }
            if (candidate is null)
                return Reject("M5_STAGING_COLLISION_LIMIT", "Could not find an unoccupied proposed name in eight trials.");
            proposals.Add(new PhysicalStagingCandidate(slot, stage.FileItemId, source, candidate,
                file.Descriptor.FileSystemIdentity!, stage.Sequence, finish.Sequence));
        }

        var records = proposals.ToImmutable();
        return new ReadOnlyPhysicalStagingPlan(preview.SnapshotDigest, schedule.ScheduleDigest,
            PhysicalStagingCandidateDigest.Calculate(preview.SnapshotDigest, schedule.ScheduleDigest, records),
            records, ImmutableArray<AppError>.Empty, true);
    }

    private async Task<bool> MatchesSourceTwiceAsync(string path, string baseline, CancellationToken ct)
    {
        var a = await _reader.ObserveAsync(path, ct).ConfigureAwait(false);
        var b = await _reader.ObserveAsync(path, ct).ConfigureAwait(false);
        return Matches(a) && Matches(b) && Equals(a.Identity, b.Identity) &&
            a.SizeBytes == b.SizeBytes && a.LastWriteUtc == b.LastWriteUtc;
        bool Matches(WindowsIdentityObservation o) => o.Status == WindowsIdentityStatus.Present &&
            o.Identity is not null && !o.IsDirectory && !o.IsReparsePoint &&
            string.Equals(o.Identity.StableDisplay, baseline, StringComparison.Ordinal);
    }

    private async Task<bool> ParentChainIsSafeAsync(string parent, CancellationToken ct)
    {
        string? current = parent;
        while (!string.IsNullOrWhiteSpace(current))
        {
            ct.ThrowIfCancellationRequested();
            var a = await _reader.ObserveAsync(current, ct).ConfigureAwait(false);
            var b = await _reader.ObserveAsync(current, ct).ConfigureAwait(false);
            if (a.Status != WindowsIdentityStatus.Present || b.Status != WindowsIdentityStatus.Present ||
                a.Identity is null || !a.Identity.Equals(b.Identity) ||
                !a.IsDirectory || !b.IsDirectory || a.IsReparsePoint || b.IsReparsePoint)
                return false;
            var next = Path.GetDirectoryName(current);
            if (string.IsNullOrEmpty(next) || Paths.Equals(next, current)) break;
            current = next;
        }
        return true;
    }

    private static bool IsCanonical(string path)
    {
        try { return Path.IsPathFullyQualified(path) && string.Equals(path, Path.GetFullPath(path), StringComparison.Ordinal); }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException) { return false; }
    }
    private static bool ValidToken(string token) => token is { Length: 32 } &&
        token.All(c => c is >= '0' and <= '9' or >= 'a' and <= 'f');
    private static bool ValidBaseline(string? baseline) => baseline is { Length: 49 } &&
        baseline[16] == ':' && baseline.Where((c, i) => i != 16)
            .All(c => c is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static AppError Error(string code, string message) => new(code, ErrorSeverity.Blocking,
        message, new ErrorLocation("M5.Staging"),
        "Refresh Workspace and preview; inspect the reported condition. Never auto-retry mutations.");


}

/// <summary>Cryptographic names; still ONLY candidates, never reservations.</summary>
public sealed class CryptographicStagingTokenSource : IStagingTokenSource
{
    public string NextToken() => Convert.ToHexString(RandomNumberGenerator.GetBytes(16)).ToLowerInvariant();
}
