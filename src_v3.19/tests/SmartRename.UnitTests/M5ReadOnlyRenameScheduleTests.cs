using System.Collections.Immutable;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5ReadOnlyRenameScheduleTests
{
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-Scheduler"));
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;

    [Fact]
    public void Chain_MovesVacatingFileFirst_WithoutStaging()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Equal(2, result.Steps.Length);
        Assert.All(result.Steps, s => Assert.Equal(LogicalRenameKind.RenameDirect, s.Kind));
        Assert.Equal("B.txt", Path.GetFileName(result.Steps[0].SourcePath));
        Assert.Equal("A.txt", Path.GetFileName(result.Steps[1].SourcePath));
        Assert.Equal(result.ScheduleDigest, Build(snapshot, preview, preflight).ScheduleDigest);
    }

    [Fact]
    public void TwoFileSwap_StagesExactlyOneMember_ThenFinalizes()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Equal(new[] { LogicalRenameKind.StageInReservedSlot,
            LogicalRenameKind.RenameDirect, LogicalRenameKind.FinalizeReservedSlot },
            result.Steps.Select(s => s.Kind));
        Assert.Equal(result.Steps[0].FileItemId, result.Steps[2].FileItemId);
        Assert.Equal(result.Steps[0].TemporarySlotId, result.Steps[2].TemporarySlotId);
        Assert.Null(result.Steps[0].TargetPath);
        Assert.Null(result.Steps[2].SourcePath);
    }

    [Fact]
    public void ThreeWayCycle_RequiresOnlyOneSlot()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"),
            ("B.txt", "C.txt"), ("C.txt", "A.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Equal(4, result.Steps.Length);
        Assert.Single(result.Steps, s => s.Kind == LogicalRenameKind.StageInReservedSlot);
        Assert.Single(result.Steps, s => s.Kind == LogicalRenameKind.FinalizeReservedSlot);
    }

    [Fact]
    public void CycleWithIncomingChain_DoesNotStageChainAncestor()
    {
        var (snapshot, preview, preflight) = Fixture(("Z.txt", "A.txt"),
            ("A.txt", "B.txt"), ("B.txt", "A.txt"));
        // This example would need two files targeting A and must be refused.
        Assert.False(Build(snapshot, preview, preflight).IsValid);
    }

    [Fact]
    public void CaseOnly_RenamesThroughSymbolicSlot()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "a.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Equal(2, result.Steps.Length);
        Assert.Equal(LogicalRenameKind.StageInReservedSlot, result.Steps[0].Kind);
        Assert.Equal(LogicalRenameKind.FinalizeReservedSlot, result.Steps[1].Kind);
    }

    [Fact]
    public void StationaryOccupant_CannotBecomeDestination()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "B.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.False(result.IsValid);
        Assert.Contains(result.Issues, x => x.Code == "M5_SCHEDULE_STATIONARY_OCCUPANT");
    }

    [Fact]
    public void DuplicateTarget_IsBlockedWithoutSchedule()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "C.txt"), ("B.txt", "C.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.False(result.IsValid);
        Assert.Empty(result.Steps);
    }

    [Fact]
    public void InjectedPreflightCannotHideMovingSourceUnicodeAlias()
    {
        // The fixture fabricates an otherwise successful preflight; scheduling
        // must independently refuse an alias dependency not represented in it.
        var (snapshot, preview, preflight) = Fixture(("Café.txt", "Gone.txt"),
            ("Other.txt", "Cafe\u0301.txt"));
        var schedule = Build(snapshot, preview, preflight);
        Assert.False(schedule.IsValid);
        Assert.Contains(schedule.Issues, e => e.Code == "M5_SCHEDULE_UNICODE_ALIAS");
        Assert.Empty(schedule.Steps);
    }

    [Fact]
    public void OrdinaryExactSpellingDependencyRemainsSupported()
    {
        var (snapshot, preview, preflight) = Fixture(("Café.txt", "Gone.txt"),
            ("Other.txt", "Café.txt"));
        var schedule = Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        Assert.Equal(2, schedule.Steps.Length);
    }

    [Fact]
    public void TamperedPreviewDigest_IsRejected()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"));
        var result = Build(snapshot, preview with { SnapshotDigest = "forged" }, preflight);
        Assert.False(result.IsValid);
        Assert.Contains(result.Issues, x => x.Code == "M5_SCHEDULE_STALE");
    }

    [Fact]
    public void UndeclaredStaging_IsRejected()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var rows = preflight.Rows.Select(x => x with { RequiresTemporaryStaging = false })
            .ToImmutableArray();
        var result = Build(snapshot, preview, preflight with { Rows = rows });
        Assert.False(result.IsValid);
        Assert.Contains(result.Issues, x => x.Code == "M5_SCHEDULE_STAGING_UNDECLARED");
    }

    [Fact]
    public void DependencyMismatches_AreRejected()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var rows = preflight.Rows.Select(x => x with { DependsOnFileItemIds = ImmutableArray<Guid>.Empty })
            .ToImmutableArray();
        var result = Build(snapshot, preview, preflight with { Rows = rows });
        Assert.False(result.IsValid);
        Assert.Contains(result.Issues, x => x.Code == "M5_SCHEDULE_DEPENDENCY_MISMATCH");
    }

    [Fact]
    public void NoOpRows_ArePreservedButNeverScheduled()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "C.txt"), ("B.txt", "B.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Single(result.Steps);
        Assert.Equal("A.txt", Path.GetFileName(result.Steps[0].SourcePath));
    }

    [Fact]
    public void TwoIndependentSwaps_RequireOneStageEach()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"),
            ("B.txt", "A.txt"), ("C.txt", "D.txt"), ("D.txt", "C.txt"));
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.Equal(6, result.Steps.Length);
        Assert.Equal(2, result.Steps.Count(s => s.Kind == LogicalRenameKind.StageInReservedSlot));
    }

    [Fact]
    public void UnchangedFolderInWorkspace_DoesNotBlockChangedFile()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "C.txt"), ("Folder", "Folder"));
        var folderId = snapshot.Files[1].Descriptor.FileItemId;
        var changedFiles = snapshot.Files.SetItem(1, snapshot.Files[1] with
        {
            Descriptor = snapshot.Files[1].Descriptor with { IsDirectory = true }
        });
        snapshot = snapshot with { Files = changedFiles };
        preview = preview with { SnapshotDigest = ValidatedPreviewDigest.Calculate(snapshot, preview.Changes) };
        preflight = preflight with { PreviewDigest = preview.SnapshotDigest };
        var result = Build(snapshot, preview, preflight);
        Assert.True(result.IsValid);
        Assert.DoesNotContain(result.Steps, x => x.FileItemId == folderId);
    }

    private static ReadOnlyRenameSchedule Build(WorkspaceSnapshot snap,
        ValidatedPreview preview, ExecutionPreflightResult result) =>
        new ReadOnlyRenameScheduleService().Build(snap, preview, result);

    private (WorkspaceSnapshot, ValidatedPreview, ExecutionPreflightResult) Fixture(
        params (string OldName, string NewName)[] renames)
    {
        var entries = renames.Select(r => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(_root, r.OldName), false, 100, DateTimeOffset.UtcNow, null),
            _root, r.OldName, false)).ToArray();
        var changes = renames.Select((r, i) => new PreviewChange(entries[i].Descriptor.FileItemId,
            entries[i].Descriptor.FullPath, Path.Combine(_root, r.NewName),
            Path.Combine(_root, r.NewName), PreviewState.Valid, false,
            ImmutableArray<PreviewRuleTrace>.Empty, ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("fixture-snapshot", Guid.NewGuid(),
            entries.ToImmutableArray(),
            new RuleSetDefinition(1, Guid.NewGuid(), "test", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, DateTimeOffset.UtcNow);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var occupants = changes.Where(x => x.OriginalPath != x.EffectiveTargetPath)
            .ToDictionary(x => x.OriginalPath, x => x.FileItemId, WindowsPaths);
        var rows = changes.Select(c =>
        {
            var noop = c.OriginalPath == c.EffectiveTargetPath;
            var dependencies = occupants.TryGetValue(c.EffectiveTargetPath, out var occupant) &&
                occupant != c.FileItemId ? ImmutableArray.Create(occupant) : ImmutableArray<Guid>.Empty;
            // Staging can be needed in cycles; the fixture marks every member of a
            // currently occupied target conservatively, like the read-only preflight.
            var staged = !noop && WindowsPaths.Equals(c.OriginalPath, c.EffectiveTargetPath) ||
                dependencies.Length != 0 && occupants.ContainsKey(c.EffectiveTargetPath);
            return new ExecutionPreflightRow(c.FileItemId, c.OriginalPath,
                c.EffectiveTargetPath, noop, staged, dependencies, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        return (snapshot, preview, new ExecutionPreflightResult(digest, rows,
            ImmutableArray<AppError>.Empty, true));
    }
}
