using System.Collections.Immutable;
using System.Text;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Metadata;
using SmartRename.Metadata.ExifTool;
using SmartRename.Metadata.Ffprobe;
using SmartRename.Metadata.Documents;
using SmartRename.Rules;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M3MetadataTests
{
    private static FileDescriptor File(string ext = ".jpg") => new(
        Guid.Parse("09000000-0000-0000-0000-000000000009"),
        Path.Combine(Path.GetTempPath(), "Ảnh thử" + ext), false, 321,
        DateTimeOffset.Parse("2026-10-30T05:00:00Z"), null);
    private static MetadataRequest Request(params string[] keys) => new(keys.ToImmutableArray());
    private static string Text(MetadataReadResult result, string key) =>
        result.Fields.Single(f => f.CanonicalKey == key).NormalizedValue!.Value.GetString()!;
    private sealed class StubProvider : IMetadataKeyProvider
    {
        private readonly Func<FileDescriptor, MetadataRequest, MetadataReadResult> _func;
        public StubProvider(string name, IReadOnlySet<string> keys,
            Func<FileDescriptor, MetadataRequest, MetadataReadResult> func)
        { ProviderId = name; SupportedKeys = keys; _func = func; }
        public string ProviderId { get; }
        public IReadOnlySet<string> SupportedKeys { get; }
        public int Calls { get; private set; }
        public MetadataRequest? LastRequest { get; private set; }
        public bool CanRead(FileDescriptor f, MetadataRequest r) => r.CanonicalKeys.Any(k => SupportedKeys.Contains(k));
        public Task<MetadataReadResult> ReadAsync(FileDescriptor f, MetadataRequest r, CancellationToken ct)
        { Calls++; LastRequest = r; return Task.FromResult(_func(f, r)); }
    }

    [Fact]
    public async Task RegistryDistinguishesMissingUnsupportedAndRedactedGps()
    {
        var stub = new StubProvider("stub", MetadataRegistry.ExifKeys,
            (f, _) => new("stub", f.FileItemId, ImmutableArray<MetadataField>.Empty, ImmutableArray<AppError>.Empty));
        var service = new NormalizedMetadataService([stub]);
        var requested = new HashSet<string> { "Exif.DateTaken", "Video.Width", "Exif.GPSLatitude" };
        var bundle = await service.GetAsync(File(), requested, new MetadataPolicy(), CancellationToken.None);
        Assert.Equal(MetadataState.Missing, bundle.Fields.Single(f => f.CanonicalKey == "Exif.DateTaken").State);
        Assert.Equal(MetadataState.Unsupported, bundle.Fields.Single(f => f.CanonicalKey == "Video.Width").State);
        Assert.Equal(MetadataState.AccessDenied, bundle.Fields.Single(f => f.CanonicalKey == "Exif.GPSLatitude").State);
        Assert.Equal(1, stub.Calls);
        Assert.DoesNotContain("Exif.GPSLatitude", stub.LastRequest!.CanonicalKeys);
    }

    [Fact]
    public void ExifDateWithoutOffsetRemainsLocalAndIsNotReinterpretedAsUtc()
    {
        var result = ExifToolMetadataProvider.ParseJson(File(), Request("Exif.DateTaken", "Exif.CameraModel"),
            """[{"EXIF:DateTimeOriginal":"2025:12:31 23:59:58","IFD0:Model":"Canon EOS R6"}]""");
        var field = result.Fields.Single(x => x.CanonicalKey == "Exif.DateTaken");
        Assert.Equal(MetadataValueKind.LocalDateTime, field.Kind);
        Assert.Equal("unspecified-local-time", field.TimezoneSemantics);
        Assert.Equal("2025-12-31T23:59:58", field.NormalizedValue!.Value.GetString());
        Assert.Equal("Canon EOS R6", Text(result, "Exif.CameraModel"));
    }

    [Fact]
    public void ExifDateWithExplicitOffsetPreservesIt()
    {
        var result = ExifToolMetadataProvider.ParseJson(File(), Request("Exif.DateTaken"),
            """[{"EXIF:DateTimeOriginal":"2025:12:31 23:59:58","EXIF:OffsetTimeOriginal":"+07:00"}]""");
        var field = Assert.Single(result.Fields);
        Assert.Equal(MetadataValueKind.Instant, field.Kind);
        Assert.Equal("offset-known", field.TimezoneSemantics);
        Assert.Contains("+07:00", field.NormalizedValue!.Value.GetString());
    }

    [Fact]
    public void ExifTrackTotalNotConfusedWithTrackNumber()
    {
        var result = ExifToolMetadataProvider.ParseJson(File(".flac"), Request("Audio.Track"),
            """[{"Vorbis:Track":"02/13"}]""");
        Assert.Equal(2, Assert.Single(result.Fields).NormalizedValue!.Value.GetInt32());
    }

    [Fact]
    public void FfprobeSelectsActualVideoNotCoverArtAndNormalizesFps()
    {
        var result = FfprobeMetadataProvider.ParseJson(File(".mp4"), Request("Video.Width", "Video.Height", "Video.Fps", "Video.Codec", "Video.Duration"),
            """{"format":{"duration":"12.34"},"streams":[{"codec_type":"video","index":0,"width":200,"height":200,"disposition":{"attached_pic":1}},{"codec_type":"video","index":1,"width":1920,"height":1080,"codec_name":"h264","avg_frame_rate":"30000/1001","disposition":{"default":1}}]}""");
        Assert.Equal(1920, result.Fields.Single(f => f.CanonicalKey == "Video.Width").NormalizedValue!.Value.GetInt32());
        Assert.InRange(result.Fields.Single(f => f.CanonicalKey == "Video.Fps").NormalizedValue!.Value.GetDouble(), 29.96, 29.98);
        Assert.Equal("h264", Text(result, "Video.Codec"));
        Assert.Equal(12.34, result.Fields.Single(f => f.CanonicalKey == "Video.Duration").NormalizedValue!.Value.GetDouble(), 2);
    }

    [Fact]
    public void FfprobeReadsAudioTagsAndTrackIndex()
    {
        var result = FfprobeMetadataProvider.ParseJson(File(".flac"), Request("Audio.Artist", "Audio.Track", "Audio.Duration"),
            """{"format":{"duration":"70.25","tags":{"ARTIST":"Artist","track":"03/14"}},"streams":[{"codec_type":"audio"}]}""");
        Assert.Equal("Artist", Text(result, "Audio.Artist"));
        Assert.Equal(3, result.Fields.Single(f => f.CanonicalKey == "Audio.Track").NormalizedValue!.Value.GetInt32());
        Assert.Equal(70.25, result.Fields.Single(f => f.CanonicalKey == "Audio.Duration").NormalizedValue!.Value.GetDouble(), 2);
    }

    [Fact]
    public void OfficeReadsCorePropertiesWithoutGuessingTimezone()
    {
        var xml = """<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/"><dc:creator>Nguyễn An</dc:creator><dc:title>Báo cáo</dc:title><dcterms:created>2026-10-30T15:20:10</dcterms:created></cp:coreProperties>""";
        using var stream = new MemoryStream(Encoding.UTF8.GetBytes(xml));
        var result = OfficeMetadataProvider.ParseCoreXml(File(".docx"), Request("Office.Author", "Office.Title", "Office.Created"), stream);
        Assert.Equal("Nguyễn An", Text(result, "Office.Author"));
        var created = result.Fields.Single(f => f.CanonicalKey == "Office.Created");
        Assert.Equal(MetadataValueKind.LocalDateTime, created.Kind);
        Assert.Equal("unspecified-local-time", created.TimezoneSemantics);
    }

    [Fact]
    public async Task ProviderFailureIsBlockingOnlyForFieldsLeftUnresolved()
    {
        var keys = new HashSet<string>(StringComparer.Ordinal) { "Audio.Title" };
        var bad = new StubProvider("broken", keys,
            (f, _) => new("broken", f.FileItemId, ImmutableArray<MetadataField>.Empty,
                ImmutableArray.Create(MetadataFields.Error(ErrorCodes.MetadataProviderFailed, "Broken reader", f.FileItemId))));
        var good = new StubProvider("fallback", keys,
            (f, _) => new("fallback", f.FileItemId,
                ImmutableArray.Create(MetadataFields.Of("Audio.Title", MetadataValueKind.Text, "Song", "title", "fallback")),
                ImmutableArray<AppError>.Empty));
        var service = new NormalizedMetadataService([bad, good]);
        var result = await service.GetAsync(File(".mp3"), keys, new MetadataPolicy(), CancellationToken.None);
        Assert.Equal("Song", result.Fields.Single().NormalizedValue!.Value.GetString());
        Assert.DoesNotContain(result.Diagnostics, e => e.Severity >= ErrorSeverity.Blocking);
    }

    [Fact]
    public async Task ProviderFailureWithoutFallbackRemainsBlocking()
    {
        var keys = new HashSet<string> { "Exif.DateTaken" };
        var bad = new StubProvider("bad", keys,
            (f, _) => new("bad", f.FileItemId, ImmutableArray<MetadataField>.Empty,
                ImmutableArray.Create(MetadataFields.Error(ErrorCodes.MetadataProviderFailed, "Failure", f.FileItemId))));
        var result = await new NormalizedMetadataService([bad]).GetAsync(File(), keys, new MetadataPolicy(), CancellationToken.None);
        Assert.Equal(MetadataState.ProviderFailed, result.Fields.Single().State);
        Assert.Contains(result.Diagnostics, e => e.Severity == ErrorSeverity.Blocking);
    }

    [Fact]
    public void ExifAndFfprobeHaveNarrowCapabilitiesByExtension()
    {
        var exif = new ExifToolMetadataProvider();
        var video = new FfprobeMetadataProvider();
        Assert.False(exif.Supports(File(".pdf"), "Exif.DateTaken"));
        Assert.True(exif.Supports(File(".pdf"), "Pdf.Pages"));
        Assert.False(video.Supports(File(".mp3"), "Video.Width"));
        Assert.True(video.Supports(File(".mp3"), "Audio.Duration"));
    }
}
