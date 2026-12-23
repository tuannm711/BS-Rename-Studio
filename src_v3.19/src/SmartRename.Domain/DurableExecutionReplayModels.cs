using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// State of journal EVIDENCE, not the state of the Windows filesystem.
/// No disposition is an authorization to mutate or automatically recover files.
/// </summary>
public enum ExecutionEvidenceDisposition
{
    NoJournal,
    PreparedOnly,
    IntentRecorded,
    NeedsDiskInspectionAfterStart,
    NeedsDiskInspectionAfterApply,
    StepVerifiedAwaitingNext,
    AllStepsVerifiedNotCompleted,
    CompletionRecorded,
    InterruptedNeedsInspection,
    FailedNeedsInspection,
    UnsupportedProtocol,
    InvalidJournal
}

public enum ExecutionEvidenceStepPhase
{
    Pending,
    IntentRecorded,
    Started,
    Applied,
    Verified,
    Failed
}

public sealed record ExecutionEvidenceStep(int StepIndex, ExecutionEvidenceStepPhase Phase);

public sealed record ExecutionEvidenceAssessment(
    Guid OperationId,
    ExecutionEvidenceDisposition Disposition,
    int ExpectedSteps,
    string? ScheduleDigest,
    ImmutableArray<ExecutionEvidenceStep> Steps,
    ImmutableArray<string> Problems)
{
    /// <summary>Always false: journal integrity is not disk integrity or user authorization.</summary>
    public bool CanAutomaticallyResume => false;
    public bool CanAutomaticallyUndo => false;
}
