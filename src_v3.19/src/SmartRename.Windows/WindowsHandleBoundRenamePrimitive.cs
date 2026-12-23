using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;
using SmartRename.Domain;

namespace SmartRename.Windows;

/// <summary>
/// An UNWIRED internal Windows primitive, not the M5 executor. It can rename one
/// ordinary file within the same directory, only while holding a handle that
/// identifies the expected file object. The OS refuses target replacement.
///
/// Deliberately NOT registered in DI, reachable from UI/CLI, or exposed through
/// IOperationExecutor: a per-batch authorization capability, verified journal
/// state machine, parent-directory handle protection, crash recovery and Windows
/// end-to-end acceptance are still missing. Do not use against user data.
/// </summary>
internal sealed class WindowsHandleBoundRenamePrimitive
{
    private const uint Delete = 0x00010000;
    private const uint ReadAttributes = 0x00000080;
    // Deny FILE_SHARE_DELETE while the source handle is open: a competing rename
    // may otherwise invalidate the verified name-to-file association.
    private const uint ShareReadWrite = 0x00000001 | 0x00000002;
    private const uint OpenExisting = 3;
    private const uint OpenReparsePoint = 0x00200000;
    private const uint ReparseAttribute = 0x00000400;
    private const uint DirectoryAttribute = 0x00000010;
    private const int FileAttributeTagInfo = 9;
    private const int FileIdInfo = 18;
    private const int FileRenameInfo = 3;

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeFileIdInfo
    {
        public ulong VolumeSerialNumber;
        public ulong IdLow;
        public ulong IdHigh;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeFileAttributeTagInfo
    {
        public uint Attributes;
        public uint ReparseTag;
    }

    // Struct field offsets are derived at runtime to respect pointer-size
    // alignment. In particular, FileNameLength is offset 16 on x64.
    [StructLayout(LayoutKind.Sequential)]
    private struct RenameBufferLayout
    {
        public uint ReplaceIfExists;
        public IntPtr RootDirectory;
        public uint FileNameLength;
        public ushort FirstFileNameChar;
    }

    [DllImport("kernel32.dll", EntryPoint = "CreateFileW", CharSet = CharSet.Unicode,
        ExactSpelling = true, SetLastError = true)]
    private static extern SafeFileHandle CreateFile(string fileName, uint desiredAccess,
        uint shareMode, IntPtr securityAttributes, uint creationDisposition,
        uint flagsAndAttributes, IntPtr templateFile);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx",
        ExactSpelling = true, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetIdentity(SafeFileHandle handle, int infoClass,
        out NativeFileIdInfo information, uint informationSize);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx",
        ExactSpelling = true, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetTag(SafeFileHandle handle, int infoClass,
        out NativeFileAttributeTagInfo information, uint informationSize);

    [DllImport("kernel32.dll", EntryPoint = "SetFileInformationByHandle",
        ExactSpelling = true, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RenameByHandle(SafeFileHandle handle, int infoClass,
        IntPtr information, uint informationSize);

    internal RenamePrimitiveResult TryRenameSameDirectory(string sourcePath, string targetPath,
        WindowsFileIdentity expectedIdentity, CancellationToken cancellationToken = default)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (!OperatingSystem.IsWindows()) return new(RenamePrimitiveStatus.Unsupported, "WindowsOnly");
        if (!CanonicalLocalPath(sourcePath) || !CanonicalLocalPath(targetPath) ||
            !string.Equals(Path.GetDirectoryName(sourcePath), Path.GetDirectoryName(targetPath),
                StringComparison.OrdinalIgnoreCase) ||
            !ValidExpectedIdentity(expectedIdentity) ||
            !SafeWindowsFileName(Path.GetFileName(sourcePath)) ||
            !SafeWindowsFileName(Path.GetFileName(targetPath)))
            return new(RenamePrimitiveStatus.Rejected, "InvalidPathOrIdentity");
        if (string.Equals(sourcePath, targetPath, StringComparison.Ordinal))
            return new(RenamePrimitiveStatus.NoChange);
        if (!SafeParentChain(sourcePath))
            return new(RenamePrimitiveStatus.Rejected, "UnsafeParent");

        using var handle = CreateFile(sourcePath, Delete | ReadAttributes,
            ShareReadWrite, IntPtr.Zero, OpenExisting, OpenReparsePoint, IntPtr.Zero);
        if (handle.IsInvalid)
            return new(RenamePrimitiveStatus.Failed, "SourceOpenFailed", Marshal.GetLastPInvokeError());

        if (!GetTag(handle, FileAttributeTagInfo, out NativeFileAttributeTagInfo tag,
                (uint)Marshal.SizeOf<NativeFileAttributeTagInfo>()) ||
            !GetIdentity(handle, FileIdInfo, out NativeFileIdInfo identity,
                (uint)Marshal.SizeOf<NativeFileIdInfo>()))
            return new(RenamePrimitiveStatus.Failed, "SourceIdentityUnavailable", Marshal.GetLastPInvokeError());

        if ((tag.Attributes & (ReparseAttribute | DirectoryAttribute)) != 0 ||
            (identity.IdLow == 0 && identity.IdHigh == 0))
            return new(RenamePrimitiveStatus.Rejected, "UnsupportedSourceType");
        var observed = new WindowsFileIdentity(identity.VolumeSerialNumber,
            $"{identity.IdHigh:X16}{identity.IdLow:X16}");
        if (observed != expectedIdentity)
            return new(RenamePrimitiveStatus.Rejected, "FileIdentityMismatch");

        // Validate again while holding the source handle. This is NOT a durable
        // directory-handle guarantee: malicious/racy parent replacement remains
        // a release blocker for the eventual executor.
        if (!SafeParentChain(sourcePath))
            return new(RenamePrimitiveStatus.Rejected, "UnsafeParent");
        cancellationToken.ThrowIfCancellationRequested();

        var pathBytes = Encoding.Unicode.GetBytes(targetPath);
        int nameOffset = Marshal.OffsetOf<RenameBufferLayout>(
            nameof(RenameBufferLayout.FirstFileNameChar)).ToInt32();
        int nameLengthOffset = Marshal.OffsetOf<RenameBufferLayout>(
            nameof(RenameBufferLayout.FileNameLength)).ToInt32();
        int rootOffset = Marshal.OffsetOf<RenameBufferLayout>(
            nameof(RenameBufferLayout.RootDirectory)).ToInt32();
        int bufferSize = checked(nameOffset + pathBytes.Length);
        IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
        try
        {
            Marshal.Copy(new byte[bufferSize], 0, buffer, bufferSize);
            // FileRenameInfo with ReplaceIfExists = FALSE. Do not set any
            // POSIX semantics or replacement flags, and never fall back to
            // overwrite-capable File.Move/MoveFileEx variants.
            Marshal.WriteInt32(buffer, 0, 0);
            Marshal.WriteIntPtr(buffer, rootOffset, IntPtr.Zero);
            Marshal.WriteInt32(buffer, nameLengthOffset, pathBytes.Length);
            Marshal.Copy(pathBytes, 0, IntPtr.Add(buffer, nameOffset), pathBytes.Length);
            if (!RenameByHandle(handle, FileRenameInfo, buffer, (uint)bufferSize))
            {
                var error = Marshal.GetLastPInvokeError();
                return new(error is 80 or 183 ? RenamePrimitiveStatus.TargetOccupied :
                    RenamePrimitiveStatus.Failed, "RenameRejectedByWindows", error);
            }
            return new(RenamePrimitiveStatus.Renamed);
        }
        finally { Marshal.FreeHGlobal(buffer); }
    }

    private static bool ValidExpectedIdentity(WindowsFileIdentity? expected) =>
        expected is not null && expected.FileId128Hex.Length == 32 &&
        expected.FileId128Hex.Any(c => c != '0') &&
        expected.FileId128Hex.All(c => c is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static bool CanonicalLocalPath(string? path)
    {
        if (string.IsNullOrWhiteSpace(path) || path.IndexOf('\0') >= 0 ||
            path.StartsWith("\\\\", StringComparison.Ordinal) ||
            path.StartsWith("\\\\.\\", StringComparison.Ordinal)) return false;
        try
        {
            var root = Path.GetPathRoot(path);
            return Path.IsPathFullyQualified(path) && root is { Length: 3 } &&
                root[1] == ':' && root[2] == '\\' &&
                string.Equals(Path.GetFullPath(path), path, StringComparison.Ordinal) &&
                !string.IsNullOrWhiteSpace(Path.GetFileName(path));
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool SafeWindowsFileName(string name)
    {
        // Keep the native write boundary at least as strict as Preview and Mapping.
        // Win32 can normalize spaces preceding an extension when interpreting DOS
        // device aliases: e.g. "CON .txt" must never pass as an ordinary filename.
        if (string.IsNullOrWhiteSpace(name) || name.Length > 255 ||
            name.EndsWith(' ') || name.EndsWith('.') ||
            name.Any(ch => ch < ' ' || "<>:\"/\\|?*".Contains(ch))) return false;
        string stem = name.Split('.')[0].TrimEnd(' ').ToUpperInvariant();
        if (stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$") return false;
        if (stem.Length == 4 && (stem.StartsWith("COM", StringComparison.Ordinal) ||
            stem.StartsWith("LPT", StringComparison.Ordinal)) &&
            (stem[3] is >= '1' and <= '9' or '¹' or '²' or '³')) return false;
        return true;
    }

    private static bool SafeParentChain(string source)
    {
        try
        {
            string? parent = Path.GetDirectoryName(source);
            while (!string.IsNullOrWhiteSpace(parent))
            {
                if ((File.GetAttributes(parent) & FileAttributes.ReparsePoint) != 0) return false;
                string? next = Path.GetDirectoryName(parent);
                if (next is null || string.Equals(next, parent, StringComparison.OrdinalIgnoreCase)) break;
                parent = next;
            }
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        { return false; }
    }
}

internal enum RenamePrimitiveStatus
{
    Renamed, NoChange, Rejected, TargetOccupied, Unsupported, Failed
}

internal sealed record RenamePrimitiveResult(RenamePrimitiveStatus Status,
    string? FailureKind = null, int? Win32Error = null);
