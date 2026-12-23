using System.Collections.Immutable;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5 logical execution rehearsal. Rebuilds the schedule from original inputs,
/// then applies its steps ONLY to dictionaries of simulated paths/slots.
/// No filesystem, journal, OS handle or write API is accessed.
/// </summary>
public sealed class ReadOnlyRenameRehearsalService
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    private readonly ReadOnlyRenameScheduleService _scheduler = new();

    public LogicalScheduleRehearsalResult Inspect(
        WorkspaceSnapshot snapshot, ValidatedPreview preview,
        ExecutionPreflightResult preflight, ReadOnlyRenameSchedule schedule)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        ArgumentNullException.ThrowIfNull(schedule);
        var trace = ImmutableArray.CreateBuilder<LogicalRehearsalStep>();

        LogicalScheduleRehearsalResult Reject(string code, string message) =>
            new(preview.SnapshotDigest, schedule.ScheduleDigest, trace.ToImmutable(),
                ImmutableArray.Create(new AppError(code, ErrorSeverity.Blocking, message,
                    new ErrorLocation("M5.Rehearsal"),
                    "Refresh the preview, preflight and logical schedule.")), false);

        // The caller may fabricate a valid-looking schedule. Regenerate the graph
        // before simulating anything; a digest alone is not trusted.
        var rebuilt = _scheduler.Build(snapshot, preview, preflight);
        if (!rebuilt.IsValid || !schedule.IsValid ||
            !string.Equals(rebuilt.PreviewDigest, schedule.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(rebuilt.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal) ||
            schedule.Steps.IsDefault || !rebuilt.Steps.SequenceEqual(schedule.Steps))
            return Reject("M5_REHEARSAL_STALE", "The supplied schedule does not match the current read-only evidence.");

        var changes = preview.Changes;
        if (changes.IsDefault || changes.Length == 0 || changes.Length > 10_000 ||
            changes.Any(c => c.FileItemId == Guid.Empty ||
                string.IsNullOrWhiteSpace(c.OriginalPath) ||
                string.IsNullOrWhiteSpace(c.EffectiveTargetPath)) ||
            changes.Select(c => c.FileItemId).Distinct().Count() != changes.Length)
            return Reject("M5_REHEARSAL_INPUT", "Changes contain missing or duplicate file identities.");

        var occupants = new Dictionary<string, Guid>(WindowsPaths);
        var desired = new Dictionary<Guid, string>();
        var current = new Dictionary<Guid, string?>();
        foreach (var change in changes)
        {
            if (!occupants.TryAdd(change.OriginalPath, change.FileItemId))
                return Reject("M5_REHEARSAL_SOURCE_ALIAS", "Two source files claim the same Windows path.");
            current.Add(change.FileItemId, change.OriginalPath);
            desired.Add(change.FileItemId, change.EffectiveTargetPath);
        }
        // A slot is only a GUID in this simulator; it is not a physical filename.
        var slots = new Dictionary<Guid, Guid>();
        var moved = new HashSet<Guid>();
        for (var index = 0; index < schedule.Steps.Length; index++)
        {
            var step = schedule.Steps[index];
            if (step.Sequence != index + 1 || !current.TryGetValue(step.FileItemId, out var location) ||
                !desired.TryGetValue(step.FileItemId, out var destination) ||
                moved.Contains(step.FileItemId))
                return Reject("M5_REHEARSAL_STEP", "Step order, source identity or completion state is invalid.");

            switch (step.Kind)
            {
                case LogicalRenameKind.RenameDirect:
                    if (location is null || step.TemporarySlotId is not null ||
                        !string.Equals(step.SourcePath, location, StringComparison.Ordinal) ||
                        !string.Equals(step.TargetPath, destination, StringComparison.Ordinal) ||
                        !occupants.TryGetValue(location, out var fromId) || fromId != step.FileItemId ||
                        occupants.ContainsKey(destination))
                        return Reject("M5_REHEARSAL_DIRECT", "Direct rename would use the wrong source or replace an occupied target.");
                    occupants.Remove(location);
                    occupants.Add(destination, step.FileItemId);
                    current[step.FileItemId] = destination;
                    moved.Add(step.FileItemId);
                    break;

                case LogicalRenameKind.StageInReservedSlot:
                    if (location is null || step.TargetPath is not null ||
                        step.TemporarySlotId != step.FileItemId ||
                        !string.Equals(step.SourcePath, location, StringComparison.Ordinal) ||
                        !occupants.TryGetValue(location, out var stagedId) || stagedId != step.FileItemId ||
                        slots.ContainsKey(step.FileItemId))
                        return Reject("M5_REHEARSAL_STAGE", "Staging would lose or duplicate a simulated file.");
                    occupants.Remove(location);
                    slots.Add(step.FileItemId, step.FileItemId);
                    current[step.FileItemId] = null;
                    break;

                case LogicalRenameKind.FinalizeReservedSlot:
                    if (location is not null || step.SourcePath is not null ||
                        step.TemporarySlotId != step.FileItemId ||
                        !string.Equals(step.TargetPath, destination, StringComparison.Ordinal) ||
                        !slots.TryGetValue(step.FileItemId, out var slotOwner) ||
                        slotOwner != step.FileItemId || occupants.ContainsKey(destination))
                        return Reject("M5_REHEARSAL_FINALIZE", "Finalization has no matching simulated slot or the destination is occupied.");
                    slots.Remove(step.FileItemId);
                    occupants.Add(destination, step.FileItemId);
                    current[step.FileItemId] = destination;
                    moved.Add(step.FileItemId);
                    break;

                default:
                    return Reject("M5_REHEARSAL_KIND", "Unknown logical rename step type.");
            }
            if (occupants.Count + slots.Count != changes.Length)
                return Reject("M5_REHEARSAL_LOST_FILE", "The simulated file count changed during replay.");
            trace.Add(new LogicalRehearsalStep(step.Sequence, step.FileItemId, step.Kind,
                step.SourcePath, step.TargetPath, occupants.Count, slots.Count));
        }

        if (slots.Count != 0 || occupants.Count != changes.Length ||
            changes.Any(c => !string.Equals(current[c.FileItemId],
                c.EffectiveTargetPath, StringComparison.Ordinal)) ||
            changes.Any(c => !occupants.TryGetValue(c.EffectiveTargetPath, out var id) || id != c.FileItemId))
            return Reject("M5_REHEARSAL_FINAL_STATE", "The simulated final paths do not match the requested result.");

        return new LogicalScheduleRehearsalResult(preview.SnapshotDigest, schedule.ScheduleDigest,
            trace.ToImmutable(), ImmutableArray<AppError>.Empty, true);
    }
}
