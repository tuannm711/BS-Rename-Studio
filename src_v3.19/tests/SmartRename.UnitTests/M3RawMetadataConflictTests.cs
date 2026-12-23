using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Metadata;
using SmartRename.Metadata.ExifTool;
using SmartRename.Metadata.Ffprobe;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M3RawMetadataConflictTests
{
    private static FileDescriptor Item(string ext = ".mp3") => new(
        Guid.Parse("11000000-0000-0000-0000-000000000011"),
        Path.Combine(Path.GetTempPath(), "metadata-trường-hợp" + ext), false, 200,
        DateTimeOffset.Parse("2026-10-31T00:00:00Z"), null);

    private sealed class Provider(string id, string value, string key = "Audio.Title") : IMetadataKeyProvider
    {
        public string ProviderId => id;
        public IReadOnlySet<string> SupportedKeys { get; } = new HashSet<string> { key };
        public bool CanRead(FileDescriptor f, MetadataRequest r) => r.CanonicalKeys.Contains(key);
        public Task<MetadataReadResult> ReadAsync(FileDescriptor f, MetadataRequest r, CancellationToken c)
        {
            var fields = ImmutableArray.Create(MetadataFields.Of(key, MetadataValueKind.Text, value, "title", id));
            var raw = ImmutableArray.Create(new RawMetadataTag(id, "SourceFile", "C:/private/f.jpg"),
                new RawMetadataTag(id, "Title", value),
                new RawMetadataTag(id, "GPSLatitude", "10.75"));
            return Task.FromResult(new MetadataReadResult(id, f.FileItemId, fields, ImmutableArray<AppError>.Empty)
                { RawTags = raw });
        }
    }

    [Fact]
    public async Task SameResultAndConflictWarningRegardlessOfProviderRegistrationOrder()
    {
        var file = Item();
        var keys = new HashSet<string> { "Audio.Title" };
        var exif = new Provider("exiftool", "Bản nhạc A");
        var probe = new Provider("ffprobe", "Bản nhạc B");
        var first = await new NormalizedMetadataService([exif, probe]).GetAsync(file, keys,
            new MetadataPolicy(), CancellationToken.None);
        var second = await new NormalizedMetadataService([probe, exif]).GetAsync(file, keys,
            new MetadataPolicy(), CancellationToken.None);
        foreach (var result in new[] { first, second })
        {
            var field = Assert.Single(result.Fields);
            Assert.Equal("exiftool", field.ProviderId);
            Assert.Equal("Bản nhạc A", field.NormalizedValue!.Value.GetString());
            Assert.Contains(field.Warnings, w => w.Contains("Conflicting providers", StringComparison.Ordinal));
            Assert.Contains(result.Diagnostics, d => d.Code == "METADATA_SOURCE_CONFLICT" &&
                d.Severity == ErrorSeverity.Warning);
            Assert.Empty(result.RawTags);
        }
    }

    [Fact]
    public async Task GpsPermissionAloneDoesNotEnableRawInventory()
    {
        var bundle = await new NormalizedMetadataService([new Provider("exiftool", "Song")])
            .GetAsync(Item(), new HashSet<string> { "Audio.Title" },
                new MetadataPolicy(PermitGps: true), CancellationToken.None);
        Assert.Empty(bundle.RawTags);
    }

    [Fact]
    public async Task BothExplicitOptInsEnableSanitizedRawInventory()
    {
        var bundle = await new NormalizedMetadataService([new Provider("exiftool", "Song")])
            .GetAsync(Item(), new HashSet<string> { "Audio.Title" },
                new MetadataPolicy(PermitGps: true, IncludeRawTags: true), CancellationToken.None);
        Assert.Contains(bundle.RawTags, x => x.Tag == "Title" && x.Value == "Song");
        Assert.Contains(bundle.RawTags, x => x.Tag == "GPSLatitude");
        Assert.DoesNotContain(bundle.RawTags, x => x.Tag == "SourceFile");
    }

    [Fact]
    public async Task NoRawInventoryWithoutGpsEvenWhenRawRequestedByCaller()
    {
        var bundle = await new NormalizedMetadataService([new Provider("exiftool", "Song")])
            .GetAsync(Item(), new HashSet<string> { "Audio.Title" },
                new MetadataPolicy(PermitGps: false, IncludeRawTags: true), CancellationToken.None);
        Assert.Empty(bundle.RawTags);
    }

    [Fact]
    public void RawValuesAreBoundedAndSourcePathsFiltered()
    {
        var source = Enumerable.Range(0, 400)
            .Select(i => new RawMetadataTag("ffprobe", "tag" + i, new string('z', 900)))
            .Append(new RawMetadataTag("ffprobe", "format.filename", "secret"))
            .ToArray();
        var safe = RawMetadataPolicy.Sanitize(source);
        Assert.Equal(RawMetadataPolicy.MaxTags, safe.Length);
        Assert.All(safe, item => Assert.True(item.Value.Length <= RawMetadataPolicy.MaxValueChars + 1));
        Assert.DoesNotContain(safe, x => x.Tag == "format.filename");
    }

    [Fact]
    public void ExifParserCanProvideFullRawInventoryWhenRequested()
    {
        var req = new MetadataRequest(ImmutableArray.Create("Exif.DateTaken"), IncludeRawTags: true);
        var result = ExifToolMetadataProvider.ParseJson(Item(".jpg"), req,
            """[{"SourceFile":"/home/private/photo.jpg","EXIF:DateTimeOriginal":"2026:10:31 09:00:00","GPS:GPSLatitude":10.2,"XMP:CustomNote":"Ghi chú"}]""");
        Assert.Contains(result.RawTags, t => t.Tag == "XMP:CustomNote" && t.Value == "Ghi chú");
        Assert.DoesNotContain(result.RawTags, t => t.Tag == "SourceFile");
    }

    [Fact]
    public void FfprobeParserExposesRawFormatTagsOnlyOnOptIn()
    {
        const string json = """{"format":{"duration":"8.3","tags":{"ARTIST":"Tác giả"}},"streams":[{"index":0,"codec_type":"audio","codec_name":"flac"}]}""";
        var raw = FfprobeMetadataProvider.ParseJson(Item(".flac"),
            new MetadataRequest(ImmutableArray.Create("Audio.Artist"), true), json);
        Assert.Contains(raw.RawTags, x => x.Tag == "format.tags.ARTIST" && x.Value == "Tác giả");
        var ordinary = FfprobeMetadataProvider.ParseJson(Item(".flac"),
            new MetadataRequest(ImmutableArray.Create("Audio.Artist")), json);
        Assert.Empty(ordinary.RawTags);
    }
}
