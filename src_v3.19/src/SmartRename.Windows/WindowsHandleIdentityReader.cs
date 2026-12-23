using System.ComponentModel;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Windows;

/// <summary>
/// Observes identity and metadata from an OPEN_EXISTING handle (Windows only).
/// FILE_FLAG_OPEN_REPARSE_POINT means the final symlink/junction itself is inspected,
/// not its destination. The parent chain must be separately audited.
/// This observer does not retain handles after a call and is NOT TOCTOU-safe.
/// </summary>
public sealed class WindowsHandleIdentityReader : IWindowsFileIdentityReader
{
    private const uint FileReadAttributes = 0x0080;
    private const uint FileShareAll = 0x00000001 | 0x00000002 | 0x00000004;
    private const uint OpenExisting = 3;
    private const uint OpenReparsePoint = 0x00200000;
    private const uint BackupSemantics = 0x02000000;
    private const int FileBasicInfo = 0;
    private const int FileStandardInfo = 1;
    private const int FileAttributeTagInfo = 9;
    private const int FileIdInfo = 18;
    private const uint AttributeReparsePoint = 0x400;
    private const uint AttributeDirectory = 0x10;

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

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeFileBasicInfo
    {
        public long CreationTime;
        public long LastAccessTime;
        public long LastWriteTime;
        public long ChangeTime;
        public uint Attributes;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeFileStandardInfo
    {
        public long AllocationSize;
        public long EndOfFile;
        public uint NumberOfLinks;
        public byte DeletePending;
        public byte Directory;
    }

    [DllImport("kernel32.dll", EntryPoint = "CreateFileW", SetLastError = true, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern SafeFileHandle CreateFile(
        string name, uint access, uint share, IntPtr security, uint creation,
        uint flags, IntPtr template);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx", SetLastError = true, ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetTagInfo(SafeFileHandle handle, int informationClass,
        out NativeFileAttributeTagInfo information, uint informationSize);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx", SetLastError = true, ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetIdInfo(SafeFileHandle handle, int informationClass,
        out NativeFileIdInfo information, uint informationSize);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx", SetLastError = true, ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetBasicInfo(SafeFileHandle handle, int informationClass,
        out NativeFileBasicInfo information, uint informationSize);

    [DllImport("kernel32.dll", EntryPoint = "GetFileInformationByHandleEx", SetLastError = true, ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetStandardInfo(SafeFileHandle handle, int informationClass,
        out NativeFileStandardInfo information, uint informationSize);

    public ValueTask<WindowsIdentityObservation> ObserveAsync(string canonicalAbsolutePath,
        CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (!OperatingSystem.IsWindows())
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Unsupported,
                FailureKind: "WindowsOnly"));
        if (!IsCanonical(canonicalAbsolutePath))
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable,
                FailureKind: "NonCanonicalPath"));
        try
        {
            using var handle = CreateFile(canonicalAbsolutePath, FileReadAttributes,
                FileShareAll, IntPtr.Zero, OpenExisting,
                OpenReparsePoint | BackupSemantics, IntPtr.Zero);
            if (handle.IsInvalid)
                return ValueTask.FromResult(FromWin32Error(Marshal.GetLastPInvokeError()));

            if (!GetTagInfo(handle, FileAttributeTagInfo,
                out NativeFileAttributeTagInfo tag, (uint)Marshal.SizeOf<NativeFileAttributeTagInfo>()) ||
                !GetIdInfo(handle, FileIdInfo,
                    out NativeFileIdInfo id, (uint)Marshal.SizeOf<NativeFileIdInfo>()) ||
                !GetBasicInfo(handle, FileBasicInfo,
                    out NativeFileBasicInfo basic, (uint)Marshal.SizeOf<NativeFileBasicInfo>()) ||
                !GetStandardInfo(handle, FileStandardInfo,
                    out NativeFileStandardInfo standard, (uint)Marshal.SizeOf<NativeFileStandardInfo>()))
            {
                return ValueTask.FromResult(FromWin32Error(Marshal.GetLastPInvokeError()));
            }

            bool isDirectory = (tag.Attributes & AttributeDirectory) != 0 || (standard.Directory != 0);
            bool isReparse = (tag.Attributes & AttributeReparsePoint) != 0;
            DateTimeOffset? modified = null;
            if (basic.LastWriteTime > 0)
            {
                try { modified = DateTimeOffset.FromFileTime(basic.LastWriteTime); }
                catch (ArgumentOutOfRangeException) { /* unknown timestamp; do not synthesize it */ }
            }
            // All-zero FILE_ID_128 is not a usable stable file identity on some volumes.
            if (id.IdLow == 0 && id.IdHigh == 0)
                return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Unsupported,
                    FailureKind: "ZeroFileId"));
            var identity = new WindowsFileIdentity(id.VolumeSerialNumber,
                $"{id.IdHigh:X16}{id.IdLow:X16}");
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Present,
                identity, isDirectory, isReparse, isDirectory ? null : standard.EndOfFile, modified));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or
            ArgumentException or NotSupportedException or Win32Exception)
        {
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Unavailable,
                FailureKind: ex.GetType().Name));
        }
    }

    private static WindowsIdentityObservation FromWin32Error(int code) => code switch
    {
        2 or 3 => new(WindowsIdentityStatus.Missing, FailureKind: $"Win32:{code}"),
        1 or 50 => new(WindowsIdentityStatus.Unsupported, FailureKind: $"Win32:{code}"),
        _ => new(WindowsIdentityStatus.Unavailable, FailureKind: $"Win32:{code}")
    };

    // A safe, read-only identity observation must use the same conservative
    // LOCAL drive-path namespace as the (still unwired) native rename primitive.
    // Browsing/indexing UNC sources remains possible; it does not give them a
    // verified M5 identity or make them eligible for an eventual write operation.
    private static bool IsCanonical(string? path)
    {
        if (string.IsNullOrWhiteSpace(path) || path.IndexOf('\0') >= 0 ||
            path.Length < 3 || !char.IsAsciiLetter(path[0]) ||
            path[1] != ':' || path[2] != '\\' ||
            path.IndexOf(':', 2) >= 0 || path.Contains('/') ||
            path.StartsWith("\\\\", StringComparison.Ordinal))
            return false;
        // C:\ itself must remain observable so parent-chain audits can
        // inspect the volume root. Reject empty/dot/dotdot components and
        // components that Win32 would silently normalize (trailing dot/space).
        if (path.Length > 3)
        {
            var components = path[3..].Split('\\');
            if (components.Any(c => c.Length == 0 || c is "." or ".." ||
                c.EndsWith(' ') || c.EndsWith('.') || IsDosDeviceAlias(c)))
                return false;
        }
        try
        {
            return Path.IsPathFullyQualified(path) &&
                string.Equals(Path.GetFullPath(path), path, StringComparison.Ordinal);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool IsDosDeviceAlias(string component)
    {
        var stem = component.Split('.')[0].TrimEnd(' ').ToUpperInvariant();
        if (stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$")
            return true;
        return stem.Length == 4 &&
            (stem.StartsWith("COM", StringComparison.Ordinal) ||
             stem.StartsWith("LPT", StringComparison.Ordinal)) &&
            (stem[3] is >= '1' and <= '9' or '¹' or '²' or '³');
    }
}
