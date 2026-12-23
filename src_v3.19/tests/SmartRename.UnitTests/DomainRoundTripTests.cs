using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class DomainRoundTripTests
{
    [Fact]
    public void RuleSet_RoundTrips_WithoutChangingJsonSettings()
    {
        using JsonDocument doc = JsonDocument.Parse("{\"template\":\"{Exif.DateTaken:yyyyMMdd}_{Counter:000}\"}");
        var original = new RuleSetDefinition(1, Guid.NewGuid(), "Photo rules",
            ImmutableArray.Create(new RuleDefinition("r1", "TemplateName", true, doc.RootElement.Clone())),
            ImmutableArray.Create(new RuleSortDefinition("File.Name", SortDirection.Ascending, MissingSortPolicy.Last)));

        string json = JsonSerializer.Serialize(original);
        var restored = JsonSerializer.Deserialize<RuleSetDefinition>(json);

        Assert.NotNull(restored);
        Assert.Equal(original.RuleSetId, restored.RuleSetId);
        Assert.Equal("{Exif.DateTaken:yyyyMMdd}_{Counter:000}",
            restored.Rules[0].Settings.GetProperty("template").GetString());
        Assert.Equal(original.Sort[0], restored.Sort[0]);
    }

    [Fact]
    public void Metadata_Missing_DoesNotBecomeEmptyText()
    {
        var field = new MetadataField("Exif.DateTaken", MetadataValueKind.LocalDateTime,
            null, null, "DateTimeOriginal", "exiftool", MetadataState.Missing, "Unknown", null,
            ImmutableArray<string>.Empty);
        var copy = JsonSerializer.Deserialize<MetadataField>(JsonSerializer.Serialize(field));

        Assert.NotNull(copy);
        Assert.Equal(MetadataState.Missing, copy.State);
        Assert.Null(copy.NormalizedValue);
    }
}
