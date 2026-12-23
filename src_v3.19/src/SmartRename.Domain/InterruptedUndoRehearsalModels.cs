using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// An in-memory diagnostic for reversing ONLY the verified prefix of a logical
/// rename schedule. It does not establish that physical files occupy these
/// paths. Journal replay alone is not proof of the disk state after a crash.
/// </summary>
public sealed record InterruptedUndoRehearsalResult(
    Guid OperationId,
    string PreviewDigest,
    string ScheduleDigest,
    int VerifiedForwardSteps,
    string InversePrefixDigest,
    ImmutableArray<LogicalRenameStep> InverseSteps,
    ImmutableArray<LogicalRehearsalStep> Trace,
    ImmutableArray<AppError> Issues,
    bool IsConsistent)
{
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyUndo => false;
    public bool CanAutomaticallyResume => false;
    public bool CanAutomaticallyRecover => false;
    public bool HasVerifiedPhysicalDiskState => false;
    public bool HasReservedPhysicalNames => false;
}
