using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// Re-checks source/target identity and ancestors after a logical review.
/// All open handles are transient; there is NO lock across this audit and any future
/// execution. A passing report is diagnostic evidence, never execute permission.
/// </summary>
public sealed class ReadOnlyFileIdentityAuditService : IReadOnlyFileIdentityAuditService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly IWindowsFileIdentityReader _reader;
    private readonly IExecutionPreflightService _preflight;
    private readonly IReadOnlyRenameScheduleService _scheduler;

    public ReadOnlyFileIdentityAuditService(IWindowsFileIdentityReader reader,
        IExecutionPreflightService preflight, IReadOnlyRenameScheduleService scheduler)
    {
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
        _preflight = preflight ?? throw new ArgumentNullException(nameof(preflight));
        _scheduler = scheduler ?? throw new ArgumentNullException(nameof(scheduler));
    }

    public async Task<ReadOnlyFileIdentityAudit> AuditAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        ct.ThrowIfCancellationRequested();
        var issues = ImmutableArray.CreateBuilder<AppError>();
        var resultRows = ImmutableArray.CreateBuilder<FileIdentityAuditRow>();

        // Fail closed on any mismatch in the caller-supplied read-only evidence.
        var regenerated = _scheduler.Build(snapshot, preview, preflight);
        if (!schedule.IsValid || !regenerated.IsValid ||
            !string.Equals(schedule.PreviewDigest, regenerated.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(schedule.ScheduleDigest, regenerated.ScheduleDigest, StringComparison.Ordinal) ||
            !schedule.Steps.SequenceEqual(regenerated.Steps))
        {
            issues.Add(Error("M5_IDENTITY_STALE_SCHEDULE", "Schedule does not match current preview/preflight."));
            return Report(preview, schedule, resultRows, issues);
        }

        // Preflight is repeated, not trusted indefinitely; in particular target occupancy
        // may have changed since the original review. It does not provide a lock.
        var fresh = await _preflight.InspectAsync(snapshot, preview, ct).ConfigureAwait(false);
        if (!fresh.CanContinueToApprovalDesign ||
            !string.Equals(fresh.PreviewDigest, preflight.PreviewDigest, StringComparison.Ordinal) ||
            !SamePreflight(fresh, preflight))
        {
            issues.Add(Error("M5_IDENTITY_STALE_PREFLIGHT", "Filesystem preflight changed; refresh review."));
            return Report(preview, schedule, resultRows, issues);
        }

        var files = snapshot.Files.IsDefault ? ImmutableArray<FileEntry>.Empty : snapshot.Files;
        var byId = files.GroupBy(f => f.Descriptor.FileItemId)
            .Where(g => g.Count() == 1).ToDictionary(g => g.Key, g => g.Single());
        var active = (preview.Changes.IsDefault ? ImmutableArray<PreviewChange>.Empty : preview.Changes)
            .Where(c => !string.Equals(c.OriginalPath, c.EffectiveTargetPath, StringComparison.Ordinal)).ToArray();
        var activeBySource = active.GroupBy(c => c.OriginalPath, Paths)
            .Where(g => g.Count() == 1).ToDictionary(g => g.Key, g => g.Single(), Paths);
        var sourceObservations = new Dictionary<Guid, WindowsIdentityObservation>();
        var targetObservations = new Dictionary<Guid, WindowsIdentityObservation>();
        var rowErrors = new Dictionary<Guid, ImmutableArray<AppError>.Builder>();
        var parentCache = new Dictionary<string, WindowsIdentityObservation>(Paths);

        foreach (var change in active.OrderBy(c => c.OriginalPath, Paths).ThenBy(c => c.FileItemId))
        {
            ct.ThrowIfCancellationRequested();
            var problems = ImmutableArray.CreateBuilder<AppError>();
            rowErrors[change.FileItemId] = problems;
            if (!byId.TryGetValue(change.FileItemId, out var entry))
            {
                problems.Add(Error("M5_IDENTITY_UNKNOWN_FILE", "Source not found in workspace snapshot.", change.FileItemId));
                continue;
            }
            if (entry.Descriptor.IsDirectory || entry.IsReparsePoint)
                problems.Add(Error("M5_IDENTITY_UNSUPPORTED_ITEM", "Directory or reparse source is not supported.", change.FileItemId));

            var source = await _reader.ObserveAsync(change.OriginalPath, ct).ConfigureAwait(false);
            sourceObservations[change.FileItemId] = source;
            if (!ValidFile(source))
                problems.Add(Error("M5_IDENTITY_SOURCE_UNAVAILABLE", "Source has no safe handle identity.", change.FileItemId));
            else
            {
                if ((entry.Descriptor.SizeBytes is long size && source.SizeBytes != size) ||
                    (entry.Descriptor.LastWriteUtc is DateTimeOffset time && source.LastWriteUtc != time))
                    problems.Add(Error("M5_IDENTITY_SOURCE_CHANGED", "File data differs from workspace scan.", change.FileItemId));
                // An old workspace (or unsupported drive) has no verified ID.
                // It may still be browsed, but must never pass the execution-design audit.
                if (string.IsNullOrWhiteSpace(entry.Descriptor.FileSystemIdentity))
                    problems.Add(Error("M5_IDENTITY_SCAN_BASELINE_MISSING", "Rescan on a supported Windows volume before proceeding.", change.FileItemId));
                else if (!string.Equals(entry.Descriptor.FileSystemIdentity, source.Identity!.StableDisplay,
                    StringComparison.Ordinal))
                    problems.Add(Error("M5_IDENTITY_SCAN_ID_CHANGED", "Windows identity differs from workspace scan.", change.FileItemId));
            }

            string? parent = Path.GetDirectoryName(change.OriginalPath);
            string? volumeRoot = Path.GetPathRoot(change.OriginalPath);
            while (!string.IsNullOrWhiteSpace(parent))
            {
                ct.ThrowIfCancellationRequested();
                if (!parentCache.TryGetValue(parent, out var ancestor))
                {
                    ancestor = await _reader.ObserveAsync(parent, ct).ConfigureAwait(false);
                    parentCache[parent] = ancestor;
                }
                if (ancestor.Status != WindowsIdentityStatus.Present ||
                    ancestor.Identity is null || !ancestor.IsDirectory || ancestor.IsReparsePoint)
                {
                    problems.Add(Error("M5_IDENTITY_UNSAFE_PARENT", "Parent identity is unavailable or reparse.", change.FileItemId));
                    break;
                }
                if (volumeRoot is not null && Paths.Equals(Path.TrimEndingDirectorySeparator(parent),
                    Path.TrimEndingDirectorySeparator(volumeRoot))) break;
                var next = Path.GetDirectoryName(parent);
                if (next is null || Paths.Equals(parent, next)) break;
                parent = next;
            }
            // Always inspect target, even if it was missing in the earlier preflight.
            targetObservations[change.FileItemId] = await _reader.ObserveAsync(change.EffectiveTargetPath, ct)
                .ConfigureAwait(false);
        }

        foreach (var change in active.OrderBy(c => c.OriginalPath, Paths).ThenBy(c => c.FileItemId))
        {
            ct.ThrowIfCancellationRequested();
            var problems = rowErrors[change.FileItemId];
            var source = sourceObservations.GetValueOrDefault(change.FileItemId) ??
                new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable);
            var target = targetObservations.GetValueOrDefault(change.FileItemId) ??
                new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable);
            bool caseOnly = Paths.Equals(change.OriginalPath, change.EffectiveTargetPath);
            if (caseOnly)
            {
                if (!ValidFile(source) || !ValidFile(target) || source.Identity != target.Identity)
                    problems.Add(Error("M5_IDENTITY_CASE_ALIAS", "Case-only path does not refer to the same file.", change.FileItemId));
            }
            else if (target.Status == WindowsIdentityStatus.Present)
            {
                if (!activeBySource.TryGetValue(change.EffectiveTargetPath, out var occupant) ||
                    !sourceObservations.TryGetValue(occupant.FileItemId, out var occupiedSource) ||
                    !ValidFile(target) || !ValidFile(occupiedSource) ||
                    target.Identity != occupiedSource.Identity)
                    problems.Add(Error("M5_IDENTITY_TARGET_OCCUPIED", "Target is not the expected moving batch member.", change.FileItemId));
            }
            else if (target.Status != WindowsIdentityStatus.Missing)
            {
                problems.Add(Error("M5_IDENTITY_TARGET_UNAVAILABLE", "Cannot prove target is currently unoccupied.", change.FileItemId));
            }
            var second = await _reader.ObserveAsync(change.OriginalPath, ct).ConfigureAwait(false);
            if (!ValidFile(source) || !ValidFile(second) || source.Identity != second.Identity ||
                source.SizeBytes != second.SizeBytes || source.LastWriteUtc != second.LastWriteUtc)
                problems.Add(Error("M5_IDENTITY_CHANGED_DURING_AUDIT", "Source changed while auditing.", change.FileItemId));
            var targetAgain = await _reader.ObserveAsync(change.EffectiveTargetPath, ct).ConfigureAwait(false);
            if (!SameObservation(target, targetAgain))
                problems.Add(Error("M5_IDENTITY_TARGET_CHANGED_DURING_AUDIT", "Target changed while auditing.", change.FileItemId));
            resultRows.Add(new FileIdentityAuditRow(change.FileItemId, change.OriginalPath,
                change.EffectiveTargetPath, source, target, problems.ToImmutable()));
            issues.AddRange(problems);
        }
        return Report(preview, schedule, resultRows, issues);
    }

    private static bool SamePreflight(ExecutionPreflightResult left, ExecutionPreflightResult right)
    {
        if (left.CanContinueToApprovalDesign != right.CanContinueToApprovalDesign ||
            left.Rows.Length != right.Rows.Length || left.Issues.Length != right.Issues.Length)
            return false;
        for (var i = 0; i < left.Rows.Length; i++)
        {
            var a = left.Rows[i];
            var b = right.Rows[i];
            if (a.FileItemId != b.FileItemId ||
                !string.Equals(a.SourcePath, b.SourcePath, StringComparison.Ordinal) ||
                !string.Equals(a.TargetPath, b.TargetPath, StringComparison.Ordinal) ||
                a.IsNoOp != b.IsNoOp || a.RequiresTemporaryStaging != b.RequiresTemporaryStaging ||
                !a.DependsOnFileItemIds.SequenceEqual(b.DependsOnFileItemIds) ||
                !a.Issues.Select(e => e.Code).SequenceEqual(b.Issues.Select(e => e.Code)))
                return false;
        }
        return left.Issues.Select(e => e.Code).SequenceEqual(right.Issues.Select(e => e.Code));
    }

    private static bool SameObservation(WindowsIdentityObservation a, WindowsIdentityObservation b) =>
        a.Status == b.Status && a.Identity == b.Identity &&
        a.IsDirectory == b.IsDirectory && a.IsReparsePoint == b.IsReparsePoint &&
        a.SizeBytes == b.SizeBytes && a.LastWriteUtc == b.LastWriteUtc;

    private static bool ValidFile(WindowsIdentityObservation item) =>
        item.Status == WindowsIdentityStatus.Present && item.Identity is not null &&
        !item.IsDirectory && !item.IsReparsePoint;

    private static ReadOnlyFileIdentityAudit Report(ValidatedPreview preview,
        ReadOnlyRenameSchedule schedule, ImmutableArray<FileIdentityAuditRow>.Builder rows,
        ImmutableArray<AppError>.Builder issues) =>
        new(preview.SnapshotDigest, schedule.ScheduleDigest, rows.ToImmutable(),
            issues.ToImmutable(), issues.Count == 0 && rows.Count > 0);

    private static AppError Error(string code, string message, Guid? fileId = null) =>
        new(code, ErrorSeverity.Blocking, message, new ErrorLocation("M5.IdentityAudit", fileId),
            "Refresh Workspace, Preview and Preflight before considering any future operation.");
}
