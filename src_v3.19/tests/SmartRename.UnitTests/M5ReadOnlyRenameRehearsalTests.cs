using System.Collections.Immutable;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5ReadOnlyRenameRehearsalTests
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-Rehearsal"));

    [Fact]
    public void Chain_ReplaysToCorrectDestinationsWithoutStaging()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(2, result.Trace.Length);
        Assert.All(result.Trace, x => Assert.Equal(LogicalRenameKind.RenameDirect, x.Kind));
        Assert.All(result.Trace, x => Assert.Equal(2, x.SimulatedOccupiedPaths));
        Assert.False(result.CanExecuteFileMutation);
    }

    [Fact]
    public void Swap_StagesOneFileAndPreservesBothFiles()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(new[] { LogicalRenameKind.StageInReservedSlot,
            LogicalRenameKind.RenameDirect, LogicalRenameKind.FinalizeReservedSlot },
            result.Trace.Select(x => x.Kind));
        Assert.Equal(1, result.Trace[0].SimulatedStagedFiles);
        Assert.Equal(0, result.Trace[^1].SimulatedStagedFiles);
        Assert.False(result.HasReservedPhysicalNames);
    }

    [Fact]
    public void ThreeWayCycle_PreservesAllThreeFiles()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"),
            ("B.txt", "C.txt"), ("C.txt", "A.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(4, result.Trace.Length);
        Assert.All(result.Trace, x => Assert.Equal(3, x.SimulatedOccupiedPaths + x.SimulatedStagedFiles));
    }

    [Fact]
    public void CaseOnly_UsesSymbolicStageAndFinalizesExactSpelling()
    {
        var (snapshot, preview, preflight) = Fixture(("Report.txt", "report.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(2, result.Trace.Length);
        Assert.Equal(LogicalRenameKind.StageInReservedSlot, result.Trace[0].Kind);
        Assert.Equal(LogicalRenameKind.FinalizeReservedSlot, result.Trace[1].Kind);
    }

    [Fact]
    public void StationaryFile_RemainsPresentDuringValidRename()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "C.txt"), ("B.txt", "B.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Single(result.Trace);
        Assert.Equal(2, result.Trace[0].SimulatedOccupiedPaths);
    }

    [Fact]
    public void TamperedSchedule_RejectsForgedDirectRename()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        var forged = schedule with { Steps = schedule.Steps.RemoveAt(0) };
        var result = new ReadOnlyRenameRehearsalService().Inspect(snapshot, preview, preflight, forged);
        Assert.False(result.IsConsistent);
        Assert.Contains(result.Issues, x => x.Code == "M5_REHEARSAL_STALE");
    }

    [Fact]
    public void TamperedSlotOwnerAndStepSequence_AreRejected()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        foreach (var forged in new[]
        {
            schedule with { Steps = schedule.Steps.SetItem(0,
                schedule.Steps[0] with { TemporarySlotId = Guid.NewGuid() }) },
            schedule with { Steps = schedule.Steps.SetItem(1,
                schedule.Steps[1] with { Sequence = 99 }) }
        })
        {
            var result = new ReadOnlyRenameRehearsalService().Inspect(snapshot, preview, preflight, forged);
            Assert.False(result.IsConsistent);
        }
    }

    [Fact]
    public void UnicodeSourceAlias_CannotBeRehearsed()
    {
        var (snapshot, preview, preflight) = Fixture(("Café.txt", "Gone.txt"),
            ("Other.txt", "Cafe\u0301.txt"));
        var result = Rehearse(snapshot, preview, preflight);
        Assert.False(result.IsConsistent);
        Assert.Empty(result.Trace);
    }

    private static LogicalScheduleRehearsalResult Rehearse(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight)
    {
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        return new ReadOnlyRenameRehearsalService().Inspect(snapshot, preview, preflight, schedule);
    }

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
            var staged = !noop && WindowsPaths.Equals(c.OriginalPath, c.EffectiveTargetPath) ||
                dependencies.Length != 0 && occupants.ContainsKey(c.EffectiveTargetPath);
            return new ExecutionPreflightRow(c.FileItemId, c.OriginalPath,
                c.EffectiveTargetPath, noop, staged, dependencies, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        return (snapshot, preview, new ExecutionPreflightResult(digest, rows,
            ImmutableArray<AppError>.Empty, true));
    }
}
