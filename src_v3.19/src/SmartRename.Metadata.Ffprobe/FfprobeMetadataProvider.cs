using System.Collections.Immutable;
using System.Globalization;
using System.Text.Json;
using SmartRename.Domain;
using SmartRename.Metadata;

namespace SmartRename.Metadata.Ffprobe;

/// <summary>Read-only multimedia JSON probe; never decodes/transcodes or modifies media.</summary>
public sealed class FfprobeMetadataProvider : IMetadataKeyProvider
{
    private static readonly HashSet<string> Extensions = new(StringComparer.OrdinalIgnoreCase)
    { ".mp3", ".flac", ".m4a", ".aac", ".wav", ".ogg", ".opus", ".aiff", ".mp4", ".mov", ".mkv", ".avi", ".wmv", ".webm", ".m4v", ".ts" };
    private readonly ToolProcessRunner _runner;
    private readonly string _executable;
    public string ProviderId => "ffprobe";
    public IReadOnlySet<string> SupportedKeys { get; } = MetadataRegistry.AudioKeys.Union(MetadataRegistry.VideoKeys);
    public FfprobeMetadataProvider(string executable = "ffprobe", ToolProcessRunner? runner = null)
    { _executable = executable; _runner = runner ?? new ToolProcessRunner(); }
    public bool Supports(FileDescriptor file, string canonicalKey)
    {
        if (file.IsDirectory) return false;
        var ext = Path.GetExtension(file.FullPath);
        return Extensions.Contains(ext) && (MetadataRegistry.AudioKeys.Contains(canonicalKey) ||
            (MetadataRegistry.VideoKeys.Contains(canonicalKey) &&
                ext is not (".mp3" or ".flac" or ".m4a" or ".aac" or ".wav" or ".ogg" or ".opus" or ".aiff")));
    }
    public bool CanRead(FileDescriptor file, MetadataRequest request) =>
        request.CanonicalKeys.Any(k => Supports(file, k));
    public async Task<MetadataReadResult> ReadAsync(FileDescriptor file, MetadataRequest request, CancellationToken ct)
    {
        if (!CanRead(file, request)) return Empty(file);
        if (!Path.IsPathFullyQualified(file.FullPath) || !File.Exists(file.FullPath))
            return Error(file, "ffprobe requires an existing local file path; URL inputs are not allowed.");
        var args = new[] { "-v", "error", "-show_format", "-show_streams", "-of", "json", "-i", file.FullPath };
        try
        {
            var output = await _runner.RunAsync(_executable, args, TimeSpan.FromSeconds(15), ct).ConfigureAwait(false);
            if (output.ExitCode != 0) return Error(file, "ffprobe could not inspect the media container.");
            return ParseJson(file, request, output.Stdout);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch (Exception ex) when (ex is TimeoutException or IOException or InvalidDataException or System.ComponentModel.Win32Exception or JsonException)
        { return Error(file, $"ffprobe read failed ({ex.GetType().Name})."); }
    }

    public static MetadataReadResult ParseJson(FileDescriptor file, MetadataRequest request, string json)
    {
        try
        {
            using var doc = JsonDocument.Parse(json);
            var root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object) return Error(file, "ffprobe JSON root is not an object.");
            var format = GetObject(root, "format");
            var streams = GetArray(root, "streams");
            var video = streams.Where(s => GetString(s, "codec_type") == "video" &&
                GetString(GetObject(s, "disposition"), "attached_pic") != "1" &&
                GetString(GetObject(s, "disposition"), "timed_thumbnails") != "1").
                OrderByDescending(s => GetInt(GetObject(s, "disposition"), "default") ?? 0)
                .ThenBy(s => GetInt(s, "index") ?? int.MaxValue).FirstOrDefault();
            var audio = streams.Where(s => GetString(s, "codec_type") == "audio")
                .OrderByDescending(s => GetInt(GetObject(s, "disposition"), "default") ?? 0)
                .ThenBy(s => GetInt(s, "index") ?? int.MaxValue).FirstOrDefault();
            var result = ImmutableArray.CreateBuilder<MetadataField>();
            foreach (var key in request.CanonicalKeys.Distinct(StringComparer.Ordinal))
            {
                if (!MetadataRegistry.VideoKeys.Contains(key) && !MetadataRegistry.AudioKeys.Contains(key)) continue;
                switch (key)
                {
                    case "Video.Width": case "Video.Height":
                        var dimension = GetInt(video, key == "Video.Width" ? "width" : "height");
                        if (dimension is > 0) result.Add(MetadataFields.Of(key, MetadataValueKind.Integer, dimension.Value,
                            "streams.video." + (key == "Video.Width" ? "width" : "height"), "ffprobe", unit: "px"));
                        break;
                    case "Video.Codec":
                        var codec = GetString(video, "codec_name");
                        if (!string.IsNullOrWhiteSpace(codec)) result.Add(MetadataFields.Of(key, MetadataValueKind.Text, codec, "streams.video.codec_name", "ffprobe"));
                        break;
                    case "Video.Fps":
                        var fps = ParseRational(GetString(video, "avg_frame_rate")) ?? ParseRational(GetString(video, "r_frame_rate"));
                        if (fps is > 0) result.Add(MetadataFields.Of(key, MetadataValueKind.Decimal, fps.Value, "streams.video.avg_frame_rate", "ffprobe", unit: "fps"));
                        break;
                    case "Video.Duration": case "Audio.Duration":
                        var duration = GetDecimal(format, "duration") ?? GetDecimal(key == "Video.Duration" ? video : audio, "duration");
                        if (duration is >= 0) result.Add(MetadataFields.Of(key, MetadataValueKind.Duration, duration.Value,
                            "format.duration", "ffprobe", unit: "seconds"));
                        break;
                    default:
                        var tag = key["Audio.".Length..].ToLowerInvariant();
                        var fromFormat = GetString(GetObject(format, "tags"), tag);
                        var fromStream = GetString(GetObject(audio, "tags"), tag);
                        var value = fromFormat ?? fromStream;
                        if (string.IsNullOrWhiteSpace(value)) break;
                        if (key == "Audio.Track")
                        {
                            if (int.TryParse(value.Split('/')[0], NumberStyles.Integer, CultureInfo.InvariantCulture, out var track))
                                result.Add(MetadataFields.Of(key, MetadataValueKind.Integer, track, "tags.track", "ffprobe"));
                        }
                        else result.Add(MetadataFields.Of(key, MetadataValueKind.Text, value, "tags." + tag, "ffprobe"));
                        break;
                }
            }
            var rawTags = ImmutableArray<RawMetadataTag>.Empty;
            if (request.IncludeRawTags)
            {
                var raw = ImmutableArray.CreateBuilder<RawMetadataTag>();
                static void AddObject(ImmutableArray<RawMetadataTag>.Builder builder, JsonElement obj, string prefix)
                {
                    if (obj.ValueKind != JsonValueKind.Object) return;
                    foreach (var property in obj.EnumerateObject())
                    {
                        if (RawMetadataPolicy.IsPathTag(prefix + property.Name)) continue;
                        if (property.Value.ValueKind is JsonValueKind.String or JsonValueKind.Number or JsonValueKind.True or JsonValueKind.False)
                            builder.Add(new RawMetadataTag("ffprobe", prefix + property.Name, property.Value.ToString()));
                    }
                }
                AddObject(raw, format, "format.");
                AddObject(raw, GetObject(format, "tags"), "format.tags.");
                foreach (var stream in streams.Take(16))
                {
                    var index = GetInt(stream, "index")?.ToString(CultureInfo.InvariantCulture) ?? "unknown";
                    AddObject(raw, stream, $"streams[{index}].");
                    AddObject(raw, GetObject(stream, "tags"), $"streams[{index}].tags.");
                }
                rawTags = raw.ToImmutable();
            }
            return new MetadataReadResult("ffprobe", file.FileItemId, result.ToImmutable(), ImmutableArray<AppError>.Empty)
            { RawTags = rawTags };
        }
        catch (JsonException) { return Error(file, "Invalid ffprobe JSON."); }
    }

