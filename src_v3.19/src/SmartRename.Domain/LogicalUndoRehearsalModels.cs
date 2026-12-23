using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Inverse logical moves of an ALREADY SIMULATED successful batch. They are not
/// physical paths to reserved staging files and cannot be used to undo a real
/// interrupted operation. Actual recovery requires a verified durable journal,
/// per-file Windows identities, live disk inspection and explicit approval.
/// </summary>
public sealed record LogicalUndoRehearsalResult(
    string PreviewDigest,
    string ForwardScheduleDigest,
    string UndoDigest,
    ImmutableArray<LogicalRenameStep> UndoSteps,
    ImmutableArray<LogicalRehearsalStep> Trace,
    ImmutableArray<AppError> Issues,
    bool IsConsistent)
{
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyUndo => false;
    public bool CanAutomaticallyRecover => false;
    public bool HasReservedPhysicalNames => false;
}
