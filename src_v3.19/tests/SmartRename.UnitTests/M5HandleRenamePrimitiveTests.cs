using SmartRename.Domain;
using SmartRename.Windows;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>
/// Only uses a GUID-named directory under Path.GetTempPath(). NEVER touches a user
/// Workspace. This tests a LOW-LEVEL primitive, NOT M5 approval/executor safety.
/// </summary>
public sealed class M5HandleRenamePrimitiveTests
{
    [Fact]
    public async Task ExistingTarget_IsNotOverwritten()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "important source");
        var target = sandbox.Create("target.txt", "important target");
        var before = await ReadIdentity(source);
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, before);
        Assert.NotEqual(RenamePrimitiveStatus.Renamed, result.Status);
        Assert.Equal("important source", await File.ReadAllTextAsync(source));
        Assert.Equal("important target", await File.ReadAllTextAsync(target));
    }

    [Fact]
    public async Task MismatchingFileId_LeavesSourceAndTargetUntouched()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "safe");
        var target = Path.Combine(sandbox.Root, "new.txt");
        var before = await ReadIdentity(source);
        var forged = before with { FileId128Hex = "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF" };
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, forged);
        Assert.Equal(RenamePrimitiveStatus.Rejected, result.Status);
        Assert.Equal("FileIdentityMismatch", result.FailureKind);
        Assert.True(File.Exists(source));
        Assert.False(File.Exists(target));
    }

    [Fact]
    public async Task UnicodeSameDirectoryRename_PreservesFileContent()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("anh-goc.txt", "Tiếng Việt có dấu");
        var target = Path.Combine(sandbox.Root, "Ảnh mới số 01.txt");
        var identity = await ReadIdentity(source);
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, identity);
        Assert.Equal(RenamePrimitiveStatus.Renamed, result.Status);
        Assert.False(File.Exists(source));
        Assert.Equal("Tiếng Việt có dấu", await File.ReadAllTextAsync(target));
        Assert.Equal(identity, await ReadIdentity(target));
    }

    [Fact]
    public async Task ReplacedSourceSinceScan_IsRejected()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "original content");
        var scanned = await ReadIdentity(source);
        File.Delete(source);
        // Ensure a different file object occupies the original path. File IDs
        // are not globally permanent, but a new existing temporary file is the
        // normal NTFS regression fixture for replacement after scan.
        var replacement = sandbox.Create("replacement.tmp", "different content");
        File.Move(replacement, source);
        var target = Path.Combine(sandbox.Root, "target.txt");
        var current = await ReadIdentity(source);
        if (current == scanned) return; // FS reused ID; cannot assert replacement
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, scanned);
        Assert.Equal(RenamePrimitiveStatus.Rejected, result.Status);
        Assert.Equal("different content", await File.ReadAllTextAsync(source));
        Assert.False(File.Exists(target));
    }

    [Fact]
    public async Task DifferentDirectory_IsRejectedWithoutMutation()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "safe");
        var other = Directory.CreateDirectory(Path.Combine(sandbox.Root, "other"));
        var target = Path.Combine(other.FullName, "source.txt");
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, await ReadIdentity(source));
        Assert.Equal(RenamePrimitiveStatus.Rejected, result.Status);
        Assert.True(File.Exists(source));
        Assert.False(File.Exists(target));
    }

    [Theory]
    [InlineData("CON.txt")]
    [InlineData("CONIN$")]
    [InlineData("CONOUT$")]
    [InlineData("conin$.txt")]
    [InlineData("conout$.pdf")]
    [InlineData("CON .txt")]
    [InlineData("PRN .log")]
    [InlineData("CONIN$ .txt")]
    [InlineData("COM¹ .txt")]
    [InlineData("LPT³ .csv")]
    [InlineData("COM¹.txt")]
    [InlineData("LPT3.pdf")]
    [InlineData("alternate:stream.txt")]
    [InlineData("trailing-space .txt ")]
    public async Task ReservedAndStreamTargets_AreRejected(string name)
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "original");
        var target = Path.Combine(sandbox.Root, name);
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, target, await ReadIdentity(source));
        Assert.Equal(RenamePrimitiveStatus.Rejected, result.Status);
        Assert.Equal("original", await File.ReadAllTextAsync(source));
    }

    // These name-validation tests run on Linux CI as well as Windows CI, without
    // attempting to open a Windows device path or writing a user file.
    [Theory]
    [InlineData("CONIN$")]
    [InlineData("CONOUT$")]
    [InlineData("conin$.txt")]
    [InlineData("ConOut$.pdf")]
    [InlineData("COM¹.txt")]
    [InlineData("LPT³.pdf")]
    [InlineData("alternate:stream.txt")]
    public void Win32DeviceNamesAndAlternateStreams_AreRejectedByNativeGate(string name)
    {
        var method = typeof(WindowsHandleBoundRenamePrimitive).GetMethod(
            "SafeWindowsFileName", System.Reflection.BindingFlags.NonPublic |
            System.Reflection.BindingFlags.Static);
        Assert.NotNull(method);
        Assert.False((bool)method.Invoke(null, new object[] { name })!);
    }

    [Theory]
    [InlineData("Ảnh mới 01.jpg")]
    [InlineData("document_0001.pdf")]
    [InlineData("my.CSV")]
    public void Win32SafeNormalFileNames_RemainAllowedByNativeGate(string name)
    {
        var method = typeof(WindowsHandleBoundRenamePrimitive).GetMethod(
            "SafeWindowsFileName", System.Reflection.BindingFlags.NonPublic |
            System.Reflection.BindingFlags.Static);
        Assert.NotNull(method);
        Assert.True((bool)method.Invoke(null, new object[] { name })!);
    }

    [Fact]
    public void NativeWriteBoundary_RejectsLongNamesEvenWithoutAnOsCall()
    {
        var method = typeof(WindowsHandleBoundRenamePrimitive).GetMethod(
            "SafeWindowsFileName", System.Reflection.BindingFlags.NonPublic |
            System.Reflection.BindingFlags.Static);
        Assert.NotNull(method);
        Assert.False((bool)method.Invoke(null, new object[] { new string('a', 256) })!);
        Assert.True((bool)method.Invoke(null, new object[] { new string('a', 255) })!);
    }

    [Fact]
    public void RenameNativeBufferLayout_MatchesX64Win32FileRenameInfo()
    {
        // The application's release target is Windows x64. No OS calls here:
        // validation is against the managed interop layout, not the kernel.
        if (IntPtr.Size != 8) return;
        var layout = typeof(WindowsHandleBoundRenamePrimitive).GetNestedType(
            "RenameBufferLayout", System.Reflection.BindingFlags.NonPublic);
        Assert.NotNull(layout);
        Assert.Equal(8, System.Runtime.InteropServices.Marshal.OffsetOf(
            layout, "RootDirectory").ToInt64());
        Assert.Equal(16, System.Runtime.InteropServices.Marshal.OffsetOf(
            layout, "FileNameLength").ToInt64());
        Assert.Equal(20, System.Runtime.InteropServices.Marshal.OffsetOf(
            layout, "FirstFileNameChar").ToInt64());
    }

    [Fact]
    public async Task NoChange_LeavesFileUntouched()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "safe");
        var result = new WindowsHandleBoundRenamePrimitive().TryRenameSameDirectory(
            source, source, await ReadIdentity(source));
        Assert.Equal(RenamePrimitiveStatus.NoChange, result.Status);
        Assert.Equal("safe", await File.ReadAllTextAsync(source));
    }

    [Fact]
    public async Task CancelledBeforeOpen_DoesNotMutate()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var sandbox = new TemporarySandbox();
        var source = sandbox.Create("source.txt", "safe");
        var target = Path.Combine(sandbox.Root, "new.txt");
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        var primitive = new WindowsHandleBoundRenamePrimitive();
        var identity = await ReadIdentity(source);
        Assert.ThrowsAny<OperationCanceledException>(() =>
            primitive.TryRenameSameDirectory(source, target, identity, cts.Token));
        Assert.True(File.Exists(source));
        Assert.False(File.Exists(target));
    }

    private static async Task<WindowsFileIdentity> ReadIdentity(string path)
    {
        var result = await new WindowsHandleIdentityReader().ObserveAsync(path, default);
        Assert.Equal(WindowsIdentityStatus.Present, result.Status);
        Assert.NotNull(result.Identity);
        return result.Identity;
    }

    private sealed class TemporarySandbox : IDisposable
    {
        public string Root { get; } = Path.Combine(Path.GetTempPath(),
            "srs-v23-test-" + Guid.NewGuid().ToString("N"));
        public TemporarySandbox() => Directory.CreateDirectory(Root);
        public string Create(string filename, string content)
        {
            var path = Path.Combine(Root, filename);
            File.WriteAllText(path, content);
            return path;
        }
        public void Dispose() => Directory.Delete(Root, recursive: true);
    }
}
