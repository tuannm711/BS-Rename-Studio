using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5: purely logical rollback of the longest VERIFIED prefix of a forward
/// schedule. Any Started, Applied, IntentRecorded or Failed journal step is
/// ambiguous and therefore rejected. The report NEVER grants permission to
/// touch a disk, even for an entirely verified prefix: observations may be
/// stale, forged, or inconsistent with the real Windows file identities.
/// </summary>
public sealed class ReadOnlyInterruptedUndoRehearsalService
{
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private readonly ReadOnlyRenameRehearsalService _forward = new();

    public InterruptedUndoRehearsalResult Inspect(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, ExecutionEvidenceAssessment evidence)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        ArgumentNullException.ThrowIfNull(evidence);

        InterruptedUndoRehearsalResult Reject(string code, string message) => new(
            evidence.OperationId, preview.SnapshotDigest, schedule.ScheduleDigest,
            0, string.Empty, ImmutableArray<LogicalRenameStep>.Empty,
            ImmutableArray<LogicalRehearsalStep>.Empty,
            ImmutableArray.Create(new AppError(code, ErrorSeverity.Blocking, message,
                new ErrorLocation("M5.InterruptedUndoRehearsal"),
                "Inspect the verified journal and current Windows file identities; do not automatically undo.")),
            false);

        // Rebuild and fully simulate the forward schedule before considering a
        // prefix. No caller-supplied schedule or digest is trusted on its own.
        var proof = _forward.Inspect(snapshot, preview, preflight, schedule);
        if (!proof.IsConsistent || schedule.Steps.IsDefaultOrEmpty)
            return Reject("M5_PREFIX_FORWARD_INVALID", "Forward logical schedule is not independently consistent.");

        var changes = preview.Changes;
        if (changes.IsDefaultOrEmpty || changes.Length > 10_000 ||
            changes.Any(c => c.FileItemId == Guid.Empty ||
                string.IsNullOrWhiteSpace(c.OriginalPath) ||
                string.IsNullOrWhiteSpace(c.EffectiveTargetPath)) ||
            changes.Select(c => c.FileItemId).Distinct().Count() != changes.Length)
            return Reject("M5_PREFIX_INPUT_INVALID", "Original file identities are missing or ambiguous.");

        // This assessment must originate from a separately integrity-checked
        // journal. Even a genuine assessment is NOT a disk-state attestation.
        if (evidence.OperationId == Guid.Empty || evidence.Problems.IsDefault ||
            !evidence.Problems.IsEmpty || evidence.Steps.IsDefault ||
            evidence.ExpectedSteps != schedule.Steps.Length ||
            evidence.Steps.Length != schedule.Steps.Length ||
            !string.Equals(evidence.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal))
            return Reject("M5_PREFIX_EVIDENCE_MISMATCH", "Journal evidence is incomplete or does not match this schedule.");

        if (evidence.Disposition is not (
            ExecutionEvidenceDisposition.PreparedOnly or
            ExecutionEvidenceDisposition.StepVerifiedAwaitingNext or
            ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted or
            ExecutionEvidenceDisposition.InterruptedNeedsInspection))
            return Reject("M5_PREFIX_UNCERTAIN_EVENT", "Journal contains an unverified/ambiguous step or terminal state.");

        var verifiedCount = 0;
        var pendingSeen = false;
        for (var index = 0; index < evidence.Steps.Length; index++)
        {
            var row = evidence.Steps[index];
            if (row.StepIndex != index + 1)
                return Reject("M5_PREFIX_OUT_OF_ORDER", "Journal step numbering is noncontiguous.");
            switch (row.Phase)
            {
                case ExecutionEvidenceStepPhase.Verified when !pendingSeen:
                    verifiedCount++;
                    break;
                case ExecutionEvidenceStepPhase.Pending:
                    pendingSeen = true;
                    break;
                default:
                    return Reject("M5_PREFIX_UNCERTAIN_STEP", "A step was started, applied, failed, or verified out of order.");
            }
        }
        if ((evidence.Disposition == ExecutionEvidenceDisposition.PreparedOnly && verifiedCount != 0) ||
            (evidence.Disposition == ExecutionEvidenceDisposition.StepVerifiedAwaitingNext &&
                (verifiedCount == 0 || verifiedCount == evidence.Steps.Length)) ||
            (evidence.Disposition == ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted &&
                verifiedCount != evidence.Steps.Length))
            return Reject("M5_PREFIX_PHASE_MISMATCH", "Journal summary disagrees with the verified prefix.");

