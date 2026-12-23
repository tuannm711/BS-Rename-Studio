using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Identification read from an open Windows handle, scoped to an observed volume.
/// It is NOT a durable trust token, a file lock, or permission to rename.
/// </summary>
public sealed record WindowsFileIdentity(ulong VolumeSerialNumber, string FileId128Hex)
{
    public string StableDisplay => $"{VolumeSerialNumber:X16}:{FileId128Hex}";
}

public enum WindowsIdentityStatus { Present, Missing, Unavailable, Unsupported }

public sealed record WindowsIdentityObservation(
    WindowsIdentityStatus Status,
    WindowsFileIdentity? Identity = null,
    bool IsDirectory = false,
    bool IsReparsePoint = false,
    long? SizeBytes = null,
    DateTimeOffset? LastWriteUtc = null,
    string? FailureKind = null);

public sealed record FileIdentityAuditRow(
    Guid FileItemId,
    string SourcePath,
    string TargetPath,
    WindowsIdentityObservation Source,
    WindowsIdentityObservation Target,
    ImmutableArray<AppError> Issues);

/// <summary>Informational, read-only report. NEVER an executable/approved plan.</summary>
public sealed record ReadOnlyFileIdentityAudit(
    string PreviewDigest,
    string ScheduleDigest,
    ImmutableArray<FileIdentityAuditRow> Rows,
    ImmutableArray<AppError> Issues,
    bool CanContinueToExecutionDesign);
