using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Observed locations at one instant after a suspected interruption. These are
/// observations, NOT proof of an OS mutation, authorization, or recovery instructions.
/// </summary>
public enum DiskReconciliationStatus
{
    ExpectedIdentityAtOriginal,
    ExpectedIdentityAtTarget,
    IdentityAtBothPaths,
    TargetOccupiedWhileSourceOriginal,
    TargetOccupiedByOther,
    ExpectedIdentityNotLocated,
    SourceReplacedOrMoved,
    ObservationUnstable,
    PathUnsafe,
    IdentityBaselineMissing,
    CaseAliasUnresolved,
    PhysicalStagingPathUnknown,
    UnsupportedObservation
}

public sealed record DiskReconciliationStep(
    int Sequence,
    Guid FileItemId,
    ExecutionEvidenceStepPhase JournalPhase,
    LogicalRenameKind LogicalKind,
    DiskReconciliationStatus DiskStatus,
    string? SourcePath,
    string? TargetPath,
    WindowsIdentityObservation? Source,
    WindowsIdentityObservation? Target,
    ImmutableArray<string> Warnings);

/// <summary>
/// Always advisory and read-only. Even an identity match is not proof of a
/// completed rename. In particular this object cannot authorize Execute/Undo.
/// </summary>
public sealed record DiskReconciliationReport(
    Guid OperationId,
    ExecutionEvidenceDisposition JournalDisposition,
    string? ScheduleDigest,
    ImmutableArray<DiskReconciliationStep> Steps,
    ImmutableArray<string> Problems)
{
    public bool CanAutomaticallyResume => false;
    public bool CanAutomaticallyUndo => false;
    public bool CanExecuteFileMutation => false;
    public bool RequiresManualReview => true;
}
