using System.Collections.Immutable;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M1FileScannerTests
{
    [Fact]
    public async Task Scanner_EnumeratesFiles_WithoutMutatingThem()
    {
        var root = Directory.CreateTempSubdirectory("srs-scan-");
        try
        {
            var nested = Directory.CreateDirectory(Path.Combine(root.FullName, "nested"));
            var file = Path.Combine(nested.FullName, "ảnh thử nghiệm.jpg");
            await File.WriteAllTextAsync(file, "original-content");
            var scanned = new List<FileEntry>();
            await foreach (var item in new SafeFileScanner().EnumerateAsync(
                new ScanOptions(ImmutableArray.Create(root.FullName), true), CancellationToken.None))
                scanned.Add(item);
            Assert.Contains(scanned, entry => entry.Descriptor.FullPath == file && !entry.Descriptor.IsDirectory);
            Assert.Equal("original-content", await File.ReadAllTextAsync(file));
            Assert.All(scanned, entry => Assert.Null(entry.Descriptor.FileSystemIdentity));
        }
        finally { root.Delete(recursive: true); }
    }

    [Fact]
    public async Task Scanner_WhenNotRecursive_DoesNotEnterNestedDirectory()
    {
        var root = Directory.CreateTempSubdirectory("srs-flat-");
        try
        {
            var subdir = Directory.CreateDirectory(Path.Combine(root.FullName, "subdir"));
            await File.WriteAllTextAsync(Path.Combine(subdir.FullName, "secret.txt"), "secret");
            var list = new List<FileEntry>();
            await foreach (var item in new SafeFileScanner().EnumerateAsync(
                new ScanOptions(ImmutableArray.Create(root.FullName), false), CancellationToken.None))
                list.Add(item);
            Assert.Single(list);
            Assert.True(list[0].Descriptor.IsDirectory);
        }
        finally { root.Delete(recursive: true); }
    }

    [Fact]
    public async Task Scanner_RejectsFollowReparsePointsRequest()
    {
        await Assert.ThrowsAsync<NotSupportedException>(async () =>
        {
            await foreach (var _ in new SafeFileScanner().EnumerateAsync(
                new ScanOptions(ImmutableArray.Create(Path.GetTempPath()), true, true), CancellationToken.None)) { }
        });
    }

    [Fact]
    public async Task Scanner_RespectsCancellation()
    {
        using var token = new CancellationTokenSource();
        token.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(async () =>
        {
            await foreach (var _ in new SafeFileScanner().EnumerateAsync(
                new ScanOptions(ImmutableArray.Create(Path.GetTempPath()), true), token.Token)) { }
        });
    }

    [Fact]
    public async Task Scanner_DoesNotDescendIntoSymlink_WhenPlatformPermitsCreatingOne()
    {
        var root = Directory.CreateTempSubdirectory("srs-links-");
        var external = Directory.CreateTempSubdirectory("srs-external-");
        try
        {
            await File.WriteAllTextAsync(Path.Combine(external.FullName, "outside.txt"), "do-not-follow");
            try { Directory.CreateSymbolicLink(Path.Combine(root.FullName, "linked"), external.FullName); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or PlatformNotSupportedException) { return; }
            var list = new List<FileEntry>();
            await foreach (var item in new SafeFileScanner().EnumerateAsync(
                new ScanOptions(ImmutableArray.Create(root.FullName), true), CancellationToken.None))
                list.Add(item);
            Assert.Contains(list, entry => entry.IsReparsePoint);
            Assert.DoesNotContain(list, entry => entry.Descriptor.FullPath.EndsWith("outside.txt", StringComparison.Ordinal));
        }
        finally
        {
            root.Delete(recursive: true);
            external.Delete(recursive: true);
        }
    }
}
