using System.Collections.Immutable;

namespace SmartRename.Domain;

public enum ActionKind { Rename, Move, Copy, RenameDirectory }
public enum OperationState
{
    Draft, Validated, Approved, Executing,
    Completed, CompletedWithErrors, Interrupted, Cancelled,
    RecoveryInspected, RecoveryApproved, Recovered, NeedsManualAction
}
public enum OperationStepState
{
    Planned, PreconditionChecked, Started, Applied,
    Verified, Completed, Failed, Skipped, UnknownAfterCrash
}
public enum VerificationMode { MetadataAndSize, ContentHash }

public sealed record OperationStepPlan(
    Guid StepId,
    Guid FileItemId,
    ActionKind Action,
    string SourcePath,
    string TargetPath,
    string? TemporaryPath,
    ImmutableArray<Guid> DependencyIds,
    string SourceFingerprint,
    VerificationMode Verification,
    ImmutableArray<string> RiskFlags);

public sealed record OperationPlan(
    Guid PlanId,
    Guid WorkspaceId,
    string SnapshotDigest,
    int PlanVersion,
    ImmutableArray<OperationStepPlan> Steps);

public sealed record OperationPlanResult(
    OperationPlan? Plan,
    ImmutableArray<AppError> Issues);

/// <summary>
/// M0 transport contract only. M5 must restrict creation to an approval service
/// that rechecks the signed plan/snapshot and authorization before execution.
/// </summary>
public sealed record ApprovedOperationPlan(OperationPlan Plan, DateTimeOffset ApprovedAtUtc);

public sealed record OperationResult(
    Guid PlanId,
    OperationState State,
    ImmutableArray<AppError> Issues);

public sealed record RecoveryInspection(
    Guid OperationId,
    OperationState State,
    ImmutableArray<AppError> Issues,
    bool CanAutoRecover);

public sealed record ApprovedRecoveryPlan(Guid OperationId, string InspectedFingerprint, DateTimeOffset ApprovedAtUtc);
public sealed record RecoveryResult(Guid OperationId, OperationState State, ImmutableArray<AppError> Issues);
