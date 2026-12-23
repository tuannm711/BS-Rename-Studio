using System.Collections.Immutable;

namespace SmartRename.Domain;

public enum MappingMatchStatus { Matched, Unmatched, Ambiguous, Duplicate, Rejected }

public sealed record MappingRow(
    string SourceRowId,
    int SourceRowNumber,
    string KeyText,
    Guid? FileItemId,
    MappingMatchStatus MatchStatus,
    string? ProposedName,
    ImmutableArray<AppError> Issues,
    string Explanation);

public sealed record MappingSnapshot(
    string SourceDigest,
    string MappingConfigDigest,
    ImmutableArray<MappingRow> Rows);
