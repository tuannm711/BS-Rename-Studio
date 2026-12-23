using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Cross-module read-only integration tests on fake Windows observations + isolated SQLite.</summary>
public sealed class M5ReadOnlyExecutionReadinessTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "SRS-Readiness-" + Guid.NewGuid().ToString("N"));
    private static readonly DateTimeOffset Timestamp = new(2026, 10, 31, 8, 0, 0, TimeSpan.Zero);
    private const string Token = "0123456789abcdef0123456789abcdef";
    private const string FolderId = "00000000000000000000000000000042";

    private static WindowsIdentityObservation File(ulong id) => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, $"{id:X32}"), SizeBytes: 10, LastWriteUtc: Timestamp);
    private static WindowsIdentityObservation DirectoryInfo() => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, FolderId), IsDirectory: true);

    private sealed class Observations : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Items { get; } = new(StringComparer.OrdinalIgnoreCase);
        public Func<string, int, WindowsIdentityObservation, WindowsIdentityObservation>? Override { get; set; }
        public Dictionary<string, int> Counts { get; } = new(StringComparer.OrdinalIgnoreCase);
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            var n = Counts.TryGetValue(path, out var previous) ? previous + 1 : 1;
            Counts[path] = n;
            var existing = Items.TryGetValue(path, out var item) ? item : new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
            return ValueTask.FromResult(Override?.Invoke(path, n, existing) ?? existing);
        }
    }
    private sealed class Preflight(ExecutionPreflightResult result) : IExecutionPreflightService
    {
        public Task<ExecutionPreflightResult> InspectAsync(WorkspaceSnapshot snapshot,
            ValidatedPreview preview, CancellationToken ct) => Task.FromResult(result);
    }
    private sealed class Tokens : IStagingTokenSource { public string NextToken() => Token; }

    private sealed record Fixture(WorkspaceSnapshot Snapshot, ValidatedPreview Preview,
        ExecutionPreflightResult Preflight, ReadOnlyRenameSchedule Schedule,
        Observations Disk, ReadOnlyPhysicalStagingPlan Plan,
        DurableStagingIntentService Intent,
        ReadOnlyExecutionReadinessService Readiness);

    private async Task<Fixture> SetupAsync()
    {
        var pairs = new[] { ("A.txt", "B.txt"), ("B.txt", "A.txt") };
        var files = pairs.Select((p, i) => new FileEntry(
            new FileDescriptor(Guid.NewGuid(), Path.Combine(_root, p.Item1), false, 10,
                Timestamp, File((ulong)i + 1).Identity!.StableDisplay), _root, p.Item1, false)).ToImmutableArray();
        var changes = pairs.Select((p, i) => new PreviewChange(files[i].Descriptor.FileItemId,
            files[i].Descriptor.FullPath, Path.Combine(_root, p.Item2), Path.Combine(_root, p.Item2),
            PreviewState.Valid, false, ImmutableArray<PreviewRuleTrace>.Empty,
            ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("initial", Guid.NewGuid(), files,
            new RuleSetDefinition(1, Guid.NewGuid(), "rules", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry", null, Timestamp);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var rows = changes.Select((c, i) => new ExecutionPreflightRow(c.FileItemId,
            c.OriginalPath, c.EffectiveTargetPath, false, true,
            ImmutableArray.Create(files[1 - i].Descriptor.FileItemId), ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, rows, ImmutableArray<AppError>.Empty, true);
        var scheduler = new ReadOnlyRenameScheduleService();
        var schedule = scheduler.Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        var disk = new Observations();
        string? parent = _root;
        while (!string.IsNullOrWhiteSpace(parent))
        {
            disk.Items[parent] = DirectoryInfo();
            var next = Path.GetDirectoryName(parent);
            if (next is null || next == parent) break;
            parent = next;
        }
        disk.Items[files[0].Descriptor.FullPath] = File(1);
        disk.Items[files[1].Descriptor.FullPath] = File(2);
        var staging = new ReadOnlyPhysicalStagingPreparationService(scheduler, disk, new Tokens());
        var plan = await staging.PrepareAsync(snapshot, preview, preflight, schedule, default);
        Assert.True(plan.IsValid);
        var journal = new SqliteOperationJournal(Path.Combine(_root, "journal.sqlite"));
        var intent = new DurableStagingIntentService(journal, journal);
        var audit = new ReadOnlyFileIdentityAuditService(disk, new Preflight(preflight), scheduler);
        return new Fixture(snapshot, preview, preflight, schedule, disk, plan, intent,
            new ReadOnlyExecutionReadinessService(scheduler, audit, intent, disk));
    }

    [Fact]
    public async Task SealedMatchingSwap_ConsistentEvidenceStillNeverAuthorizesRename()
    {
        var f = await SetupAsync();
        var intent = await f.Intent.RecordAsync(f.Plan, default);
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, f.Plan, intent.IntentId, default);
        Assert.True(report.EvidenceConsistent, string.Join(", ", report.Issues.Select(i => i.Code)));
        Assert.Empty(report.Issues);
        Assert.False(report.CanExecuteFileMutation);
        Assert.False(report.HasReservedPhysicalNames);
        Assert.False(report.CanAutomaticallyRecover);
        Assert.False(File.Exists(f.Plan.Candidates[0].ProposedTemporaryPath));
    }

    [Fact]
    public async Task UnsealedOrUnknownIntent_IsRejected()
    {
        var f = await SetupAsync();
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, f.Plan, Guid.NewGuid(), default);
        Assert.False(report.EvidenceConsistent);
        Assert.Contains(report.Issues, x => x.Code == "M5_READY_INTENT_CHANGED");
    }

    [Fact]
    public async Task CandidateDigestChangedAfterSealing_IsBlocked()
    {
        var f = await SetupAsync();
        var intent = await f.Intent.RecordAsync(f.Plan, default);
        var changed = f.Plan with { CandidateDigest = new string('E', 64) };
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, changed, intent.IntentId, default);
        Assert.False(report.EvidenceConsistent);
        Assert.Contains(report.Issues, x => x.Code == "M5_READY_DIGEST_MISMATCH");
    }

    [Fact]
    public async Task TemporaryPathOccupiedAfterIntentSealed_IsBlocked()
    {
        var f = await SetupAsync();
        var intent = await f.Intent.RecordAsync(f.Plan, default);
        f.Disk.Items[f.Plan.Candidates[0].ProposedTemporaryPath] = File(90);
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, f.Plan, intent.IntentId, default);
        Assert.False(report.EvidenceConsistent);
        Assert.Contains(report.Issues, x => x.Code == "M5_READY_TEMP_OCCUPIED");
    }

    [Fact]
    public async Task TemporaryPathAppearsBetweenTwoReads_IsBlocked()
    {
        var f = await SetupAsync();
        var intent = await f.Intent.RecordAsync(f.Plan, default);
        var temporary = f.Plan.Candidates[0].ProposedTemporaryPath;
        f.Disk.Override = (path, count, original) =>
            string.Equals(path, temporary, StringComparison.OrdinalIgnoreCase) && count > 3
                ? File(999) : original;
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, f.Plan, intent.IntentId, default);
        Assert.False(report.EvidenceConsistent);
        Assert.Contains(report.Issues, x => x.Code == "M5_READY_TEMP_OCCUPIED");
    }

    [Fact]
    public async Task ChangedSourceFileIdentity_IsBlocked()
    {
        var f = await SetupAsync();
        var intent = await f.Intent.RecordAsync(f.Plan, default);
        f.Disk.Items[f.Plan.Candidates[0].SourcePath] = File(101);
        var report = await f.Readiness.InspectAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule, f.Plan, intent.IntentId, default);
        Assert.False(report.EvidenceConsistent);
        Assert.Contains(report.Issues, x => x.Code is "M5_READY_AUDIT_BLOCKED" or "M5_READY_SOURCE_CHANGED");
    }

    [Fact]
    public async Task CancelledInspectionNeverReadsDisk()
    {
        var f = await SetupAsync();
        using var token = new CancellationTokenSource();
        token.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => f.Readiness.InspectAsync(
            f.Snapshot, f.Preview, f.Preflight, f.Schedule, f.Plan, Guid.NewGuid(), token.Token));
    }

    public void Dispose()
    {
        try { if (Directory.Exists(_root)) Directory.Delete(_root, true); }
        catch (IOException) { /* Ignore cleanup errors when source tests already completed. */ }
    }
}
