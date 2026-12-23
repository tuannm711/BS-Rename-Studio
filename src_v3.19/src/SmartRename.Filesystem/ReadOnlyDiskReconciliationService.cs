using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// Diagnostic-only reconciliation of a hash-verified journal with disk observations.
/// Does not open handles for rename rights, create temporary names, append journal
/// events, resolve symbolic staging slots, or infer exactly-once execution.
/// </summary>
public sealed class ReadOnlyDiskReconciliationService : IReadOnlyDiskReconciliationService
{
    private readonly IReadOnlyExecutionStateInspector _inspector;
    private readonly IReadOnlyRenameScheduleService _scheduler;
    private readonly IWindowsFileIdentityReader _reader;
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;

    public ReadOnlyDiskReconciliationService(IReadOnlyExecutionStateInspector inspector,
        IReadOnlyRenameScheduleService scheduler, IWindowsFileIdentityReader reader)
    {
        _inspector = inspector ?? throw new ArgumentNullException(nameof(inspector));
        _scheduler = scheduler ?? throw new ArgumentNullException(nameof(scheduler));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
    }

    public async Task<DiskReconciliationReport> ReconcileAsync(Guid operationId,
        WorkspaceSnapshot snapshot, ValidatedPreview preview,
        ExecutionPreflightResult preflight, ReadOnlyRenameSchedule schedule,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID required.", nameof(operationId));
        cancellationToken.ThrowIfCancellationRequested();

        // InspectAsync verifies the independent SQLite journal hash/head first.
        // Fail closed on an unsupported/invalid/legacy journal and do not probe disk.
        var evidence = await _inspector.InspectAsync(operationId, cancellationToken).ConfigureAwait(false);
        DiskReconciliationReport Rejected(string reason) => new(operationId,
            evidence.Disposition, evidence.ScheduleDigest,
            ImmutableArray<DiskReconciliationStep>.Empty, ImmutableArray.Create(reason));

        if (evidence.OperationId != operationId || evidence.Disposition is
            ExecutionEvidenceDisposition.InvalidJournal or ExecutionEvidenceDisposition.UnsupportedProtocol or
            ExecutionEvidenceDisposition.NoJournal || evidence.Problems.Length > 0)
            return Rejected("Execution journal is invalid, absent or unsupported; preserve evidence for manual inspection.");

        // Rebuild the purely logical schedule from the supplied snapshot, preview,
        // and original preflight. Do NOT re-run preflight on a possibly changed disk.
        var regenerated = _scheduler.Build(snapshot, preview, preflight);
        if (!schedule.IsValid || !regenerated.IsValid ||
            !string.Equals(schedule.PreviewDigest, regenerated.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(schedule.ScheduleDigest, regenerated.ScheduleDigest, StringComparison.Ordinal) ||
            !schedule.Steps.SequenceEqual(regenerated.Steps) ||
            !string.Equals(evidence.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal) ||
            evidence.ExpectedSteps != schedule.Steps.Length ||
            evidence.Steps.Length != schedule.Steps.Length ||
            evidence.Steps.Where((s, i) => s.StepIndex != i + 1).Any())
            return Rejected("Journal, schedule, preview and original Workspace snapshot do not match.");

        var byId = (snapshot.Files.IsDefault ? ImmutableArray<FileEntry>.Empty : snapshot.Files)
            .GroupBy(f => f.Descriptor.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        var result = ImmutableArray.CreateBuilder<DiskReconciliationStep>();
        var parentCache = new Dictionary<string, WindowsIdentityObservation>(Paths);
        foreach (var step in schedule.Steps)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var phase = evidence.Steps[step.Sequence - 1].Phase;
            var warnings = ImmutableArray.CreateBuilder<string>();
            if (!byId.TryGetValue(step.FileItemId, out var entry) ||
                entry.Descriptor.IsDirectory || entry.IsReparsePoint)
            {
                result.Add(Row(DiskReconciliationStatus.IdentityBaselineMissing,
                    "Scanned file identity or file type is unavailable."));
                continue;
            }
            var baseline = entry.Descriptor.FileSystemIdentity;
            if (!ValidBaseline(baseline))
            {
                result.Add(Row(DiskReconciliationStatus.IdentityBaselineMissing,
                    "No trustworthy 128-bit Windows File ID was captured at scan time."));
                continue;
            }
            // The scheduler's slot is opaque; it MUST NOT be guessed from disk names.
            if (step.Kind != LogicalRenameKind.RenameDirect ||
                step.TemporarySlotId is not null || step.SourcePath is null || step.TargetPath is null)
            {
                result.Add(Row(DiskReconciliationStatus.PhysicalStagingPathUnknown,
                    "Logical staging slot has no bound physical path/identity; manual inspection required."));
                continue;
            }
            if (Paths.Equals(step.SourcePath, step.TargetPath))
            {
                result.Add(Row(DiskReconciliationStatus.CaseAliasUnresolved,
                    "Case-only path cannot establish the actual spelling via file identity."));
                continue;
            }
            if (!CanonicalSameParent(step.SourcePath, step.TargetPath))
            {
                result.Add(Row(DiskReconciliationStatus.PathUnsafe,
                    "Source or target is not a canonical same-directory rename."));
                continue;
            }
            if (!await SafeParentChainAsync(step.SourcePath, parentCache, cancellationToken).ConfigureAwait(false))
            {
                result.Add(Row(DiskReconciliationStatus.PathUnsafe,
                    "A parent is missing, unavailable or a reparse point."));
                continue;
            }

            var sourceFirst = await _reader.ObserveAsync(step.SourcePath, cancellationToken).ConfigureAwait(false);
            var targetFirst = await _reader.ObserveAsync(step.TargetPath, cancellationToken).ConfigureAwait(false);
            var sourceSecond = await _reader.ObserveAsync(step.SourcePath, cancellationToken).ConfigureAwait(false);
            var targetSecond = await _reader.ObserveAsync(step.TargetPath, cancellationToken).ConfigureAwait(false);
            if (!SameObservation(sourceFirst, sourceSecond) || !SameObservation(targetFirst, targetSecond))
            {
                result.Add(Row(DiskReconciliationStatus.ObservationUnstable,
                    "Source/target changed between two observations.", sourceSecond, targetSecond));
                continue;
            }
            if (sourceSecond.Status is WindowsIdentityStatus.Unavailable or WindowsIdentityStatus.Unsupported ||
                targetSecond.Status is WindowsIdentityStatus.Unavailable or WindowsIdentityStatus.Unsupported ||
                (sourceSecond.Status == WindowsIdentityStatus.Present &&
                    (sourceSecond.Identity is null || sourceSecond.IsDirectory || sourceSecond.IsReparsePoint)) ||
                (targetSecond.Status == WindowsIdentityStatus.Present &&
                    (targetSecond.Identity is null || targetSecond.IsDirectory || targetSecond.IsReparsePoint)))
            {
                result.Add(Row(DiskReconciliationStatus.UnsupportedObservation,
                    "At least one path cannot be safely identified.", sourceSecond, targetSecond));
                continue;
            }
            var isSource = sourceSecond.Status == WindowsIdentityStatus.Present &&
                string.Equals(sourceSecond.Identity!.StableDisplay, baseline, StringComparison.Ordinal);
            var isTarget = targetSecond.Status == WindowsIdentityStatus.Present &&
                string.Equals(targetSecond.Identity!.StableDisplay, baseline, StringComparison.Ordinal);
            var status = (isSource, isTarget) switch
            {
                (true, true) => DiskReconciliationStatus.IdentityAtBothPaths,
                (true, false) when targetSecond.Status == WindowsIdentityStatus.Missing =>
                    DiskReconciliationStatus.ExpectedIdentityAtOriginal,
                (true, false) => DiskReconciliationStatus.TargetOccupiedWhileSourceOriginal,
                (false, true) => DiskReconciliationStatus.ExpectedIdentityAtTarget,
                (false, false) when sourceSecond.Status == WindowsIdentityStatus.Missing &&
                    targetSecond.Status == WindowsIdentityStatus.Missing =>
                    DiskReconciliationStatus.ExpectedIdentityNotLocated,
                (false, false) when targetSecond.Status == WindowsIdentityStatus.Present =>
                    DiskReconciliationStatus.TargetOccupiedByOther,
                _ => DiskReconciliationStatus.SourceReplacedOrMoved
            };
            warnings.Add("Observed disk state is not proof of which operation caused it; no automated action is allowed.");
            if (phase == ExecutionEvidenceStepPhase.Verified && status != DiskReconciliationStatus.ExpectedIdentityAtTarget)
                warnings.Add("Journal says step verified but expected identity is not exclusively at target.");
            if (phase == ExecutionEvidenceStepPhase.Pending && status == DiskReconciliationStatus.ExpectedIdentityAtTarget)
                warnings.Add("Target appears updated despite no journaled step intent.");
            if ((isSource && ChangedMetadata(entry, sourceSecond)) ||
                (isTarget && ChangedMetadata(entry, targetSecond)))
                warnings.Add("File size or last-write timestamp differs from scanned metadata.");
            result.Add(new DiskReconciliationStep(step.Sequence, step.FileItemId,
                phase, step.Kind, status, step.SourcePath, step.TargetPath,
                sourceSecond, targetSecond, warnings.ToImmutable()));
            continue;

            DiskReconciliationStep Row(DiskReconciliationStatus status, string warning,
                WindowsIdentityObservation? source = null, WindowsIdentityObservation? target = null)
                => new(step.Sequence, step.FileItemId, phase, step.Kind, status,
                    step.SourcePath, step.TargetPath, source, target, ImmutableArray.Create(warning));
        }
        return new DiskReconciliationReport(operationId, evidence.Disposition,
            schedule.ScheduleDigest, result.ToImmutable(), ImmutableArray<string>.Empty);
    }

    private async Task<bool> SafeParentChainAsync(string path,
        IDictionary<string, WindowsIdentityObservation> cache, CancellationToken ct)
    {
        var parent = Path.GetDirectoryName(path);
        var root = Path.GetPathRoot(path);
        while (!string.IsNullOrEmpty(parent))
        {
            ct.ThrowIfCancellationRequested();
            if (!cache.TryGetValue(parent, out var observed))
            {
                observed = await _reader.ObserveAsync(parent, ct).ConfigureAwait(false);
                cache.Add(parent, observed);
            }
            if (observed.Status != WindowsIdentityStatus.Present || observed.Identity is null ||
                !observed.IsDirectory || observed.IsReparsePoint) return false;
            if (root is not null && Paths.Equals(Path.TrimEndingDirectorySeparator(parent),
                Path.TrimEndingDirectorySeparator(root))) break;
            var next = Path.GetDirectoryName(parent);
            if (next is null || Paths.Equals(parent, next)) break;
            parent = next;
        }
        return true;
    }

    private static bool ValidBaseline(string? baseline) =>
        baseline is { Length: 49 } && baseline[16] == ':' &&
        baseline.Where((c, i) => i != 16).All(c => c is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static bool CanonicalSameParent(string source, string target)
    {
        try
        {
            return Path.IsPathFullyQualified(source) && Path.IsPathFullyQualified(target) &&
                string.Equals(Path.GetFullPath(source), source, StringComparison.Ordinal) &&
                string.Equals(Path.GetFullPath(target), target, StringComparison.Ordinal) &&
                Paths.Equals(Path.GetDirectoryName(source), Path.GetDirectoryName(target));
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool SameObservation(WindowsIdentityObservation a, WindowsIdentityObservation b) =>
        a.Status == b.Status && a.Identity == b.Identity && a.IsDirectory == b.IsDirectory &&
        a.IsReparsePoint == b.IsReparsePoint && a.SizeBytes == b.SizeBytes &&
        a.LastWriteUtc == b.LastWriteUtc;

    private static bool ChangedMetadata(FileEntry entry, WindowsIdentityObservation observed) =>
        entry.Descriptor.SizeBytes is long size && observed.SizeBytes != size ||
        entry.Descriptor.LastWriteUtc is DateTimeOffset modified && observed.LastWriteUtc != modified;
}
