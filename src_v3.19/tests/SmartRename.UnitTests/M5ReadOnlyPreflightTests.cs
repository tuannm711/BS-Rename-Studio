using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5ReadOnlyPreflightTests
{
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-Preflight"));
    private static readonly DateTimeOffset Modified = new(2026, 10, 31, 8, 0, 0, TimeSpan.Zero);

    [Fact]
    public async Task SwapCycle_IsDetectedAndRequiresTemporaryStaging()
    {
        var a = Entry("A.txt");
        var b = Entry("B.txt");
        var preview = Preview(Change(a, "B.txt"), Change(b, "A.txt"));
        var reader = Reader(a, b);
        var result = await new ReadOnlyExecutionPreflightService(reader).InspectAsync(Snapshot(a, b), preview, default);
        Assert.True(result.CanContinueToApprovalDesign);
        Assert.Equal(2, result.Rows.Length);
        Assert.All(result.Rows, row => Assert.True(row.RequiresTemporaryStaging));
        Assert.All(result.Rows, row => Assert.Single(row.DependsOnFileItemIds));
    }

    [Fact]
    public async Task TargetOccupiedOutsideBatch_IsBlocked()
    {
        var a = Entry("A.txt");
        var reader = Reader(a);
        reader.Paths[Path.Combine(_root, "Taken.txt")] = PresentFile();
        var result = await Inspect(reader, Preview(Change(a, "Taken.txt")), a);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Issues, e => e.Code == "M5_TARGET_OCCUPIED");
    }

    [Fact]
    public async Task ForgedPreviewWithUnicodeEquivalentTargetsIsBlockedAgainAtPreflight()
    {
        // Deliberately bypass M2: M5 must not trust a caller-supplied valid flag
        // if two different active rows propose canonically equivalent names.
        var a = Entry("A.txt");
        var b = Entry("B.txt");
        var forged = Preview(Change(a, "Café.txt"), Change(b, "Cafe\u0301.txt"));
        var result = await Inspect(Reader(a, b), forged, a, b);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Equal(2, result.Issues.Count(i => i.Code == "M5_DUPLICATE_PATH"));
    }

    [Fact]
    public async Task ForgedPreviewWithUnicodeEquivalentUnchangedOccupantIsBlockedAtPreflight()
    {
        var unchanged = Entry("Café.txt");
        var other = Entry("Other.txt");
        var forged = Preview(Change(unchanged, "Café.txt"), Change(other, "Cafe\u0301.txt"));
        var result = await Inspect(Reader(unchanged, other), forged, unchanged, other);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Rows.Single(r => r.FileItemId == other.Descriptor.FileItemId).Issues,
            i => i.Code == "M5_TARGET_OCCUPIED");
    }

    [Fact]
    public async Task MovingUnicodeSourceAliasIsBlockedEvenWhenTargetIsReportedMissing()
    {
        var occupied = Entry("Café.txt");
        var other = Entry("Other.txt");
        var forged = Preview(Change(occupied, "Gone.txt"), Change(other, "Cafe\u0301.txt"));
        var result = await Inspect(Reader(occupied, other), forged, occupied, other);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Rows.Single(r => r.FileItemId == other.Descriptor.FileItemId).Issues,
            issue => issue.Code == "M5_SOURCE_TARGET_UNICODE_ALIAS");
    }

    [Fact]
    public async Task SelfUnicodeSourceAliasIsBlockedAtPreflight()
    {
        var entry = Entry("Café.txt");
        var result = await Inspect(Reader(entry), Preview(Change(entry, "Cafe\u0301.txt")), entry);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Issues, issue => issue.Code == "M5_SOURCE_TARGET_UNICODE_ALIAS");
    }

    [Fact]
    public async Task ChangedSourceSize_IsBlocked()
    {
        var a = Entry("A.txt");
        var reader = Reader(a);
        reader.Paths[a.Descriptor.FullPath] = PresentFile(size: 999);
        var result = await Inspect(reader, Preview(Change(a, "B.txt")), a);
        Assert.Contains(result.Issues, e => e.Code == "M5_SOURCE_CHANGED");
        Assert.False(result.CanContinueToApprovalDesign);
    }

    [Fact]
    public async Task ReparsePointParent_IsBlocked()
    {
        var a = Entry("A.txt");
        var reader = Reader(a);
        reader.Paths[_root] = new PathObservation(PathObservationStatus.Present,
            IsDirectory: true, IsReparsePoint: true);
        var result = await Inspect(reader, Preview(Change(a, "B.txt")), a);
        Assert.Contains(result.Issues, e => e.Code == "M5_UNSAFE_PARENT");
    }

    [Fact]
    public async Task UnchangedFolder_IsSkippedAndDoesNotBlockFileRename()
    {
        var a = Entry("A.txt");
        var folder = Entry("Folder", directory: true);
        var reader = Reader(a);
        var result = await Inspect(reader, Preview(Change(a, "B.txt"), Change(folder, "Folder")), a, folder);
        Assert.True(result.CanContinueToApprovalDesign);
        Assert.Single(result.Rows, r => r.IsNoOp);
    }

    [Fact]
    public async Task OccupiedByUnchangedSource_IsBlocked()
    {
        var a = Entry("A.txt");
        var unchanged = Entry("B.txt");
        var result = await Inspect(Reader(a, unchanged),
            Preview(Change(a, "B.txt"), Change(unchanged, "B.txt")), a, unchanged);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Issues, e => e.Code == "M5_TARGET_OCCUPIED");
    }

    [Fact]
    public async Task RenameChainWithoutCycle_HasDependencyButNeedsNoStaging()
    {
        var a = Entry("A.txt");
        var b = Entry("B.txt");
        var result = await Inspect(Reader(a, b),
            Preview(Change(a, "B.txt"), Change(b, "C.txt")), a, b);
        Assert.True(result.CanContinueToApprovalDesign);
        Assert.All(result.Rows, row => Assert.False(row.RequiresTemporaryStaging));
        Assert.Equal(b.Descriptor.FileItemId,
            Assert.Single(result.Rows.First(r => r.FileItemId == a.Descriptor.FileItemId).DependsOnFileItemIds));
    }

    [Fact]
    public async Task MovingToDifferentDirectory_IsBlocked()
    {
        var a = Entry("A.txt");
        var target = Path.Combine(_root, "another", "B.txt");
        var orig = Change(a, "B.txt");
        var edited = orig with { CalculatedTargetPath = target, EffectiveTargetPath = target };
        var result = await Inspect(Reader(a), Preview(edited), a);
        Assert.False(result.CanContinueToApprovalDesign);
        Assert.Contains(result.Issues, e => e.Code == "M5_MOVE_UNSUPPORTED");
    }

    [Fact]
    public async Task UnexpectedFileId_IsBlockedWithoutThrowing()
    {
        var a = Entry("A.txt");
        var fake = a with { Descriptor = a.Descriptor with { FileItemId = Guid.NewGuid() } };
        var result = await Inspect(Reader(a), Preview(Change(fake, "B.txt")), a);
        Assert.Contains(result.Issues, e => e.Code == "M5_SNAPSHOT_MISMATCH");
    }

    [Fact]
    public async Task CaseOnlyRename_MarkedForStaging()
    {
        var a = Entry("A.txt");
        var result = await Inspect(Reader(a), Preview(Change(a, "a.txt")), a);
        Assert.True(result.CanContinueToApprovalDesign);
        Assert.True(Assert.Single(result.Rows).RequiresTemporaryStaging);
    }

    [Fact]
    public async Task UnavailableTarget_IsBlockedInsteadOfAssumedFree()
    {
        var a = Entry("A.txt");
        var reader = Reader(a);
        reader.Paths[Path.Combine(_root, "B.txt")] = new PathObservation(PathObservationStatus.Unavailable);
        var result = await Inspect(reader, Preview(Change(a, "B.txt")), a);
        Assert.Contains(result.Issues, e => e.Code == "M5_TARGET_UNAVAILABLE");
    }

    [Fact]
    public async Task DirectoryRename_IsNotSilentlyAuthorized()
    {
        var folder = Entry("Folder", directory: true);
        var reader = Reader(folder);
        reader.Paths[folder.Descriptor.FullPath] = new PathObservation(PathObservationStatus.Present, IsDirectory: true);
        var result = await Inspect(reader, Preview(Change(folder, "NewFolder")), folder);
        Assert.Contains(result.Issues, e => e.Code == "M5_DIRECTORY_UNSUPPORTED");
    }

    private FileEntry Entry(string name, bool directory = false)
    {
        var path = Path.Combine(_root, name);
        return new FileEntry(new FileDescriptor(Guid.NewGuid(), path, directory,
            directory ? null : 10, directory ? null : Modified, null),
            _root, name, false);
    }

    private static PreviewChange Change(FileEntry entry, string newName)
    {
        var target = Path.Combine(Path.GetDirectoryName(entry.Descriptor.FullPath)!, newName);
        return new PreviewChange(entry.Descriptor.FileItemId, entry.Descriptor.FullPath,
            target, target, PreviewState.Valid, false,
            ImmutableArray<PreviewRuleTrace>.Empty, ImmutableArray<AppError>.Empty);
    }

    private static ValidatedPreview Preview(params PreviewChange[] changes) => new(
        "test-preview-digest", changes.ToImmutableArray(),
        new ValidationSummary(true, ImmutableArray<AppError>.Empty));

    private static WorkspaceSnapshot Snapshot(params FileEntry[] entries) => new(
        "snapshot", Guid.NewGuid(), entries.ToImmutableArray(),
        new RuleSetDefinition(1, Guid.NewGuid(), "test",
            ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty),
        "test", null, Modified);

    private static PathObservation PresentFile(long size = 10) => new(PathObservationStatus.Present,
        SizeBytes: size, LastWriteUtc: Modified);

    private FakeReader Reader(params FileEntry[] entries)
    {
        var reader = new FakeReader(_root);
        foreach (var entry in entries)
            reader.Paths[entry.Descriptor.FullPath] = entry.Descriptor.IsDirectory
                ? new PathObservation(PathObservationStatus.Present, IsDirectory: true)
                : PresentFile();
        return reader;
    }

    private static Task<ExecutionPreflightResult> Inspect(FakeReader reader,
        ValidatedPreview preview, params FileEntry[] entries) =>
        new ReadOnlyExecutionPreflightService(reader).InspectAsync(Snapshot(entries), preview, default);

    private sealed class FakeReader(string root) : IPathObservationReader
    {
        public Dictionary<string, PathObservation> Paths { get; } = new(StringComparer.OrdinalIgnoreCase);
        public ValueTask<PathObservation> ReadAsync(string absolutePath, CancellationToken cancellationToken)
        {
            if (Paths.TryGetValue(absolutePath, out var found)) return ValueTask.FromResult(found);
            if (string.Equals(absolutePath, root, StringComparison.OrdinalIgnoreCase) ||
                Directory.Exists(absolutePath))
                return ValueTask.FromResult(new PathObservation(PathObservationStatus.Present, IsDirectory: true));
            return ValueTask.FromResult(new PathObservation(PathObservationStatus.Missing));
        }
    }
}
