using System.Collections.Immutable;
using Microsoft.Data.Sqlite;
using SmartRename.Domain;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M1WorkspacePersistenceTests
{
    private static WorkspaceRecord Record(Guid id, string root) => new(
        id, "Ảnh mùa hè", ImmutableArray.Create(root),
        new RuleSetDefinition(1, Guid.NewGuid(), "Photo preset", ImmutableArray<RuleDefinition>.Empty,
            ImmutableArray<RuleSortDefinition>.Empty), DateTimeOffset.UtcNow);

    private static FileEntry Entry(Guid id, string root, string filename)
    {
        var full = Path.Combine(root, filename);
        return new FileEntry(new FileDescriptor(id, full, false, 50, DateTimeOffset.UtcNow, null),
            root, filename, false);
    }

    [Fact]
    public async Task Workspace_RoundTripsUnicode_AndFileEntries()
    {
        var root = Directory.CreateTempSubdirectory("srs-db-");
        try
        {
            var db = Path.Combine(root.FullName, "workspace.db");
            var id = Guid.NewGuid();
            var repository = new SqliteWorkspaceRepository(db);
            await repository.SaveWorkspaceAsync(Record(id, root.FullName), CancellationToken.None);
            var original = new[] { Entry(Guid.NewGuid(), root.FullName, "ảnh 01.jpg") };
            await repository.ReplaceFileEntriesAsync(id, original, CancellationToken.None);
            var reopened = new SqliteWorkspaceRepository(db);
            var loaded = await reopened.LoadWorkspaceAsync(id, CancellationToken.None);
            Assert.NotNull(loaded);
            Assert.Equal("Ảnh mùa hè", loaded.Name);
            Assert.Equal("Photo preset", loaded.RuleSet.Name);
            var list = new List<FileEntry>();
            await foreach (var file in reopened.EnumerateFileEntriesAsync(id, CancellationToken.None)) list.Add(file);
            Assert.Single(list);
            Assert.Equal("ảnh 01.jpg", list[0].RelativePath);
            Assert.Equal(1, (await reopened.ListWorkspacesAsync(CancellationToken.None)).Single().FileCount);
        }
        finally { root.Delete(recursive: true); }
    }

    [Fact]
    public async Task FailedReplacement_PreservesPreviousItems()
    {
        var root = Directory.CreateTempSubdirectory("srs-rollback-");
        try
        {
            var id = Guid.NewGuid();
            var repo = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "workspace.db"));
            await repo.SaveWorkspaceAsync(Record(id, root.FullName), CancellationToken.None);
            var previous = Entry(Guid.NewGuid(), root.FullName, "original.txt");
            await repo.ReplaceFileEntriesAsync(id, new[] { previous }, CancellationToken.None);
            var duplicateId = Guid.NewGuid();
            var invalidImport = new[] {
                Entry(duplicateId, root.FullName, "a.txt"),
                Entry(duplicateId, root.FullName, "b.txt")
            };
            await Assert.ThrowsAsync<SqliteException>(() =>
                repo.ReplaceFileEntriesAsync(id, invalidImport, CancellationToken.None));
            var actual = new List<FileEntry>();
            await foreach (var file in repo.EnumerateFileEntriesAsync(id, CancellationToken.None)) actual.Add(file);
            Assert.Single(actual);
            Assert.Equal(previous.Descriptor.FileItemId, actual[0].Descriptor.FileItemId);
        }
        finally { root.Delete(recursive: true); }
    }

    [Fact]
    public async Task RefusesEntriesOutsideApprovedRoots_WithoutChangingCurrentIndex()
    {
        var root = Directory.CreateTempSubdirectory("srs-scope-");
        var other = Directory.CreateTempSubdirectory("srs-outside-");
        try
        {
            var id = Guid.NewGuid();
            var repo = new SqliteWorkspaceRepository(Path.Combine(root.FullName, "workspace.db"));
            await repo.SaveWorkspaceAsync(Record(id, root.FullName), CancellationToken.None);
            await repo.ReplaceFileEntriesAsync(id,
                new[] { Entry(Guid.NewGuid(), root.FullName, "safe.txt") }, CancellationToken.None);
            await Assert.ThrowsAsync<InvalidDataException>(() => repo.ReplaceFileEntriesAsync(id,
                new[] { Entry(Guid.NewGuid(), other.FullName, "outside.txt") }, CancellationToken.None));
            Assert.Equal(1, (await repo.ListWorkspacesAsync(CancellationToken.None)).Single().FileCount);
        }
        finally { root.Delete(recursive: true); other.Delete(recursive: true); }
    }

    [Fact]
    public async Task ChangingWorkspaceRoots_ClearsOldIndexAtomically()
    {
        var folder = Directory.CreateTempSubdirectory("srs-root-change-");
        try
        {
            var originalRoot = Directory.CreateDirectory(Path.Combine(folder.FullName, "old"));
            var newRoot = Directory.CreateDirectory(Path.Combine(folder.FullName, "new"));
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "workspace.db"));
            var wsId = Guid.NewGuid();
            var original = Record(wsId, originalRoot.FullName);
            await repo.SaveWorkspaceAsync(original, CancellationToken.None);
            await repo.ReplaceFileEntriesAsync(wsId,
                new[] { Entry(Guid.NewGuid(), originalRoot.FullName, "old.txt") }, CancellationToken.None);
            Assert.Single((await repo.ReadIndexSnapshotAsync(wsId, 10, CancellationToken.None))!.Files);

            await repo.SaveWorkspaceAsync(original with {
                RootPaths = ImmutableArray.Create(newRoot.FullName),
                UpdatedAtUtc = original.UpdatedAtUtc.AddMinutes(1)
            }, CancellationToken.None);
            var reopened = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "workspace.db"));
            var current = await reopened.ReadIndexSnapshotAsync(wsId, 10, CancellationToken.None);
            Assert.NotNull(current);
            Assert.Equal(newRoot.FullName, Assert.Single(current.Workspace.RootPaths));
            Assert.Empty(current.Files); // Never show old paths under new roots.
        }
        finally { folder.Delete(recursive: true); }
    }

    [Fact]
    public async Task ChangingRulesWithoutChangingRoots_PreservesIndex()
    {
        var folder = Directory.CreateTempSubdirectory("srs-rules-change-");
        try
        {
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "workspace.db"));
            var id = Guid.NewGuid();
            var original = Record(id, folder.FullName);
            await repo.SaveWorkspaceAsync(original, CancellationToken.None);
            var item = Entry(Guid.NewGuid(), folder.FullName, "keep.txt");
            await repo.ReplaceFileEntriesAsync(id, new[] { item }, CancellationToken.None);
            await repo.SaveWorkspaceAsync(original with {
                Name = "Renamed workspace", UpdatedAtUtc = original.UpdatedAtUtc.AddMinutes(1)
            }, CancellationToken.None);
            var current = await repo.ReadIndexSnapshotAsync(id, 10, CancellationToken.None);
            Assert.NotNull(current);
            Assert.Equal("Renamed workspace", current.Workspace.Name);
            Assert.Equal(item.Descriptor.FileItemId, Assert.Single(current.Files).Descriptor.FileItemId);
        }
        finally { folder.Delete(recursive: true); }
    }

    [Fact]
    public async Task FutureSchema_IsRejectedWithoutDowngrade()
    {
        var root = Directory.CreateTempSubdirectory("srs-future-");
        try
        {
            var path = Path.Combine(root.FullName, "future.db");
            await using (var db = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = path }.ToString()))
            {
                await db.OpenAsync();
                await using var command = db.CreateCommand();
                command.CommandText = "PRAGMA user_version=999;";
                await command.ExecuteNonQueryAsync();
            }
            var repo = new SqliteWorkspaceRepository(path);
            await Assert.ThrowsAsync<NotSupportedException>(() => repo.InitializeAsync(CancellationToken.None));
            await using var verify = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = path }.ToString());
            await verify.OpenAsync();
            await using var version = verify.CreateCommand();
            version.CommandText = "PRAGMA user_version;";
            Assert.Equal(999L, Convert.ToInt64(await version.ExecuteScalarAsync()));
        }
        finally { root.Delete(recursive: true); }
    }
}

