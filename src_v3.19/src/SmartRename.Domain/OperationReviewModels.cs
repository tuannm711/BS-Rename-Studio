using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// A short-lived, read-only review of a specific workspace and preview.
/// NOT an ApprovedOperationPlan, lock, capability or permission to mutate files.
/// Paths are private; never include a review row in telemetry.
/// </summary>
public sealed record OperationReviewRow(
    Guid FileItemId,
    string SourcePath,
    string TargetPath,
    bool RequiresTemporaryStaging,
    ImmutableArray<Guid> DependsOnFileItemIds);

public sealed record OperationReviewDraft(
    Guid ReviewId,
    Guid WorkspaceId,
    string SnapshotDigest,
    string PreviewDigest,
    string ManifestDigest,
    DateTimeOffset ExpiresAtUtc,
    ImmutableArray<OperationReviewRow> Rows,
    ImmutableArray<AppError> Issues,
    bool IsReviewable);

public enum ReviewAcknowledgementStatus
{
    Recorded,
    Declined,
    UnknownOrConsumed,
    Expired,
    ManifestMismatch,
    StagingNotAcknowledged
}

/// <summary>
/// Acknowledgement records user intent only. It cannot be converted to an executable plan.
/// </summary>
public sealed record ReviewAcknowledgementResult(
    Guid ReviewId,
    ReviewAcknowledgementStatus Status,
    DateTimeOffset? RecordedAtUtc = null);