    private static JsonElement GetObject(JsonElement root, string key) =>
        root.ValueKind == JsonValueKind.Object && root.TryGetProperty(key, out var value) && value.ValueKind == JsonValueKind.Object ? value : default;
    private static IEnumerable<JsonElement> GetArray(JsonElement root, string key) =>
        root.ValueKind == JsonValueKind.Object && root.TryGetProperty(key, out var value) && value.ValueKind == JsonValueKind.Array ? value.EnumerateArray().ToArray() : [];
    private static string? GetString(JsonElement root, string key)
    {
        if (root.ValueKind != JsonValueKind.Object) return null;
        foreach (var prop in root.EnumerateObject())
            if (prop.Name.Equals(key, StringComparison.OrdinalIgnoreCase))
                return prop.Value.ValueKind == JsonValueKind.String ? prop.Value.GetString() : prop.Value.ToString();
        return null;
    }
    private static int? GetInt(JsonElement e, string name) => int.TryParse(GetString(e, name), NumberStyles.Integer, CultureInfo.InvariantCulture, out var v) ? v : null;
    private static double? GetDecimal(JsonElement e, string name) => double.TryParse(GetString(e, name), NumberStyles.Float, CultureInfo.InvariantCulture, out var v) && double.IsFinite(v) ? v : null;
    private static double? ParseRational(string? text)
    {
        if (string.IsNullOrWhiteSpace(text)) return null;
        var values = text.Split('/');
        if (values.Length != 2 || !double.TryParse(values[0], NumberStyles.Float, CultureInfo.InvariantCulture, out var a) ||
            !double.TryParse(values[1], NumberStyles.Float, CultureInfo.InvariantCulture, out var b) || b == 0) return null;
        var rate = a / b;
        return double.IsFinite(rate) && rate > 0 ? rate : null;
    }
    private static MetadataReadResult Empty(FileDescriptor f) => new("ffprobe", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray<AppError>.Empty);
    private static MetadataReadResult Error(FileDescriptor f, string message) => new("ffprobe", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray.Create(MetadataFields.Error(ErrorCodes.MetadataProviderFailed, message, f.FileItemId)));
}
