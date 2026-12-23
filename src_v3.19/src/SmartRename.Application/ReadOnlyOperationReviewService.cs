using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>
/// A fail-closed review/intent recorder. No source-file writes, token for execution,
/// or durable permission is produced here. A future executor MUST use its own
/// OS-handle identity validation and protected target staging before every rename.
/// </summary>
public sealed class ReadOnlyOperationReviewService : IOperationReviewService, IDisposable
{
    private sealed record Pending(OperationReviewDraft Draft);
    private readonly IExecutionPreflightService _preflight;
    private readonly IOperationJournal _journal;
    private readonly IClock _clock;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private readonly Dictionary<Guid, Pending> _pending = new();
    private readonly TimeSpan _reviewLifetime;
    private const int MaxPending = 32;
    private const int MaxRows = 10000;

    public ReadOnlyOperationReviewService(IExecutionPreflightService preflight,
        IOperationJournal journal, IClock clock, TimeSpan? reviewLifetime = null)
    {
        _preflight = preflight ?? throw new ArgumentNullException(nameof(preflight));
        _journal = journal ?? throw new ArgumentNullException(nameof(journal));
        _clock = clock ?? throw new ArgumentNullException(nameof(clock));
        _reviewLifetime = reviewLifetime ?? TimeSpan.FromMinutes(10);
        if (_reviewLifetime <= TimeSpan.Zero || _reviewLifetime > TimeSpan.FromHours(1))
            throw new ArgumentOutOfRangeException(nameof(reviewLifetime),
                "Review lifetime must be positive and at most one hour.");
    }

    public async Task<OperationReviewDraft> PrepareAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        cancellationToken.ThrowIfCancellationRequested();
        var now = _clock.UtcNow;
        var issues = ImmutableArray.CreateBuilder<AppError>();

        var changes = preview.Changes.IsDefault
            ? ImmutableArray<PreviewChange>.Empty : preview.Changes;
        if (string.IsNullOrWhiteSpace(snapshot.SnapshotDigest) ||
            string.IsNullOrWhiteSpace(preview.SnapshotDigest) ||
            !string.Equals(ValidatedPreviewDigest.Calculate(snapshot, changes),
                preview.SnapshotDigest, StringComparison.Ordinal))
        {
            issues.Add(Blocking("M5_REVIEW_SNAPSHOT_STALE",
                "Preview content does not match this workspace snapshot. Regenerate preview."));
            return Rejected(snapshot, preview, now, issues.ToImmutable());
        }
        if (snapshot.WorkspaceId == Guid.Empty || !preview.Validation.IsValid)
        {
            issues.Add(Blocking("M5_REVIEW_NOT_VALID",
                "A valid workspace and preview are required."));
            return Rejected(snapshot, preview, now, issues.ToImmutable());
        }

        // A preflight is sampled now; it is NOT a lock and can become stale immediately.
        var checkedRows = await _preflight.InspectAsync(snapshot, preview, cancellationToken)
            .ConfigureAwait(false);
        issues.AddRange(checkedRows.Issues);
        if (!checkedRows.CanContinueToApprovalDesign ||
            !string.Equals(checkedRows.PreviewDigest, preview.SnapshotDigest, StringComparison.Ordinal))
            issues.Add(Blocking("M5_REVIEW_PREFLIGHT_BLOCKED",
                "The read-only filesystem preflight is blocked or refers to another preview."));

