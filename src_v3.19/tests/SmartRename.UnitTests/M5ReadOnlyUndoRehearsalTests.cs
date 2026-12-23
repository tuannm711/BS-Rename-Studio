using System.Collections.Immutable;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5ReadOnlyUndoRehearsalTests
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-UndoRehearsal"));

    [Fact]
    public void Chain_UndoesInReverseOrderAndRestoresAllSources()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(2, result.UndoSteps.Length);
        Assert.Equal(Path.Combine(_root, "B.txt"), result.UndoSteps[0].SourcePath);
        Assert.Equal(Path.Combine(_root, "A.txt"), result.UndoSteps[0].TargetPath);
        Assert.Equal(64, result.UndoDigest.Length);
        Assert.False(result.CanExecuteFileMutation);
        Assert.False(result.CanAutomaticallyUndo);
    }

    [Fact]
    public void Swap_InvertsStageAndFinalizeAndConservesBothFiles()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(new[] { LogicalRenameKind.StageInReservedSlot,
            LogicalRenameKind.RenameDirect, LogicalRenameKind.FinalizeReservedSlot },
            result.UndoSteps.Select(x => x.Kind));
        Assert.All(result.Trace, x => Assert.Equal(2,
            x.SimulatedOccupiedPaths + x.SimulatedStagedFiles));
        Assert.False(result.HasReservedPhysicalNames);
    }

    [Fact]
    public void ThreeWayCycle_AllOriginalPositionsAreRestored()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"),
            ("B.txt", "C.txt"), ("C.txt", "A.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(4, result.UndoSteps.Length);
        Assert.All(result.Trace, x => Assert.Equal(3,
            x.SimulatedOccupiedPaths + x.SimulatedStagedFiles));
    }

    [Fact]
    public void CaseOnly_RoundTripPreservesExactOriginalSpelling()
    {
        var (snapshot, preview, preflight) = Fixture(("Report.txt", "report.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Equal(new[] { LogicalRenameKind.StageInReservedSlot,
            LogicalRenameKind.FinalizeReservedSlot }, result.UndoSteps.Select(x => x.Kind));
        Assert.Equal(Path.Combine(_root, "Report.txt"), result.UndoSteps[^1].TargetPath);
    }

    [Fact]
    public void StationarySource_IsNeverMoved()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "C.txt"), ("B.txt", "B.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.True(result.IsConsistent);
        Assert.Single(result.UndoSteps);
        Assert.Equal(2, result.Trace[0].SimulatedOccupiedPaths);
    }

    [Fact]
    public void SameForwardEvidence_ProducesStableUndoDigest()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        var first = new ReadOnlyUndoRehearsalService().Inspect(snapshot, preview, preflight, schedule);
        var second = new ReadOnlyUndoRehearsalService().Inspect(snapshot, preview, preflight, schedule);
        Assert.True(first.IsConsistent);
        Assert.Equal(first.UndoDigest, second.UndoDigest);
        Assert.True(first.UndoSteps.SequenceEqual(second.UndoSteps));
    }

    [Fact]
    public void ForgedSchedule_FailsClosedWithoutUndoSteps()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        var forged = schedule with { Steps = schedule.Steps.RemoveAt(0) };
        var result = new ReadOnlyUndoRehearsalService().Inspect(snapshot, preview, preflight, forged);
        Assert.False(result.IsConsistent);
        Assert.Empty(result.UndoSteps);
        Assert.Contains(result.Issues, i => i.Code == "M5_UNDO_FORWARD_NOT_PROVEN");
    }

    [Fact]
    public void UnicodeSourceAlias_CannotProduceUndoProof()
    {
        var (snapshot, preview, preflight) = Fixture(("Café.txt", "Gone.txt"),
            ("Other.txt", "Cafe\u0301.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.False(result.IsConsistent);
        Assert.Empty(result.UndoSteps);
    }

    [Fact]
    public void AllStationary_IsNotAnExecutionSchedule()
    {
        var (snapshot, preview, preflight) = Fixture(("A.txt", "A.txt"));
        var result = Undo(snapshot, preview, preflight);
        Assert.False(result.IsConsistent);
        Assert.False(result.CanAutomaticallyRecover);
    }

    private static LogicalUndoRehearsalResult Undo(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight)
    {
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        return new ReadOnlyUndoRehearsalService().Inspect(snapshot, preview, preflight, schedule);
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
