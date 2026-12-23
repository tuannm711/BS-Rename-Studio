using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5 MEMORY-ONLY inverse schedule proof. First reruns forward scheduling AND
/// forward rehearsal from the source evidence, rather than trusting a caller's
/// claimed success. Then reverses all logical steps with the SAME symbolic slot
/// owner and checks that every file returns to its original path without loss,
/// replacement or aliasing. This cannot undo real filesystem mutations.
/// </summary>
public sealed class ReadOnlyUndoRehearsalService
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    private readonly ReadOnlyRenameRehearsalService _forward = new();

    public LogicalUndoRehearsalResult Inspect(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        var steps = ImmutableArray.CreateBuilder<LogicalRenameStep>();
        var trace = ImmutableArray.CreateBuilder<LogicalRehearsalStep>();

        LogicalUndoRehearsalResult Reject(string code, string message) => new(
            preview.SnapshotDigest, schedule.ScheduleDigest, string.Empty,
            steps.ToImmutable(), trace.ToImmutable(),
            ImmutableArray.Create(new AppError(code, ErrorSeverity.Blocking, message,
                new ErrorLocation("M5.UndoRehearsal"),
                "Refresh workspace, preview and preflight; inspect the operation journal before attempting real recovery.")),
            false);

        // The read-only forward rehearsal itself regenerates the schedule and
        // verifies its digest and every step. This is NOT disk-state evidence.
        var forward = _forward.Inspect(snapshot, preview, preflight, schedule);
        if (!forward.IsConsistent || schedule.Steps.IsDefault || schedule.Steps.IsEmpty)
            return Reject("M5_UNDO_FORWARD_NOT_PROVEN", "Forward schedule failed read-only verification.");

        var changes = preview.Changes;
        if (changes.IsDefault || changes.Length is < 1 or > 10_000 ||
            changes.Any(c => c.FileItemId == Guid.Empty ||
                string.IsNullOrWhiteSpace(c.OriginalPath) ||
                string.IsNullOrWhiteSpace(c.EffectiveTargetPath)) ||
            changes.Select(c => c.FileItemId).Distinct().Count() != changes.Length)
            return Reject("M5_UNDO_INPUT", "Missing or ambiguous original file identities.");

        var occupied = new Dictionary<string, Guid>(WindowsPaths);
        var position = new Dictionary<Guid, string?>();
        var original = new Dictionary<Guid, string>();
        foreach (var change in changes)
        {
            // A forward rehearsal may accept distinct Unix paths; explicitly
            // enforce Windows-style occupancy at the inverse boundary as well.
            if (!occupied.TryAdd(change.EffectiveTargetPath, change.FileItemId))
                return Reject("M5_UNDO_TARGET_ALIAS", "Final paths have ambiguous Windows occupancy.");
            position.Add(change.FileItemId, change.EffectiveTargetPath);
            original.Add(change.FileItemId, change.OriginalPath);
        }

        var slots = new Dictionary<Guid, Guid>();
        var completed = new HashSet<Guid>();
        for (var index = schedule.Steps.Length - 1; index >= 0; index--)
        {
            var forwardStep = schedule.Steps[index];
            var inverse = forwardStep.Kind switch
            {
                LogicalRenameKind.RenameDirect => new LogicalRenameStep(steps.Count + 1,
                    forwardStep.FileItemId, LogicalRenameKind.RenameDirect,
                    forwardStep.TargetPath, forwardStep.SourcePath, null),
                LogicalRenameKind.StageInReservedSlot => new LogicalRenameStep(steps.Count + 1,
                    forwardStep.FileItemId, LogicalRenameKind.FinalizeReservedSlot,
                    null, forwardStep.SourcePath, forwardStep.TemporarySlotId),
                LogicalRenameKind.FinalizeReservedSlot => new LogicalRenameStep(steps.Count + 1,
                    forwardStep.FileItemId, LogicalRenameKind.StageInReservedSlot,
                    forwardStep.TargetPath, null, forwardStep.TemporarySlotId),
                _ => null
            };
            if (inverse is null || !position.TryGetValue(inverse.FileItemId, out var current) ||
                completed.Contains(inverse.FileItemId))
                return Reject("M5_UNDO_STEP", "Unknown operation, missing file or duplicate inverse completion.");

            switch (inverse.Kind)
            {
                case LogicalRenameKind.RenameDirect:
                    if (current is null || inverse.SourcePath is null || inverse.TargetPath is null ||
                        !string.Equals(current, inverse.SourcePath, StringComparison.Ordinal) ||
                        !occupied.TryGetValue(current, out var directOwner) ||
                        directOwner != inverse.FileItemId || occupied.ContainsKey(inverse.TargetPath))
                        return Reject("M5_UNDO_OCCUPIED", "Inverse direct rename has an occupied target or wrong source.");
                    occupied.Remove(current);
                    occupied.Add(inverse.TargetPath, inverse.FileItemId);
                    position[inverse.FileItemId] = inverse.TargetPath;
                    completed.Add(inverse.FileItemId);
                    break;

                case LogicalRenameKind.StageInReservedSlot:
                    if (current is null || inverse.SourcePath is null || inverse.TargetPath is not null ||
                        !string.Equals(current, inverse.SourcePath, StringComparison.Ordinal) ||
                        inverse.TemporarySlotId != inverse.FileItemId ||
                        !occupied.TryGetValue(current, out var stageOwner) ||
                        stageOwner != inverse.FileItemId || slots.ContainsKey(inverse.FileItemId))
                        return Reject("M5_UNDO_STAGE", "Inverse stage has no matching simulated file or slot owner.");
                    occupied.Remove(current);
                    slots.Add(inverse.FileItemId, inverse.FileItemId);
                    position[inverse.FileItemId] = null;
                    break;

                case LogicalRenameKind.FinalizeReservedSlot:
                    if (current is not null || inverse.SourcePath is not null ||
                        inverse.TargetPath is null || inverse.TemporarySlotId != inverse.FileItemId ||
                        !slots.TryGetValue(inverse.FileItemId, out var slotOwner) ||
                        slotOwner != inverse.FileItemId || occupied.ContainsKey(inverse.TargetPath))
                        return Reject("M5_UNDO_FINALIZE", "Inverse finalize has a missing slot or occupied destination.");
                    slots.Remove(inverse.FileItemId);
                    occupied.Add(inverse.TargetPath, inverse.FileItemId);
                    position[inverse.FileItemId] = inverse.TargetPath;
                    completed.Add(inverse.FileItemId);
                    break;

                default:
                    return Reject("M5_UNDO_KIND", "Unknown inverse step kind.");
            }
            steps.Add(inverse);
            if (occupied.Count + slots.Count != changes.Length)
                return Reject("M5_UNDO_CONSERVATION", "Inverse replay lost or duplicated a simulated file.");
            trace.Add(new LogicalRehearsalStep(inverse.Sequence, inverse.FileItemId,
                inverse.Kind, inverse.SourcePath, inverse.TargetPath,
                occupied.Count, slots.Count));
        }

        if (slots.Count != 0 || occupied.Count != changes.Length ||
            changes.Any(c => !string.Equals(position[c.FileItemId], c.OriginalPath,
                StringComparison.Ordinal) ||
                !occupied.TryGetValue(c.OriginalPath, out var owner) || owner != c.FileItemId) ||
            changes.Where(c => !string.Equals(c.OriginalPath,
                c.EffectiveTargetPath, StringComparison.Ordinal))
                .Any(c => !completed.Contains(c.FileItemId)))
            return Reject("M5_UNDO_FINAL_STATE", "Inverse rehearsal did not restore all original file positions.");

        var inverseSteps = steps.ToImmutable();
        return new LogicalUndoRehearsalResult(preview.SnapshotDigest,
            schedule.ScheduleDigest, CalculateUndoDigest(schedule.ScheduleDigest, inverseSteps),
            inverseSteps, trace.ToImmutable(), ImmutableArray<AppError>.Empty, true);
    }

    private static string CalculateUndoDigest(string forwardDigest,
        ImmutableArray<LogicalRenameStep> steps)
    {
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-LogicalUndo-v1");
            writer.Write(forwardDigest);
            writer.Write(steps.Length);
            foreach (var step in steps)
            {
                writer.Write(step.Sequence);
                writer.Write(step.FileItemId.ToByteArray());
                writer.Write((int)step.Kind);
                writer.Write(step.SourcePath ?? string.Empty);
                writer.Write(step.TargetPath ?? string.Empty);
                writer.Write(step.TemporarySlotId?.ToByteArray() ?? new byte[16]);
            }
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