        var preflightRows = checkedRows.Rows.IsDefault
            ? ImmutableArray<ExecutionPreflightRow>.Empty : checkedRows.Rows;
        // Verify preflight output matches exactly the validated preview, including
        // no-op rows, instead of treating an injected/misconfigured adapter as trusted.
        var previewById = changes.GroupBy(c => c.FileItemId).ToArray();
        var preflightById = preflightRows.GroupBy(r => r.FileItemId).ToArray();
        if (previewById.Any(g => g.Count() != 1) ||
            preflightById.Any(g => g.Count() != 1) ||
            changes.Length != preflightRows.Length ||
            preflightRows.Any(row => !changes.Any(change =>
                change.FileItemId == row.FileItemId &&
                string.Equals(change.OriginalPath, row.SourcePath, StringComparison.Ordinal) &&
                string.Equals(change.EffectiveTargetPath, row.TargetPath, StringComparison.Ordinal) &&
                row.IsNoOp == string.Equals(change.OriginalPath, change.EffectiveTargetPath,
                    StringComparison.Ordinal))))
            issues.Add(Blocking("M5_REVIEW_PREFLIGHT_MISMATCH",
                "Preflight observations do not correspond exactly to the preview."));

        var active = preflightRows.Where(row => !row.IsNoOp)
            .OrderBy(row => row.SourcePath, StringComparer.OrdinalIgnoreCase)
            .ThenBy(row => row.SourcePath, StringComparer.Ordinal)
            .ThenBy(row => row.FileItemId)
            .ToArray();
        if (active.Length == 0 || active.Length > MaxRows)
            issues.Add(Blocking("M5_REVIEW_BATCH_SIZE",
                "Review must include between 1 and 10,000 changed files."));
        var activeIds = active.Select(r => r.FileItemId).ToHashSet();
        if (active.Any(r => r.FileItemId == Guid.Empty) || activeIds.Count != active.Length)
            issues.Add(Blocking("M5_REVIEW_DUPLICATE_ID", "Review has invalid file identities."));
        if (active.Any(r => r.DependsOnFileItemIds.Any(id => !activeIds.Contains(id))))
            issues.Add(Blocking("M5_REVIEW_DEPENDENCY_INVALID",
                "Preflight has a dependency outside the changed-file set."));
        if (active.Any(r => r.Issues.Any(i => i.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal)))
            issues.Add(Blocking("M5_REVIEW_ROW_BLOCKED", "At least one file is blocked by preflight."));
        if (issues.Any(i => i.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal))
            return Rejected(snapshot, preview, now, issues.ToImmutable());