// v3.9: bounded, consistent Workspace/index read used to create a rename preview.
public sealed class M1AtomicWorkspaceReadTests
{
    [Fact]
    public async Task AtomicIndexRead_BindsHeaderAndRows_AndKeepsStableOrder()
    {
        var folder = Directory.CreateTempSubdirectory("srs-atomic-index-");
        try
        {
            var wsId = Guid.NewGuid();
            var firstRoot = Directory.CreateDirectory(Path.Combine(folder.FullName, "a"));
            var secondRoot = Directory.CreateDirectory(Path.Combine(folder.FullName, "b"));
            var rules = new RuleSetDefinition(1, Guid.NewGuid(), "Default",
                ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
            var header = new WorkspaceRecord(wsId, "Two roots",
                ImmutableArray.Create(firstRoot.FullName, secondRoot.FullName), rules, DateTimeOffset.UtcNow);
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "db.sqlite"));
            await repo.SaveWorkspaceAsync(header, CancellationToken.None);
            FileEntry Make(DirectoryInfo root) => new(
                new FileDescriptor(Guid.NewGuid(), Path.Combine(root.FullName, "same.txt"), false,
                    10, DateTimeOffset.UtcNow, null), root.FullName, "same.txt", false);
            var b = Make(secondRoot);
            var a = Make(firstRoot);
            await repo.ReplaceFileEntriesAsync(wsId, new[] { b, a }, CancellationToken.None);

            var snapshot = await repo.ReadIndexSnapshotAsync(wsId, 2, CancellationToken.None);
            Assert.NotNull(snapshot);
            Assert.Equal(header.RootPaths.ToArray(), snapshot.Workspace.RootPaths.ToArray());
            Assert.Equal(new[] { a.Descriptor.FullPath, b.Descriptor.FullPath },
                snapshot.Files.Select(f => f.Descriptor.FullPath));
            Assert.Single(snapshot.Files.Where(f => f.RootPath == firstRoot.FullName));
        }
        finally { folder.Delete(true); }
    }

    [Fact]
    public async Task AtomicIndexRead_RejectsOverflowWithoutMutatingExistingRows()
    {
        var folder = Directory.CreateTempSubdirectory("srs-atomic-cap-");
        try
        {
            var id = Guid.NewGuid();
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "db.sqlite"));
            var header = new WorkspaceRecord(id, "Bounded", ImmutableArray.Create(folder.FullName),
                new RuleSetDefinition(1, Guid.NewGuid(), "Default",
                    ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty), DateTimeOffset.UtcNow);
            await repo.SaveWorkspaceAsync(header, CancellationToken.None);
            var rows = new[] { "a.txt", "b.txt", "c.txt" }.Select(name =>
                new FileEntry(new FileDescriptor(Guid.NewGuid(), Path.Combine(folder.FullName, name), false,
                    1, DateTimeOffset.UtcNow, null), folder.FullName, name, false)).ToArray();
            await repo.ReplaceFileEntriesAsync(id, rows, CancellationToken.None);
            await Assert.ThrowsAsync<InvalidOperationException>(() =>
                repo.ReadIndexSnapshotAsync(id, 2, CancellationToken.None));
            var after = await repo.ReadIndexSnapshotAsync(id, 3, CancellationToken.None);
            Assert.NotNull(after);
            Assert.Equal(3, after.Files.Length);
        }
        finally { folder.Delete(true); }
    }

    [Fact]
    public async Task AtomicIndexRead_MissingWorkspace_ReturnsNull()
    {
        var folder = Directory.CreateTempSubdirectory("srs-atomic-missing-");
        try
        {
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "db.sqlite"));
            Assert.Null(await repo.ReadIndexSnapshotAsync(Guid.NewGuid(), 100, CancellationToken.None));
        }
        finally { folder.Delete(true); }
    }
}

