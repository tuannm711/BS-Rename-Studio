using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>SQLite tests write exclusively into a random test-local directory.</summary>
public sealed class M5DurableStagingIntentTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "srs-staging-intent-tests-" + Guid.NewGuid().ToString("N"));
    private const string Identity = "0123456789ABCDEF:0123456789ABCDEF0123456789ABCDEF";
    private static readonly string Digest1 = new('A', 64);
    private static readonly string Digest2 = new('B', 64);

    private (SqliteOperationJournal Journal, DurableStagingIntentService Service) Open()
    {
        Directory.CreateDirectory(_dir);
        var journal = new SqliteOperationJournal(Path.Combine(_dir, "operation.db"));
        return (journal, new DurableStagingIntentService(journal, journal));
    }

    private ReadOnlyPhysicalStagingPlan Plan(int count = 1)
    {
        var items = ImmutableArray.CreateBuilder<PhysicalStagingCandidate>();
        for (int i = 0; i < count; i++)
        {
            var source = Path.Combine(_dir, $"File{i}.txt");
            var stage = Path.Combine(_dir, ".srs-stage-" + i.ToString("x32") + ".tmp");
            items.Add(new PhysicalStagingCandidate(Guid.NewGuid(), Guid.NewGuid(),
                Path.GetFullPath(source), Path.GetFullPath(stage), Identity, 1 + i, 10 + i));
        }
        var entries = items.ToImmutable();
        return new ReadOnlyPhysicalStagingPlan(Digest1, Digest2,
            PhysicalStagingCandidateDigest.Calculate(Digest1, Digest2, entries),
            entries, ImmutableArray<AppError>.Empty, true);
    }

    [Fact]
    public async Task SealedIntent_SurvivesReopeningDatabaseWithoutRenamingFiles()
    {
        var p = Plan(2);
        var (journal, service) = Open();
        var result = await service.RecordAsync(p, default);
        Assert.Equal(StagingIntentStatus.Sealed, result.Status);
        Assert.Equal(2, result.Entries.Length);
        Assert.False(result.HasReservedPhysicalNames);
        Assert.False(result.CanExecuteFileMutation);
        Assert.False(result.CanAutomaticallyRecover);
        Assert.All(p.Candidates, entry => Assert.False(File.Exists(entry.ProposedTemporaryPath)));
        Assert.Equal(4, (await journal.ReadEventsAsync(result.IntentId, default)).Count);

        var reopened = new SqliteOperationJournal(Path.Combine(_dir, "operation.db"));
        var inspected = await new DurableStagingIntentService(reopened, reopened)
            .InspectAsync(result.IntentId, default);
        Assert.Equal(StagingIntentStatus.Sealed, inspected.Status);
        Assert.Equal(p.CandidateDigest, inspected.CandidateDigest);
        Assert.Equal(p.Candidates, inspected.Entries);
    }

    [Fact]
    public async Task TamperedCandidateDigest_RejectedBeforeWritingAnyJournalEntry()
    {
        var plan = Plan();
        var (journal, service) = Open();
        await Assert.ThrowsAsync<ArgumentException>(() => service.RecordAsync(
            plan with { CandidateDigest = new string('C', 64) }, default));
        Assert.Empty(await journal.ListOperationIdsAsync(default));
    }

    [Fact]
    public async Task ForgedTemporaryPath_RejectedEvenWithValidRecomputedDigest()
    {
        var plan = Plan();
        var badItems = plan.Candidates.SetItem(0, plan.Candidates[0] with
            { ProposedTemporaryPath = Path.Combine(_dir, "outside.tmp") });
        var forged = plan with { Candidates = badItems,
            CandidateDigest = PhysicalStagingCandidateDigest.Calculate(plan.PreviewDigest, plan.ScheduleDigest, badItems) };
        var (_, service) = Open();
        await Assert.ThrowsAsync<ArgumentException>(() => service.RecordAsync(forged, default));
    }

    [Fact]
    public async Task InterruptedRecordingIsIncomplete_AndNeverAuthorizesMutation()
    {
        var plan = Plan();
        var id = Guid.NewGuid();
        var (journal, service) = Open();
        await journal.AppendEventAsync(id, "PhysicalStageIntentOpened", JsonSerializer.Serialize(new
        {
            ProtocolVersion = 1, PreviewDigest = plan.PreviewDigest, ScheduleDigest = plan.ScheduleDigest,
            CandidateDigest = plan.CandidateDigest, EntryCount = 1
        }), default);
        var result = await service.InspectAsync(id, default);
        Assert.Equal(StagingIntentStatus.Incomplete, result.Status);
        Assert.False(result.CanExecuteFileMutation);
        Assert.False(result.CanAutomaticallyRecover);
    }

    [Fact]
    public async Task TruncatedIntentBeforeSeal_RemainsIncomplete()
    {
        var plan = Plan();
        var id = Guid.NewGuid();
        var (journal, service) = Open();
        await journal.AppendEventAsync(id, "PhysicalStageIntentOpened", JsonSerializer.Serialize(new
        {
            ProtocolVersion = 1, PreviewDigest = plan.PreviewDigest, ScheduleDigest = plan.ScheduleDigest,
            CandidateDigest = plan.CandidateDigest, EntryCount = 1
        }), default);
        await journal.AppendEventAsync(id, "PhysicalStageCandidateRecorded", JsonSerializer.Serialize(new
        {
            ProtocolVersion = 1, Index = 1, Candidate = plan.Candidates[0]
        }), default);
        Assert.Equal(StagingIntentStatus.Incomplete, (await service.InspectAsync(id, default)).Status);
    }

    [Fact]
    public async Task PrematureSealIsInvalid()
    {
        var plan = Plan();
        var id = Guid.NewGuid();
        var (journal, service) = Open();
        await journal.AppendEventAsync(id, "PhysicalStageIntentOpened", JsonSerializer.Serialize(new
        {
            ProtocolVersion = 1, PreviewDigest = plan.PreviewDigest, ScheduleDigest = plan.ScheduleDigest,
            CandidateDigest = plan.CandidateDigest, EntryCount = 1
        }), default);
        await journal.AppendEventAsync(id, "PhysicalStageIntentSealed", JsonSerializer.Serialize(new
        {
            ProtocolVersion = 1, CandidateDigest = plan.CandidateDigest, EntryCount = 1
        }), default);
        Assert.Equal(StagingIntentStatus.Invalid, (await service.InspectAsync(id, default)).Status);
    }

    [Fact]
    public async Task UnknownIntentReturnsAbsent()
    {
        var (_, service) = Open();
        Assert.Equal(StagingIntentStatus.Absent,
            (await service.InspectAsync(Guid.NewGuid(), default)).Status);
    }

    [Fact]
    public async Task InvalidOrDuplicateSlotIdsAreRejected()
    {
        var plan = Plan(2);
        var items = plan.Candidates.SetItem(1,
            plan.Candidates[1] with { SlotId = plan.Candidates[0].SlotId });
        var bad = plan with { Candidates = items,
            CandidateDigest = PhysicalStagingCandidateDigest.Calculate(plan.PreviewDigest, plan.ScheduleDigest, items) };
        var (_, service) = Open();
        await Assert.ThrowsAsync<ArgumentException>(() => service.RecordAsync(bad, default));
    }

    public void Dispose()
    {
        try { if (Directory.Exists(_dir)) Directory.Delete(_dir, recursive: true); }
        catch (IOException) { /* Do not turn a test's diagnostic into a cleanup failure. */ }
    }
}