        var rows = active.Select(r => new OperationReviewRow(r.FileItemId, r.SourcePath,
            r.TargetPath, r.RequiresTemporaryStaging,
            r.DependsOnFileItemIds.IsDefault ? ImmutableArray<Guid>.Empty :
                r.DependsOnFileItemIds)).ToImmutableArray();
        var reviewId = Guid.NewGuid();
        var expires = now.Add(_reviewLifetime);
        var digest = CalculateManifestDigest(reviewId, snapshot, preview, expires, rows);
        var draft = new OperationReviewDraft(reviewId, snapshot.WorkspaceId,
            snapshot.SnapshotDigest, preview.SnapshotDigest, digest, expires, rows,
            issues.ToImmutable(), true);
        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            RemoveExpired(now);
            // A later review of the same workspace supersedes its earlier drafts.
            foreach (var id in _pending.Where(x => x.Value.Draft.WorkspaceId ==
                snapshot.WorkspaceId).Select(x => x.Key).ToArray()) _pending.Remove(id);
            if (_pending.Count >= MaxPending)
                return Rejected(snapshot, preview, now,
                    ImmutableArray.Create(Blocking("M5_REVIEW_TOO_MANY",
                        "Too many open reviews; close or allow an older review to expire.")));
            _pending.Add(reviewId, new Pending(draft));
        }
        finally { _gate.Release(); }
        return draft;
    }

    public async Task<ReviewAcknowledgementResult> AcknowledgeAsync(Guid reviewId,
        string manifestDigest, bool userConfirmed, bool stagingAcknowledged,
        CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (!userConfirmed)
            return new(reviewId, ReviewAcknowledgementStatus.Declined);
        await _gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (!_pending.TryGetValue(reviewId, out var pending))
                return new(reviewId, ReviewAcknowledgementStatus.UnknownOrConsumed);
            var draft = pending.Draft;
            if (_clock.UtcNow >= draft.ExpiresAtUtc)
            {
                _pending.Remove(reviewId);
                return new(reviewId, ReviewAcknowledgementStatus.Expired);
            }
            var expected = Encoding.ASCII.GetBytes(draft.ManifestDigest);
            var provided = Encoding.ASCII.GetBytes(manifestDigest ?? string.Empty);
            if (expected.Length != provided.Length ||
                !CryptographicOperations.FixedTimeEquals(expected, provided))
                return new(reviewId, ReviewAcknowledgementStatus.ManifestMismatch);
            if (draft.Rows.Any(row => row.RequiresTemporaryStaging) && !stagingAcknowledged)
                return new(reviewId, ReviewAcknowledgementStatus.StagingNotAcknowledged);

            var now = _clock.UtcNow;
            var eventJson = JsonSerializer.Serialize(new
            {
                ReviewId = reviewId,
                ManifestDigest = draft.ManifestDigest,
                WorkspaceId = draft.WorkspaceId,
                SnapshotDigest = draft.SnapshotDigest,
                ChangedFileCount = draft.Rows.Length,
                TemporaryStagingRequired = draft.Rows.Any(r => r.RequiresTemporaryStaging),
                AcknowledgedAtUtc = now,
                ReadOnly = true,
                ExecutionAuthorized = false
            });
            // Journal append failure is NOT reported as success; no source paths are logged.
            await _journal.AppendEventAsync(reviewId, "ReviewAcknowledged", eventJson,
                cancellationToken).ConfigureAwait(false);
            _pending.Remove(reviewId);  // single use within this application process
            return new(reviewId, ReviewAcknowledgementStatus.Recorded, now);
        }
        finally { _gate.Release(); }
    }

    private void RemoveExpired(DateTimeOffset now)
    {
        foreach (var id in _pending.Where(x => now >= x.Value.Draft.ExpiresAtUtc)
            .Select(x => x.Key).ToArray()) _pending.Remove(id);
    }

    private static OperationReviewDraft Rejected(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, DateTimeOffset now, ImmutableArray<AppError> issues) =>
        new(Guid.Empty, snapshot.WorkspaceId, snapshot.SnapshotDigest,
            preview.SnapshotDigest, string.Empty, now,
            ImmutableArray<OperationReviewRow>.Empty, issues, false);

    private static AppError Blocking(string code, string message) => new(
        code, ErrorSeverity.Blocking, message, new ErrorLocation("M5.Review"),
        "Refresh the workspace and preview, resolve conflicts, and review the entire batch again.");

    private static string CalculateManifestDigest(Guid reviewId, WorkspaceSnapshot snapshot,
        ValidatedPreview preview, DateTimeOffset expires, ImmutableArray<OperationReviewRow> rows)
    {
        using var memory = new MemoryStream();
        using (var writer = new BinaryWriter(memory, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-M5-ReviewManifest-v1");
            writer.Write(reviewId.ToByteArray());
            writer.Write(snapshot.WorkspaceId.ToByteArray());
            writer.Write(snapshot.SnapshotDigest);
            writer.Write(preview.SnapshotDigest);
            writer.Write(snapshot.RegistryVersion ?? string.Empty);
            writer.Write(snapshot.MappingDigest ?? string.Empty);
            writer.Write(expires.ToUniversalTime().Ticks);
            writer.Write(rows.Length);
            foreach (var row in rows)
            {
                writer.Write(row.FileItemId.ToByteArray());
                writer.Write(row.SourcePath);
                writer.Write(row.TargetPath);
                writer.Write(row.RequiresTemporaryStaging);
                writer.Write(row.DependsOnFileItemIds.Length);
                foreach (var dependency in row.DependsOnFileItemIds.OrderBy(id => id))
                    writer.Write(dependency.ToByteArray());
            }
        }
        return Convert.ToHexString(SHA256.HashData(memory.ToArray()));
    }

    public void Dispose() => _gate.Dispose();
}
