using System.Collections.Immutable;
using System.Runtime.CompilerServices;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// Read-only, streaming scanner. Does not follow directory reparse points.
/// It deliberately fails on inaccessible paths instead of silently returning a partial scan.
/// </summary>
public sealed class SafeFileScanner : IFileScanner
{
    public async IAsyncEnumerable<FileEntry> EnumerateAsync(
        ScanOptions options,
        [EnumeratorCancellation] CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (options.RootPaths.IsDefaultOrEmpty)
            throw new ArgumentException("At least one root path is required.", nameof(options));
        if (options.FollowReparsePoints)
            throw new NotSupportedException("Following reparse points needs explicit cycle and containment safeguards; currently disabled.");

        var roots = new HashSet<string>(OperatingSystem.IsWindows() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal);
        foreach (var rawRoot in options.RootPaths)
        {
            cancellationToken.ThrowIfCancellationRequested();
            if (string.IsNullOrWhiteSpace(rawRoot))
                throw new ArgumentException("Root paths cannot be empty.", nameof(options));
            string root = Path.GetFullPath(rawRoot);
            if (!roots.Add(root)) continue;

            FileAttributes attrs = File.GetAttributes(root);
            if ((attrs & FileAttributes.ReparsePoint) != 0)
                throw new IOException("Scanning a reparse-point root is disabled for safety.");
            // A regular-looking root may still reside below a junction/symlink ancestor.
            DirectoryInfo? ancestor = (attrs & FileAttributes.Directory) != 0
                ? new DirectoryInfo(root) : new FileInfo(root).Directory;
            while (ancestor is not null)
            {
                if ((ancestor.Attributes & FileAttributes.ReparsePoint) != 0)
                    throw new IOException("Root has a reparse-point ancestor; explicit containment validation is required.");
                ancestor = ancestor.Parent;
            }

            if ((attrs & FileAttributes.Directory) == 0)
            {
                yield return Describe(root, Path.GetDirectoryName(root)!, Path.GetFileName(root), attrs);
                continue;
            }

            var pending = new Stack<string>();
            pending.Push(root);
            while (pending.Count != 0)
            {
                cancellationToken.ThrowIfCancellationRequested();
                var current = pending.Pop();
                var childOptions = new EnumerationOptions
                {
                    RecurseSubdirectories = false,
                    IgnoreInaccessible = false,
                    AttributesToSkip = 0,
                    ReturnSpecialDirectories = false
                };
                // Use explicit recursion rather than .NET auto-recursion so reparse points
                // are never descended and every entry can be checked before use.
                foreach (var child in new DirectoryInfo(current).EnumerateFileSystemInfos("*", childOptions))
                {
                    cancellationToken.ThrowIfCancellationRequested();
                    string path = Path.GetFullPath(child.FullName);
                    string relative = Path.GetRelativePath(root, path);
                    if (relative == ".." || relative.StartsWith(".." + Path.DirectorySeparatorChar, StringComparison.Ordinal) || Path.IsPathRooted(relative))
                        throw new IOException("An enumerated path escapes the selected root.");
                    var attributes = child.Attributes;
                    bool isDirectory = (attributes & FileAttributes.Directory) != 0;
                    bool isReparsePoint = (attributes & FileAttributes.ReparsePoint) != 0;
                    yield return Describe(path, root, relative, attributes);
                    if (options.Recursive && isDirectory && !isReparsePoint)
                        pending.Push(path);
                }
                // Asynchronous cooperative scheduling so scanning a large tree does not
                // monopolize a consuming UI context. No file mutation is performed.
                await Task.Yield();
            }
        }
    }

    private static FileEntry Describe(string path, string root, string relative, FileAttributes attrs)
    {
        bool isDirectory = (attrs & FileAttributes.Directory) != 0;
        bool reparse = (attrs & FileAttributes.ReparsePoint) != 0;
        long? length = null;
        if (!isDirectory && !reparse)
            length = new FileInfo(path).Length;
        DateTimeOffset? lastWrite = reparse ? null : new DateTimeOffset(File.GetLastWriteTimeUtc(path), TimeSpan.Zero);
        // Only a deterministic workspace item ID; NOT the underlying NTFS file ID.
        var hash = SHA256.HashData(Encoding.UTF8.GetBytes(path));
        var itemId = new Guid(hash.AsSpan(0, 16));
        var descriptor = new FileDescriptor(itemId, path, isDirectory, length, lastWrite, null);
        return new FileEntry(descriptor, root, relative, reparse);
    }
}
