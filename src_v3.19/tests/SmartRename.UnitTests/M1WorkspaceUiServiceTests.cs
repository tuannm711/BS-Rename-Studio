using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M1WorkspaceUiServiceTests
{
    private sealed class FixedClock : IClock
    {
        public DateTimeOffset UtcNow => new(2026, 10, 31, 0, 0, 0, TimeSpan.Zero);
    }

    [Fact]
    public async Task Coordinator_CreatesWorkspaceAndPagesDirectory_WithoutRenamingSourceFiles()
    {
        var root = Directory.CreateTempSubdirectory("srs-coordinator-");
        var dbRoot = Directory.CreateTempSubdirectory("srs-coordinator-db-");
        try
        {
            for (var i = 0; i < 125; i++)
                await File.WriteAllTextAsync(Path.Combine(root.FullName, $"tệp_{i:D3}.txt"), "data");
            var service = new WorkspaceCoordinator(new SqliteWorkspaceRepository(Path.Combine(dbRoot.FullName, "db.sqlite")),
                new SafeFileScanner(), new FixedClock());
            var scan = await service.CreateFromPathsAsync(new[] { root.FullName }, false, null, CancellationToken.None);
            Assert.Equal(125, scan.FileCount);
            var page1 = await service.ReadPageAsync(scan.WorkspaceId, new FilePageRequest(0, 100), CancellationToken.None);
            var page2 = await service.ReadPageAsync(scan.WorkspaceId, new FilePageRequest(100, 100), CancellationToken.None);
            Assert.Equal(125, page1.TotalCount);
            Assert.Equal(100, page1.Items.Count);
            Assert.Equal(25, page2.Items.Count);
            Assert.Equal(125, Directory.EnumerateFiles(root.FullName).Count());
            Assert.All(page1.Items, f => Assert.Contains("tệp_", f.RelativePath));
        }
        finally { root.Delete(true); dbRoot.Delete(true); }
    }

    [Fact]
    public async Task Coordinator_RescanFailure_KeepsOldIndex()
    {
        var root = Directory.CreateTempSubdirectory("srs-rescan-");
        var dbRoot = Directory.CreateTempSubdirectory("srs-rescan-db-");
        try
        {
            await File.WriteAllTextAsync(Path.Combine(root.FullName, "keep.txt"), "data");
            var service = new WorkspaceCoordinator(new SqliteWorkspaceRepository(Path.Combine(dbRoot.FullName, "db.sqlite")),
                new SafeFileScanner(), new FixedClock());
            var scan = await service.CreateFromPathsAsync(new[] { root.FullName }, false, null, CancellationToken.None);
            root.Delete(recursive: true);
            await Assert.ThrowsAnyAsync<IOException>(async () =>
                await service.RescanAsync(scan.WorkspaceId, true, null, CancellationToken.None));
            var preserved = await service.ReadPageAsync(scan.WorkspaceId, new FilePageRequest(), CancellationToken.None);
            Assert.Equal(1, preserved.TotalCount);
            Assert.Equal("keep.txt", preserved.Items.Single().RelativePath);
        }
        finally { if (Directory.Exists(root.FullName)) root.Delete(true); dbRoot.Delete(true); }
    }

    [Fact]
    public async Task PreviewSnapshotDigest_ChangesWhenIndexChanges_EvenIfWorkspaceClockDoesNot()
    {
        var root = Directory.CreateTempSubdirectory("srs-index-digest-");
        var dbRoot = Directory.CreateTempSubdirectory("srs-index-digest-db-");
        try
        {
            var path = Path.Combine(root.FullName, "photo.jpg");
            await File.WriteAllTextAsync(path, "small");
            var service = new WorkspaceCoordinator(
                new SqliteWorkspaceRepository(Path.Combine(dbRoot.FullName, "db.sqlite")),
                new SafeFileScanner(), new FixedClock());
            var scan = await service.CreateFromPathsAsync(
                new[] { root.FullName }, false, null, CancellationToken.None);
            var workspace = await service.LoadAsync(scan.WorkspaceId, CancellationToken.None);
            Assert.NotNull(workspace);
            var first = await service.CreatePreviewSnapshotAsync(
                scan.WorkspaceId, workspace.RuleSet, CancellationToken.None);
            var repeat = await service.CreatePreviewSnapshotAsync(
                scan.WorkspaceId, workspace.RuleSet, CancellationToken.None);
            Assert.Equal(first.SnapshotDigest, repeat.SnapshotDigest);

            // The fixed clock and unmodified Workspace UpdatedAtUtc cannot be used
            // as a proxy for whether the indexed file rows are still identical.
            await File.WriteAllTextAsync(path, "a much longer image placeholder");
            await service.RescanAsync(scan.WorkspaceId, false, null, CancellationToken.None);
            var after = await service.CreatePreviewSnapshotAsync(
                scan.WorkspaceId, workspace.RuleSet, CancellationToken.None);
            Assert.NotEqual(first.SnapshotDigest, after.SnapshotDigest);
            Assert.Equal(workspace.UpdatedAtUtc,
                (await service.LoadAsync(scan.WorkspaceId, CancellationToken.None))!.UpdatedAtUtc);
            Assert.Equal("a much longer image placeholder", await File.ReadAllTextAsync(path));
        }
        finally { root.Delete(true); dbRoot.Delete(true); }
    }

    [Fact]
    public async Task PreviewSnapshotDigest_ChangesWhenIndexedFileIdentityChanges()
    {
        var root = Directory.CreateTempSubdirectory("srs-id-digest-");
        try
        {
            var db = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "workspace.db"));
            var workspaceId = Guid.NewGuid();
            var rules = new RuleSetDefinition(1, Guid.NewGuid(), "Default",
                ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
            var workspace = new WorkspaceRecord(workspaceId, "Identity fixture",
                ImmutableArray.Create(root.FullName), rules, new FixedClock().UtcNow);
            await db.SaveWorkspaceAsync(workspace, CancellationToken.None);
            var path = Path.Combine(root.FullName, "photo.jpg");
            var fileId = Guid.NewGuid();
            FileEntry Entry(string fsId) => new(
                new FileDescriptor(fileId, path, false, 123L, workspace.UpdatedAtUtc, fsId),
                root.FullName, "photo.jpg", false);
            var service = new WorkspaceCoordinator(db, new SafeFileScanner(), new FixedClock());
            await db.ReplaceFileEntriesAsync(workspaceId, new[] { Entry("file-id-before") }, CancellationToken.None);
            var first = await service.CreatePreviewSnapshotAsync(workspaceId, rules, CancellationToken.None);
            await db.ReplaceFileEntriesAsync(workspaceId, new[] { Entry("file-id-after") }, CancellationToken.None);
            var second = await service.CreatePreviewSnapshotAsync(workspaceId, rules, CancellationToken.None);
            Assert.NotEqual(first.SnapshotDigest, second.SnapshotDigest);
            Assert.Equal(first.Files[0].Descriptor.FullPath, second.Files[0].Descriptor.FullPath);
            Assert.Equal(first.Files[0].Descriptor.SizeBytes, second.Files[0].Descriptor.SizeBytes);
        }
        finally { root.Delete(true); }
    }


    [Fact]
    public async Task PreviewSnapshot_SameMultiRootIndex_ReorderedInsertsKeepOrderAndDigest()
    {
        var home = Directory.CreateTempSubdirectory("srs-deterministic-index-");
        try
        {
            var rootA = Directory.CreateDirectory(Path.Combine(home.FullName, "a"));
            var rootB = Directory.CreateDirectory(Path.Combine(home.FullName, "b"));
            var rules = new RuleSetDefinition(1, Guid.NewGuid(), "Default",
                ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
            var workspaceId = Guid.NewGuid();
            var record = new WorkspaceRecord(workspaceId, "Multi-root",
                ImmutableArray.Create(rootA.FullName, rootB.FullName), rules, new FixedClock().UtcNow);
            var repo = new SqliteWorkspaceRepository(Path.Combine(home.FullName, "workspaces.db"));
            await repo.SaveWorkspaceAsync(record, CancellationToken.None);
            FileEntry MakeEntry(DirectoryInfo root, Guid fileId) => new(
                new FileDescriptor(fileId, Path.Combine(root.FullName, "same.txt"), false, 10,
                    record.UpdatedAtUtc, "scan-id-" + fileId.ToString("N")),
                root.FullName, "same.txt", false);
            var a = MakeEntry(rootA, Guid.NewGuid());
            var b = MakeEntry(rootB, Guid.NewGuid());
            var coordinator = new WorkspaceCoordinator(repo, new SafeFileScanner(), new FixedClock());

            await repo.ReplaceFileEntriesAsync(workspaceId, new[] { b, a }, CancellationToken.None);
            var first = await coordinator.CreatePreviewSnapshotAsync(workspaceId, rules, CancellationToken.None);
            var firstPage = await repo.ReadFilePageAsync(workspaceId,
                new FilePageRequest(0, 100), CancellationToken.None);
            await repo.ReplaceFileEntriesAsync(workspaceId, new[] { a, b }, CancellationToken.None);
            var second = await coordinator.CreatePreviewSnapshotAsync(workspaceId, rules, CancellationToken.None);
            var secondPage = await repo.ReadFilePageAsync(workspaceId,
                new FilePageRequest(0, 100), CancellationToken.None);

            Assert.Equal(first.SnapshotDigest, second.SnapshotDigest);
            Assert.Equal(first.Files.Select(x => x.Descriptor.FullPath),
                second.Files.Select(x => x.Descriptor.FullPath));
            Assert.Equal(firstPage.Items.Select(x => x.Descriptor.FullPath),
                secondPage.Items.Select(x => x.Descriptor.FullPath));
            Assert.Equal(first.Files.Select(x => x.Descriptor.FullPath),
                firstPage.Items.Select(x => x.Descriptor.FullPath));
            Assert.Equal(new[] { a.Descriptor.FullPath, b.Descriptor.FullPath },
                first.Files.Select(x => x.Descriptor.FullPath));
        }
        finally { home.Delete(true); }
    }

    [Fact]
    public async Task PreviewSnapshot_SupplementaryUnicode_OrderAgreesWithSqliteBinaryPaging()
    {
        var temp = Directory.CreateTempSubdirectory("srs-unicode-order-");
        try
        {
            var rules = new RuleSetDefinition(1, Guid.NewGuid(), "Default",
                ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
            var id = Guid.NewGuid();
            var repository = new SqliteWorkspaceRepository(Path.Combine(temp.FullName, "workspace.db"));
            var record = new WorkspaceRecord(id, "Unicode", ImmutableArray.Create(temp.FullName),
                rules, new FixedClock().UtcNow);
            await repository.SaveWorkspaceAsync(record, CancellationToken.None);
            var names = new[] { "\U00010000.txt", "\uE000.txt" };
            var entries = names.Select(name => new FileEntry(
                new FileDescriptor(Guid.NewGuid(), Path.Combine(temp.FullName, name),
                    false, 1, record.UpdatedAtUtc, null), temp.FullName, name, false)).ToArray();
            await repository.ReplaceFileEntriesAsync(id, entries, CancellationToken.None);
            var service = new WorkspaceCoordinator(repository, new SafeFileScanner(), new FixedClock());
            var snapshot = await service.CreatePreviewSnapshotAsync(id, rules, CancellationToken.None);
            var page = await repository.ReadFilePageAsync(id, new FilePageRequest(0, 100),
                CancellationToken.None);
            // UTF-8 lexical order puts U+E000 (EE...) before U+10000 (F0...).
            // UTF-16 StringComparer.Ordinal reverses this; use SQLite BINARY order.
            Assert.Equal(new[] { "\uE000.txt", "\U00010000.txt" },
                snapshot.Files.Select(f => f.RelativePath));
            Assert.Equal(snapshot.Files.Select(f => f.RelativePath),
                page.Items.Select(f => f.RelativePath));
        }
        finally { temp.Delete(true); }
    }

    [Theory]
    [InlineData(-1, 10)]
    [InlineData(0, 0)]
    [InlineData(0, 501)]
    public async Task Repository_RejectsInvalidPaging(int offset, int size)
    {
        var root = Directory.CreateTempSubdirectory("srs-pages-");
        try
        {
            var repository = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "db.sqlite"));
            await Assert.ThrowsAsync<ArgumentOutOfRangeException>(async () =>
                await repository.ReadFilePageAsync(Guid.NewGuid(), new FilePageRequest(offset, size), CancellationToken.None));
        }
        finally { root.Delete(true); }
    }

    [Fact]
    public async Task Repository_FilterTreatsWildcardCharactersAsLiteral()
    {
        var root = Directory.CreateTempSubdirectory("srs-filter-");
        var dbRoot = Directory.CreateTempSubdirectory("srs-filter-db-");
        try
        {
            await File.WriteAllTextAsync(Path.Combine(root.FullName, "50%_photo.txt"), "data");
            await File.WriteAllTextAsync(Path.Combine(root.FullName, "other-photo.txt"), "data");
            var service = new WorkspaceCoordinator(new SqliteWorkspaceRepository(Path.Combine(dbRoot.FullName, "db.sqlite")),
                new SafeFileScanner(), new FixedClock());
            var scan = await service.CreateFromPathsAsync(new[] { root.FullName }, false, null, CancellationToken.None);
            var filtered = await service.ReadPageAsync(scan.WorkspaceId, new FilePageRequest(0, 100, "%_"), CancellationToken.None);
            Assert.Single(filtered.Items);
            Assert.Equal("50%_photo.txt", filtered.Items.Single().RelativePath);
        }
        finally { root.Delete(true); dbRoot.Delete(true); }
    }

    [Fact]
    public async Task AtomicInitialIndexFailure_DoesNotLeaveEmptyWorkspace()
    {
        var root = Directory.CreateTempSubdirectory("srs-atomic-");
        try
        {
            var repo = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "db.sqlite"));
            var id = Guid.NewGuid();
            var ws = new WorkspaceRecord(id, "Atomic", ImmutableArray.Create(root.FullName),
                new RuleSetDefinition(1, Guid.NewGuid(), "Default", ImmutableArray<RuleDefinition>.Empty,
                    ImmutableArray<RuleSortDefinition>.Empty), DateTimeOffset.UtcNow);
            var repeated = Guid.NewGuid();
            var entries = new[] {
                new FileEntry(new FileDescriptor(repeated, Path.Combine(root.FullName, "one.txt"), false, 1, null, null), root.FullName, "one.txt", false),
                new FileEntry(new FileDescriptor(repeated, Path.Combine(root.FullName, "two.txt"), false, 1, null, null), root.FullName, "two.txt", false)
            };
            await Assert.ThrowsAsync<Microsoft.Data.Sqlite.SqliteException>(async () =>
                await repo.CreateIndexedWorkspaceAsync(ws, entries, CancellationToken.None));
            Assert.Null(await repo.LoadWorkspaceAsync(id, CancellationToken.None));
            Assert.Empty(await repo.ListWorkspacesAsync(CancellationToken.None));
        }
        finally { root.Delete(true); }
    }

    [Fact]
    public async Task CancelledCreate_DoesNotCreateWorkspace()
    {
        var root = Directory.CreateTempSubdirectory("srs-cancel-");
        try
        {
            var repo = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "db.sqlite"));
            var service = new WorkspaceCoordinator(repo, new SafeFileScanner(), new FixedClock());
            using var cancelled = new CancellationTokenSource();
            cancelled.Cancel();
            await Assert.ThrowsAnyAsync<OperationCanceledException>(async () =>
                await service.CreateFromPathsAsync(new[] { root.FullName }, true, null, cancelled.Token));
            Assert.Empty(await service.ListAsync(CancellationToken.None));
        }
        finally { root.Delete(true); }
    }
}
