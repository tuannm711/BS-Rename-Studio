using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Review tests only write to a fake in-memory journal; no user files are touched.</summary>
public sealed class M5ReadOnlyReviewTests
{
    private static readonly DateTimeOffset Now = new(2026, 10, 31, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public async Task ExactPreview_CanBeReviewedAndAcknowledgedOnce()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        var preflight = new FakePreflight();
        using var review = new ReadOnlyOperationReviewService(preflight, journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        Assert.True(draft.IsReviewable);
        Assert.Single(draft.Rows);
        Assert.Equal(64, draft.ManifestDigest.Length);
        Assert.Single(preflight.Invocations);
        var accepted = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            userConfirmed: true, stagingAcknowledged: false, default);
        Assert.Equal(ReviewAcknowledgementStatus.Recorded, accepted.Status);
        var repeated = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            true, false, default);
        Assert.Equal(ReviewAcknowledgementStatus.UnknownOrConsumed, repeated.Status);
        Assert.Single(journal.Events);
        Assert.Equal("ReviewAcknowledged", journal.Events[0].Kind);
        using var payload = JsonDocument.Parse(journal.Events[0].Json);
        Assert.False(payload.RootElement.GetProperty("ExecutionAuthorized").GetBoolean());
        Assert.DoesNotContain(draft.Rows[0].SourcePath, journal.Events[0].Json,
            StringComparison.Ordinal);
    }

    [Fact]
    public async Task ChangedWorkspaceOrTamperedPreview_FailsClosedBeforePreflight()
    {
        var (snapshot, preview) = Sample();
        var preflight = new FakePreflight();
        using var review = new ReadOnlyOperationReviewService(preflight, new FakeJournal(), new FakeClock());
        var changed = snapshot with { SnapshotDigest = "NEW-SCAN" };
        var stale = await review.PrepareAsync(changed, preview, default);
        Assert.False(stale.IsReviewable);
        Assert.Contains(stale.Issues, e => e.Code == "M5_REVIEW_SNAPSHOT_STALE");
        var altered = preview with { Changes = preview.Changes.SetItem(0,
            preview.Changes[0] with { EffectiveTargetPath = @"C:\\Elsewhere\\X.txt" }) };
        var modified = await review.PrepareAsync(snapshot, altered, default);
        Assert.False(modified.IsReviewable);
        Assert.Empty(preflight.Invocations);
    }

    [Fact]
    public async Task ForgedManifestAndAbsentUserConsent_DoNotAppend()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(new FakePreflight(), journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        var declined = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            false, false, default);
        var wrong = await review.AcknowledgeAsync(draft.ReviewId, new string('0', 64),
            true, false, default);
        Assert.Equal(ReviewAcknowledgementStatus.Declined, declined.Status);
        Assert.Equal(ReviewAcknowledgementStatus.ManifestMismatch, wrong.Status);
        Assert.Empty(journal.Events);
        Assert.Equal(ReviewAcknowledgementStatus.Recorded,
            (await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
                true, false, default)).Status);
    }

    [Fact]
    public async Task StagingNeedsSeparateAcknowledgement()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(
            new FakePreflight { RequiresStaging = true }, journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        Assert.True(draft.Rows[0].RequiresTemporaryStaging);
        var no = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            true, false, default);
        Assert.Equal(ReviewAcknowledgementStatus.StagingNotAcknowledged, no.Status);
        Assert.Empty(journal.Events);
        var yes = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            true, true, default);
        Assert.Equal(ReviewAcknowledgementStatus.Recorded, yes.Status);
    }

    [Fact]
    public async Task ExpiredReviewCannotBeAcknowledged()
    {
        var (snapshot, preview) = Sample();
        var clock = new FakeClock();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(new FakePreflight(), journal,
            clock, TimeSpan.FromSeconds(30));
        var draft = await review.PrepareAsync(snapshot, preview, default);
        clock.Time = clock.Time.AddSeconds(31);
        var result = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            true, false, default);
        Assert.Equal(ReviewAcknowledgementStatus.Expired, result.Status);
        Assert.Empty(journal.Events);
    }

    [Fact]
    public async Task BlockedPreflightIsNotReviewable()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(
            new FakePreflight { Blocked = true }, journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        Assert.False(draft.IsReviewable);
        Assert.Equal(Guid.Empty, draft.ReviewId);
        Assert.Contains(draft.Issues, e => e.Code == "M5_REVIEW_PREFLIGHT_BLOCKED");
        Assert.Empty(journal.Events);
    }

    [Fact]
    public async Task JournalFailureCannotClaimReviewRecorded()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal { Fail = true };
        using var review = new ReadOnlyOperationReviewService(new FakePreflight(), journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        await Assert.ThrowsAsync<IOException>(() => review.AcknowledgeAsync(draft.ReviewId,
            draft.ManifestDigest, true, false, default));
        Assert.Empty(journal.Events);
        journal.Fail = false;
        var outcome = await review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
            true, false, default);
        Assert.Equal(ReviewAcknowledgementStatus.Recorded, outcome.Status);
    }

    [Fact]
    public async Task CancelledAcknowledgementLeavesJournalUnchanged()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(new FakePreflight(), journal, new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            review.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest, true, false, cts.Token));
        Assert.Empty(journal.Events);
    }

    [Fact]
    public async Task NewReviewForSameWorkspaceInvalidatesOldReview()
    {
        var (snapshot, preview) = Sample();
        var journal = new FakeJournal();
        using var review = new ReadOnlyOperationReviewService(new FakePreflight(), journal, new FakeClock());
        var older = await review.PrepareAsync(snapshot, preview, default);
        var newer = await review.PrepareAsync(snapshot, preview, default);
        Assert.NotEqual(older.ReviewId, newer.ReviewId);
        Assert.Equal(ReviewAcknowledgementStatus.UnknownOrConsumed,
            (await review.AcknowledgeAsync(older.ReviewId, older.ManifestDigest,
                true, false, default)).Status);
        Assert.Equal(ReviewAcknowledgementStatus.Recorded,
            (await review.AcknowledgeAsync(newer.ReviewId, newer.ManifestDigest,
                true, false, default)).Status);
        Assert.Single(journal.Events);
    }

    [Fact]
    public async Task PreflightPathMismatchIsRejectedEvenIfAdapterClaimsReady()
    {
        var (snapshot, preview) = Sample();
        using var review = new ReadOnlyOperationReviewService(
            new FakePreflight { OverrideTarget = @"C:\Other\Unrelated.txt" },
            new FakeJournal(), new FakeClock());
        var draft = await review.PrepareAsync(snapshot, preview, default);
        Assert.False(draft.IsReviewable);
        Assert.Contains(draft.Issues, e => e.Code == "M5_REVIEW_PREFLIGHT_MISMATCH");
    }

    private static (WorkspaceSnapshot Snapshot, ValidatedPreview Preview) Sample()
    {
        var id = Guid.NewGuid();
        var source = Path.Combine(Path.GetTempPath(), "srs-review-sample", "A.txt");
        var target = Path.Combine(Path.GetDirectoryName(source)!, "B.txt");
        var file = new FileEntry(new FileDescriptor(id, source, false, 123, Now, null),
            Path.GetDirectoryName(source)!, "A.txt", false);
        var snapshot = new WorkspaceSnapshot("scan-fingerprint", Guid.NewGuid(),
            ImmutableArray.Create(file),
            new RuleSetDefinition(1, Guid.NewGuid(), "test", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "metadata-v1", null, Now);
        var change = new PreviewChange(id, source, target, target, PreviewState.Valid,
            false, ImmutableArray<PreviewRuleTrace>.Empty, ImmutableArray<AppError>.Empty);
        var changes = ImmutableArray.Create(change);
        var preview = new ValidatedPreview(ValidatedPreviewDigest.Calculate(snapshot, changes),
            changes, new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        return (snapshot, preview);
    }

    private sealed class FakeClock : IClock
    {
        public DateTimeOffset Time { get; set; } = Now;
        public DateTimeOffset UtcNow => Time;
    }

    private sealed class FakeJournal : IOperationJournal
    {
        public bool Fail { get; set; }
        public List<(Guid Id, string Kind, string Json)> Events { get; } = new();
        public Task AppendEventAsync(Guid id, string type, string json, CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            if (Fail) throw new IOException("Test journal error");
            Events.Add((id, type, json));
            return Task.CompletedTask;
        }
    }

    private sealed class FakePreflight : IExecutionPreflightService
    {
        public bool Blocked { get; init; }
        public bool RequiresStaging { get; init; }
        public string? OverrideTarget { get; init; }
        public List<Guid> Invocations { get; } = new();
        public Task<ExecutionPreflightResult> InspectAsync(WorkspaceSnapshot snapshot,
            ValidatedPreview preview, CancellationToken ct)
        {
            Invocations.Add(snapshot.WorkspaceId);
            var changes = preview.Changes.Select(c => new ExecutionPreflightRow(
                c.FileItemId, c.OriginalPath, OverrideTarget ?? c.EffectiveTargetPath, false,
                RequiresStaging, ImmutableArray<Guid>.Empty, ImmutableArray<AppError>.Empty));
            return Task.FromResult(new ExecutionPreflightResult(preview.SnapshotDigest,
                changes.ToImmutableArray(), ImmutableArray<AppError>.Empty, !Blocked));
        }
    }
}
