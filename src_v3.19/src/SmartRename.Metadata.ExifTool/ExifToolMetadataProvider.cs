using System.Collections.Immutable;
using System.Globalization;
using System.Text.Json;
using SmartRename.Domain;
using SmartRename.Metadata;

namespace SmartRename.Metadata.ExifTool;

/// <summary>Read-only ExifTool JSON adapter. Tool binary is external and NOT bundled by M3 candidate.</summary>
public sealed class ExifToolMetadataProvider : IMetadataKeyProvider
{
    private static readonly HashSet<string> Extensions = new(StringComparer.OrdinalIgnoreCase)
    { ".jpg", ".jpeg", ".png", ".tif", ".tiff", ".heic", ".heif", ".webp", ".dng", ".cr2", ".cr3", ".nef", ".arw", ".orf", ".rw2", ".mp3", ".flac", ".m4a", ".aac", ".ogg", ".wav", ".aiff", ".pdf" };
    private static readonly HashSet<string> ImageExtensions = new(StringComparer.OrdinalIgnoreCase)
    { ".jpg", ".jpeg", ".png", ".tif", ".tiff", ".heic", ".heif", ".webp", ".dng", ".cr2", ".cr3", ".nef", ".arw", ".orf", ".rw2" };
    private static readonly HashSet<string> AudioExtensions = new(StringComparer.OrdinalIgnoreCase)
    { ".mp3", ".flac", ".m4a", ".aac", ".ogg", ".wav", ".aiff" };
    private static readonly ImmutableDictionary<string, string[]> Tags = new Dictionary<string, string[]>(StringComparer.Ordinal)
    {
        ["Exif.DateTaken"] = ["DateTimeOriginal", "OffsetTimeOriginal"],
        ["Exif.CameraMake"] = ["Make"], ["Exif.CameraModel"] = ["Model"], ["Exif.ISO"] = ["ISO"],
        ["Exif.GPSLatitude"] = ["GPSLatitude"], ["Exif.GPSLongitude"] = ["GPSLongitude"],
        ["Audio.Artist"] = ["Artist"], ["Audio.Album"] = ["Album"],
        ["Audio.Title"] = ["Title"], ["Audio.Track"] = ["Track"],
        ["Pdf.Author"] = ["Author"], ["Pdf.Title"] = ["Title"], ["Pdf.Pages"] = ["PageCount"]
    }.ToImmutableDictionary(StringComparer.Ordinal);
    private readonly ToolProcessRunner _runner;
    private readonly string _executable;
    public string ProviderId => "exiftool";
    public IReadOnlySet<string> SupportedKeys { get; } = Tags.Keys.ToHashSet(StringComparer.Ordinal);
    public ExifToolMetadataProvider(string executable = "exiftool", ToolProcessRunner? runner = null)
    { _executable = executable; _runner = runner ?? new ToolProcessRunner(); }
    public bool Supports(FileDescriptor file, string canonicalKey)
    {
        if (file.IsDirectory) return false;
        var ext = Path.GetExtension(file.FullPath);
        return (MetadataRegistry.ExifKeys.Contains(canonicalKey) && ImageExtensions.Contains(ext)) ||
            (MetadataRegistry.AudioKeys.Contains(canonicalKey) && AudioExtensions.Contains(ext) && canonicalKey != "Audio.Duration") ||
            (MetadataRegistry.PdfKeys.Contains(canonicalKey) && ext.Equals(".pdf", StringComparison.OrdinalIgnoreCase));
    }
    public bool CanRead(FileDescriptor file, MetadataRequest request) =>
        request.CanonicalKeys.Any(k => Supports(file, k));

