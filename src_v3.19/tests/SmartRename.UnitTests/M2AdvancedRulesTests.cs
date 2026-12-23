using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;
using SmartRename.Rules;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M2AdvancedRulesTests
{
    private static RuleDefinition Rule(string id, string type, object settings,
        RuleCondition? condition = null, RuleTargetScope scope = RuleTargetScope.All,
        bool enabled = true) =>
        new(id, type, enabled, JsonSerializer.SerializeToElement(settings), condition, scope);

    private static RuleSetDefinition Pipeline(params RuleDefinition[] rules) =>
        new(1, Guid.Parse("321d9442-368e-46d9-a9c2-9150a559df41"), "advanced tests",
            rules.ToImmutableArray(), ImmutableArray<RuleSortDefinition>.Empty);

    private static WorkspaceSnapshot Snapshot(RuleSetDefinition rules, params (string Name, bool IsDirectory, long? Size)[] items)
    {
        var root = Path.Combine(Path.GetTempPath(), "srs-advanced-candidate");
        var entries = items.Select((item, index) =>
        {
            var path = Path.Combine(root, item.Name);
            return new FileEntry(new FileDescriptor(Guid.Parse($"00000000-0000-0000-0000-{index + 1:D12}"),
                path, item.IsDirectory, item.Size, null, null), root, item.Name, false);
        }).ToImmutableArray();
        return new WorkspaceSnapshot("immutable-index-1", Guid.Parse("a764a8a6-aed7-4b6d-9ec3-5d3dc8d89f60"),
            entries, rules, "metadata-pending", null, DateTimeOffset.UnixEpoch);
    }
    private static Task<ValidatedPreview> Preview(WorkspaceSnapshot snapshot) =>
        new DeterministicPreviewService(new RuleCompiler()).ValidateAsync(snapshot, null, CancellationToken.None);

    [Fact]
    public async Task RuleOrderAffectsResultsAndTraceShowsEachStep()
    {
        var first = Pipeline(Rule("prefix", "Prefix", new { text = "IMG_" }),
            Rule("replace", "Replace", new { find = "IMG_", replacement = "Ảnh_" }));
        var second = Pipeline(Rule("replace", "Replace", new { find = "IMG_", replacement = "Ảnh_" }),
            Rule("prefix", "Prefix", new { text = "IMG_" }));
        var a = await Preview(Snapshot(first, ("01.jpg", false, 10)));
        var b = await Preview(Snapshot(second, ("01.jpg", false, 10)));
        Assert.Equal("Ảnh_01.jpg", Path.GetFileName(a.Changes[0].EffectiveTargetPath));
        Assert.Equal("IMG_01.jpg", Path.GetFileName(b.Changes[0].EffectiveTargetPath));
        Assert.Equal(2, a.Changes[0].Trace.Length);
    }

    [Fact]
    public async Task ExtensionConditionSkipsNonmatchingFileWithExplicitTrace()
    {
        var r = Pipeline(Rule("p", "Prefix", new { text = "PHOTO_" },
            new RuleCondition("File.Extension", RuleConditionOperator.Equals, ".jpg"), RuleTargetScope.FilesOnly));
        var result = await Preview(Snapshot(r, ("one.jpg", false, 7), ("two.png", false, 8)));
        Assert.True(result.Validation.IsValid);
        Assert.Equal("PHOTO_one.jpg", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
        Assert.Equal("two.png", Path.GetFileName(result.Changes[1].EffectiveTargetPath));
        Assert.Contains("Skipped", result.Changes[1].Trace[0].Explanation);
    }

    [Fact]
    public async Task DirectoryOnlyScopeDoesNotTouchFile()
    {
        var result = await Preview(Snapshot(Pipeline(Rule("p", "Prefix", new { text = "Folder_" },
            scope: RuleTargetScope.DirectoriesOnly)), ("folder", true, null), ("file.pdf", false, 42)));
        Assert.True(result.Validation.IsValid);
        Assert.Equal("Folder_folder", Path.GetFileName(result.Changes.Single(x => Path.GetFileName(x.OriginalPath) == "folder").EffectiveTargetPath));
        Assert.Equal("file.pdf", Path.GetFileName(result.Changes.Single(x => Path.GetFileName(x.OriginalPath) == "file.pdf").EffectiveTargetPath));
    }

    [Fact]
    public async Task NumericFileSizeConditionFiltersSmallFiles()
    {
        var r = Pipeline(Rule("big", "Prefix", new { text = "LARGE_" },
            new RuleCondition("File.SizeBytes", RuleConditionOperator.GreaterThan, "100")));
        var result = await Preview(Snapshot(r, ("large.txt", false, 101), ("small.txt", false, 100)));
        Assert.Equal("LARGE_large.txt", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
        Assert.Equal("small.txt", Path.GetFileName(result.Changes[1].EffectiveTargetPath));
    }

    [Fact]
    public async Task MetadataConditionMissingBlocksInsteadOfSkipping()
    {
        var condition = new RuleCondition("Exif.DateTaken", RuleConditionOperator.NotEquals, "20200101");
        var rules = Pipeline(Rule("meta", "Prefix", new { text = "Photo_" }, condition));
        var compile = new RuleCompiler().Compile(rules);
        Assert.True(compile.Success);
        Assert.Contains("Exif.DateTaken", compile.Compiled!.RequiredMetadataKeys);
        var result = await Preview(Snapshot(rules, ("a.jpg", false, 10)));
        Assert.False(result.Validation.IsValid);
        Assert.Contains(result.Validation.Issues, i => i.Code == ErrorCodes.MetadataMissing);
    }

    [Fact]
    public void InvalidConditionFieldAndNumericComparatorAreRejected()
    {
        var compiler = new RuleCompiler();
        Assert.False(compiler.Compile(Pipeline(Rule("a", "Prefix", new { text = "x" },
            new RuleCondition("File.NotReal", RuleConditionOperator.Contains, "x")))).Success);
        Assert.False(compiler.Compile(Pipeline(Rule("b", "Prefix", new { text = "x" },
            new RuleCondition("File.Name", RuleConditionOperator.GreaterThan, "3")))).Success);
        Assert.False(compiler.Compile(Pipeline(Rule("c", "Prefix", new { text = "x" },
            new RuleCondition("Exif.", RuleConditionOperator.Equals, "bad")))).Success);
    }

    [Fact]
    public async Task DisabledRuleDoesNotEvaluateOrGenerateTrace()
    {
        var pipeline = Pipeline(Rule("ignore", "Prefix", new { text = "will_not_apply" }, enabled: false),
            Rule("use", "Suffix", new { text = "_valid" }));
        var result = await Preview(Snapshot(pipeline, ("alpha.txt", false, 1)));
        Assert.True(result.Validation.IsValid);
        Assert.Equal("alpha_valid.txt", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
        Assert.Single(result.Changes[0].Trace);
    }
}
