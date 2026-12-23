using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Read-only suggestion for where a symbolic temporary slot COULD be materialized.
/// Both absence observations can immediately become stale. No name has been created,
/// reserved, locked, approved or journaled by this model.
/// </summary>
public sealed record PhysicalStagingCandidate(
    Guid SlotId,
    Guid FileItemId,
    string SourcePath,
    string ProposedTemporaryPath,
    string ExpectedSourceIdentity,
    int StageStepSequence,
    int FinalizeStepSequence);

/// <summary>
/// Staging candidate inventory, NOT a physical reservation or execution plan.
/// A future executor must create a fresh journaled StageIntent and attempt the
/// handle-bound no-replace operation; it must not trust candidate availability.
/// </summary>
public sealed record ReadOnlyPhysicalStagingPlan(
    string PreviewDigest,
    string ScheduleDigest,
    string CandidateDigest,
    ImmutableArray<PhysicalStagingCandidate> Candidates,
    ImmutableArray<AppError> Issues,
    bool IsValid)
{
    public bool HasReservedPhysicalNames => false;
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyRecover => false;
}
