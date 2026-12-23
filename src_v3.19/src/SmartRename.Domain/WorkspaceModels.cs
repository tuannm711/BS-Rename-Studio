using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>Workspace settings. File entries are stored separately for paging and streaming.</summary>
public sealed record WorkspaceRecord(
    Guid WorkspaceId,
    string Name,
    ImmutableArray<string> RootPaths,
    RuleSetDefinition RuleSet,
    DateTimeOffset UpdatedAtUtc);

public sealed record WorkspaceSummary(Guid WorkspaceId, string Name, long FileCount, DateTimeOffset UpdatedAtUtc);

/// <summary>Bounded, exact-case relative-path search; offset is zero-based.</summary>
public sealed record FilePageRequest(int Offset = 0, int PageSize = 100, string SearchText = "");

public sealed record FilePageResult(long TotalCount, IReadOnlyList<FileEntry> Items);

/// <summary>Workspace settings and its file index from a single repository read transaction.</summary>
public sealed record WorkspaceIndexRead(WorkspaceRecord Workspace, ImmutableArray<FileEntry> Files);

/// <summary>
/// Immutable evidence of the indexed rows and root settings at the start of a scan.
/// A rescan may replace the index only if this fingerprint is still current.
/// </summary>
public sealed record WorkspaceIndexStamp(ImmutableArray<string> RootPaths, string IndexDigest);

