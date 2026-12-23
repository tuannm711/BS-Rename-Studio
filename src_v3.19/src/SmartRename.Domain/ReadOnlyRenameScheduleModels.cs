using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Abstract ordering for a SAME-DIRECTORY batch rename. Not an executable plan.
/// A slot represents an unresolved destination: it is NEVER a filesystem path.
/// A future executor must reserve a real temporary name using Windows file handles,
/// revalidate file identities and destinations, and journal each mutation.
/// </summary>
public enum LogicalRenameKind
{
    RenameDirect,
    StageInReservedSlot,
    FinalizeReservedSlot
}

public sealed record LogicalRenameStep(
    int Sequence,
    Guid FileItemId,
    LogicalRenameKind Kind,
    string? SourcePath,
    string? TargetPath,
    Guid? TemporarySlotId);

public sealed record ReadOnlyRenameSchedule(
    string PreviewDigest,
    string ScheduleDigest,
    ImmutableArray<LogicalRenameStep> Steps,
    ImmutableArray<AppError> Issues,
    bool IsValid);
