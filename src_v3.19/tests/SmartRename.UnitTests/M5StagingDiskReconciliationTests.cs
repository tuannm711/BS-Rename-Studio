using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5StagingDiskReconciliationTests
{
    private const string Root = @"C:\SRS-M5-StagingDisk";
    private static readonly DateTimeOffset Modified = new(2025, 1, 1, 0, 0, 0, TimeSpan.Zero);
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;

    [Fact]
    public async Task Swap_AfterVerifiedStage_DetectsFileAtCandidatePath()
    {
        var f = Fixture();
        Assert.Equal(LogicalRenameKind.StageInReservedSlot, f.Schedule.Steps[0].Kind);
        var reader = ReaderFor(f, 1);
        var report = await Run(f, reader, 1);
        Assert.True(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Equal(1, report.VerifiedForwardSteps);
        Assert.Contains(report.Rows, r => Paths.Equals(r.Path, f.Candidate.ProposedTemporaryPath) &&
            r.ExpectedFileItemId == f.Candidate.FileItemId && r.AgreesWithExpectedState);
        Assert.False(report.HasVerifiedExecutedStageBinding);
        Assert.False(report.CanAutomaticallyUndo);
        Assert.False(report.CanExecuteFileMutation);
    }

    [Fact]
    public async Task Swap_AfterCompletePrefix_RequiresCandidateToBeMissingAgain()
    {
        var f = Fixture();
        var reader = ReaderFor(f, f.Schedule.Steps.Length);
        var report = await Run(f, reader, f.Schedule.Steps.Length);
        Assert.True(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Contains(report.Rows, r => Paths.Equals(r.Path, f.Candidate.ProposedTemporaryPath) &&
            r.ExpectedFileItemId is null && r.AgreesWithExpectedState);
    }

    [Fact]
    public async Task ChangedStageIdentity_FailsClosed()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 1);
        reader.Values[f.Candidate.ProposedTemporaryPath] = Present(new WindowsFileIdentity(7, new string('F', 32)));
        var report = await Run(f, reader, 1);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Null(report.ObservationDigest);
    }

    [Fact]
    public async Task MissingStageFile_FailsClosed()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 1);
        reader.Values[f.Candidate.ProposedTemporaryPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
        Assert.False((await Run(f, reader, 1)).MatchesCandidateHypothesisAtObservationTime);
    }

    [Fact]
    public async Task UnsealedOrChangedIntent_RejectsBeforeAnyDiskProbing()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 1);
        var report = await Run(f, reader, 1, StagingIntentStatus.Incomplete);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Empty(reader.Calls);
        Assert.Contains("M5_STAGE_OBSERVATION_INTENT_UNSEALED_OR_MISMATCHED", report.Issues);
    }

    [Fact]
    public async Task CandidatePathCollisionWithSource_IsRejected()
    {
        var f = Fixture();
        var other = f.Candidate with { ProposedTemporaryPath = Path.Combine(Root, "A.txt") };
        var mutated = f.Plan with { Candidates = ImmutableArray.Create(other),
            CandidateDigest = PhysicalStagingCandidateDigest.Calculate(f.Preview.SnapshotDigest,
                f.Schedule.ScheduleDigest, ImmutableArray.Create(other)) };
        var reader = ReaderFor(f, 1);
        var report = await Run(f with { Candidate = other, Plan = mutated }, reader, 1);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Empty(reader.Calls);
    }

    [Fact]
    public async Task ObservationChangesBetweenPasses_FailsClosed()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 1);
        reader.SecondOverride = path => Paths.Equals(path, f.Candidate.ProposedTemporaryPath)
            ? new WindowsIdentityObservation(WindowsIdentityStatus.Missing) : null;
        var report = await Run(f, reader, 1);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Null(report.ObservationDigest);
    }

    [Fact]
    public async Task PreparedOnly_RequiresCandidateNameToBeUnoccupied()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 0);
        var report = await Run(f, reader, 0);
        Assert.True(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Equal(0, report.VerifiedForwardSteps);
        Assert.Contains(report.Rows, r => Paths.Equals(r.Path, f.Candidate.ProposedTemporaryPath) &&
            r.ExpectedFileItemId is null && r.AgreesWithExpectedState);
        reader = ReaderFor(f, 0);
        reader.Values[f.Candidate.ProposedTemporaryPath] = Present(new WindowsFileIdentity(1, new string('F', 32)));
        Assert.False((await Run(f, reader, 0)).MatchesCandidateHypothesisAtObservationTime);
    }

    [Fact]
    public async Task ParentReparsePoint_RejectsPositiveObservation()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 1);
        reader.Values[Root] = new WindowsIdentityObservation(WindowsIdentityStatus.Present,
            new WindowsFileIdentity(1, new string('E', 32)), IsDirectory: true, IsReparsePoint: true);
        var report = await Run(f, reader, 1);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Null(report.ObservationDigest);
        Assert.Contains(report.Issues, i => i.Contains("PARENT_CHANGED", StringComparison.Ordinal));
    }

    [Fact]
    public async Task UnverifiedStartedStep_RejectsBeforeDiskProbing()
    {
        var f = Fixture();
        var reader = ReaderFor(f, 0);
        var evidence = Evidence(f, 0) with {
            Disposition = ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart,
            Steps = ImmutableArray.Create(new ExecutionEvidenceStep(1, ExecutionEvidenceStepPhase.Started))
                .AddRange(Enumerable.Range(2, f.Schedule.Steps.Length - 1)
                    .Select(i => new ExecutionEvidenceStep(i, ExecutionEvidenceStepPhase.Pending)))
        };
        var report = await Run(f, reader, 0, overrideEvidence: evidence);
        Assert.False(report.MatchesCandidateHypothesisAtObservationTime);
        Assert.Empty(reader.Calls);
    }

    private static async Task<ReadOnlyStagingDiskReconciliationReport> Run(FixtureData f,
        FakeReader reader, int verified, StagingIntentStatus status = StagingIntentStatus.Sealed,
        ExecutionEvidenceAssessment? overrideEvidence = null)
    {
        var inspector = new FakeInspector(overrideEvidence ?? Evidence(f, verified));
        var intent = new FakeIntent(new DurableStagingIntentInspection(f.IntentId, status,
            f.Plan.CandidateDigest, f.Plan.Candidates, status == StagingIntentStatus.Sealed
                ? ImmutableArray<string>.Empty : ImmutableArray.Create("Unsealed")));
        return await new ReadOnlyStagingDiskReconciliationService(inspector, intent, reader)
            .InspectAsync(f.OperationId, f.IntentId, f.Snapshot, f.Preview,
                f.Preflight, f.Schedule, f.Plan, CancellationToken.None);
    }

    private static ExecutionEvidenceAssessment Evidence(FixtureData f, int verified)
    {
        var steps = Enumerable.Range(1, f.Schedule.Steps.Length)
            .Select(i => new ExecutionEvidenceStep(i, i <= verified ?
                ExecutionEvidenceStepPhase.Verified : ExecutionEvidenceStepPhase.Pending)).ToImmutableArray();
        var disposition = verified == 0 ? ExecutionEvidenceDisposition.PreparedOnly :
            verified == steps.Length ? ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted :
            ExecutionEvidenceDisposition.StepVerifiedAwaitingNext;
        return new ExecutionEvidenceAssessment(f.OperationId, disposition, steps.Length,
            f.Schedule.ScheduleDigest, steps, ImmutableArray<string>.Empty);
    }

    private static FixtureData Fixture()
    {
        var renames = new[] { (Old: "A.txt", Target: "B.txt"), (Old: "B.txt", Target: "A.txt") };
        var files = renames.Select((r, i) => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(Root, r.Old), false, 100, Modified,
            $"{1UL:X16}:{(i + 1):X32}"), Root, r.Old, false)).ToImmutableArray();
        var changes = renames.Select((r, i) => new PreviewChange(files[i].Descriptor.FileItemId,
            files[i].Descriptor.FullPath, Path.Combine(Root, r.Target), Path.Combine(Root, r.Target),
            PreviewState.Valid, false, ImmutableArray<PreviewRuleTrace>.Empty,
            ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("swap", Guid.NewGuid(), files,
            new RuleSetDefinition(1, Guid.NewGuid(), "test", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, Modified);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var preflightRows = changes.Select(c => new ExecutionPreflightRow(c.FileItemId,
            c.OriginalPath, c.EffectiveTargetPath, false, true,
            ImmutableArray.Create(changes.Single(other => Paths.Equals(other.OriginalPath,
                c.EffectiveTargetPath)).FileItemId), ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, preflightRows, ImmutableArray<AppError>.Empty, true);
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        var stage = Assert.Single(schedule.Steps.Where(s => s.Kind == LogicalRenameKind.StageInReservedSlot));
        var finish = Assert.Single(schedule.Steps.Where(s => s.Kind == LogicalRenameKind.FinalizeReservedSlot));
        var file = files.Single(f => f.Descriptor.FileItemId == stage.FileItemId);
        var candidate = new PhysicalStagingCandidate(stage.TemporarySlotId!.Value, stage.FileItemId,
            stage.SourcePath!, Path.Combine(Root, ".srs-stage-0123456789abcdef0123456789abcdef.tmp"),
            file.Descriptor.FileSystemIdentity!, stage.Sequence, finish.Sequence);
        var candidates = ImmutableArray.Create(candidate);
        var plan = new ReadOnlyPhysicalStagingPlan(digest, schedule.ScheduleDigest,
            PhysicalStagingCandidateDigest.Calculate(digest, schedule.ScheduleDigest, candidates),
            candidates, ImmutableArray<AppError>.Empty, true);
        return new FixtureData(Guid.NewGuid(), Guid.NewGuid(), snapshot, preview, preflight,
            schedule, candidate, plan);
    }

    private static WindowsIdentityObservation Present(WindowsFileIdentity id) =>
        new(WindowsIdentityStatus.Present, id, SizeBytes: 100, LastWriteUtc: Modified);

    private static FakeReader ReaderFor(FixtureData f, int verified)
    {
        var values = new Dictionary<string, WindowsIdentityObservation>(Paths);
        foreach (var change in f.Preview.Changes)
        {
            values[change.OriginalPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
            values[change.EffectiveTargetPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
        }
        values[f.Candidate.ProposedTemporaryPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
        foreach (var file in f.Snapshot.Files)
            values[file.Descriptor.FullPath] = Present(new WindowsFileIdentity(1,
                file.Descriptor.FileSystemIdentity![17..]));
        foreach (var step in f.Schedule.Steps.Take(verified))
        {
            var from = step.Kind == LogicalRenameKind.FinalizeReservedSlot
                ? f.Candidate.ProposedTemporaryPath : step.SourcePath!;
            var to = step.Kind == LogicalRenameKind.StageInReservedSlot
                ? f.Candidate.ProposedTemporaryPath : step.TargetPath!;
            values[to] = values[from];
            values[from] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
        }
        return new FakeReader(values);
    }

    private sealed record FixtureData(Guid OperationId, Guid IntentId, WorkspaceSnapshot Snapshot,
        ValidatedPreview Preview, ExecutionPreflightResult Preflight, ReadOnlyRenameSchedule Schedule,
        PhysicalStagingCandidate Candidate, ReadOnlyPhysicalStagingPlan Plan);

    private sealed class FakeInspector(ExecutionEvidenceAssessment result) : IReadOnlyExecutionStateInspector
    {
        public Task<ExecutionEvidenceAssessment> InspectAsync(Guid operationId, CancellationToken ct)
            => Task.FromResult(result);
    }
    private sealed class FakeIntent(DurableStagingIntentInspection result) : IDurableStagingIntentService
    {
        public Task<DurableStagingIntentInspection> RecordAsync(ReadOnlyPhysicalStagingPlan plan, CancellationToken ct)
            => throw new NotSupportedException();
        public Task<DurableStagingIntentInspection> InspectAsync(Guid intentId, CancellationToken ct)
            => Task.FromResult(result);
    }
    private sealed class FakeReader(Dictionary<string, WindowsIdentityObservation> values) : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Values => values;
        public Dictionary<string, int> Calls { get; } = new(Paths);
        public Func<string, WindowsIdentityObservation?>? SecondOverride { get; set; }
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            Calls.TryGetValue(path, out var previous);
            Calls[path] = previous + 1;
            if (previous > 0 && SecondOverride?.Invoke(path) is { } other)
                return ValueTask.FromResult(other);
            if (Values.TryGetValue(path, out var found)) return ValueTask.FromResult(found);
            if (path.EndsWith(".txt", StringComparison.OrdinalIgnoreCase) ||
                path.Contains(".srs-stage-", StringComparison.Ordinal))
                return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Missing));
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Present,
                new WindowsFileIdentity(1, new string('E', 32)), IsDirectory: true));
        }
    }
}
