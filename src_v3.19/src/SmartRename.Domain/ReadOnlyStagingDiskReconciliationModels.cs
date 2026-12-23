using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// A CONDITIONAL, read-only disk observation: the operator-proposed staging paths
/// happen to contain the expected File IDs at observation time. A sealed intent
/// is NOT an execution-time binding, reservation, or proof of the physical path
/// that was used. No automatic file mutation or recovery is ever permitted.
/// </summary>
public sealed record ReadOnlyStagingDiskReconciliationReport(
    Guid OperationId,
    Guid StagingIntentId,
    string ScheduleDigest,
    string CandidateDigest,
    int VerifiedForwardSteps,
    string? ObservationDigest,
    ImmutableArray<VerifiedPrefixDiskCheckpointRow> Rows,
    ImmutableArray<string> Issues,
    bool MatchesCandidateHypothesisAtObservationTime)
{
    public bool HasVerifiedExecutedStageBinding => false;
    public bool HasHeldFileLocks => false;
    public bool IsAtomicDiskSnapshot => false;
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyUndo => false;
    public bool CanAutomaticallyResume => false;
    public bool CanAutomaticallyRecover => false;
}
