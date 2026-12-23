using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Diagnostic-only agreement between a VERIFIED journal prefix and two read-only
/// Windows File ID observations. This is a time-limited observation, NOT a lock,
/// transaction, mutation permit, or reliable claim about intervening OS writes.
/// </summary>
public sealed record VerifiedPrefixDiskCheckpointRow(
    string Path, Guid? ExpectedFileItemId, string? ExpectedWindowsFileId,
    WindowsIdentityObservation First, WindowsIdentityObservation Second,
    bool AgreesWithExpectedState);

public sealed record VerifiedPrefixDiskCheckpointReport(
    Guid OperationId, string ScheduleDigest, int VerifiedForwardSteps,
    string? ObservationDigest, ImmutableArray<VerifiedPrefixDiskCheckpointRow> Rows,
    ImmutableArray<string> Issues, bool MatchesAtObservationTime)
{
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyUndo => false;
    public bool CanAutomaticallyResume => false;
    public bool CanAutomaticallyRecover => false;
    public bool HasHeldFileLocks => false;
    public bool IsAtomicDiskSnapshot => false;
}