/// <summary>v3.11: optimistic index compare-and-swap prevents stale rescans.</summary>
public sealed class M1IndexVersionConcurrencyTests
{
    private static WorkspaceRecord Workspace(Guid id, string root) => new(id, "Concurrent rescan",
        ImmutableArray.Create(root), new RuleSetDefinition(1, Guid.NewGuid(), "Default",
            ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty), DateTimeOffset.UtcNow);

    private static FileEntry File(string root, string name) => new(
        new FileDescriptor(Guid.NewGuid(), Path.Combine(root, name), false, 20,
            DateTimeOffset.UtcNow, null), root, name, false);

    [Fact]
    public async Task LaterScan_CannotOverwriteNewerIndex()
    {
        var folder = Directory.CreateTempSubdirectory("srs-cas-late-");
        try
        {
            var workspaceId = Guid.NewGuid();
            var db = Path.Combine(folder.FullName, "workspaces.sqlite");
            var first = new SqliteWorkspaceRepository(db);
            var second = new SqliteWorkspaceRepository(db);
            await first.SaveWorkspaceAsync(Workspace(workspaceId, folder.FullName), CancellationToken.None);
            var previous = await first.ReadIndexStampAsync(workspaceId, CancellationToken.None);
            Assert.NotNull(previous);

            // Two scans started with identical roots and index; the newer scan saves first.
            await second.ReplaceFileEntriesIfUnchangedAsync(workspaceId,
                new[] { File(folder.FullName, "newer.txt") }, previous, CancellationToken.None);
            await Assert.ThrowsAsync<InvalidOperationException>(() =>
                first.ReplaceFileEntriesIfUnchangedAsync(workspaceId,
                    new[] { File(folder.FullName, "stale.txt") }, previous, CancellationToken.None));

            var current = await first.ReadIndexSnapshotAsync(workspaceId, 10, CancellationToken.None);
            Assert.NotNull(current);
            Assert.Equal("newer.txt", Assert.Single(current.Files).RelativePath);
        }
        finally { folder.Delete(true); }
    }

