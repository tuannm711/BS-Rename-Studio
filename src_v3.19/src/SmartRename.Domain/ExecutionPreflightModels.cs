using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Read-only preflight output, NOT an operation plan, approval or authorization.
/// Every observation becomes stale as soon as the filesystem changes.
/// </summary>
public sealed record ExecutionPreflightRow(
    Guid FileItemId,
    string SourcePath,
    string TargetPath,
    bool IsNoOp,
    bool RequiresTemporaryStaging,
    ImmutableArray<Guid> DependsOnFileItemIds,
    ImmutableArray<AppError> Issues);

public sealed record ExecutionPreflightResult(
    string PreviewDigest,
    ImmutableArray<ExecutionPreflightRow> Rows,
    ImmutableArray<AppError> Issues,
    bool CanContinueToApprovalDesign);

/// <summary>Filesystem observation. Not a locked file handle or a durable identity.</summary>
public enum PathObservationStatus { Missing, Present, Unavailable }
public sealed record PathObservation(
    PathObservationStatus Status,
    bool IsDirectory = false,
    bool IsReparsePoint = false,
    long? SizeBytes = null,
    DateTimeOffset? LastWriteUtc = null,
    string? FailureKind = null);
