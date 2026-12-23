using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Metadata;

/// <summary>Versioned canonical metadata namespace; raw tool tag names are never public tokens.</summary>
public static class MetadataRegistry
{
    public const string Version = "srs-metadata-v1";
    public static readonly ImmutableHashSet<string> FileKeys = Keys("File.Name", "File.BaseName", "File.Extension", "File.Parent", "File.SizeBytes", "File.CreatedUtc", "File.ModifiedUtc");
    public static readonly ImmutableHashSet<string> ExifKeys = Keys("Exif.DateTaken", "Exif.CameraMake", "Exif.CameraModel", "Exif.ISO", "Exif.GPSLatitude", "Exif.GPSLongitude");
    public static readonly ImmutableHashSet<string> AudioKeys = Keys("Audio.Artist", "Audio.Album", "Audio.Title", "Audio.Track", "Audio.Duration");
    public static readonly ImmutableHashSet<string> VideoKeys = Keys("Video.Width", "Video.Height", "Video.Fps", "Video.Codec", "Video.Duration");
    public static readonly ImmutableHashSet<string> PdfKeys = Keys("Pdf.Author", "Pdf.Title", "Pdf.Pages");
    public static readonly ImmutableHashSet<string> OfficeKeys = Keys("Office.Author", "Office.Title", "Office.Created");
    public static readonly ImmutableHashSet<string> KnownKeys = FileKeys.Union(ExifKeys).Union(AudioKeys).Union(VideoKeys).Union(PdfKeys).Union(OfficeKeys);
    public static readonly ImmutableHashSet<string> GpsKeys = Keys("Exif.GPSLatitude", "Exif.GPSLongitude");
    private static ImmutableHashSet<string> Keys(params string[] items) => items.ToImmutableHashSet(StringComparer.Ordinal);
}

public static class MetadataFields
{
    public static MetadataField Of<T>(string key, MetadataValueKind kind, T value,
        string tag, string provider, string? timezone = null, string? unit = null) =>
        new(key, kind, JsonSerializer.SerializeToElement(value), value is null ? null : value.ToString(), tag, provider,
            MetadataState.Present, timezone, unit, ImmutableArray<string>.Empty);

    public static MetadataField Unavailable(string key, MetadataState state, string provider = "registry") =>
        new(key, MetadataValueKind.Raw, null, null, "", provider, state, null, null,
            ImmutableArray<string>.Empty);

    public static AppError Error(string code, string message, Guid fileId, ErrorSeverity severity = ErrorSeverity.Blocking) =>
        new(code, severity, message, new ErrorLocation("Metadata", fileId),
            "Check file accessibility, provider installation, and the source metadata; retry if appropriate.");
}
