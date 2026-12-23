using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Read-only fake disk and verified-journal responses; does not touch real files.</summary>
public sealed class M5DiskReconciliationTests
{
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(),
        "SRS-ReadOnly-Reconciliation-Fixture"));
    private readonly DateTimeOffset _modified = new(2026, 10, 31, 8, 0, 0, TimeSpan.Zero);

    [Fact]
    public async Task StartedStep_SourceStillPresent_IsObservationNotPermission()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.ExpectedIdentityAtOriginal, report.Steps[0].DiskStatus);
        Assert.Equal(ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart, report.JournalDisposition);
        Assert.False(report.CanAutomaticallyResume);
        Assert.False(report.CanAutomaticallyUndo);
        Assert.False(report.CanExecuteFileMutation);
    }

    [Fact]
    public async Task AppliedStep_DestinationHasScannedIdentity_NotProofOfExecution()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Data[f.Snapshot.Files[0].Descriptor.FullPath] = Missing();
        disk.Data[f.Preview.Changes[0].EffectiveTargetPath] = File(1);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Applied);
        Assert.Equal(DiskReconciliationStatus.ExpectedIdentityAtTarget, report.Steps[0].DiskStatus);
        Assert.False(report.CanAutomaticallyResume);
        Assert.True(report.RequiresManualReview);
    }

    [Fact]
    public async Task UnexpectedTargetOccupant_IsReportedWithoutOverwrite()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Data[f.Preview.Changes[0].EffectiveTargetPath] = File(77);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.TargetOccupiedWhileSourceOriginal,
            report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task ReplacedSourceAndMissingTarget_CannotInferLostFile()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Data[f.Snapshot.Files[0].Descriptor.FullPath] = File(999);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.SourceReplacedOrMoved, report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task IdentityPresentAtBothPaths_IsAmbiguousHardlinkOrRace()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Data[f.Preview.Changes[0].EffectiveTargetPath] = File(1);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Applied);
        Assert.Equal(DiskReconciliationStatus.IdentityAtBothPaths, report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task DifferentIdentityOnSecondRead_IsUnstable()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Transform = (path, n, original) =>
            path == f.Snapshot.Files[0].Descriptor.FullPath && n == 2 ? File(12) : original;
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.ObservationUnstable, report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task ParentJunction_IsUnsafe()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        disk.Data[_root] = Folder() with { IsReparsePoint = true };
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.PathUnsafe, report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task SwappingFiles_RequiresUnrecordedPhysicalSlotAndManualReview()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        Assert.Contains(f.Schedule.Steps, s => s.Kind == LogicalRenameKind.StageInReservedSlot);
        var report = await Inspect(f, Reader(f), ExecutionEvidenceStepPhase.Pending);
        Assert.Contains(report.Steps, s =>
            s.DiskStatus == DiskReconciliationStatus.PhysicalStagingPathUnknown);
        Assert.False(report.CanAutomaticallyUndo);
    }

    [Fact]
    public async Task VerifiedJournalAndOriginalStillPresent_AreContradictory()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var report = await Inspect(f, Reader(f), ExecutionEvidenceStepPhase.Verified);
        Assert.Contains(report.Steps[0].Warnings, w => w.Contains("verified", StringComparison.Ordinal));
    }

    [Fact]
    public async Task TamperedOrMismatchedSchedule_StopsBeforeDiskReads()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        var invalid = f with { Schedule = f.Schedule with { ScheduleDigest = "MISMATCH" } };
        var report = await Inspect(invalid, disk, ExecutionEvidenceStepPhase.Started);
        Assert.Empty(report.Steps);
        Assert.NotEmpty(report.Problems);
        Assert.Equal(0, disk.ReadCount);
    }

    [Fact]
    public async Task UnsupportedJournal_StopsBeforeDiskReads()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        var report = await Inspect(f, disk, ExecutionEvidenceStepPhase.Started,
            ExecutionEvidenceDisposition.InvalidJournal);
        Assert.Empty(report.Steps);
        Assert.Equal(0, disk.ReadCount);
    }

    [Fact]
    public async Task MissingScanIdentity_RequiresRescan()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var entry = f.Snapshot.Files[0];
        var changedSnapshot = f.Snapshot with { Files = f.Snapshot.Files.SetItem(0,
            entry with { Descriptor = entry.Descriptor with { FileSystemIdentity = null } }) };
        var changes = f.Preview.Changes;
        var digest = ValidatedPreviewDigest.Calculate(changedSnapshot, changes);
        var preview = f.Preview with { SnapshotDigest = digest };
        var preflight = f.Preflight with { PreviewDigest = digest };
        var schedule = new ReadOnlyRenameScheduleService().Build(changedSnapshot, preview, preflight);
        var changed = new FixtureData(changedSnapshot, preview, preflight, schedule);
        var report = await Inspect(changed, Reader(changed), ExecutionEvidenceStepPhase.Started);
        Assert.Equal(DiskReconciliationStatus.IdentityBaselineMissing, report.Steps[0].DiskStatus);
    }

    [Fact]
    public async Task CanceledOperation_DoesNotContinueReads()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var disk = Reader(f);
        using var cancel = new CancellationTokenSource();
        cancel.Cancel();
        var inspector = new FakeInspector(Evidence(f, ExecutionEvidenceStepPhase.Started));
        var service = new ReadOnlyDiskReconciliationService(inspector,
            new ReadOnlyRenameScheduleService(), disk);
        await Assert.ThrowsAnyAsync<OperationCanceledException>(async () =>
            await service.ReconcileAsync(Guid.NewGuid(), f.Snapshot,
                f.Preview, f.Preflight, f.Schedule, cancel.Token));
        Assert.Equal(0, disk.ReadCount);
    }

    private async Task<DiskReconciliationReport> Inspect(FixtureData f, FakeReader disk,
        ExecutionEvidenceStepPhase phase, ExecutionEvidenceDisposition? forceDisposition = null)
    {
        var operationId = Guid.NewGuid();
        var inspector = new FakeInspector(Evidence(f, phase, forceDisposition, operationId));
        return await new ReadOnlyDiskReconciliationService(inspector,
            new ReadOnlyRenameScheduleService(), disk).ReconcileAsync(operationId,
                f.Snapshot, f.Preview, f.Preflight, f.Schedule, default);
    }

    private static ExecutionEvidenceAssessment Evidence(FixtureData f,
        ExecutionEvidenceStepPhase phase,
        ExecutionEvidenceDisposition? force = null, Guid? operationId = null)
    {
        var disposition = force ?? (phase switch
        {
            ExecutionEvidenceStepPhase.Started => ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart,
            ExecutionEvidenceStepPhase.Applied => ExecutionEvidenceDisposition.NeedsDiskInspectionAfterApply,
            ExecutionEvidenceStepPhase.Verified => ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted,
            _ => ExecutionEvidenceDisposition.PreparedOnly
        });
        return new ExecutionEvidenceAssessment(operationId ?? Guid.Empty, disposition,
            f.Schedule.Steps.Length, f.Schedule.ScheduleDigest,
            f.Schedule.Steps.Select(s => new ExecutionEvidenceStep(s.Sequence, phase)).ToImmutableArray(),
            ImmutableArray<string>.Empty);
    }

    private FixtureData Fixture(params (string Old, string New)[] pairs)
    {
        var entries = pairs.Select((p, i) => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(_root, p.Old), false, 10, _modified, File((ulong)(i + 1)).Identity!.StableDisplay),
            _root, p.Old, false)).ToImmutableArray();
        var changes = pairs.Select((p, i) =>
        {
            var original = entries[i].Descriptor.FullPath;
            var target = Path.Combine(_root, p.New);
            return new PreviewChange(entries[i].Descriptor.FileItemId, original, target, target,
                PreviewState.Valid, false, ImmutableArray<PreviewRuleTrace>.Empty,
                ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("fixture", Guid.NewGuid(), entries,
            new RuleSetDefinition(1, Guid.NewGuid(), "rules", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, _modified);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var occupied = changes.ToDictionary(c => c.OriginalPath, c => c.FileItemId,
            StringComparer.OrdinalIgnoreCase);
        var rows = changes.Select(c =>
        {
            var dependency = occupied.TryGetValue(c.EffectiveTargetPath, out var occupant) &&
                occupant != c.FileItemId ? ImmutableArray.Create(occupant) : ImmutableArray<Guid>.Empty;
            var staging = dependency.Length > 0 && changes.Any(x =>
                StringComparer.OrdinalIgnoreCase.Equals(x.EffectiveTargetPath, c.OriginalPath));
            return new ExecutionPreflightRow(c.FileItemId, c.OriginalPath, c.EffectiveTargetPath,
                false, staging, dependency, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, rows,
            ImmutableArray<AppError>.Empty, true);
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        return new FixtureData(snapshot, preview, preflight, schedule);
    }

    private FakeReader Reader(FixtureData f)
    {
        var disk = new FakeReader();
        var p = _root;
        while (!string.IsNullOrEmpty(p))
        {
            disk.Data[p] = Folder();
            var next = Path.GetDirectoryName(p);
            if (next is null || next == p) break;
            p = next;
        }
        for (int i = 0; i < f.Snapshot.Files.Length; i++)
            disk.Data[f.Snapshot.Files[i].Descriptor.FullPath] = File((ulong)(i + 1));
        foreach (var c in f.Preview.Changes)
            if (!disk.Data.ContainsKey(c.EffectiveTargetPath)) disk.Data[c.EffectiveTargetPath] = Missing();
        return disk;
    }

    private WindowsIdentityObservation File(ulong id) => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, $"{id:X32}"), SizeBytes: 10, LastWriteUtc: _modified);
    private static WindowsIdentityObservation Folder() => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, "00000000000000000000000000000099"), IsDirectory: true);
    private static WindowsIdentityObservation Missing() => new(WindowsIdentityStatus.Missing);

    private sealed record FixtureData(WorkspaceSnapshot Snapshot, ValidatedPreview Preview,
        ExecutionPreflightResult Preflight, ReadOnlyRenameSchedule Schedule);

    private sealed class FakeInspector(ExecutionEvidenceAssessment response) : IReadOnlyExecutionStateInspector
    {
        public Task<ExecutionEvidenceAssessment> InspectAsync(Guid operationId, CancellationToken ct) =>
            Task.FromResult(response with { OperationId = operationId });
    }

    private sealed class FakeReader : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Data { get; } =
            new(StringComparer.OrdinalIgnoreCase);
        public Func<string, int, WindowsIdentityObservation, WindowsIdentityObservation>? Transform { get; set; }
        private readonly Dictionary<string, int> _counts = new(StringComparer.OrdinalIgnoreCase);
        public int ReadCount { get; private set; }
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            ReadCount++;
            var count = _counts.TryGetValue(path, out var old) ? old + 1 : 1;
            _counts[path] = count;
            var value = Data.TryGetValue(path, out var item) ? item : Missing();
            return ValueTask.FromResult(Transform?.Invoke(path, count, value) ?? value);
        }
    }
}
