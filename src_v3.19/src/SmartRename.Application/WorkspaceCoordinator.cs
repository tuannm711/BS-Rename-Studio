using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>Read-only filesystem scan plus storage of its index; source files are never changed.</summary>
public sealed class WorkspaceCoordinator
{
    private const int MaxScannedEntries = 200_000;
    // SQLite COLLATE BINARY sorts UTF-8 encoded strings. StringComparer.Ordinal
    // compares UTF-16 code units and can disagree for supplementary Unicode
    // characters, so use a matching comparer for canonical preview ordering.
    private static readonly IComparer<string> SqliteBinaryTextComparer =
        Comparer<string>.Create(static (left, right) =>
            Encoding.UTF8.GetBytes(left ?? string.Empty).AsSpan()
                .SequenceCompareTo(Encoding.UTF8.GetBytes(right ?? string.Empty)));
    private readonly IWorkspaceRepository _repository;
    private readonly IFileScanner _scanner;
    private readonly IClock _clock;

    public WorkspaceCoordinator(IWorkspaceRepository repository, IFileScanner scanner, IClock clock)
    {
        _repository = repository ?? throw new ArgumentNullException(nameof(repository));
        _scanner = scanner ?? throw new ArgumentNullException(nameof(scanner));
        _clock = clock ?? throw new ArgumentNullException(nameof(clock));
    }

    public Task<IReadOnlyList<WorkspaceSummary>> ListAsync(CancellationToken ct) =>
        _repository.ListWorkspacesAsync(ct);

    public Task<WorkspaceRecord?> LoadAsync(Guid id, CancellationToken ct) =>
        _repository.LoadWorkspaceAsync(id, ct);

    public Task<FilePageResult> ReadPageAsync(Guid id, FilePageRequest request, CancellationToken ct) =>
        _repository.ReadFilePageAsync(id, request, ct);

    public async Task<WorkspaceScanResult> CreateFromPathsAsync(
        IReadOnlyCollection<string> inputPaths, bool recursive, IProgress<int>? progress, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(inputPaths);
        if (inputPaths.Count == 0) throw new ArgumentException("Select at least one file or folder.", nameof(inputPaths));
        var roots = inputPaths.Select(Path.GetFullPath)
            .Distinct(OperatingSystem.IsWindows() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal)
            .ToImmutableArray();
        // All input roots are validated by the scanner before a workspace is persisted.
        var entries = await ScanOffDispatcherAsync(new ScanOptions(roots, recursive), progress, ct)
            .ConfigureAwait(false);
        ct.ThrowIfCancellationRequested();
        var displayName = roots.Length == 1
            ? Path.GetFileName(roots[0].TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar))
            : $"Workspace ({roots.Length} paths)";
        if (string.IsNullOrWhiteSpace(displayName)) displayName = "Workspace";
        var id = Guid.NewGuid();
        var workspace = new WorkspaceRecord(id, displayName, roots,
            new RuleSetDefinition(1, Guid.NewGuid(), "Default", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), _clock.UtcNow);
        // Workspace metadata and file index commit together; cancellation cannot leave a blank Workspace.
        await _repository.CreateIndexedWorkspaceAsync(workspace, entries, ct).ConfigureAwait(false);
        return new WorkspaceScanResult(id, entries.Count);
    }

    public async Task<WorkspaceScanResult> RescanAsync(Guid workspaceId, bool recursive, IProgress<int>? progress, CancellationToken ct)
    {
        // Take a consistent index version BEFORE scanning. Another process may rescan
        // the same Workspace during this potentially long filesystem enumeration.
        var expected = await _repository.ReadIndexStampAsync(workspaceId, ct).ConfigureAwait(false)
            ?? throw new KeyNotFoundException("Workspace no longer exists.");
        var entries = await ScanOffDispatcherAsync(new ScanOptions(expected.RootPaths, recursive), progress, ct)
            .ConfigureAwait(false);
        ct.ThrowIfCancellationRequested();
        // Compare the captured index version INSIDE the write transaction. A slower
        // stale scan must not overwrite a newer committed scan (even across processes).
        await _repository.ReplaceFileEntriesIfUnchangedAsync(workspaceId, entries, expected, ct)
            .ConfigureAwait(false);
        return new WorkspaceScanResult(workspaceId, entries.Count);
    }

    /// <summary>Builds a bounded read-only snapshot of the saved index for the M2 preview candidate.</summary>
    public async Task<WorkspaceSnapshot> CreatePreviewSnapshotAsync(Guid workspaceId,
        RuleSetDefinition rules, CancellationToken ct)
    {
        // A single repository transaction binds the root settings and file rows.
        // Reading them via two separate connections risks a hybrid snapshot during rescan.
        var index = await _repository.ReadIndexSnapshotAsync(workspaceId, 10_000, ct).ConfigureAwait(false)
            ?? throw new KeyNotFoundException("Workspace no longer exists.");
        var workspace = index.Workspace;
        // Canonical order is part of the snapshot contract: different SQLite scan/insertion
        // orders (including equal relative paths in separate workspace roots) must not
        // silently change numbering or the content hash of an otherwise identical index.
        // Sort the result here as well as in SQL so a future repository implementation
        // cannot accidentally reintroduce order-dependent preview identities.
        var files = index.Files
            .OrderBy(file => file.RelativePath, SqliteBinaryTextComparer)
            .ThenBy(file => file.Descriptor.FullPath, SqliteBinaryTextComparer)
            .ThenBy(file => file.Descriptor.FileItemId)
            .ToImmutableArray();
        // UpdatedAtUtc is workspace settings metadata, NOT an index revision: a rescan
        // can replace every row without changing it. Bind each preview to the exact
        // stored file listing (including File ID, timestamps, roots and reparse flags).
        // A new scan with unchanged content may reuse this digest; changed content may not.
        var fingerprintInput = JsonSerializer.SerializeToUtf8Bytes(new
        {
            workspace.WorkspaceId,
            workspace.RootPaths,
            Files = files
        });
        var indexDigest = Convert.ToHexString(SHA256.HashData(fingerprintInput));
        return new WorkspaceSnapshot($"m2-index-sha256-{indexDigest}",
            workspaceId, files, rules, "registry-v0-metadata-pending", null, _clock.UtcNow);
    }

    private async Task<IReadOnlyCollection<FileEntry>> ScanOffDispatcherAsync(
        ScanOptions options, IProgress<int>? progress, CancellationToken ct)
    {
        return await Task.Run(async () =>
        {
            var entries = new List<FileEntry>();
            await foreach (var entry in _scanner.EnumerateAsync(options, ct).ConfigureAwait(false))
            {
                ct.ThrowIfCancellationRequested();
                if (entries.Count == MaxScannedEntries)
                    throw new InvalidOperationException($"This candidate is limited to {MaxScannedEntries:N0} indexed entries per scan; no index was changed.");
                entries.Add(entry);
                if (entries.Count % 100 == 0) progress?.Report(entries.Count);
            }
            progress?.Report(entries.Count);
            return (IReadOnlyCollection<FileEntry>)entries;
        }, ct).ConfigureAwait(false);
    }
}

public sealed record WorkspaceScanResult(Guid WorkspaceId, int FileCount);