    [Fact]
    public async Task IndexStamp_IsStableWithoutChanges_AndChangesAfterReplacement()
    {
        var folder = Directory.CreateTempSubdirectory("srs-cas-stamp-");
        try
        {
            var id = Guid.NewGuid();
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "ws.sqlite"));
            await repo.SaveWorkspaceAsync(Workspace(id, folder.FullName), CancellationToken.None);
            var initial = await repo.ReadIndexStampAsync(id, CancellationToken.None);
            var repeated = await repo.ReadIndexStampAsync(id, CancellationToken.None);
            Assert.NotNull(initial);
            Assert.NotNull(repeated);
            Assert.Equal(initial.IndexDigest, repeated.IndexDigest);
            Assert.Equal(initial.RootPaths.ToArray(), repeated.RootPaths.ToArray());
            await repo.ReplaceFileEntriesAsync(id, new[] { File(folder.FullName, "changed.txt") }, CancellationToken.None);
            var changed = await repo.ReadIndexStampAsync(id, CancellationToken.None);
            Assert.NotNull(changed);
            Assert.NotEqual(initial.IndexDigest, changed.IndexDigest);
        }
        finally { folder.Delete(true); }
    }

    [Fact]
    public async Task StaleRootStamp_CannotRestoreOldIndex()
    {
        var folder = Directory.CreateTempSubdirectory("srs-cas-roots-");
        try
        {
            var old = Directory.CreateDirectory(Path.Combine(folder.FullName, "old"));
            var newer = Directory.CreateDirectory(Path.Combine(folder.FullName, "new"));
            var id = Guid.NewGuid();
            var repo = new SqliteWorkspaceRepository(Path.Combine(folder.FullName, "ws.sqlite"));
            var settings = Workspace(id, old.FullName);
            await repo.SaveWorkspaceAsync(settings, CancellationToken.None);
            var stale = await repo.ReadIndexStampAsync(id, CancellationToken.None);
            Assert.NotNull(stale);
            await repo.SaveWorkspaceAsync(settings with { RootPaths = ImmutableArray.Create(newer.FullName) }, CancellationToken.None);
            await Assert.ThrowsAsync<InvalidOperationException>(() =>
                repo.ReplaceFileEntriesIfUnchangedAsync(id, new[] { File(old.FullName, "obsolete.txt") },
                    stale, CancellationToken.None));
            var actual = await repo.ReadIndexSnapshotAsync(id, 10, CancellationToken.None);
            Assert.NotNull(actual);
            Assert.Empty(actual.Files);
        }
        finally { folder.Delete(true); }
    }
}