    public async Task<MetadataReadResult> ReadAsync(FileDescriptor file, MetadataRequest request, CancellationToken ct)
    {
        var keys = request.CanonicalKeys.Where(k => Supports(file, k)).Distinct(StringComparer.Ordinal).ToArray();
        if (!CanRead(file, request)) return Empty(file);
        if (!Path.IsPathFullyQualified(file.FullPath) || !File.Exists(file.FullPath))
            return Error(file, "ExifTool requires an existing local file path.");
        // Request all raw tags only when the coordinator has explicitly enabled private inventory.
        var tags = request.IncludeRawTags
            ? new[] { "-all" }
            : keys.SelectMany(k => Tags[k]).Distinct(StringComparer.Ordinal).Select(t => "-" + t);
        var args = new[] { "-json", "-G1", "-n", "-api", "LargeFileSupport=1" }.Concat(tags)
            .Append(file.FullPath).ToArray();
        try
        {
            var output = await _runner.RunAsync(_executable, args, TimeSpan.FromSeconds(15), ct).ConfigureAwait(false);
            if (output.ExitCode != 0) return Error(file, "ExifTool returned an error while reading metadata.");
            return ParseJson(file, request, output.Stdout);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch (Exception ex) when (ex is TimeoutException or System.ComponentModel.Win32Exception or IOException or InvalidDataException or JsonException)
        { return Error(file, $"ExifTool read failed ({ex.GetType().Name})."); }
    }

    /// <summary>Public parser is separately fixture-testable without invoking an external binary.</summary>
    public static MetadataReadResult ParseJson(FileDescriptor file, MetadataRequest request, string json)
    {
        try
        {
            using var doc = JsonDocument.Parse(json);
            var array = doc.RootElement;
            if (array.ValueKind != JsonValueKind.Array || array.GetArrayLength() != 1 || array[0].ValueKind != JsonValueKind.Object)
                return Error(file, "ExifTool returned unexpected JSON structure.");
            var raw = array[0];
            var builder = ImmutableArray.CreateBuilder<MetadataField>();
            foreach (var key in request.CanonicalKeys.Distinct(StringComparer.Ordinal))
            {
                if (!Tags.ContainsKey(key)) continue;
                var primary = key switch
                {
                    "Exif.DateTaken" => Find(raw, "DateTimeOriginal"),
                    "Exif.CameraMake" => Find(raw, "Make"),
                    "Exif.CameraModel" => Find(raw, "Model"),
                    "Exif.GPSLatitude" => Find(raw, "GPSLatitude"),
                    "Exif.GPSLongitude" => Find(raw, "GPSLongitude"),
                    "Pdf.Pages" => Find(raw, "PageCount"),
                    "Audio.Track" => Find(raw, "Track"),
                    _ => Find(raw, Tags[key][0])
                };
                if (primary is null || primary.Value.Value.ValueKind is JsonValueKind.Null or JsonValueKind.Undefined) continue;
                var (tag, rawValue) = primary.Value;
                var text = rawValue.ValueKind == JsonValueKind.String ? rawValue.GetString() : rawValue.ToString();
                if (string.IsNullOrEmpty(text)) continue;
                if (key == "Exif.DateTaken")
                {
                    var date = ParseExifDate(text, Find(raw, "OffsetTimeOriginal")?.Value.ToString(), tag);
                    if (date is not null) builder.Add(date with { RawValue = text });
                }
                else if (key is "Exif.ISO" or "Pdf.Pages" or "Audio.Track")
                {
                    // Track 02/12 -> 2; don't assume total track is the current index.
                    var numeric = key == "Audio.Track" ? text.Split('/')[0] : text;
                    if (int.TryParse(numeric, NumberStyles.Integer, CultureInfo.InvariantCulture, out var parsed))
                        builder.Add(MetadataFields.Of(key, MetadataValueKind.Integer, parsed, tag, "exiftool") with { RawValue = text });
                }
                else if (key is "Exif.GPSLatitude" or "Exif.GPSLongitude")
                {
                    if (double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out var value) &&
                        double.IsFinite(value) && (key.EndsWith("Latitude", StringComparison.Ordinal) ? Math.Abs(value) <= 90 : Math.Abs(value) <= 180))
                        builder.Add(MetadataFields.Of(key, MetadataValueKind.Decimal, value, tag, "exiftool", unit: "degrees"));
                }
                else builder.Add(MetadataFields.Of(key, MetadataValueKind.Text, text, tag, "exiftool"));
            }
            var rawTags = request.IncludeRawTags
                ? raw.EnumerateObject()
                    .Where(x => !RawMetadataPolicy.IsPathTag(x.Name))
                    .Select(x => new RawMetadataTag("exiftool", x.Name, x.Value.ToString()))
                    .ToImmutableArray()
                : ImmutableArray<RawMetadataTag>.Empty;
            return new MetadataReadResult("exiftool", file.FileItemId, builder.ToImmutable(), ImmutableArray<AppError>.Empty)
            { RawTags = rawTags };
        }
        catch (JsonException) { return Error(file, "ExifTool output is not valid JSON."); }
    }

    private static MetadataField? ParseExifDate(string value, string? offset, string tag)
    {
        var formats = new[] { "yyyy:MM:dd HH:mm:ss", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-ddTHH:mm:ss" };
        if (!DateTime.TryParseExact(value, formats, CultureInfo.InvariantCulture, DateTimeStyles.None, out var date)) return null;
        var local = date.ToString("yyyy-MM-ddTHH:mm:ss", CultureInfo.InvariantCulture);
        if (!string.IsNullOrWhiteSpace(offset) && TimeSpan.TryParseExact(offset, @"hh\:mm", CultureInfo.InvariantCulture, out var positive))
        {
            // OffsetTimeOriginal commonly includes a sign; the separate signed parser below handles it.
            return MetadataFields.Of("Exif.DateTaken", MetadataValueKind.Instant,
                new DateTimeOffset(date, positive).ToString("O", CultureInfo.InvariantCulture), tag, "exiftool", "offset-known");
        }
        if (!string.IsNullOrWhiteSpace(offset) && offset.Length == 6 && offset[0] is '+' or '-' &&
            TimeSpan.TryParseExact(offset[1..], @"hh\:mm", CultureInfo.InvariantCulture, out var span))
        {
            if (offset[0] == '-') span = -span;
            return MetadataFields.Of("Exif.DateTaken", MetadataValueKind.Instant,
                new DateTimeOffset(date, span).ToString("O", CultureInfo.InvariantCulture), tag, "exiftool", "offset-known");
        }
        return MetadataFields.Of("Exif.DateTaken", MetadataValueKind.LocalDateTime, local,
            tag, "exiftool", "unspecified-local-time");
    }

    private static (string Tag, JsonElement Value)? Find(JsonElement obj, string suffix)
    {
        foreach (var prop in obj.EnumerateObject())
            if (prop.Name.Equals(suffix, StringComparison.OrdinalIgnoreCase) ||
                prop.Name.EndsWith(":" + suffix, StringComparison.OrdinalIgnoreCase))
                return (prop.Name, prop.Value);
        return null;
    }
    private static MetadataReadResult Empty(FileDescriptor f) => new("exiftool", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray<AppError>.Empty);
    private static MetadataReadResult Error(FileDescriptor f, string message) => new("exiftool", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray.Create(
            MetadataFields.Error(ErrorCodes.MetadataProviderFailed, message, f.FileItemId)));
}
