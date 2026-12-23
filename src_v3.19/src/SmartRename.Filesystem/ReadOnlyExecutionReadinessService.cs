using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5 v2.8: combines pre-existing read-only proofs; deliberately NO mutation API.
/// Audit observations are time-of-check evidence, NOT a lock or a write capability.
/// The future executor must independently re-open and retain handles, re-check all
/// invariants, atomically claim a temporary destination with no-replace semantics,
/// and journal every physical step before enabling real file changes.
/// </summary>
public sealed class ReadOnlyExecutionReadinessService : IReadOnlyExecutionReadinessService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly IReadOnlyRenameScheduleService _scheduler;
    private readonly IReadOnlyFileIdentityAuditService _audit;
    private readonly IDurableStagingIntentService _intent;
    private readonly IWindowsFileIdentityReader _disk;

    public ReadOnlyExecutionReadinessService(IReadOnlyRenameScheduleService scheduler,
        IReadOnlyFileIdentityAuditService audit, IDurableStagingIntentService intent,
        IWindowsFileIdentityReader disk)
    {
        _scheduler = scheduler ?? throw new ArgumentNullException(nameof(scheduler));
        _audit = audit ?? throw new ArgumentNullException(nameof(audit));
        _intent = intent ?? throw new ArgumentNullException(nameof(intent));
        _disk = disk ?? throw new ArgumentNullException(nameof(disk));
    }

    public async Task<ReadOnlyExecutionReadinessReport> InspectAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, ReadOnlyPhysicalStagingPlan stagingPlan,
        Guid stagingIntentId, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        ArgumentNullException.ThrowIfNull(stagingPlan);
        cancellationToken.ThrowIfCancellationRequested();
        var problems = ImmutableArray.CreateBuilder<AppError>();
        ReadOnlyExecutionReadinessReport Reject(string code, string message)
        {
            problems.Add(new AppError(code, ErrorSeverity.Blocking, message,
                new ErrorLocation("M5.Readiness"),
                "Rescan, regenerate preview/preflight/schedule and prepare a new staging intent."));
            return Result(false);
        }
        ReadOnlyExecutionReadinessReport Result(bool consistent) =>
            new(stagingIntentId, preview.SnapshotDigest, schedule.ScheduleDigest,
                stagingPlan.CandidateDigest, problems.ToImmutable(), consistent);

        if (snapshot.WorkspaceId == Guid.Empty || stagingIntentId == Guid.Empty ||
            snapshot.Files.IsDefaultOrEmpty || preview.Changes.IsDefaultOrEmpty ||
            schedule.Steps.IsDefaultOrEmpty ||
            !preview.Validation.IsValid || !preflight.CanContinueToApprovalDesign ||
            !schedule.IsValid || !stagingPlan.IsValid ||
            stagingPlan.Candidates.IsDefaultOrEmpty || stagingPlan.Candidates.Length > 10000 ||
            !stagingPlan.Issues.IsEmpty || !schedule.Issues.IsEmpty || !preflight.Issues.IsEmpty ||
            preview.Validation.Issues.Any(x => x.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal) ||
            preview.Changes.Any(x => x.State != PreviewState.Valid))
            return Reject("M5_READY_INPUT_BLOCKED", "Required read-only evidence is absent, incomplete or blocked.");

        if (string.IsNullOrWhiteSpace(preview.SnapshotDigest) ||
            !string.Equals(preview.SnapshotDigest, schedule.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(preview.SnapshotDigest, stagingPlan.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(schedule.ScheduleDigest, stagingPlan.ScheduleDigest, StringComparison.Ordinal) ||
            !string.Equals(PhysicalStagingCandidateDigest.Calculate(stagingPlan.PreviewDigest,
                stagingPlan.ScheduleDigest, stagingPlan.Candidates),
                stagingPlan.CandidateDigest, StringComparison.Ordinal))
            return Reject("M5_READY_DIGEST_MISMATCH", "Workspace, preview, schedule and proposed stage names are not bound together.");

        // Regenerate from the snapshot rather than trusting a fabricated schedule.
        var rebuilt = _scheduler.Build(snapshot, preview, preflight);
        if (!rebuilt.IsValid || !string.Equals(schedule.ScheduleDigest, rebuilt.ScheduleDigest,
                StringComparison.Ordinal) || !schedule.Steps.SequenceEqual(rebuilt.Steps))
            return Reject("M5_READY_STALE_SCHEDULE", "Logical schedule does not match the current read-only inputs.");

        // Every symbolic stage slot must map to EXACTLY one recorded physical candidate,
        // and every finalize must reference that same file and slot in a later step.
        var stages = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.StageInReservedSlot).ToArray();
        var ends = schedule.Steps.Where(s => s.Kind == LogicalRenameKind.FinalizeReservedSlot).ToArray();
        if (stages.Length == 0 || ends.Length != stages.Length ||
            stages.Length != stagingPlan.Candidates.Length ||
            stages.Any(s => s.TemporarySlotId is null) ||
            ends.Any(s => s.TemporarySlotId is null) ||
            stages.Select(s => s.TemporarySlotId).Distinct().Count() != stages.Length ||
            ends.Select(s => s.TemporarySlotId).Distinct().Count() != ends.Length)
            return Reject("M5_READY_SLOT_MISMATCH", "Symbolic stage and finalization steps do not map one-to-one.");

        var names = new HashSet<string>(Paths);
        var existingPaths = new HashSet<string>(Paths);
        foreach (var step in schedule.Steps)
        {
            if (step.SourcePath is not null) existingPaths.Add(step.SourcePath);
            if (step.TargetPath is not null) existingPaths.Add(step.TargetPath);
        }
        var files = snapshot.Files.GroupBy(x => x.Descriptor.FileItemId)
            .Where(g => g.Count() == 1 && g.Key != Guid.Empty)
            .ToDictionary(g => g.Key, g => g.Single());
        foreach (var candidate in stagingPlan.Candidates)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var matchingStage = stages.Where(s => s.TemporarySlotId == candidate.SlotId &&
                s.FileItemId == candidate.FileItemId && s.Sequence == candidate.StageStepSequence &&
                string.Equals(s.SourcePath, candidate.SourcePath, StringComparison.Ordinal)).ToArray();
            var matchingEnd = ends.Where(s => s.TemporarySlotId == candidate.SlotId &&
                s.FileItemId == candidate.FileItemId && s.Sequence == candidate.FinalizeStepSequence).ToArray();
            if (matchingStage.Length != 1 || matchingEnd.Length != 1 ||
                !files.TryGetValue(candidate.FileItemId, out var file) ||
                file.IsReparsePoint || file.Descriptor.IsDirectory ||
                !string.Equals(file.Descriptor.FullPath, candidate.SourcePath, StringComparison.Ordinal) ||
                !string.Equals(file.Descriptor.FileSystemIdentity, candidate.ExpectedSourceIdentity,
                    StringComparison.Ordinal) ||
                !names.Add(candidate.ProposedTemporaryPath) ||
                existingPaths.Contains(candidate.ProposedTemporaryPath) ||
                !Path.IsPathFullyQualified(candidate.ProposedTemporaryPath) ||
                !Paths.Equals(Path.GetDirectoryName(candidate.SourcePath),
                    Path.GetDirectoryName(candidate.ProposedTemporaryPath)))
                return Reject("M5_READY_STAGING_CHANGED", "A stage entry differs from its source, slot or scanned identity.");
        }

        // The journal is immutable evidence only and must match the exact ordered
        // candidate plan, not merely share the same claimed digest.
        var recorded = await _intent.InspectAsync(stagingIntentId, cancellationToken).ConfigureAwait(false);
        if (recorded.Status != StagingIntentStatus.Sealed ||
            !string.Equals(recorded.CandidateDigest, stagingPlan.CandidateDigest,
                StringComparison.Ordinal) ||
            !recorded.Entries.SequenceEqual(stagingPlan.Candidates))
            return Reject("M5_READY_INTENT_CHANGED", "Staging intent is absent, incomplete, invalid or different from the candidate plan.");

        // This rereads the filesystem AND regenerates preflight. A passing audit
        // cannot keep a handle or guarantee the target will remain vacant.
        var audit = await _audit.AuditAsync(snapshot, preview, preflight,
            schedule, cancellationToken).ConfigureAwait(false);
        var active = preview.Changes.Count(c => !string.Equals(c.OriginalPath,
            c.EffectiveTargetPath, StringComparison.Ordinal));
        if (!audit.CanContinueToExecutionDesign || !audit.Issues.IsEmpty ||
            audit.Rows.Length != active ||
            !string.Equals(audit.PreviewDigest, preview.SnapshotDigest, StringComparison.Ordinal) ||
            !string.Equals(audit.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal))
            return Reject("M5_READY_AUDIT_BLOCKED", "Fresh identity audit is blocked or incomplete.");

        var auditRows = audit.Rows.GroupBy(x => x.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        if (auditRows.Count != active || audit.Rows.Any(r => !r.Issues.IsEmpty))
            return Reject("M5_READY_AUDIT_ROWS", "File identity audit contains ambiguous or blocked rows.");

        foreach (var candidate in stagingPlan.Candidates)
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (!auditRows.TryGetValue(candidate.FileItemId, out var row) ||
                row.Source.Status != WindowsIdentityStatus.Present ||
                row.Source.Identity?.StableDisplay != candidate.ExpectedSourceIdentity ||
                row.Source.IsDirectory || row.Source.IsReparsePoint ||
                !string.Equals(row.SourcePath, candidate.SourcePath, StringComparison.Ordinal))
                return Reject("M5_READY_SOURCE_CHANGED", "Source file identity differs from the journaled stage proposal.");
            var a = await _disk.ObserveAsync(candidate.ProposedTemporaryPath, cancellationToken).ConfigureAwait(false);
            var b = await _disk.ObserveAsync(candidate.ProposedTemporaryPath, cancellationToken).ConfigureAwait(false);
            if (a.Status != WindowsIdentityStatus.Missing || b.Status != WindowsIdentityStatus.Missing)
                return Reject("M5_READY_TEMP_OCCUPIED", "Proposed temporary name is no longer confirmed vacant.");
            // One more observation reduces stale-audit exposure, but still is NOT a lock.
            var source = await _disk.ObserveAsync(candidate.SourcePath, cancellationToken).ConfigureAwait(false);
            if (source.Status != WindowsIdentityStatus.Present || source.IsDirectory ||
                source.IsReparsePoint || source.Identity?.StableDisplay != candidate.ExpectedSourceIdentity ||
                source.SizeBytes != row.Source.SizeBytes || source.LastWriteUtc != row.Source.LastWriteUtc)
                return Reject("M5_READY_SOURCE_CHANGED", "File source changed during the readiness inspection.");
        }
        return Result(true);
    }
}
