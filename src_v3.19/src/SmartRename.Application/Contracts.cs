using System.Collections.Immutable;
using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>All UI/CLI mutations must go via application services, not direct File.Move.</summary>
public interface IFileScanner
{
    IAsyncEnumerable<FileEntry> EnumerateAsync(ScanOptions options, CancellationToken cancellationToken);
}
public interface IMetadataProvider
{
    string ProviderId { get; }
    bool CanRead(FileDescriptor file, MetadataRequest request);
    Task<MetadataReadResult> ReadAsync(FileDescriptor file, MetadataRequest request, CancellationToken cancellationToken);
}
public interface IMetadataService
{
    Task<MetadataBundle> GetAsync(
        FileDescriptor file,
        IReadOnlySet<string> requiredKeys,
        MetadataPolicy policy,
        CancellationToken cancellationToken);
}
public interface IRuleCompiler
{
    RuleCompileResult Compile(RuleSetDefinition definition);
}
public interface IPreviewService
{
    IAsyncEnumerable<PreviewChange> PreviewAsync(WorkspaceSnapshot snapshot, CancellationToken cancellationToken);
}
/// <summary>Read-only batch validation. Does not approve or execute an operation.</summary>
public interface IPreviewValidationService
{
    Task<ValidatedPreview> ValidateAsync(WorkspaceSnapshot snapshot,
        IReadOnlyDictionary<Guid, string>? manualNames, CancellationToken cancellationToken);
}
/// <summary>
/// M5 read-only preflight: never mutates files, issues no approval and no executable plan.
/// The future execution service must inspect filesystem identities again under its own locks.
/// </summary>
public interface IExecutionPreflightService
{
    Task<ExecutionPreflightResult> InspectAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, CancellationToken cancellationToken);
}

/// <summary>Filesystem read abstraction so preflight can be deterministically tested.</summary>
public interface IPathObservationReader
{
    ValueTask<PathObservation> ReadAsync(string absolutePath, CancellationToken cancellationToken);
}

/// <summary>
/// M5 review only: binds an explicit user acknowledgement to a short-lived, exact
/// read-only preflight manifest. Never returns ApprovedOperationPlan or permits I/O writes.
/// </summary>
public interface IOperationReviewService
{
    Task<OperationReviewDraft> PrepareAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, CancellationToken cancellationToken);
    Task<ReviewAcknowledgementResult> AcknowledgeAsync(Guid reviewId,
        string manifestDigest, bool userConfirmed, bool stagingAcknowledged,
        CancellationToken cancellationToken);
}

/// <summary>
/// Purely logical ordering based on a fresh read-only preflight, with symbolic
/// temporary slots. Does not touch disk and cannot authorize an operation.
/// </summary>
public interface IReadOnlyRenameScheduleService
{
    ReadOnlyRenameSchedule Build(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight);
}

/// <summary>Windows handle identity observation; never requests delete/rename access.</summary>
public interface IWindowsFileIdentityReader
{
    ValueTask<WindowsIdentityObservation> ObserveAsync(string canonicalAbsolutePath,
        CancellationToken cancellationToken);
}

/// <summary>Re-observes identities and occupancy; never authorizes filesystem writes.</summary>
public interface IReadOnlyFileIdentityAuditService
{
    Task<ReadOnlyFileIdentityAudit> AuditAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, CancellationToken cancellationToken);
}

/// <summary>Inspection of a previously journaled plan against current disk identities.
/// Never grants an execution or recovery authorization.</summary>
public interface IReadOnlyDiskReconciliationService
{
    Task<DiskReconciliationReport> ReconcileAsync(Guid operationId,
        WorkspaceSnapshot snapshot, ValidatedPreview preview,
        ExecutionPreflightResult preflight, ReadOnlyRenameSchedule schedule,
        CancellationToken cancellationToken);
}

public interface IOperationPlanner
{
    Task<OperationPlanResult> PlanAsync(ValidatedPreview preview, CancellationToken cancellationToken);
}
public interface IOperationExecutor
{
    Task<OperationResult> ExecuteAsync(ApprovedOperationPlan plan, CancellationToken cancellationToken);
}
public interface IRecoveryService
{
    Task<RecoveryInspection> InspectAsync(Guid operationId, CancellationToken cancellationToken);
    Task<RecoveryResult> ApplyAsync(ApprovedRecoveryPlan plan, CancellationToken cancellationToken);
}
public interface IMappingResolver
{
    Task<MappingSnapshot> ResolveAsync(WorkspaceSnapshot workspace, CancellationToken cancellationToken);
}
public interface IOperationJournal
{
    Task AppendEventAsync(Guid operationId, string eventType, string eventJson, CancellationToken cancellationToken);
}
/// <summary>Read-only replay/audit. A verified journal is NOT an execution approval.</summary>
/// <summary>Read-only, fail-closed replay. Never grants execution or recovery permissions.</summary>
public interface IReadOnlyExecutionStateInspector
{
    Task<ExecutionEvidenceAssessment> InspectAsync(Guid operationId, CancellationToken cancellationToken);
}
public interface IOperationJournalReader
{
    Task<IReadOnlyList<OperationJournalEvent>> ReadEventsAsync(Guid operationId, CancellationToken cancellationToken);
    Task<OperationJournalIntegrity> VerifyAsync(Guid operationId, CancellationToken cancellationToken);
    Task<IReadOnlyList<Guid>> ListOperationIdsAsync(CancellationToken cancellationToken);
}
public interface IClock
{
    DateTimeOffset UtcNow { get; }
}

/// <summary>Random opaque staging-name token. Injectable solely to test collision paths.
/// Implementations must be cryptographically unpredictable for real operation preparation.</summary>
public interface IStagingTokenSource
{
    string NextToken();
}

/// <summary>
/// M5 v2.6: evaluates temporary-name CANDIDATES for a previously validated logical
/// rename schedule. No reservations, journal mutations, File.Move or authorization.
/// </summary>
public interface IReadOnlyPhysicalStagingPreparationService
{
    Task<ReadOnlyPhysicalStagingPlan> PrepareAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, CancellationToken cancellationToken);
}

/// <summary>
/// M5 v2.7: durable record of a read-only staging candidate inventory. This protocol uses
/// its own operation identifier, separate from an execution/review operation journal.
/// Nothing returned by this service is an approval or a filesystem reservation.
/// </summary>
/// <summary>
/// v2.8: fail-closed read-only reconciliation of Workspace, current preview,
/// schedule, sealed staging intent and fresh filesystem observations.
/// Does not write a journal, reserve names, approve or execute renames.
/// </summary>
public interface IReadOnlyExecutionReadinessService
{
    Task<ReadOnlyExecutionReadinessReport> InspectAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule, ReadOnlyPhysicalStagingPlan stagingPlan,
        Guid stagingIntentId, CancellationToken cancellationToken);
}

public interface IDurableStagingIntentService
{
    Task<DurableStagingIntentInspection> RecordAsync(ReadOnlyPhysicalStagingPlan plan,
        CancellationToken cancellationToken);
    Task<DurableStagingIntentInspection> InspectAsync(Guid intentId,
        CancellationToken cancellationToken);
}