        // Start from the exact original logical occupancy. No disk probing occurs.
        var occupied = new Dictionary<string, Guid>(Paths);
        var locations = new Dictionary<Guid, string?>();
        var originals = new Dictionary<Guid, string>();
        foreach (var change in changes)
        {
            if (!occupied.TryAdd(change.OriginalPath, change.FileItemId))
                return Reject("M5_PREFIX_SOURCE_ALIAS", "Two original files occupy the same logical Windows path.");
            locations.Add(change.FileItemId, change.OriginalPath);
            originals.Add(change.FileItemId, change.OriginalPath);
        }
        var slots = new Dictionary<Guid, Guid>();

        for (var index = 0; index < verifiedCount; index++)
        {
            var step = schedule.Steps[index];
            if (step.Sequence != index + 1 || !locations.TryGetValue(step.FileItemId, out var location))
                return Reject("M5_PREFIX_FORWARD_STEP", "Forward step or owner is not valid.");
            switch (step.Kind)
            {
                case LogicalRenameKind.RenameDirect:
                    if (location is null || step.SourcePath is null || step.TargetPath is null ||
                        step.TemporarySlotId is not null ||
                        !string.Equals(location, step.SourcePath, StringComparison.Ordinal) ||
                        !occupied.TryGetValue(location, out var directId) || directId != step.FileItemId ||
                        occupied.ContainsKey(step.TargetPath))
                        return Reject("M5_PREFIX_FORWARD_OCCUPIED", "Verified prefix cannot be simulated without replacement.");
                    occupied.Remove(location);
                    occupied.Add(step.TargetPath, step.FileItemId);
                    locations[step.FileItemId] = step.TargetPath;
                    break;
                case LogicalRenameKind.StageInReservedSlot:
                    if (location is null || step.SourcePath is null || step.TargetPath is not null ||
                        !string.Equals(location, step.SourcePath, StringComparison.Ordinal) ||
                        step.TemporarySlotId != step.FileItemId ||
                        !occupied.TryGetValue(location, out var stagedId) || stagedId != step.FileItemId ||
                        slots.ContainsKey(step.FileItemId))
                        return Reject("M5_PREFIX_FORWARD_STAGE", "Verified staging prefix has an invalid slot.");
                    occupied.Remove(location);
                    slots.Add(step.FileItemId, step.FileItemId);
                    locations[step.FileItemId] = null;
                    break;
                case LogicalRenameKind.FinalizeReservedSlot:
                    if (location is not null || step.SourcePath is not null || step.TargetPath is null ||
                        step.TemporarySlotId != step.FileItemId ||
                        !slots.TryGetValue(step.FileItemId, out var slotId) || slotId != step.FileItemId ||
                        occupied.ContainsKey(step.TargetPath))
                        return Reject("M5_PREFIX_FORWARD_FINALIZE", "Verified finalization cannot be simulated.");
                    slots.Remove(step.FileItemId);
                    occupied.Add(step.TargetPath, step.FileItemId);
                    locations[step.FileItemId] = step.TargetPath;
                    break;
                default:
                    return Reject("M5_PREFIX_FORWARD_KIND", "Unknown logical forward operation.");
            }
            if (occupied.Count + slots.Count != changes.Length)
                return Reject("M5_PREFIX_FORWARD_CONSERVATION", "A simulated file was lost or duplicated.");
        }

