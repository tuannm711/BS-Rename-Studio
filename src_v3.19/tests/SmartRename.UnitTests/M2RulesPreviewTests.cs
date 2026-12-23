using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;
using SmartRename.Rules;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M2RulesPreviewTests
{
    private static RuleDefinition Rule(string id, string type, object settings, bool enabled = true) =>
        new(id, type, enabled, JsonSerializer.SerializeToElement(settings));
    private static RuleSetDefinition RuleSet(params RuleDefinition[] rules) =>
        new(1, Guid.NewGuid(), "test", rules.ToImmutableArray(), ImmutableArray<RuleSortDefinition>.Empty);
    private static WorkspaceSnapshot Snapshot(RuleSetDefinition rules, params string[] paths)
    {
        var files = paths.Select((p, i) => new FileEntry(
            new FileDescriptor(Guid.Parse($"00000000-0000-0000-0000-{i + 1:D12}"), p, false, 42,
                new DateTimeOffset(2026, 10, 31, 12, 30, 0, TimeSpan.Zero), null),
            Path.GetDirectoryName(p)!, Path.GetFileName(p), false)).ToImmutableArray();
        return new WorkspaceSnapshot("scan-snapshot", Guid.NewGuid(), files, rules, "metadata-registry-v1", null, DateTimeOffset.UtcNow);
    }
    private static DeterministicPreviewService Service() => new(new RuleCompiler());
    private static async Task<ValidatedPreview> Validate(WorkspaceSnapshot snapshot) =>
        await Service().ValidateAsync(snapshot, null, CancellationToken.None);

    [Fact]
    public void CompilerRejectsUnknownTokenAndInvalidRegex()
    {
        var compiler = new RuleCompiler();
        Assert.False(compiler.Compile(RuleSet(Rule("a", "TemplateName", new { template = "{File.NotReal}" }))).Success);
        Assert.False(compiler.Compile(RuleSet(Rule("a", "RegexReplace", new { find = "[", replacement = "" }))).Success);
    }

    [Fact]
    public void CompilerIncludesFallbackMetadataDependencies()
    {
        var compiled = new RuleCompiler().Compile(RuleSet(Rule("template", "TemplateName",
            new { template = "{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc}_{Audio.Artist|'Unknown'}" })));
        Assert.True(compiled.Success);
        Assert.Equal(new[] { "Audio.Artist", "Exif.DateTaken" }, compiled.Compiled!.RequiredMetadataKeys);
    }

    [Fact]
    public async Task UnicodeReplacePrefixAndExtensionPreservation()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-UNIQUE-DIR");
        var snap = Snapshot(RuleSet(Rule("replace", "Replace", new { find = "IMG_", replacement = "Ảnh_" }),
            Rule("prefix", "Prefix", new { text = "2026_" })), Path.Combine(root, "Tệp_IMG_001.JPG"));
        var result = await Validate(snap);
        Assert.True(result.Validation.IsValid);
        Assert.Equal("2026_Tệp_Ảnh_001.JPG", Path.GetFileName(result.Changes[0].EffectiveTargetPath));
        Assert.Equal(2, result.Changes[0].Trace.Length);
    }

    [Fact]
    public async Task CounterUsesSortedFilesNotScannerCompletionOrder()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-counter");
        var snap = Snapshot(RuleSet(Rule("template", "TemplateName",
            new { template = "Photo_{Counter:000}" })),
            Path.Combine(root, "z.jpg"), Path.Combine(root, "a.jpg"), Path.Combine(root, "m.jpg"));
        var actual = await Validate(snap);
        Assert.Equal(new[] { "Photo_001.jpg", "Photo_002.jpg", "Photo_003.jpg" },
            actual.Changes.Select(c => Path.GetFileName(c.EffectiveTargetPath)).ToArray());
        Assert.Equal("a.jpg", Path.GetFileName(actual.Changes[0].OriginalPath));
        Assert.True(actual.Validation.IsValid);
    }

    [Fact]
    public async Task ResetByParentIsDeterministic()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-counter-parent");
        var snap = Snapshot(RuleSet(Rule("seq", "Sequence",
            new { start = 1, step = 1, width = 2, prefix = "", suffix = "_", resetByParent = true })),
            Path.Combine(root, "A", "one.txt"), Path.Combine(root, "A", "two.txt"),
            Path.Combine(root, "B", "three.txt"));
        var actual = await Validate(snap);
        Assert.Equal(new[] { "one_01.txt", "two_02.txt", "three_01.txt" },
            actual.Changes.Select(c => Path.GetFileName(c.EffectiveTargetPath)));
    }

    [Fact]
    public async Task BatchTargetCollisionBlocksAllAffectedRows()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-collision");
        var snap = Snapshot(RuleSet(Rule("template", "TemplateName", new { template = "same" })),
            Path.Combine(root, "a.txt"), Path.Combine(root, "b.txt"));
        var actual = await Validate(snap);
        Assert.False(actual.Validation.IsValid);
        Assert.Equal(2, actual.Changes.Count(c => c.Issues.Any(i => i.Code == "FILE_BATCH_TARGET_COLLISION")));
    }

    [Fact]
    public async Task ReservedDeviceAndTraversalNamesAreBlocked()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-invalid");
        foreach (var bad in new[] { "CON", "..", "xx/yy", "x:y", "hello.",
            "CON .txt", "PRN .log", "CONIN$ .txt", "COM¹ .txt" })
        {
            var snap = Snapshot(RuleSet(Rule("template", "TemplateName", new { template = bad, preserveOriginalExtension = false })),
                Path.Combine(root, "a.txt"));
            var result = await Validate(snap);
            Assert.False(result.Validation.IsValid);
            Assert.Contains(result.Changes[0].Issues, i => i.Code == ErrorCodes.FilePathInvalid);
        }
    }

    [Fact]
    public async Task MissingMetadataNeedsFallbackAndNeverAssumesUtc()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-meta");
        var invalid = await Validate(Snapshot(RuleSet(Rule("template", "TemplateName",
            new { template = "{Exif.DateTaken:yyyyMMdd}" })), Path.Combine(root, "a.jpg")));
        Assert.False(invalid.Validation.IsValid);
        Assert.Contains(invalid.Changes[0].Issues, i => i.Code == ErrorCodes.MetadataMissing);
        var valid = await Validate(Snapshot(RuleSet(Rule("template", "TemplateName",
            new { template = "{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}" })), Path.Combine(root, "a.jpg")));
        Assert.True(valid.Validation.IsValid);
        Assert.Equal("20261031.jpg", Path.GetFileName(valid.Changes[0].EffectiveTargetPath));
    }

    [Fact]
    public async Task ManualOverrideIsTrackedAndValidated()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-override");
        var snap = Snapshot(RuleSet(Rule("prefix", "Prefix", new { text = "safe_" })),
            Path.Combine(root, "one.txt"), Path.Combine(root, "two.txt"));
        var id = snap.Files[0].Descriptor.FileItemId;
        var actual = await Service().ValidateAsync(snap, new Dictionary<Guid, string> { [id] = "CON.txt" }, CancellationToken.None);
        Assert.False(actual.Validation.IsValid);
        Assert.True(actual.Changes.Single(c => c.FileItemId == id).HasManualOverride);
    }

    [Fact]
    public async Task SameInputProducesSamePreviewDigest()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-hash");
        var snap = Snapshot(RuleSet(Rule("prefix", "Prefix", new { text = "x_" })), Path.Combine(root, "a.txt"));
        var first = await Validate(snap);
        var second = await Validate(snap);
        Assert.Equal(first.SnapshotDigest, second.SnapshotDigest);
        Assert.Equal(first.Changes.Select(c => c.EffectiveTargetPath), second.Changes.Select(c => c.EffectiveTargetPath));
    }

    [Fact]
    public async Task RegexCanReplaceDigitsButPreservesExtension()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-regex");
        var rules = RuleSet(Rule("regex", "RegexReplace",
            new { find = @"[0-9]+", replacement = "N" }));
        var output = await Validate(Snapshot(rules, Path.Combine(root, "scan0042.png")));
        Assert.True(output.Validation.IsValid);
        Assert.Equal("scanN.png", Path.GetFileName(output.Changes[0].EffectiveTargetPath));
    }

    [Fact]
    public async Task ExistingUnchangedSourceBlocksCollision()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-occupant");
        var rules = RuleSet(Rule("replace", "Replace", new { find = "a", replacement = "b" }));
        var output = await Validate(Snapshot(rules, Path.Combine(root, "a.txt"), Path.Combine(root, "b.txt")));
        Assert.False(output.Validation.IsValid);
        Assert.Contains(output.Validation.Issues, i => i.Code == ErrorCodes.FileTargetExists);
    }

    [Fact]
    public async Task WindowsCaseInsensitiveTargetsAreDetected()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-case");
        var rules = RuleSet(Rule("case", "Case", new { mode = "lower" }));
        var output = await Validate(Snapshot(rules, Path.Combine(root, "ABC.txt"), Path.Combine(root, "abc.txt")));
        Assert.False(output.Validation.IsValid);
        Assert.Equal(2, output.Validation.Issues.Count(i => i.Code == "FILE_BATCH_TARGET_COLLISION"));
    }

    [Fact]
    public async Task EquivalentUnicodeManualTargetsAreBlockedInOneDirectory()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-nfc-collision");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "one.txt"), Path.Combine(root, "two.txt"));
        var manual = new Dictionary<Guid, string>
        {
            [snapshot.Files[0].Descriptor.FileItemId] = "Café.txt",
            [snapshot.Files[1].Descriptor.FileItemId] = "Cafe\u0301.txt"
        };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.False(result.Validation.IsValid);
        Assert.Equal(2, result.Changes.Count(c => c.Issues.Any(i => i.Code == "FILE_BATCH_TARGET_COLLISION")));
    }

    [Fact]
    public async Task UnicodeEquivalentUnchangedSourceBlocksTargetOccupancy()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-nfc-occupancy");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "Café.txt"), Path.Combine(root, "other.txt"));
        var manual = new Dictionary<Guid, string>
        {
            [snapshot.Files[1].Descriptor.FileItemId] = "Cafe\u0301.txt"
        };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.False(result.Validation.IsValid);
        Assert.Contains(result.Changes.Single(c => c.FileItemId == snapshot.Files[1].Descriptor.FileItemId).Issues,
            i => i.Code == ErrorCodes.FileTargetExists);
    }

    [Fact]
    public async Task MovingSourceCannotBeReusedThroughDifferentUnicodeSpelling()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-v314-preview-moving-source-alias");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "Café.txt"), Path.Combine(root, "Other.txt"));
        var manual = new Dictionary<Guid, string>
        {
            [snapshot.Files[0].Descriptor.FileItemId] = "Gone.txt",
            [snapshot.Files[1].Descriptor.FileItemId] = "Cafe\u0301.txt"
        };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.False(result.Validation.IsValid);
        Assert.Contains(result.Changes.Single(c => c.FileItemId == snapshot.Files[1].Descriptor.FileItemId).Issues,
            issue => issue.Code == "FILE_TARGET_SOURCE_ALIAS");
    }

    [Fact]
    public async Task SelfUnicodeNormalizationRenameDoesNotPretendToBeAnOrdinaryFreeTarget()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-v314-preview-self-alias");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "Café.txt"));
        var manual = new Dictionary<Guid, string> { [snapshot.Files[0].Descriptor.FileItemId] = "Cafe\u0301.txt" };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.False(result.Validation.IsValid);
        Assert.Contains(result.Validation.Issues, issue => issue.Code == "FILE_TARGET_SOURCE_ALIAS");
    }

    [Fact]
    public async Task SameCanonicalTargetInDifferentFoldersDoesNotCollide()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-nfc-different-folders");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "A", "one.txt"), Path.Combine(root, "B", "two.txt"));
        var manual = new Dictionary<Guid, string>
        {
            [snapshot.Files[0].Descriptor.FileItemId] = "Café.txt",
            [snapshot.Files[1].Descriptor.FileItemId] = "Cafe\u0301.txt"
        };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.True(result.Validation.IsValid);
        Assert.DoesNotContain(result.Validation.Issues, i => i.Code == "FILE_BATCH_TARGET_COLLISION");
    }

    [Fact]
    public async Task EquivalentUnicodeFolderNamesDoNotMergeDistinctDirectories()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-nfc-folders");
        var snapshot = Snapshot(RuleSet(), Path.Combine(root, "Café", "one.txt"),
            Path.Combine(root, "Cafe\u0301", "two.txt"));
        var manual = new Dictionary<Guid, string>
        {
            [snapshot.Files[0].Descriptor.FileItemId] = "same.txt",
            [snapshot.Files[1].Descriptor.FileItemId] = "same.txt"
        };
        var result = await Service().ValidateAsync(snapshot, manual, CancellationToken.None);
        Assert.True(result.Validation.IsValid);
    }

    [Fact]
    public async Task EscapedBracesAreNotParsedAsTokens()
    {
        var root = Path.Combine(Path.GetTempPath(), "SRS-braces");
        var rules = RuleSet(Rule("template", "TemplateName", new { template = "{{photo}}_{Counter:000}" }));
        var output = await Validate(Snapshot(rules, Path.Combine(root, "foo.jpg")));
        Assert.True(output.Validation.IsValid);
        Assert.Equal("{photo}_001.jpg", Path.GetFileName(output.Changes[0].EffectiveTargetPath));
    }

    [Fact]
    public async Task CancellationNeverMutatesFiles()
    {
        var root = Directory.CreateTempSubdirectory("srs-m2-readonly-");
        try
        {
            var file = Path.Combine(root.FullName, "original.txt");
            await File.WriteAllTextAsync(file, "must remain intact");
            var snap = Snapshot(RuleSet(Rule("prefix", "Prefix", new { text = "renamed_" })), file);
            var valid = await Validate(snap);
            Assert.True(valid.Validation.IsValid);
            Assert.True(File.Exists(file));
            Assert.False(File.Exists(Path.Combine(root.FullName, "renamed_original.txt")));
            Assert.Equal("must remain intact", await File.ReadAllTextAsync(file));
            using var canceled = new CancellationTokenSource(); canceled.Cancel();
            await Assert.ThrowsAnyAsync<OperationCanceledException>(async () =>
                await Service().ValidateAsync(snap, null, canceled.Token));
        }
        finally { root.Delete(true); }
    }
}
