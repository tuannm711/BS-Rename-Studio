using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>Workspace-local item identity; not necessarily the filesystem file ID.</summary>
public sealed record FileDescriptor(
    Guid FileItemId,
    string FullPath,
    bool IsDirectory,
    long? SizeBytes,
    DateTimeOffset? LastWriteUtc,
    string? FileSystemIdentity);

public sealed record FileEntry(
    FileDescriptor Descriptor,
    string RootPath,
    string RelativePath,
    bool IsReparsePoint);

public sealed record ScanOptions(
    ImmutableArray<string> RootPaths,
    bool Recursive,
    bool FollowReparsePoints = false);

public sealed record WorkspaceSnapshot(
    string SnapshotDigest,
    Guid WorkspaceId,
    ImmutableArray<FileEntry> Files,
    RuleSetDefinition RuleSet,
    string RegistryVersion,
    string? MappingDigest,
    DateTimeOffset CapturedAtUtc);
