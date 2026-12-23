using System.Collections.Immutable;
using SmartRename.Domain;

namespace SmartRename.Metadata;

/// <summary>Stable canonical-field resolution independent of DI provider enumeration order.</summary>
public static class MetadataConflictResolver
{
    public static MetadataField Resolve(string key, IEnumerable<MetadataField> candidates,
        MetadataPolicy policy)
    {
        var values = candidates.Where(x => x.CanonicalKey == key && x.State == MetadataState.Present)
            .OrderBy(x => Rank(key, x, policy))
            .ThenBy(x => x.ProviderId, StringComparer.Ordinal)
            .ThenBy(x => x.RawTag, StringComparer.Ordinal).ToArray();
        if (values.Length == 0) throw new ArgumentException("No present candidate was supplied.", nameof(candidates));
        var winner = values[0];
        var conflicting = values.Skip(1).Where(x => !Equivalent(winner, x)).ToArray();
        if (conflicting.Length == 0) return winner;
        // Do not put raw metadata values into log-safe warnings.
        var sources = string.Join(", ", conflicting.Select(x => x.ProviderId).Distinct(StringComparer.Ordinal)
            .OrderBy(x => x, StringComparer.Ordinal));
        var note = $"Conflicting providers for {key}; selected {winner.ProviderId}; alternatives: {sources}.";
        return winner with { Warnings = winner.Warnings.Add(note) };
    }

    private static int Rank(string key, MetadataField field, MetadataPolicy policy)
    {
        // Offset-aware EXIF capture time is preferred to ambiguous local time when requested.
        if (key == "Exif.DateTaken" && policy.PreferCaptureTimeWithOffset &&
            field.TimezoneSemantics == "offset-known") return -1;
        if (key.StartsWith("Video.", StringComparison.Ordinal) || key == "Audio.Duration")
            return field.ProviderId == "ffprobe" ? 0 : 10;
        if (key.StartsWith("Audio.", StringComparison.Ordinal))
            return field.ProviderId == "exiftool" ? 0 : field.ProviderId == "ffprobe" ? 1 : 10;
        if (key.StartsWith("Office.", StringComparison.Ordinal))
            return field.ProviderId == "office-ooxml" ? 0 : 10;
        if (key.StartsWith("Exif.", StringComparison.Ordinal) || key.StartsWith("Pdf.", StringComparison.Ordinal))
            return field.ProviderId == "exiftool" ? 0 : 10;
        return 10;
    }

    private static bool Equivalent(MetadataField a, MetadataField b) =>
        a.Kind == b.Kind && a.TimezoneSemantics == b.TimezoneSemantics &&
        string.Equals(a.NormalizedValue?.GetRawText(), b.NormalizedValue?.GetRawText(), StringComparison.Ordinal);
}