        // Roll back only the prefix, not steps that the journal says are Pending.
        var inverse = ImmutableArray.CreateBuilder<LogicalRenameStep>();
        var trace = ImmutableArray.CreateBuilder<LogicalRehearsalStep>();
        for (var index = verifiedCount - 1; index >= 0; index--)
        {
            var step = schedule.Steps[index];
            if (!locations.TryGetValue(step.FileItemId, out var location))
                return Reject("M5_PREFIX_INVERSE_OWNER", "Inverse file owner is missing.");
            var reverse = step.Kind switch
            {
                LogicalRenameKind.RenameDirect => new LogicalRenameStep(inverse.Count + 1,
                    step.FileItemId, LogicalRenameKind.RenameDirect, step.TargetPath, step.SourcePath, null),
                LogicalRenameKind.StageInReservedSlot => new LogicalRenameStep(inverse.Count + 1,
                    step.FileItemId, LogicalRenameKind.FinalizeReservedSlot, null, step.SourcePath, step.TemporarySlotId),
                LogicalRenameKind.FinalizeReservedSlot => new LogicalRenameStep(inverse.Count + 1,
                    step.FileItemId, LogicalRenameKind.StageInReservedSlot, step.TargetPath, null, step.TemporarySlotId),
                _ => null
            };
            if (reverse is null)
                return Reject("M5_PREFIX_INVERSE_KIND", "Unknown inverse operation.");
            switch (reverse.Kind)
            {
                case LogicalRenameKind.RenameDirect:
                    if (location is null || reverse.SourcePath is null || reverse.TargetPath is null ||
                        !string.Equals(location, reverse.SourcePath, StringComparison.Ordinal) ||
                        !occupied.TryGetValue(location, out var directId) || directId != step.FileItemId ||
                        occupied.ContainsKey(reverse.TargetPath))
                        return Reject("M5_PREFIX_INVERSE_OCCUPIED", "Inverse path would replace another logical file.");
                    occupied.Remove(location);
                    occupied.Add(reverse.TargetPath, step.FileItemId);
                    locations[step.FileItemId] = reverse.TargetPath;
                    break;
                case LogicalRenameKind.StageInReservedSlot:
                    if (location is null || reverse.SourcePath is null || reverse.TargetPath is not null ||
                        !string.Equals(location, reverse.SourcePath, StringComparison.Ordinal) ||
                        reverse.TemporarySlotId != step.FileItemId || slots.ContainsKey(step.FileItemId) ||
                        !occupied.TryGetValue(location, out var stagedId) || stagedId != step.FileItemId)
                        return Reject("M5_PREFIX_INVERSE_STAGE", "Cannot invert logical finalization.");
                    occupied.Remove(location);
                    slots.Add(step.FileItemId, step.FileItemId);
                    locations[step.FileItemId] = null;
                    break;
                case LogicalRenameKind.FinalizeReservedSlot:
                    if (location is not null || reverse.SourcePath is not null || reverse.TargetPath is null ||
                        reverse.TemporarySlotId != step.FileItemId ||
                        !slots.TryGetValue(step.FileItemId, out var slotId) || slotId != step.FileItemId ||
                        occupied.ContainsKey(reverse.TargetPath))
                        return Reject("M5_PREFIX_INVERSE_FINALIZE", "Cannot invert logical staging.");
                    slots.Remove(step.FileItemId);
                    occupied.Add(reverse.TargetPath, step.FileItemId);
                    locations[step.FileItemId] = reverse.TargetPath;
                    break;
            }
            inverse.Add(reverse);
            if (occupied.Count + slots.Count != changes.Length)
                return Reject("M5_PREFIX_INVERSE_CONSERVATION", "Inverse replay lost or duplicated a logical file.");
            trace.Add(new LogicalRehearsalStep(reverse.Sequence, reverse.FileItemId, reverse.Kind,
                reverse.SourcePath, reverse.TargetPath, occupied.Count, slots.Count));
        }

        if (slots.Count != 0 || occupied.Count != changes.Length ||
            originals.Any(pair => !string.Equals(locations[pair.Key], pair.Value, StringComparison.Ordinal) ||
                !occupied.TryGetValue(pair.Value, out var id) || id != pair.Key))
            return Reject("M5_PREFIX_NOT_RESTORED", "Logical original occupancy was not restored.");

        var steps = inverse.ToImmutable();
        return new InterruptedUndoRehearsalResult(evidence.OperationId,
            preview.SnapshotDigest, schedule.ScheduleDigest, verifiedCount,
            Digest(evidence.OperationId, schedule.ScheduleDigest, verifiedCount, steps),
            steps, trace.ToImmutable(), ImmutableArray<AppError>.Empty, true);
    }

    private static string Digest(Guid operationId, string scheduleDigest, int count,
        ImmutableArray<LogicalRenameStep> steps)
    {
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-InterruptedUndoRehearsal-v1");
            writer.Write(operationId.ToByteArray());
            writer.Write(scheduleDigest);
            writer.Write(count);
            writer.Write(steps.Length);
            foreach (var s in steps)
            {
                writer.Write(s.Sequence);
                writer.Write(s.FileItemId.ToByteArray());
                writer.Write((int)s.Kind);
                writer.Write(s.SourcePath ?? string.Empty);
                writer.Write(s.TargetPath ?? string.Empty);
                writer.Write(s.TemporarySlotId?.ToByteArray() ?? new byte[16]);
            }
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
