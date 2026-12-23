using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>SQLite-backed workspace operations. No API here mutates source files.</summary>
public interface IWorkspaceRepository
{
    Task InitializeAsync(CancellationToken cancellationToken);
    Task SaveWorkspaceAsync(WorkspaceRecord workspace, CancellationToken cancellationToken);
    Task CreateIndexedWorkspaceAsync(WorkspaceRecord workspace, IReadOnlyCollection<FileEntry> entries, CancellationToken cancellationToken);
    Task<WorkspaceRecord?> LoadWorkspaceAsync(Guid workspaceId, CancellationToken cancellationToken);
    Task<IReadOnlyList<WorkspaceSummary>> ListWorkspacesAsync(CancellationToken cancellationToken);
    Task ReplaceFileEntriesAsync(Guid workspaceId, IReadOnlyCollection<FileEntry> entries, CancellationToken cancellationToken);
    Task<WorkspaceIndexStamp?> ReadIndexStampAsync(Guid workspaceId, CancellationToken cancellationToken);
    Task ReplaceFileEntriesIfUnchangedAsync(Guid workspaceId, IReadOnlyCollection<FileEntry> entries,
        WorkspaceIndexStamp expected, CancellationToken cancellationToken);
    Task<WorkspaceIndexRead?> ReadIndexSnapshotAsync(Guid workspaceId, int maximumEntries, CancellationToken cancellationToken);
    IAsyncEnumerable<FileEntry> EnumerateFileEntriesAsync(Guid workspaceId, CancellationToken cancellationToken);
    Task<FilePageResult> ReadFilePageAsync(Guid workspaceId, FilePageRequest request, CancellationToken cancellationToken);
}
