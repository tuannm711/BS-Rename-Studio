using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Metadata;
using SmartRename.Rules;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Same rule compiler and preview evaluator used by Metadata Rule Builder UI.</summary>
public sealed class M3MetadataTemplateBuilderTests
{
    private static readonly DateTimeOffset Timestamp = new(2026, 10, 31, 0, 0, 0, TimeSpan.Zero);

    private static WorkspaceSnapshot Snapshot(string template, string file = "Ảnh thử.jpg")
    {
        var path = Path.Combine(Path.GetTempPath(), "srs-m3-builder", file);
        var descriptor = new FileDescriptor(Guid.Parse("10000000-0000-0000-0000-000000000001"),
            path, false, 123, Timestamp, null);
        var rule = new RuleDefinition("metadata", "TemplateName", true,
            JsonSerializer.SerializeToElement(new { template, preserveOriginalExtension = true }),
            null, RuleTargetScope.FilesOnly);
        var ruleSet = new RuleSetDefinition(1, Guid.Parse("10000000-0000-0000-0000-000000000002"),
            "test metadata builder", ImmutableArray.Create(rule), ImmutableArray<RuleSortDefinition>.Empty);
        return new WorkspaceSnapshot("read-only", Guid.Parse("10000000-0000-0000-0000-000000000003"),
            ImmutableArray.Create(new FileEntry(descriptor, Path.GetDirectoryName(path)!, file, false)),
            ruleSet, MetadataRegistry.Version, null, Timestamp);
    }

    private sealed class StaticMetadataReader : IMetadataService
    {
        private readonly ImmutableDictionary<string, MetadataField> _values;
        public MetadataPolicy? LastPolicy { get; private set; }
        public StaticMetadataReader(params MetadataField[] values) =>
            _values = values.ToImmutableDictionary(f => f.CanonicalKey, StringComparer.Ordinal);
        public Task<MetadataBundle> GetAsync(FileDescriptor file, IReadOnlySet<string> keys,
            MetadataPolicy policy, CancellationToken cancellationToken)
        {
            cancellationToken.ThrowIfCancellationRequested();
            LastPolicy = policy;
            var fields = keys.OrderBy(x => x, StringComparer.Ordinal)
                .Select(key => _values.TryGetValue(key, out var field) ? field :
                    MetadataFields.Unavailable(key, MetadataState.Missing)).ToImmutableArray();
            return Task.FromResult(new MetadataBundle(file.FileItemId, MetadataRegistry.Version,
                fields, ImmutableArray<AppError>.Empty));
        }
    }

    [Fact]
    public void BuilderTokenAndFallbackCompileIntoMetadataDependencies()
    {
        var snapshot = Snapshot("{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Exif.CameraModel|'Camera'}_{Counter:000}");
        var compiled = new RuleCompiler().Compile(snapshot.RuleSet);
        Assert.True(compiled.Success);
        Assert.Equal(new[] { "Exif.CameraModel", "Exif.DateTaken" }, compiled.Compiled!.RequiredMetadataKeys);
    }

    [Fact]
    public async Task BuilderUsesRealMetadataAndPreservesLocalDateAndExtension()
    {
        var reader = new StaticMetadataReader(
            MetadataFields.Of("Exif.DateTaken", MetadataValueKind.LocalDateTime, "2025-12-31T23:59:58",
                "EXIF:DateTimeOriginal", "fixture", "unspecified-local-time"),
            MetadataFields.Of("Exif.CameraModel", MetadataValueKind.Text, "CanonR6", "IFD0:Model", "fixture"));
        var snapshot = Snapshot("{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Exif.CameraModel}_{Counter:000}");
        var result = await new DeterministicPreviewService(new RuleCompiler(), reader)
            .ValidateAsync(snapshot, null, CancellationToken.None);
        Assert.True(result.Validation.IsValid);
        Assert.Equal("20251231_CanonR6_001.jpg", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
        Assert.False(reader.LastPolicy!.PermitGps);
    }

    [Fact]
    public async Task MissingPhotoDateFallsBackToFileModifiedUtc()
    {
        var snapshot = Snapshot("{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Counter:000}");
        var result = await new DeterministicPreviewService(new RuleCompiler(), new StaticMetadataReader())
            .ValidateAsync(snapshot, null, CancellationToken.None);
        Assert.True(result.Validation.IsValid);
        Assert.Equal("20261031_001.jpg", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
    }

    [Fact]
    public async Task MissingRequiredTagWithoutFallbackBlocksPreview()
    {
        var snapshot = Snapshot("{Exif.CameraModel}");
        var result = await new DeterministicPreviewService(new RuleCompiler(), new StaticMetadataReader())
            .ValidateAsync(snapshot, null, CancellationToken.None);
        Assert.False(result.Validation.IsValid);
        Assert.Contains(result.Validation.Issues, i => i.Code == ErrorCodes.MetadataMissing);
    }

    [Fact]
    public async Task PreviewNeverModifiesPhysicalFile()
    {
        using var folder = new TemporaryDirectory();
        var input = Path.Combine(folder.Path, "đầu-vào.jpg");
        await File.WriteAllTextAsync(input, "Original content");
        var baseSnapshot = Snapshot("Photo_{Counter:000}", "đầu-vào.jpg");
        var record = baseSnapshot.Files[0];
        var snapshot = baseSnapshot with { Files = ImmutableArray.Create(record with {
            Descriptor = record.Descriptor with { FullPath = input }, RootPath = folder.Path
        }) };
        // Preview deliberately references a physical input, but must never mutate it.
        var result = await new DeterministicPreviewService(new RuleCompiler(), new StaticMetadataReader())
            .ValidateAsync(snapshot, null, CancellationToken.None);
        Assert.True(result.Validation.IsValid);
        Assert.Equal("Original content", await File.ReadAllTextAsync(input));
        Assert.False(File.Exists(Path.Combine(folder.Path, "Photo_001.jpg")));
    }

    private sealed class TemporaryDirectory : IDisposable
    {
        public string Path { get; } = Directory.CreateTempSubdirectory("srs-m3-template-").FullName;
        public void Dispose() => Directory.Delete(Path, true);
    }
}
