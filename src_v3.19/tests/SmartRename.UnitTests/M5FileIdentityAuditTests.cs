using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using SmartRename.Windows;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5FileIdentityAuditTests
{
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-Identity-Tests"));
    private static readonly DateTimeOffset Modified = new(2026, 10, 31, 8, 0, 0, TimeSpan.Zero);
    private static WindowsIdentityObservation File(ulong id) => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, $"{id:X32}"), SizeBytes: 10, LastWriteUtc: Modified);
    private static WindowsIdentityObservation Folder() => new(WindowsIdentityStatus.Present,
        new WindowsFileIdentity(42, "00000000000000000000000000ABCDEF"), IsDirectory: true);
    private static WindowsIdentityObservation Missing() => new(WindowsIdentityStatus.Missing);

    [Theory]
    [InlineData(@"\\server\share\file.txt")]
    [InlineData(@"\\?\C:\work\file.txt")]
    [InlineData(@"\\.\C:\work\file.txt")]
    [InlineData(@"C:relative.txt")]
    [InlineData(@"C:\work\file.txt:metadata")]
    [InlineData(@"C:\work\..\file.txt")]
    [InlineData(@"C:\work\\file.txt")]
    [InlineData(@"C:\work\trailing.\file.txt")]
    [InlineData(@"C:\work\trailing \file.txt")]
    [InlineData(@"C:\work\CONIN$\file.txt")]
    [InlineData(@"C:\work\COM¹\file.txt")]
    public async Task NativeObserverRejectsUnsafePathNamespace_WithoutOpeningIt(string path)
    {
        if (!OperatingSystem.IsWindows()) return;
        var observation = await new WindowsHandleIdentityReader().ObserveAsync(path, CancellationToken.None);
        Assert.Equal(WindowsIdentityStatus.Unavailable, observation.Status);
        Assert.Equal("NonCanonicalPath", observation.FailureKind);
    }

    [Fact]
    public async Task NativeObserverStillSupportsOrdinaryLocalPathAndDriveRoot()
    {
        if (!OperatingSystem.IsWindows()) return;
        var reader = new WindowsHandleIdentityReader();
        var root = Path.GetPathRoot(Path.GetTempPath())!;
        var rootObservation = await reader.ObserveAsync(root, CancellationToken.None);
        Assert.Equal(WindowsIdentityStatus.Present, rootObservation.Status);
        Assert.True(rootObservation.IsDirectory);
        var file = Path.Combine(Path.GetTempPath(), "srs-v33-" + Guid.NewGuid().ToString("N") + ".txt");
        try
        {
            await File.WriteAllTextAsync(file, "identity-test");
            var observed = await reader.ObserveAsync(file, CancellationToken.None);
            Assert.Equal(WindowsIdentityStatus.Present, observed.Status);
            Assert.NotNull(observed.Identity);
        }
        finally { File.Delete(file); }
    }

    [Fact]
    public async Task UniqueTarget_NoConflict_ReadOnlyAuditCanContinueDesign()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.True(result.CanContinueToExecutionDesign);
        Assert.Single(result.Rows);
        Assert.Empty(result.Issues);
        Assert.Equal(WindowsIdentityStatus.Missing, result.Rows[0].Target.Status);
    }

    [Fact]
    public async Task UnexpectedNewTargetOccupant_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        reader.Observations[preview.Changes[0].EffectiveTargetPath] = File(900);
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.False(result.CanContinueToExecutionDesign);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_TARGET_OCCUPIED");
    }

    [Fact]
    public async Task Swap_ExpectedTargetFileIds_AreCompared()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var reader = Reader(snapshot, preview);
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.True(result.CanContinueToExecutionDesign);
        Assert.Equal(2, result.Rows.Length);
    }

    [Fact]
    public async Task MissingScanBaseline_IsBlockedEvenWhenHandleAuditLooksValid()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var entry = snapshot.Files[0];
        snapshot = snapshot with { Files = snapshot.Files.SetItem(0,
            entry with { Descriptor = entry.Descriptor with { FileSystemIdentity = null } }) };
        preview = preview with { SnapshotDigest = ValidatedPreviewDigest.Calculate(snapshot, preview.Changes) };
        preflight = preflight with { PreviewDigest = preview.SnapshotDigest };
        schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        var result = await Audit(Reader(snapshot, preview), snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_SCAN_BASELINE_MISSING");
        Assert.False(result.CanContinueToExecutionDesign);
    }

    [Fact]
    public async Task ScanIdentityMismatch_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var file = snapshot.Files[0];
        snapshot = snapshot with { Files = snapshot.Files.SetItem(0,
            file with { Descriptor = file.Descriptor with { FileSystemIdentity = "wrong" } }) };
        preview = preview with { SnapshotDigest = ValidatedPreviewDigest.Calculate(snapshot, preview.Changes) };
        preflight = preflight with { PreviewDigest = preview.SnapshotDigest };
        schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        var result = await Audit(Reader(snapshot, preview), snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_SCAN_ID_CHANGED");
    }

    [Fact]
    public async Task ReparseParent_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        reader.Observations[_root] = Folder() with { IsReparsePoint = true };
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_UNSAFE_PARENT");
    }

    [Fact]
    public async Task IdentityChangesBetweenTwoReads_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        reader.OnRead = (path, count, current) => path == preview.Changes[0].OriginalPath && count >= 2
            ? File(999) : current;
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_CHANGED_DURING_AUDIT");
    }

    [Fact]
    public async Task TargetAppearsDuringAudit_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        reader.OnRead = (path, count, current) => path == preview.Changes[0].EffectiveTargetPath && count >= 2
            ? File(991) : current;
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_TARGET_CHANGED_DURING_AUDIT");
    }

    [Fact]
    public async Task CaseOnlyAliasDifferentIdentity_IsBlocked()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "a.txt"));
        var reader = Reader(snapshot, preview);
        // Use a case-sensitive fake to emulate unexpected per-directory case mode.
        reader.Observations = new Dictionary<string, WindowsIdentityObservation>(reader.Observations,
            StringComparer.Ordinal);
        reader.Observations[preview.Changes[0].EffectiveTargetPath] = File(888);
        var result = await Audit(reader, snapshot, preview, preflight, schedule);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_CASE_ALIAS");
    }

    [Fact]
    public async Task ModifiedPreflight_IsRejectedBeforeIdentityReads()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var fake = new FakePreflight(preflight with { CanContinueToApprovalDesign = false });
        var reader = Reader(snapshot, preview);
        var audit = new ReadOnlyFileIdentityAuditService(reader, fake,
            new ReadOnlyRenameScheduleService());
        var result = await audit.AuditAsync(snapshot, preview, preflight, schedule, default);
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_STALE_PREFLIGHT");
        Assert.Equal(0, reader.TotalReads);
    }

    [Fact]
    public async Task AlteredSchedule_IsRejectedBeforeIdentityReads()
    {
        var (snapshot, preview, preflight, schedule) = Fixture(("A.txt", "B.txt"));
        var reader = Reader(snapshot, preview);
        var result = await Audit(reader, snapshot, preview, preflight, schedule with { ScheduleDigest = "tampered" });
        Assert.Contains(result.Issues, i => i.Code == "M5_IDENTITY_STALE_SCHEDULE");
        Assert.Equal(0, reader.TotalReads);
    }

    [Fact]
    public async Task NativeReaderOnWindows_UsesRealHandleIdentity()
    {
        if (!OperatingSystem.IsWindows()) return;
        var root = Path.Combine(Path.GetTempPath(), "SmartRename-Identity-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(root);
        try
        {
            var file = Path.Combine(root, "original.txt");
            System.IO.File.WriteAllText(file, "sample");
            var native = new WindowsHandleIdentityReader();
            var a = await native.ObserveAsync(file, default);
            var b = await native.ObserveAsync(file, default);
            Assert.Equal(WindowsIdentityStatus.Present, a.Status);
            Assert.Equal(a.Identity, b.Identity);
            Assert.False(a.IsReparsePoint);
            Assert.Equal(6, a.SizeBytes);
            Assert.Equal(WindowsIdentityStatus.Missing,
                (await native.ObserveAsync(Path.Combine(root, "not-there.txt"), default)).Status);
        }
        finally { Directory.Delete(root, recursive: true); }
    }

    private async Task<ReadOnlyFileIdentityAudit> Audit(FakeReader reader,
        WorkspaceSnapshot snapshot, ValidatedPreview preview, ExecutionPreflightResult preflight,
        ReadOnlyRenameSchedule schedule) => await new ReadOnlyFileIdentityAuditService(reader,
        new FakePreflight(preflight), new ReadOnlyRenameScheduleService())
            .AuditAsync(snapshot, preview, preflight, schedule, default);

    private FakeReader Reader(WorkspaceSnapshot snap, ValidatedPreview preview)
    {
        var result = new FakeReader();
        // Ancestors across root are returned as valid folders.
        var ancestor = _root;
        while (!string.IsNullOrEmpty(ancestor))
        {
            result.Observations[ancestor] = Folder();
            var next = Path.GetDirectoryName(ancestor);
            if (next is null || next == ancestor) break;
            ancestor = next;
        }
        for (int i = 0; i < snap.Files.Length; i++)
            result.Observations[snap.Files[i].Descriptor.FullPath] = File((ulong)(i + 1));
        foreach (var change in preview.Changes)
            if (!result.Observations.ContainsKey(change.EffectiveTargetPath))
                result.Observations[change.EffectiveTargetPath] = Missing();
        return result;
    }

    private (WorkspaceSnapshot, ValidatedPreview, ExecutionPreflightResult, ReadOnlyRenameSchedule)
        Fixture(params (string Old, string New)[] pairs)
    {
        var entries = pairs.Select((p, i) => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(_root, p.Old), false, 10, Modified,
            new WindowsFileIdentity(42, $"{(i + 1):X32}").StableDisplay), _root, p.Old, false)).ToImmutableArray();
        var changes = pairs.Select((p,i) =>
        {
            var original = entries[i].Descriptor.FullPath;
            var target = Path.Combine(_root, p.New);
            return new PreviewChange(entries[i].Descriptor.FileItemId, original, target, target,
                PreviewState.Valid, false, ImmutableArray<PreviewRuleTrace>.Empty,
                ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var snap = new WorkspaceSnapshot("fixture", Guid.NewGuid(), entries,
            new RuleSetDefinition(1, Guid.NewGuid(), "rules", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, Modified);
        var digest = ValidatedPreviewDigest.Calculate(snap, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var active = changes.Where(x => x.OriginalPath != x.EffectiveTargetPath).ToArray();
        var byPath = active.ToDictionary(x => x.OriginalPath, x => x.FileItemId, StringComparer.OrdinalIgnoreCase);
        var rows = changes.Select(x =>
        {
            var noop = x.OriginalPath == x.EffectiveTargetPath;
            var dep = byPath.TryGetValue(x.EffectiveTargetPath, out var occupant) && occupant != x.FileItemId
                ? ImmutableArray.Create(occupant) : ImmutableArray<Guid>.Empty;
            var staging = !noop && (StringComparer.OrdinalIgnoreCase.Equals(x.OriginalPath, x.EffectiveTargetPath)
                || dep.Length != 0 && active.Any(y => y.EffectiveTargetPath == x.OriginalPath));
            return new ExecutionPreflightRow(x.FileItemId, x.OriginalPath, x.EffectiveTargetPath,
                noop, staging, dep, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, rows, ImmutableArray<AppError>.Empty, true);
        var schedule = new ReadOnlyRenameScheduleService().Build(snap, preview, preflight);
        Assert.True(schedule.IsValid);
        return (snap, preview, preflight, schedule);
    }

    private sealed class FakeReader : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Observations { get; set; } =
            new(StringComparer.OrdinalIgnoreCase);
        public Func<string,int,WindowsIdentityObservation,WindowsIdentityObservation>? OnRead { get; set; }
        private readonly Dictionary<string,int> _counts = new(StringComparer.Ordinal);
        public int TotalReads { get; private set; }
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            TotalReads++;
            int count = _counts.TryGetValue(path, out var old) ? old + 1 : 1;
            _counts[path] = count;
            var value = Observations.GetValueOrDefault(path) ?? new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
            return ValueTask.FromResult(OnRead?.Invoke(path, count, value) ?? value);
        }
    }

    private sealed class FakePreflight(ExecutionPreflightResult result) : IExecutionPreflightService
    {
        public Task<ExecutionPreflightResult> InspectAsync(WorkspaceSnapshot snapshot,
            ValidatedPreview preview, CancellationToken ct) => Task.FromResult(result);
    }
}
