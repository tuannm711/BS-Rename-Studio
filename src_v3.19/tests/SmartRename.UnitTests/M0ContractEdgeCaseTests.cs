using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>
/// M0 guards for semantic contract distinctions relied on by later metadata and
/// preview implementations. These tests do NOT claim that providers are implemented.
/// </summary>
public sealed class M0ContractEdgeCaseTests
{
    [Fact]
    public void ExifLocalDate_RoundTrip_DoesNotInventTimezone()
    {
        using var json = JsonDocument.Parse("\"2026:10:31 08:30:00\"");
        var value = new MetadataField(
            "Exif.DateTaken", MetadataValueKind.LocalDateTime,
            json.RootElement.Clone(), "2026:10:31 08:30:00", "DateTimeOriginal",
            "exiftool", MetadataState.Present, "UnspecifiedLocal", null,
            ImmutableArray<string>.Empty);

        var result = JsonSerializer.Deserialize<MetadataField>(JsonSerializer.Serialize(value));

        Assert.NotNull(result);
        Assert.Equal(MetadataValueKind.LocalDateTime, result.Kind);
        Assert.Equal("UnspecifiedLocal", result.TimezoneSemantics);
        Assert.Equal("2026:10:31 08:30:00", result.NormalizedValue?.GetString());
        Assert.Equal("exiftool", result.ProviderId);
    }

    [Fact]
    public void MetadataMissing_IsDistinctFromPresentEmptyString()
    {
        using var json = JsonDocument.Parse("\"\"");
        var present = new MetadataField("Audio.Title", MetadataValueKind.Text,
            json.RootElement.Clone(), "", "Title", "tag-reader",
            MetadataState.Present, null, null, ImmutableArray<string>.Empty);
        var missing = present with { NormalizedValue = null, RawValue = null, State = MetadataState.Missing };

        Assert.NotEqual(present.State, missing.State);
        Assert.Equal(string.Empty, present.NormalizedValue?.GetString());
        Assert.Null(missing.NormalizedValue);
    }

    [Theory]
    [InlineData(ErrorSeverity.Info, true)]
    [InlineData(ErrorSeverity.Warning, true)]
    [InlineData(ErrorSeverity.Blocking, false)]
    [InlineData(ErrorSeverity.Fatal, false)]
    public void RuleCompilation_FailsOnlyForBlockingAndFatalIssues(ErrorSeverity severity, bool expectedSuccess)
    {
        var compiled = new CompiledRuleSet("digest", ImmutableArray<string>.Empty);
        var issue = new AppError("TEST_CODE", severity, "Test issue", new ErrorLocation("rules"), "Review issue");
        var compilation = new RuleCompileResult(compiled, ImmutableArray.Create(issue));
        Assert.Equal(expectedSuccess, compilation.Success);
    }

    [Fact]
    public void ScanOptions_DoesNotFollowReparsePointsByDefault()
    {
        var options = new ScanOptions(ImmutableArray.Create("C:\\Data"), Recursive: true);
        Assert.False(options.FollowReparsePoints);
    }

    [Fact]
    public void WorkspaceSnapshot_RoundTrips_WithoutLosingMappingDigest()
    {
        var rules = new RuleSetDefinition(1, Guid.NewGuid(), "Empty",
            ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
        var snapshot = new WorkspaceSnapshot(
            "snapshot-sha256", Guid.NewGuid(), ImmutableArray<FileEntry>.Empty,
            rules, "metadata-registry-v1", "mapping-sha256", DateTimeOffset.UtcNow);

        var copy = JsonSerializer.Deserialize<WorkspaceSnapshot>(JsonSerializer.Serialize(snapshot));

        Assert.NotNull(copy);
        Assert.Equal(snapshot.SnapshotDigest, copy.SnapshotDigest);
        Assert.Equal("mapping-sha256", copy.MappingDigest);
        Assert.Equal("metadata-registry-v1", copy.RegistryVersion);
    }
}
