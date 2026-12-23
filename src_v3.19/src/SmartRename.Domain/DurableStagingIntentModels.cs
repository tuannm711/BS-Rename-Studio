using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>Evidence status ONLY. No state authorizes filesystem mutation or recovery.</summary>
public enum StagingIntentStatus { Absent, Incomplete, Sealed, Invalid }

/// <summary>
/// Disk paths in Entries are private local journal evidence. Never send them to telemetry.
/// A Sealed record means all intent events were durably recorded; it is NOT reservation.
/// </summary>
public sealed record DurableStagingIntentInspection(
    Guid IntentId,
    StagingIntentStatus Status,
    string? CandidateDigest,
    ImmutableArray<PhysicalStagingCandidate> Entries,
    ImmutableArray<string> Problems)
{
    public bool HasReservedPhysicalNames => false;
    public bool CanExecuteFileMutation => false;
    public bool CanAutomaticallyRecover => false;
}
