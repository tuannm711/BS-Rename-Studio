using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Read-only fake Windows disk. No test creates, deletes, or renames source files.</summary>
public sealed class M5PhysicalStagingCandidatesTests
{
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-Staging-Fake-Root"));
    private readonly DateTimeOffset _time = new(2026, 10, 31, 10, 0, 0, TimeSpan.Zero);
    private const string T1 = "0123456789abcdef0123456789abcdef";
    private const string T2 = "fedcba9876543210fedcba9876543210";

    [Fact]
    public async Task Swap_CreatesReadOnlyCandidateWithoutReservationOrPermission()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.True(plan.IsValid);
        var candidate = Assert.Single(plan.Candidates);
        Assert.Equal(Path.Combine(_root, ".srs-stage-" + T1 + ".tmp"), candidate.ProposedTemporaryPath);
        Assert.Equal(f.Snapshot.Files.Single(x => x.Descriptor.FileItemId == candidate.FileItemId)
            .Descriptor.FileSystemIdentity, candidate.ExpectedSourceIdentity);
        Assert.False(plan.HasReservedPhysicalNames);
        Assert.False(plan.CanExecuteFileMutation);
        Assert.False(plan.CanAutomaticallyRecover);
        Assert.Equal(64, plan.CandidateDigest.Length);
    }

    [Fact]
    public async Task OccupiedCandidate_RetriesWithSecondRandomToken()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Data[Path.Combine(_root, ".srs-stage-" + T1 + ".tmp")] = File(99);
        var plan = await Service(disk, T1, T2).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.True(plan.IsValid);
        Assert.EndsWith(T2 + ".tmp", Assert.Single(plan.Candidates).ProposedTemporaryPath);
    }

    [Fact]
    public async Task AllEightProposalsOccupied_RejectsWithoutPartialCandidates()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Data[Path.Combine(_root, ".srs-stage-" + T1 + ".tmp")] = File(99);
        var plan = await Service(disk, Enumerable.Repeat(T1, 8).ToArray())
            .PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Empty(plan.Candidates);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_COLLISION_LIMIT");
    }

    [Fact]
    public async Task TemporaryNameUnavailable_RejectsRatherThanAssumingMissing()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Data[Path.Combine(_root, ".srs-stage-" + T1 + ".tmp")] =
            new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable);
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_PATH_UNOBSERVABLE");
    }

    [Fact]
    public async Task ParentReparsePoint_BlocksCandidatePreparation()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Data[_root] = Folder() with { IsReparsePoint = true };
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_UNSAFE_PARENT");
    }

    [Fact]
    public async Task ChangedFileId_BlocksCandidatePreparation()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Data[Path.Combine(_root, "A.txt")] = File(998);
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_SOURCE_CHANGED");
    }

    [Fact]
    public async Task SourceChangesBetweenReads_IsRejected()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        disk.Transform = (path, count, value) => path == Path.Combine(_root, "A.txt") && count == 2
            ? File(998) : value;
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_SOURCE_CHANGED");
    }

    [Fact]
    public async Task TamperedSchedule_StopsWithoutObservingDisk()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight,
            f.Schedule with { ScheduleDigest = "tampered" }, default);
        Assert.False(plan.IsValid);
        Assert.Equal(0, disk.ReadCount);
    }

    [Fact]
    public async Task NoStagingForSimpleRename_ReturnsNoSlotIssue()
    {
        var f = Fixture(("A.txt", "C.txt"));
        var disk = Reader(f);
        var plan = await Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Empty(plan.Candidates);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_NO_SLOTS");
    }

    [Fact]
    public async Task InvalidToken_FailsClosed()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var plan = await Service(Reader(f), "../not-a-token")
            .PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
        Assert.False(plan.IsValid);
        Assert.Contains(plan.Issues, x => x.Code == "M5_STAGING_TOKEN_INVALID");
    }

    [Fact]
    public async Task CancellationStopsBeforeObservations()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var disk = Reader(f);
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            Service(disk, T1).PrepareAsync(f.Snapshot, f.Preview, f.Preflight, f.Schedule, cts.Token));
        Assert.Equal(0, disk.ReadCount);
    }

    private IReadOnlyPhysicalStagingPreparationService Service(FakeReader disk, params string[] tokens) =>
        new ReadOnlyPhysicalStagingPreparationService(new ReadOnlyRenameScheduleService(), disk,
            new FakeTokens(tokens));

    private TestFixture Fixture(params (string Old, string New)[] pairs)
    {
        var entries = pairs.Select((p, i) => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(_root, p.Old), false, 10, _time, File((ulong)i + 1).Identity!.StableDisplay),
            _root, p.Old, false)).ToImmutableArray();
        var changes = pairs.Select((p, i) =>
        {
            var source = entries[i].Descriptor.FullPath;
            var target = Path.Combine(_root, p.New);
            return new PreviewChange(entries[i].Descriptor.FileItemId, source, target, target,
                PreviewState.Valid, false, ImmutableArray<PreviewRuleTrace>.Empty, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("fixture", Guid.NewGuid(), entries,
            new RuleSetDefinition(1, Guid.NewGuid(), "rules", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, _time);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var occupants = changes.ToDictionary(c => c.OriginalPath, c => c.FileItemId,
            StringComparer.OrdinalIgnoreCase);
        var rows = changes.Select(c =>
        {
            var deps = occupants.TryGetValue(c.EffectiveTargetPath, out var occupant) && occupant != c.FileItemId
                ? ImmutableArray.Create(occupant) : ImmutableArray<Guid>.Empty;
            var staging = deps.Length > 0 && changes.Any(x =>
                StringComparer.OrdinalIgnoreCase.Equals(x.EffectiveTargetPath, c.OriginalPath));
            return new ExecutionPreflightRow(c.FileItemId, c.OriginalPath, c.EffectiveTargetPath,
                false, staging, deps, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, rows, ImmutableArray<AppError>.Empty, true);
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        return new TestFixture(snapshot, preview, preflight, schedule);
    }

    private FakeReader Reader(TestFixture f)
    {
        var disk = new FakeReader();
        string? p = _root;
        while (!string.IsNullOrEmpty(p))
        {
            disk.Data[p] = Folder();
            var next = Path.GetDirectoryName(p);
            if (next is null || next == p) break;
            p = next;
        }
        for (var i = 0; i < f.Snapshot.Files.Length; i++)
            disk.Data[f.Snapshot.Files[i].Descriptor.FullPath] = File((ulong)i + 1);
        return disk;
    }

    private WindowsIdentityObservation File(ulong id) => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, $"{id:X32}"), SizeBytes: 10, LastWriteUtc: _time);
    private static WindowsIdentityObservation Folder() => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, "00000000000000000000000000000099"), IsDirectory: true);

    private sealed record TestFixture(WorkspaceSnapshot Snapshot, ValidatedPreview Preview,
        ExecutionPreflightResult Preflight, ReadOnlyRenameSchedule Schedule);

    private sealed class FakeTokens(params string[] tokens) : IStagingTokenSource
    {
        private int _index;
        public string NextToken() => tokens[Math.Min(_index++, tokens.Length - 1)];
    }

    private sealed class FakeReader : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Data { get; } =
            new(StringComparer.OrdinalIgnoreCase);
        public Func<string, int, WindowsIdentityObservation, WindowsIdentityObservation>? Transform { get; set; }
        private readonly Dictionary<string, int> _counts = new(StringComparer.OrdinalIgnoreCase);
        public int ReadCount { get; private set; }
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken token)
        {
            token.ThrowIfCancellationRequested();
            ReadCount++;
            var count = _counts.TryGetValue(path, out var previous) ? previous + 1 : 1;
            _counts[path] = count;
            var value = Data.TryGetValue(path, out var found) ? found :
                new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
            return ValueTask.FromResult(Transform?.Invoke(path, count, value) ?? value);
        }
    }
}
