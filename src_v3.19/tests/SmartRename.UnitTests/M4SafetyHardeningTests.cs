using System.Collections.Immutable;
using SmartRename.Domain;
using SmartRename.Mapping;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Regression tests for M4 safety fixes. Must be executed on Windows with .NET 10.</summary>
public sealed class M4SafetyHardeningTests
{
    private static FileEntry Entry(string relativePath, bool reparse = false)
    {
        var path = Path.Combine("C:/mapping-tests", relativePath.Replace('/', Path.DirectorySeparatorChar));
        return new FileEntry(new FileDescriptor(Guid.NewGuid(), path, false, 16, DateTimeOffset.UtcNow, null),
            "C:/mapping-tests", relativePath, reparse);
    }

    private static TableMappingResult Matched(FileEntry file, string target = "new.jpg")
    {
        var table = new TableDocument("mapping.csv", "snapshot-hash",
            ImmutableArray.Create("RelativePath", "NewName"),
            ImmutableArray.Create(new TableRow(2, ImmutableArray.Create(file.RelativePath, target))));
        return new ExactTableMappingService().Resolve(table, new[] { file },
            new TableMappingOptions(TableMatchMode.RelativePath, "RelativePath", "NewName"), CancellationToken.None);
    }

    [Fact]
    public void StalePreviousAssignmentIsRejectedInsteadOfThrowing()
    {
        var old = Entry("A/old.jpg");
        var other = Entry("B/other.jpg");
        var resolved = Matched(old);
        Assert.Equal(1, resolved.Matched);

        var reviewed = new ManualTableMappingService().Apply(resolved, new[] { other },
            new Dictionary<int, string>(), CancellationToken.None);
        Assert.Equal(0, reviewed.Matched);
        Assert.Equal(1, reviewed.Rejected);
        var row = Assert.Single(reviewed.Snapshot.Rows);
        Assert.Null(row.FileItemId);
        Assert.Contains(row.Issues, issue => issue.Code == "MAPPING_WORKSPACE_STALE");
    }

    [Fact]
    public void ReparsePointIntroducedAfterMatchingIsRejected()
    {
        var old = Entry("A/old.jpg");
        var initiallyMatched = Matched(old);
        var changed = old with { IsReparsePoint = true };
        var reviewed = new ManualTableMappingService().Apply(initiallyMatched, new[] { changed },
            new Dictionary<int, string>(), CancellationToken.None);
        Assert.Equal(1, reviewed.Rejected);
        Assert.Contains(Assert.Single(reviewed.Snapshot.Rows).Issues,
            issue => issue.Code == "MAPPING_REPARSE_POINT");
    }

    [Theory]
    [InlineData("COM¹.txt")]
    [InlineData("COM².txt")]
    [InlineData("COM³.txt")]
    [InlineData("LPT¹")]
    [InlineData("LPT².xlsx")]
    [InlineData("LPT³.pdf")]
    [InlineData("CON .txt")]
    [InlineData("PRN .log")]
    [InlineData("CONIN$ .txt")]
    [InlineData("COM¹ .txt")]
    public void ReservedSuperscriptDeviceNamesAreRejectedInAutomaticAndManualMapping(string name)
    {
        var file = Entry("A/source.jpg");
        var automatic = Matched(file, name);
        Assert.Equal(1, automatic.Rejected);

        var baseMap = Matched(file);
        var candidate = baseMap.Snapshot.Rows.Select(row => row with { ProposedName = name }).ToImmutableArray();
        var altered = baseMap with { Snapshot = baseMap.Snapshot with { Rows = candidate } };
        var manual = new ManualTableMappingService().Apply(altered, new[] { file },
            new Dictionary<int, string> { [2] = file.RelativePath }, CancellationToken.None);
        Assert.Equal(1, manual.Rejected);
        Assert.Null(Assert.Single(manual.Snapshot.Rows).FileItemId);
    }

    [Fact]
    public void ValidPreviousMappingRemainsValidWhenWorkspaceIsUnchanged()
    {
        var file = Entry("A/source.jpg");
        var previous = Matched(file);
        var result = new ManualTableMappingService().Apply(previous, new[] { file },
            new Dictionary<int, string>(), CancellationToken.None);
        Assert.Equal(1, result.Matched);
        Assert.Equal(file.Descriptor.FileItemId, Assert.Single(result.Snapshot.Rows).FileItemId);
    }
}
