using System.Collections.Immutable;
using System.Text.Json;

namespace SmartRename.Domain;

public enum MetadataState
{
    Present, Missing, Unsupported, AccessDenied, Encrypted, Malformed,
    Timeout, ProviderFailed, Cancelled
}
public enum MetadataValueKind
{
    Text, Integer, Decimal, Boolean, Instant, LocalDateTime,
    Duration, Coordinates, TextList, Raw
}

/// <summary>
/// NormalizedValue is a typed JSON value. Kind+TimezoneSemantics+Unit distinguish
/// a local EXIF date from a UTC filesystem timestamp. Never imply unknown UTC.
/// </summary>
public sealed record MetadataField(
    string CanonicalKey,
    MetadataValueKind Kind,
    JsonElement? NormalizedValue,
    string? RawValue,
    string RawTag,
    string ProviderId,
    MetadataState State,
    string? TimezoneSemantics,
    string? Unit,
    ImmutableArray<string> Warnings);

/// <summary>Unmapped source data is private; never log or persist its values.</summary>
public sealed record RawMetadataTag(string ProviderId, string Tag, string Value);

public sealed record MetadataBundle(
    Guid FileItemId,
    string RegistryVersion,
    ImmutableArray<MetadataField> Fields,
    ImmutableArray<AppError> Diagnostics)
{
    public ImmutableArray<RawMetadataTag> RawTags { get; init; } = ImmutableArray<RawMetadataTag>.Empty;
}

public sealed record MetadataRequest(ImmutableArray<string> CanonicalKeys, bool IncludeRawTags = false);
/// <summary>Full raw inventory requires an explicit GPS/private-data opt-in.</summary>
public sealed record MetadataPolicy(bool PermitGps = false, bool PreferCaptureTimeWithOffset = true, bool IncludeRawTags = false);
public sealed record MetadataReadResult(
    string ProviderId,
    Guid FileItemId,
    ImmutableArray<MetadataField> Fields,
    ImmutableArray<AppError> Diagnostics)
{
    public ImmutableArray<RawMetadataTag> RawTags { get; init; } = ImmutableArray<RawMetadataTag>.Empty;
}
