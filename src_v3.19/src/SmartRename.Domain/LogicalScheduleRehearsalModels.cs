using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// A purely in-memory replay of a logical schedule. The positions in this report
/// are simulated dictionary keys, never observed or reserved disk locations.
/// No result of this service is an authorization to modify user files.
/// </summary>
public sealed record LogicalRehearsalStep(
    int Sequence,
    Guid FileItemId,
    LogicalRenameKind Kind,
    string? SourcePath,
    string? TargetPath,
    int SimulatedOccupiedPaths,
    int SimulatedStagedFiles);

public sealed record LogicalScheduleRehearsalResult(
    string PreviewDigest,
    string ScheduleDigest,
    ImmutableArray<LogicalRehearsalStep> Trace,
    ImmutableArray<AppError> Issues,
    bool IsConsistent)
{
    public bool CanExecuteFileMutation => false;
    public bool HasReservedPhysicalNames => false;
    public bool CanAutomaticallyRecover => false;
}
