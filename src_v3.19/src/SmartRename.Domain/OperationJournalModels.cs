using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Append-only operation evidence. Its digest detects accidental modification; it is
/// NOT an authentication signature and cannot authorize filesystem mutations.
/// EventJson may contain private paths: never write it to application logs.
/// </summary>
public sealed record OperationJournalEvent(
    Guid OperationId,
    long Sequence,
    string EventType,
    string EventJson,
    DateTimeOffset RecordedAtUtc,
    string PreviousDigest,
    string Digest);

public sealed record OperationJournalIntegrity(
    Guid OperationId,
    bool IsValid,
    long EventCount,
    ImmutableArray<string> Problems);
