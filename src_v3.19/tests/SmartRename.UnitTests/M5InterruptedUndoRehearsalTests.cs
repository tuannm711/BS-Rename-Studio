using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5InterruptedUndoRehearsalTests
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    private readonly string _root = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "SRS-M5-PartialUndo"));

    [Fact]
    public void Chain_OneVerifiedStep_RewindsOnlyThatStep()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var schedule = Schedule(s, p, f);
        Assert.Equal(2, schedule.Steps.Length);
        var report = Inspect(s, p, f, schedule, Evidence(schedule, 1));
        Assert.True(report.IsConsistent);
        Assert.Equal(1, report.VerifiedForwardSteps);
        Assert.Single(report.InverseSteps);
        Assert.Equal(schedule.Steps[0].TargetPath, report.InverseSteps[0].SourcePath);
        Assert.Equal(schedule.Steps[0].SourcePath, report.InverseSteps[0].TargetPath);
        Assert.False(report.CanAutomaticallyRecover);
        Assert.False(report.CanExecuteFileMutation);
        Assert.False(report.HasVerifiedPhysicalDiskState);
    }

    [Fact]
    public void PreparedOnly_NoChangeToRewind_IsConsistentButNeverAuthorized()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"));
        var schedule = Schedule(s, p, f);
        var report = Inspect(s, p, f, schedule, Evidence(schedule, 0));
        Assert.True(report.IsConsistent);
        Assert.Empty(report.InverseSteps);
        Assert.Equal(64, report.InversePrefixDigest.Length);
        Assert.False(report.CanAutomaticallyUndo);
    }

    [Fact]
    public void Swap_StageOnly_UsesSymbolicFinalizeToRestoreSource()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = Schedule(s, p, f);
        Assert.Equal(LogicalRenameKind.StageInReservedSlot, schedule.Steps[0].Kind);
        var report = Inspect(s, p, f, schedule, Evidence(schedule, 1));
        Assert.True(report.IsConsistent);
        Assert.Single(report.InverseSteps);
        Assert.Equal(LogicalRenameKind.FinalizeReservedSlot, report.InverseSteps[0].Kind);
        Assert.Equal(schedule.Steps[0].SourcePath, report.InverseSteps[0].TargetPath);
        Assert.Equal(2, report.Trace[0].SimulatedOccupiedPaths);
        Assert.Equal(0, report.Trace[0].SimulatedStagedFiles);
        Assert.False(report.HasReservedPhysicalNames);
    }

    [Fact]
    public void Swap_StageAndDirect_RewindsBothBeforeTouchingUnverifiedFinalize()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = Schedule(s, p, f);
        var report = Inspect(s, p, f, schedule, Evidence(schedule, 2));
        Assert.True(report.IsConsistent);
        Assert.Equal(2, report.InverseSteps.Length);
        Assert.Equal(new[] { LogicalRenameKind.RenameDirect, LogicalRenameKind.FinalizeReservedSlot },
            report.InverseSteps.Select(x => x.Kind));
        Assert.All(report.Trace, x => Assert.Equal(2,
            x.SimulatedOccupiedPaths + x.SimulatedStagedFiles));
    }

    [Fact]
    public void AllVerifiedButNotCommitted_RoundTripsAndHasStableDigest()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = Schedule(s, p, f);
        var evidence = Evidence(schedule, schedule.Steps.Length);
        var first = Inspect(s, p, f, schedule, evidence);
        var second = Inspect(s, p, f, schedule, evidence);
        Assert.True(first.IsConsistent);
        Assert.Equal(schedule.Steps.Length, first.InverseSteps.Length);
        Assert.Equal(first.InversePrefixDigest, second.InversePrefixDigest);
        Assert.Equal(64, first.InversePrefixDigest.Length);
    }

    [Fact]
    public void InterruptedWithCleanVerifiedPrefix_IsDiagnosticOnly()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = Schedule(s, p, f);
        var evidence = Evidence(schedule, 1) with {
            Disposition = ExecutionEvidenceDisposition.InterruptedNeedsInspection
        };
        var result = Inspect(s, p, f, schedule, evidence);
        Assert.True(result.IsConsistent);
        Assert.False(result.CanAutomaticallyResume);
        Assert.False(result.CanAutomaticallyRecover);
    }

    [Theory]
    [InlineData(ExecutionEvidenceStepPhase.IntentRecorded)]
    [InlineData(ExecutionEvidenceStepPhase.Started)]
    [InlineData(ExecutionEvidenceStepPhase.Applied)]
    [InlineData(ExecutionEvidenceStepPhase.Failed)]
    public void AmbiguousStep_RefusesToProduceInverse(ExecutionEvidenceStepPhase phase)
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"));
        var schedule = Schedule(s, p, f);
        var evidence = Evidence(schedule, 0) with {
            Disposition = ExecutionEvidenceDisposition.InterruptedNeedsInspection,
            Steps = ImmutableArray.Create(new ExecutionEvidenceStep(1, phase))
        };
        var report = Inspect(s, p, f, schedule, evidence);
        Assert.False(report.IsConsistent);
        Assert.Empty(report.InverseSteps);
        Assert.False(report.CanAutomaticallyUndo);
    }

    [Fact]
    public void ForgedDigestOrStepSequence_IsRejected()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        var schedule = Schedule(s, p, f);
        var good = Evidence(schedule, 1);
        Assert.False(Inspect(s, p, f, schedule, good with { ScheduleDigest = new string('A', 64) }).IsConsistent);
        Assert.False(Inspect(s, p, f, schedule, good with { ExpectedSteps = 3 }).IsConsistent);
        Assert.False(Inspect(s, p, f, schedule, good with {
            Steps = good.Steps.SetItem(0, new ExecutionEvidenceStep(99, ExecutionEvidenceStepPhase.Verified))
        }).IsConsistent);
        Assert.False(Inspect(s, p, f, schedule, good with {
            Steps = ImmutableArray.Create(new ExecutionEvidenceStep(1, ExecutionEvidenceStepPhase.Pending),
                new ExecutionEvidenceStep(2, ExecutionEvidenceStepPhase.Verified))
        }).IsConsistent);
    }

    [Fact]
    public void CompletedAndInvalidJournal_AreNotInterruptedRollbackCandidates()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"));
        var schedule = Schedule(s, p, f);
        var full = Evidence(schedule, schedule.Steps.Length);
        Assert.False(Inspect(s, p, f, schedule, full with {
            Disposition = ExecutionEvidenceDisposition.CompletionRecorded
        }).IsConsistent);
        Assert.False(Inspect(s, p, f, schedule, full with {
            Disposition = ExecutionEvidenceDisposition.InvalidJournal,
            Problems = ImmutableArray.Create("tamper")
        }).IsConsistent);
    }

    [Fact]
    public void RealJournalProtocolReplay_ProvidesOnlyReadOnlyPrefixEvidence()
    {
        var (s, p, f) = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        var schedule = Schedule(s, p, f);
        var operationId = Guid.NewGuid();
        var payloads = new List<(string type, int? step)> {
            ("PlanPrepared", null), ("StepIntent", 1), ("StepStarted", 1),
            ("StepApplied", 1), ("StepVerified", 1), ("OperationInterrupted", null)
        };
        var events = payloads.Select((row, index) =>
        {
            var data = new Dictionary<string, object> {
                ["ProtocolVersion"] = 2, ["ScheduleDigest"] = schedule.ScheduleDigest
            };
            if (index == 0) data["StepCount"] = schedule.Steps.Length;
            if (row.step.HasValue) data["StepIndex"] = row.step.Value;
            return new OperationJournalEvent(operationId, index + 1, row.type,
                JsonSerializer.Serialize(data), DateTimeOffset.UtcNow,
                "not-integrity-checked", "not-integrity-checked");
        }).ToArray();
        var assessment = ExecutionEvidenceReplay.Replay(operationId, events);
        Assert.Equal(ExecutionEvidenceDisposition.InterruptedNeedsInspection, assessment.Disposition);
        var result = Inspect(s, p, f, schedule, assessment);
        Assert.True(result.IsConsistent);
        Assert.Single(result.InverseSteps);
        Assert.False(result.HasVerifiedPhysicalDiskState);
    }

    private static ReadOnlyRenameSchedule Schedule(WorkspaceSnapshot s, ValidatedPreview p, ExecutionPreflightResult f) =>
        new ReadOnlyRenameScheduleService().Build(s, p, f);

    private static InterruptedUndoRehearsalResult Inspect(WorkspaceSnapshot s, ValidatedPreview p,
        ExecutionPreflightResult f, ReadOnlyRenameSchedule schedule, ExecutionEvidenceAssessment evidence) =>
        new ReadOnlyInterruptedUndoRehearsalService().Inspect(s, p, f, schedule, evidence);

    private static ExecutionEvidenceAssessment Evidence(ReadOnlyRenameSchedule schedule, int verified)
    {
        var phases = Enumerable.Range(1, schedule.Steps.Length)
            .Select(i => new ExecutionEvidenceStep(i, i <= verified ?
                ExecutionEvidenceStepPhase.Verified : ExecutionEvidenceStepPhase.Pending))
            .ToImmutableArray();
        var disposition = verified == 0 ? ExecutionEvidenceDisposition.PreparedOnly :
            verified == schedule.Steps.Length ? ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted :
            ExecutionEvidenceDisposition.StepVerifiedAwaitingNext;
        return new ExecutionEvidenceAssessment(Guid.NewGuid(), disposition, schedule.Steps.Length,
            schedule.ScheduleDigest, phases, ImmutableArray<string>.Empty);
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
