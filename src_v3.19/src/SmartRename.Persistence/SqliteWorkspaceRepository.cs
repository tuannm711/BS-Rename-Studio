using System.Buffers.Binary;
using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using System.Globalization;
using System.Runtime.CompilerServices;
using System.Text.Json;
using Microsoft.Data.Sqlite;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Persistence;

/// <summary>Local-only SQLite workspace storage. Does not mutate indexed user files.</summary>
public sealed class SqliteWorkspaceRepository : IWorkspaceRepository
{
    private const int CurrentSchemaVersion = 1;
    private readonly string _connectionString;
    private readonly SemaphoreSlim _migrationLock = new(1, 1);
    private bool _initialized;

    public SqliteWorkspaceRepository(string databasePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(databasePath);
        var path = Path.GetFullPath(databasePath);
        _connectionString = new SqliteConnectionStringBuilder
        {
            DataSource = path,
            Mode = SqliteOpenMode.ReadWriteCreate,
            ForeignKeys = true,
            Pooling = true
        }.ToString();
    }

    public static string DefaultDatabasePath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SmartRenameStudio", "workspace.db");

    public async Task InitializeAsync(CancellationToken cancellationToken)
    {
        await _migrationLock.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (_initialized) return;
            var builder = new SqliteConnectionStringBuilder(_connectionString);
            Directory.CreateDirectory(Path.GetDirectoryName(builder.DataSource)!);
            await using var connection = new SqliteConnection(_connectionString);
            await connection.OpenAsync(cancellationToken).ConfigureAwait(false);
            await ExecuteAsync(connection, null, "PRAGMA busy_timeout=5000;",
                cancellationToken).ConfigureAwait(false);
            // Inspect version before changing journal mode on an existing database.
            await using var command = connection.CreateCommand();
            command.CommandText = "PRAGMA user_version;";
            var version = Convert.ToInt32(await command.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false), CultureInfo.InvariantCulture);
            if (version > CurrentSchemaVersion)
                throw new NotSupportedException($"Database schema {version} is newer than supported schema {CurrentSchemaVersion}. No changes made.");
            if (version == 0)
            {
                // Avoid taking ownership of an unrelated pre-existing SQLite database.
                await using (var existingSchema = connection.CreateCommand())
                {
                    existingSchema.CommandText = "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%';";
                    var tableCount = Convert.ToInt64(await existingSchema.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false), CultureInfo.InvariantCulture);
                    if (tableCount != 0)
                        throw new InvalidDataException("Unversioned database already contains tables; refusing migration.");
                }
                await ExecuteAsync(connection, null, "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
                    cancellationToken).ConfigureAwait(false);
                await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
                const string migration = """
                    CREATE TABLE IF NOT EXISTS Workspaces (
                      WorkspaceId TEXT PRIMARY KEY NOT NULL,
                      Name TEXT NOT NULL,
                      RootPathsJson TEXT NOT NULL,
                      RuleSetJson TEXT NOT NULL,
                      UpdatedAtUtc TEXT NOT NULL
                    );
                    CREATE TABLE IF NOT EXISTS FileItems (
                      WorkspaceId TEXT NOT NULL,
                      FileItemId TEXT NOT NULL,
                      FullPath TEXT NOT NULL,
                      RelativePath TEXT NOT NULL,
                      IsDirectory INTEGER NOT NULL,
                      IsReparsePoint INTEGER NOT NULL,
                      EntryJson TEXT NOT NULL,
                      PRIMARY KEY(WorkspaceId, FileItemId),
                      UNIQUE(WorkspaceId, FullPath),
                      FOREIGN KEY (WorkspaceId) REFERENCES Workspaces(WorkspaceId) ON DELETE CASCADE
                    );
                    CREATE INDEX IF NOT EXISTS IX_FileItems_Workspace_Path
                      ON FileItems(WorkspaceId, RelativePath);
                    PRAGMA user_version=1;
                    """;
                await ExecuteAsync(connection, transaction, migration, cancellationToken).ConfigureAwait(false);
                await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
            }
            _initialized = true;
        }
        finally { _migrationLock.Release(); }
    }

    /// <summary>
    /// Persist Workspace settings. Changing roots invalidates the old index in the
    /// SAME transaction, so old paths cannot be previewed under new root settings.
    /// Updating name/rules with unchanged roots preserves the current file index.
    /// </summary>
    public async Task SaveWorkspaceAsync(WorkspaceRecord workspace, CancellationToken cancellationToken)
    {
        ValidateWorkspace(workspace);
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var newRootsJson = JsonSerializer.Serialize(workspace.RootPaths);
        object? oldRoots;
        await using (var lookup = connection.CreateCommand())
        {
            lookup.Transaction = (SqliteTransaction)transaction;
            lookup.CommandText = "SELECT RootPathsJson FROM Workspaces WHERE WorkspaceId=$id;";
            lookup.Parameters.AddWithValue("$id", workspace.WorkspaceId.ToString("D"));
            oldRoots = await lookup.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false);
        }
        await ExecuteAsync(connection, transaction, """
            INSERT INTO Workspaces(WorkspaceId, Name, RootPathsJson, RuleSetJson, UpdatedAtUtc)
            VALUES ($id, $name, $roots, $rules, $time)
            ON CONFLICT(WorkspaceId) DO UPDATE SET
              Name=excluded.Name, RootPathsJson=excluded.RootPathsJson,
              RuleSetJson=excluded.RuleSetJson, UpdatedAtUtc=excluded.UpdatedAtUtc;
            """, cancellationToken,
            ("$id", workspace.WorkspaceId.ToString("D")),
            ("$name", workspace.Name),
            ("$roots", newRootsJson),
            ("$rules", JsonSerializer.Serialize(workspace.RuleSet)),
            ("$time", workspace.UpdatedAtUtc.ToString("O", CultureInfo.InvariantCulture))).ConfigureAwait(false);
        if (oldRoots is string previousRoots &&
            !string.Equals(previousRoots, newRootsJson, StringComparison.Ordinal))
        {
            // The index is scoped to the roots that generated it. Fail closed on
            // any root change, including a reordering: the next scan rebuilds it.
            await ExecuteAsync(connection, transaction,
                "DELETE FROM FileItems WHERE WorkspaceId=$id;", cancellationToken,
                ("$id", workspace.WorkspaceId.ToString("D"))).ConfigureAwait(false);
        }
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    public async Task<WorkspaceRecord?> LoadWorkspaceAsync(Guid workspaceId, CancellationToken cancellationToken)
    {
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var command = connection.CreateCommand();
        command.CommandText = "SELECT Name, RootPathsJson, RuleSetJson, UpdatedAtUtc FROM Workspaces WHERE WorkspaceId=$id;";
        command.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
        await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
        if (!await reader.ReadAsync(cancellationToken).ConfigureAwait(false)) return null;
        return new WorkspaceRecord(workspaceId, reader.GetString(0),
            JsonSerializer.Deserialize<ImmutableArray<string>>(reader.GetString(1)),
            JsonSerializer.Deserialize<RuleSetDefinition>(reader.GetString(2))
                ?? throw new InvalidDataException("Workspace rules JSON is missing."),
            DateTimeOffset.Parse(reader.GetString(3), CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind));
    }

    public async Task<IReadOnlyList<WorkspaceSummary>> ListWorkspacesAsync(CancellationToken cancellationToken)
    {
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT w.WorkspaceId, w.Name, COUNT(f.FileItemId), w.UpdatedAtUtc
            FROM Workspaces w LEFT JOIN FileItems f ON f.WorkspaceId=w.WorkspaceId
            GROUP BY w.WorkspaceId ORDER BY w.UpdatedAtUtc DESC;
            """;
        var result = new List<WorkspaceSummary>();
        await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
        while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
            result.Add(new WorkspaceSummary(Guid.Parse(reader.GetString(0)), reader.GetString(1), reader.GetInt64(2),
                DateTimeOffset.Parse(reader.GetString(3), CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind)));
        return result;
    }

    /// <summary>Creates a Workspace and its initial index as one atomic unit.</summary>
    public async Task CreateIndexedWorkspaceAsync(WorkspaceRecord workspace, IReadOnlyCollection<FileEntry> entries,
        CancellationToken cancellationToken)
    {
        ValidateWorkspace(workspace);
        ValidateEntries(workspace, entries, cancellationToken);
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        await ExecuteAsync(connection, transaction, """
            INSERT INTO Workspaces(WorkspaceId, Name, RootPathsJson, RuleSetJson, UpdatedAtUtc)
            VALUES ($id, $name, $roots, $rules, $time);
            """, cancellationToken,
            ("$id", workspace.WorkspaceId.ToString("D")),
            ("$name", workspace.Name),
            ("$roots", JsonSerializer.Serialize(workspace.RootPaths)),
            ("$rules", JsonSerializer.Serialize(workspace.RuleSet)),
            ("$time", workspace.UpdatedAtUtc.ToString("O", CultureInfo.InvariantCulture))).ConfigureAwait(false);
        await InsertIndexAsync(connection, (SqliteTransaction)transaction, workspace.WorkspaceId, entries, cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    public async Task ReplaceFileEntriesAsync(Guid workspaceId, IReadOnlyCollection<FileEntry> entries, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(entries);
        cancellationToken.ThrowIfCancellationRequested();
        var workspace = await LoadWorkspaceAsync(workspaceId, cancellationToken).ConfigureAwait(false)
            ?? throw new KeyNotFoundException("Workspace does not exist. The prior file list remains unchanged.");
        ValidateEntries(workspace, entries, cancellationToken);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        // Roots can change between LoadWorkspaceAsync/ValidateEntries and this
        // write transaction. Re-check under the same write lock as DELETE/INSERT.
        await using (var rootsCheck = connection.CreateCommand())
        {
            rootsCheck.Transaction = (SqliteTransaction)transaction;
            rootsCheck.CommandText = "SELECT RootPathsJson FROM Workspaces WHERE WorkspaceId=$id;";
            rootsCheck.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
            var actualRoots = await rootsCheck.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false);
            if (actualRoots is not string actual)
                throw new KeyNotFoundException("Workspace was deleted before the index transaction.");
            if (!string.Equals(actual, JsonSerializer.Serialize(workspace.RootPaths), StringComparison.Ordinal))
                throw new InvalidOperationException("Workspace roots changed during the scan. Rescan before saving its index.");
        }
        await ExecuteAsync(connection, transaction, "DELETE FROM FileItems WHERE WorkspaceId=$id;", cancellationToken,
            ("$id", workspaceId.ToString("D"))).ConfigureAwait(false);
        await InsertIndexAsync(connection, (SqliteTransaction)transaction, workspaceId, entries, cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    /// <summary>
    /// Reads an index fingerprint from one SQLite snapshot. The result is a compare-
    /// and-swap token, not a claim that files on disk have remained unchanged.
    /// </summary>
    public async Task<WorkspaceIndexStamp?> ReadIndexStampAsync(Guid workspaceId, CancellationToken cancellationToken)
    {
        if (workspaceId == Guid.Empty) throw new ArgumentException("Workspace ID cannot be empty.", nameof(workspaceId));
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var stamp = await ComputeStampAsync(connection, (SqliteTransaction)transaction, workspaceId, cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return stamp;
    }

    /// <summary>Reject a late rescan when any indexed row or approved root changed.</summary>
    public async Task ReplaceFileEntriesIfUnchangedAsync(Guid workspaceId,
        IReadOnlyCollection<FileEntry> entries, WorkspaceIndexStamp expected, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(entries);
        ArgumentNullException.ThrowIfNull(expected);
        var workspace = await LoadWorkspaceAsync(workspaceId, cancellationToken).ConfigureAwait(false)
            ?? throw new KeyNotFoundException("Workspace no longer exists.");
        if (!workspace.RootPaths.SequenceEqual(expected.RootPaths, StringComparer.Ordinal))
            throw new InvalidOperationException("Workspace roots changed during the scan. Rescan before saving the index.");
        ValidateEntries(workspace, entries, cancellationToken);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var current = await ComputeStampAsync(connection, (SqliteTransaction)transaction, workspaceId, cancellationToken)
            .ConfigureAwait(false);
        if (current is null || current.RootPaths.Length != expected.RootPaths.Length ||
            !current.RootPaths.SequenceEqual(expected.RootPaths, StringComparer.Ordinal) ||
            !string.Equals(current.IndexDigest, expected.IndexDigest, StringComparison.Ordinal))
            throw new InvalidOperationException("Workspace index was updated during the scan. Rescan before replacing the index.");
        await ExecuteAsync(connection, transaction, "DELETE FROM FileItems WHERE WorkspaceId=$id;",
            cancellationToken, ("$id", workspaceId.ToString("D"))).ConfigureAwait(false);
        await InsertIndexAsync(connection, (SqliteTransaction)transaction, workspaceId, entries, cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    private static async Task<WorkspaceIndexStamp?> ComputeStampAsync(SqliteConnection connection,
        SqliteTransaction transaction, Guid workspaceId, CancellationToken cancellationToken)
    {
        string? rootsJson;
        await using (var command = connection.CreateCommand())
        {
            command.Transaction = transaction;
            command.CommandText = "SELECT RootPathsJson FROM Workspaces WHERE WorkspaceId=$id;";
            command.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
            rootsJson = await command.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false) as string;
        }
        if (rootsJson is null) return null;
        using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        static void AddField(IncrementalHash digest, string field)
        {
            var bytes = Encoding.UTF8.GetBytes(field);
            Span<byte> lengthBytes = stackalloc byte[4];
            BinaryPrimitives.WriteInt32LittleEndian(lengthBytes, bytes.Length);
            digest.AppendData(lengthBytes);
            digest.AppendData(bytes);
        }
        AddField(hash, rootsJson);
        await using (var command = connection.CreateCommand())
        {
            command.Transaction = transaction;
            command.CommandText = "SELECT EntryJson FROM FileItems WHERE WorkspaceId=$id " +
                "ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY;";
            command.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
            await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
            while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
            {
                cancellationToken.ThrowIfCancellationRequested();
                AddField(hash, reader.GetString(0));
            }
        }
        return new WorkspaceIndexStamp(JsonSerializer.Deserialize<ImmutableArray<string>>(rootsJson),
            Convert.ToHexString(hash.GetHashAndReset()));
    }

    private static void ValidateWorkspace(WorkspaceRecord workspace)
    {
        ArgumentNullException.ThrowIfNull(workspace);
        if (workspace.WorkspaceId == Guid.Empty || string.IsNullOrWhiteSpace(workspace.Name) || workspace.RootPaths.IsDefaultOrEmpty)
            throw new ArgumentException("Workspace requires an ID, name and at least one root.", nameof(workspace));
    }

    private static void ValidateEntries(WorkspaceRecord workspace, IReadOnlyCollection<FileEntry> entries,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(entries);
        cancellationToken.ThrowIfCancellationRequested();
        var approvedRoots = workspace.RootPaths.Select(Path.GetFullPath).ToArray();
        var comparison = OperatingSystem.IsWindows() ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
        var paths = new HashSet<string>(OperatingSystem.IsWindows() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal);
        foreach (var entry in entries)
        {
            cancellationToken.ThrowIfCancellationRequested();
            string path = Path.GetFullPath(entry.Descriptor.FullPath);
            if (!paths.Add(path)) throw new InvalidDataException("Duplicate file path in workspace import.");
            if (entry.Descriptor.FileItemId == Guid.Empty)
                throw new InvalidDataException("File entry has no workspace item ID.");
            bool matchesRoot = approvedRoots.Any(root =>
            {
                if (!IsInside(path, root)) return false;
                bool isRootFile = string.Equals(path, root, comparison);
                string expectedRelative = isRootFile ? Path.GetFileName(path) : Path.GetRelativePath(root, path);
                string expectedRoot = isRootFile ? Path.GetDirectoryName(path)! : root;
                return string.Equals(Path.GetFullPath(entry.RootPath), expectedRoot, comparison) &&
                    string.Equals(entry.RelativePath, expectedRelative, comparison);
            });
            if (!matchesRoot)
                throw new InvalidDataException("File entry path, root or relative path does not match workspace roots.");
        }
    }

    private static async Task InsertIndexAsync(SqliteConnection connection, SqliteTransaction transaction,
        Guid workspaceId, IReadOnlyCollection<FileEntry> entries, CancellationToken cancellationToken)
    {
        await using var command = connection.CreateCommand();
        command.Transaction = transaction;
        command.CommandText = """
            INSERT INTO FileItems(WorkspaceId, FileItemId, FullPath, RelativePath, IsDirectory, IsReparsePoint, EntryJson)
            VALUES ($workspace, $item, $path, $relative, $directory, $reparse, $json);
            """;
        var pWorkspace = command.Parameters.Add("$workspace", SqliteType.Text);
        var pItem = command.Parameters.Add("$item", SqliteType.Text);
        var pPath = command.Parameters.Add("$path", SqliteType.Text);
        var pRelative = command.Parameters.Add("$relative", SqliteType.Text);
        var pDirectory = command.Parameters.Add("$directory", SqliteType.Integer);
        var pReparse = command.Parameters.Add("$reparse", SqliteType.Integer);
        var pJson = command.Parameters.Add("$json", SqliteType.Text);
        pWorkspace.Value = workspaceId.ToString("D");
        foreach (var entry in entries)
        {
            cancellationToken.ThrowIfCancellationRequested();
            pItem.Value = entry.Descriptor.FileItemId.ToString("D");
            pPath.Value = Path.GetFullPath(entry.Descriptor.FullPath);
            pRelative.Value = entry.RelativePath;
            pDirectory.Value = entry.Descriptor.IsDirectory ? 1 : 0;
            pReparse.Value = entry.IsReparsePoint ? 1 : 0;
            pJson.Value = JsonSerializer.Serialize(entry);
            await command.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false);
        }
    }

    public async IAsyncEnumerable<FileEntry> EnumerateFileEntriesAsync(Guid workspaceId,
        [EnumeratorCancellation] CancellationToken cancellationToken)
    {
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var command = connection.CreateCommand();
        // RelativePath is not globally unique for a multi-root Workspace. Tie-break on
        // the canonical full path and item ID; never rely on SQLite insertion order.
        command.CommandText = "SELECT EntryJson FROM FileItems WHERE WorkspaceId=$id ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY;";
        command.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
        await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
        while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
            yield return JsonSerializer.Deserialize<FileEntry>(reader.GetString(0))
                ?? throw new InvalidDataException("Stored file entry JSON is invalid.");
    }

    /// <summary>
    /// Read Workspace metadata and its ordered index from ONE SQLite snapshot.
    /// A simultaneous rescan must not mix old root settings with new file rows.
    /// This is a bounded read only; it does not authorize file modification.
    /// </summary>
    public async Task<WorkspaceIndexRead?> ReadIndexSnapshotAsync(Guid workspaceId, int maximumEntries,
        CancellationToken cancellationToken)
    {
        if (workspaceId == Guid.Empty) throw new ArgumentException("Workspace ID cannot be empty.", nameof(workspaceId));
        if (maximumEntries is < 1 or > 200_000)
            throw new ArgumentOutOfRangeException(nameof(maximumEntries));
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);

        WorkspaceRecord workspace;
        await using (var header = connection.CreateCommand())
        {
            header.Transaction = (SqliteTransaction)transaction;
            header.CommandText = "SELECT Name, RootPathsJson, RuleSetJson, UpdatedAtUtc FROM Workspaces WHERE WorkspaceId=$id;";
            header.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
            await using var headerReader = await header.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
            if (!await headerReader.ReadAsync(cancellationToken).ConfigureAwait(false)) return null;
            workspace = new WorkspaceRecord(workspaceId, headerReader.GetString(0),
                JsonSerializer.Deserialize<ImmutableArray<string>>(headerReader.GetString(1)),
                JsonSerializer.Deserialize<RuleSetDefinition>(headerReader.GetString(2))
                    ?? throw new InvalidDataException("Workspace rules JSON is missing."),
                DateTimeOffset.Parse(headerReader.GetString(3), CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind));
        }

        var entries = ImmutableArray.CreateBuilder<FileEntry>();
        await using (var listing = connection.CreateCommand())
        {
            listing.Transaction = (SqliteTransaction)transaction;
            // Read one extra row so oversized indexes fail CLOSED before preview.
            listing.CommandText = "SELECT EntryJson FROM FileItems WHERE WorkspaceId=$id " +
                "ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY LIMIT $limit;";
            listing.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
            listing.Parameters.AddWithValue("$limit", maximumEntries + 1);
            await using var fileReader = await listing.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
            while (await fileReader.ReadAsync(cancellationToken).ConfigureAwait(false))
            {
                cancellationToken.ThrowIfCancellationRequested();
                if (entries.Count == maximumEntries)
                    throw new InvalidOperationException($"Preview limit: {maximumEntries:N0} indexed entries. No files were modified.");
                entries.Add(JsonSerializer.Deserialize<FileEntry>(fileReader.GetString(0))
                    ?? throw new InvalidDataException("Stored file entry JSON is invalid."));
            }
        }
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return new WorkspaceIndexRead(workspace, entries.ToImmutable());
    }

    /// <summary>SQLite-side paging avoids materializing the entire stored workspace in the desktop UI.</summary>
    public async Task<FilePageResult> ReadFilePageAsync(Guid workspaceId, FilePageRequest request, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(request);
        if (request.Offset < 0 || request.PageSize is < 1 or > 500 || (request.SearchText?.Length ?? 0) > 256)
            throw new ArgumentOutOfRangeException(nameof(request), "Offset must be nonnegative, page size 1–500 and search length <=256.");
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenAsync(cancellationToken).ConfigureAwait(false);
        await using var transaction = await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var search = request.SearchText ?? string.Empty;
        const string criteria = "WorkspaceId=$id AND ($search='' OR instr(RelativePath, $search)>0)";
        await using var countCommand = connection.CreateCommand();
        countCommand.Transaction = (SqliteTransaction)transaction;
        countCommand.CommandText = $"SELECT COUNT(*) FROM FileItems WHERE {criteria};";
        countCommand.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
        countCommand.Parameters.AddWithValue("$search", search);
        var total = Convert.ToInt64(await countCommand.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false), CultureInfo.InvariantCulture);

        await using var pageCommand = connection.CreateCommand();
        pageCommand.Transaction = (SqliteTransaction)transaction;
        pageCommand.CommandText = $"SELECT EntryJson FROM FileItems WHERE {criteria} ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY LIMIT $take OFFSET $skip;";
        pageCommand.Parameters.AddWithValue("$id", workspaceId.ToString("D"));
        pageCommand.Parameters.AddWithValue("$search", search);
        pageCommand.Parameters.AddWithValue("$take", request.PageSize);
        pageCommand.Parameters.AddWithValue("$skip", request.Offset);
        var results = new List<FileEntry>(request.PageSize);
        await using (var reader = await pageCommand.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false))
        {
            while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
                results.Add(JsonSerializer.Deserialize<FileEntry>(reader.GetString(0))
                    ?? throw new InvalidDataException("Stored file entry JSON is invalid."));
        }
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return new FilePageResult(total, results);
    }

    private static bool IsInside(string file, string root)
    {
        var comparison = OperatingSystem.IsWindows() ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
        if (string.Equals(file, root, comparison)) return true;
        var relative = Path.GetRelativePath(root, file);
        return !Path.IsPathRooted(relative) && relative != ".." &&
            !relative.StartsWith(".." + Path.DirectorySeparatorChar, StringComparison.Ordinal);
    }

    private async Task<SqliteConnection> OpenAsync(CancellationToken cancellationToken)
    {
        var connection = new SqliteConnection(_connectionString);
        try
        {
            await connection.OpenAsync(cancellationToken).ConfigureAwait(false);
            return connection;
        }
        catch { await connection.DisposeAsync().ConfigureAwait(false); throw; }
    }

    private static async Task ExecuteAsync(SqliteConnection connection, System.Data.Common.DbTransaction? transaction,
        string sql, CancellationToken cancellationToken, params (string key, object value)[] parameters)
    {
        await using var command = connection.CreateCommand();
        command.Transaction = transaction as SqliteTransaction;
        command.CommandText = sql;
        foreach (var p in parameters) command.Parameters.AddWithValue(p.key, p.value);
        await command.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false);
    }
}
