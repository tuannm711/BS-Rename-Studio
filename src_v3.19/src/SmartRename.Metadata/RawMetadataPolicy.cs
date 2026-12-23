using System.Collections.Immutable;
using SmartRename.Domain;

namespace SmartRename.Metadata;

/// <summary>Privacy boundary for external provider raw inventories; do not serialize/log raw values.</summary>
public static class RawMetadataPolicy
{
    public const int MaxTags = 256;
    public const int MaxValueChars = 512;
    public const int MaxTagChars = 160;

    public static bool IsAllowed(MetadataPolicy policy) => policy.PermitGps && policy.IncludeRawTags;

    public static ImmutableArray<RawMetadataTag> Sanitize(IEnumerable<RawMetadataTag> input)
    {
        return input.Where(x => x is not null && !string.IsNullOrWhiteSpace(x.Tag) &&
            !IsPathTag(x.Tag) && !string.IsNullOrWhiteSpace(x.ProviderId))
            .OrderBy(x => x.ProviderId, StringComparer.Ordinal)
            .ThenBy(x => x.Tag, StringComparer.Ordinal)
            .Take(MaxTags)
            .Select(x => new RawMetadataTag(x.ProviderId,
                Truncate(x.Tag, MaxTagChars), Truncate(x.Value ?? "", MaxValueChars)))
            .ToImmutableArray();
    }

    // Absolute source paths must not be exposed by an inventory dump.
    public static bool IsPathTag(string key) =>
        key.Equals("SourceFile", StringComparison.OrdinalIgnoreCase) ||
        key.EndsWith(":SourceFile", StringComparison.OrdinalIgnoreCase) ||
        key.Equals("filename", StringComparison.OrdinalIgnoreCase) ||
        key.Equals("Directory", StringComparison.OrdinalIgnoreCase) ||
        key.EndsWith(":Directory", StringComparison.OrdinalIgnoreCase) ||
        key.EndsWith(":FileName", StringComparison.OrdinalIgnoreCase) ||
        key.Equals("format.filename", StringComparison.OrdinalIgnoreCase) ||
        key.Equals("format:filename", StringComparison.OrdinalIgnoreCase);

    private static string Truncate(string s, int max) => s.Length <= max ? s : s[..max] + "…";
}
