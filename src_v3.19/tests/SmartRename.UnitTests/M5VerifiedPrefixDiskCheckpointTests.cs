using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5VerifiedPrefixDiskCheckpointTests
{
    private static readonly string Root = Path.GetFullPath(Path.Combine(Path.GetTempPath(),
        "SRS-M5-PrefixDiskCheckpoint"));
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase;
    private static readonly DateTimeOffset Modified = new(2025, 1, 1, 0, 0, 0, TimeSpan.Zero);

    [Fact]
    public async Task PreparedOnly_ObservesOriginalIdentityWithoutGrantingUndo()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        var report = await Inspect(f, reader, 0);
        Assert.True(report.MatchesAtObservationTime);
        Assert.Equal(0, report.VerifiedForwardSteps);
        Assert.Equal(2, report.Rows.Length);
        Assert.Equal(64, report.ObservationDigest!.Length);
        Assert.False(report.CanExecuteFileMutation);
        Assert.False(report.CanAutomaticallyUndo);
        Assert.False(report.CanAutomaticallyRecover);
        Assert.False(report.IsAtomicDiskSnapshot);
    }

    [Fact]
    public async Task VerifiedChainPrefix_MatchesBothMovedAndNotYetMovedFiles()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "C.txt"));
        Assert.All(f.Schedule.Steps, s => Assert.Equal(LogicalRenameKind.RenameDirect, s.Kind));
        var reader = ReaderFor(f, 1);
        var report = await Inspect(f, reader, 1);
        Assert.True(report.MatchesAtObservationTime);
        Assert.Equal(1, report.VerifiedForwardSteps);
        Assert.Equal(3, report.Rows.Length);
        Assert.All(report.Rows, row => Assert.True(row.AgreesWithExpectedState));
    }

    [Fact]
    public async Task ReplacedFileId_RefusesCheckpoint()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        reader.Values[Path.Combine(Root, "A.txt")] = Present(new WindowsFileIdentity(99,
            new string('F', 32)));
        var report = await Inspect(f, reader, 0);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Null(report.ObservationDigest);
        Assert.Contains(report.Issues, x => x.Contains("LOCATION_MISMATCH", StringComparison.Ordinal));
    }

    [Fact]
    public async Task UnrelatedOccupantAtTarget_RefusesCheckpoint()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        reader.Values[Path.Combine(Root, "B.txt")] = Present(new WindowsFileIdentity(1,
            new string('F', 32)));
        Assert.False((await Inspect(f, reader, 0)).MatchesAtObservationTime);
    }

    [Fact]
    public async Task ParentBecomesReparsePoint_RefusesCheckpoint()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        reader.Values[Root] = new WindowsIdentityObservation(WindowsIdentityStatus.Present,
            new WindowsFileIdentity(1, new string('F', 32)), IsDirectory: true, IsReparsePoint: true);
        var report = await Inspect(f, reader, 0);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Contains(report.Issues, x => x.Contains("PARENT_UNSAFE", StringComparison.Ordinal));
    }

    [Fact]
    public async Task ChangingObservationBetweenPasses_RefusesCheckpoint()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        reader.SecondOverride = path => Paths.Equals(path, Path.Combine(Root, "A.txt"))
            ? new WindowsIdentityObservation(WindowsIdentityStatus.Missing) : null;
        var report = await Inspect(f, reader, 0);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Null(report.ObservationDigest);
    }

    [Fact]
    public async Task VerifiedPhysicalStagingCannotBeReconstructedFromSymbolicSlot()
    {
        var f = Fixture(("A.txt", "B.txt"), ("B.txt", "A.txt"));
        Assert.Equal(LogicalRenameKind.StageInReservedSlot, f.Schedule.Steps[0].Kind);
        var reader = ReaderFor(f, 0);
        var report = await Inspect(f, reader, 1);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Empty(report.Rows);
        Assert.Contains("M5_CHECKPOINT_PHYSICAL_STAGE_UNBOUND", report.Issues);
        Assert.Empty(reader.Calls);
    }

    [Fact]
    public async Task JournalWithUncertainStepCannotAttestCheckpoint()
    {
        var f = Fixture(("A.txt", "B.txt"));
        var reader = ReaderFor(f, 0);
        var e = Evidence(f, 0) with
        {
            Disposition = ExecutionEvidenceDisposition.InterruptedNeedsInspection,
            Steps = ImmutableArray.Create(new ExecutionEvidenceStep(1, ExecutionEvidenceStepPhase.Applied))
        };
        var report = await Inspect(f, reader, 0, e);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Empty(reader.Calls);
    }

    [Fact]
    public async Task DuplicateBaselineIdentityCannotPass()
    {
        var f = Fixture(("A.txt", "C.txt"), ("B.txt", "D.txt"));
        var other = f.Snapshot.Files[1];
        var duplicate = f.Snapshot with { Files = f.Snapshot.Files.SetItem(1,
            other with { Descriptor = other.Descriptor with
            { FileSystemIdentity = f.Snapshot.Files[0].Descriptor.FileSystemIdentity } }) };
        var reader = ReaderFor(f, 0);
        var inspector = new FakeInspector(Evidence(f, 0));
        var service = new ReadOnlyVerifiedPrefixDiskCheckpointService(inspector, reader);
        var report = await service.InspectAsync(f.OperationId, duplicate,
            f.Preview, f.Preflight, f.Schedule, CancellationToken.None);
        Assert.False(report.MatchesAtObservationTime);
        Assert.Empty(reader.Calls);
    }

    private static async Task<VerifiedPrefixDiskCheckpointReport> Inspect(FixtureData f,
        FakeReader reader, int verified, ExecutionEvidenceAssessment? overrideEvidence = null)
    {
        var inspector = new FakeInspector(overrideEvidence ?? Evidence(f, verified));
        return await new ReadOnlyVerifiedPrefixDiskCheckpointService(inspector, reader).InspectAsync(
            f.OperationId, f.Snapshot, f.Preview, f.Preflight, f.Schedule, CancellationToken.None);
    }

    private static ExecutionEvidenceAssessment Evidence(FixtureData f, int verified)
    {
        var states = Enumerable.Range(1, f.Schedule.Steps.Length)
            .Select(i => new ExecutionEvidenceStep(i, i <= verified ?
                ExecutionEvidenceStepPhase.Verified : ExecutionEvidenceStepPhase.Pending)).ToImmutableArray();
        var phase = verified == 0 ? ExecutionEvidenceDisposition.PreparedOnly :
            verified == states.Length ? ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted :
            ExecutionEvidenceDisposition.StepVerifiedAwaitingNext;
        return new ExecutionEvidenceAssessment(f.OperationId, phase, states.Length,
            f.Schedule.ScheduleDigest, states, ImmutableArray<string>.Empty);
    }

    private static WindowsIdentityObservation Present(WindowsFileIdentity id) =>
        new(WindowsIdentityStatus.Present, id, SizeBytes: 100, LastWriteUtc: Modified);

    private static FakeReader ReaderFor(FixtureData fixture, int verified)
    {
        var values = new Dictionary<string, WindowsIdentityObservation>(Paths);
        var identities = fixture.Snapshot.Files.ToDictionary(f => f.Descriptor.FileItemId,
            f => new WindowsFileIdentity(1, f.Descriptor.FileSystemIdentity![17..]));
        foreach (var c in fixture.Preview.Changes)
        {
            values[c.OriginalPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
            values[c.EffectiveTargetPath] = new WindowsIdentityObservation(WindowsIdentityStatus.Missing);
        }
        foreach (var c in fixture.Preview.Changes) values[c.OriginalPath] = Present(identities[c.FileItemId]);
        foreach (var step in fixture.Schedule.Steps.Take(verified))
        {
            if (step.Kind != LogicalRenameKind.RenameDirect) break;
            values.Remove(step.SourcePath!);
            values[step.TargetPath!] = Present(identities[step.FileItemId]);
        }
        return new FakeReader(values);
    }

    private static FixtureData Fixture(params (string Old, string Target)[] renames)
    {
        var files = renames.Select((r, i) => new FileEntry(new FileDescriptor(Guid.NewGuid(),
            Path.Combine(Root, r.Old), false, 100, Modified,
            $"{1UL:X16}:{(i+1):X32}"), Root, r.Old, false)).ToImmutableArray();
        var changes = renames.Select((r, i) => new PreviewChange(files[i].Descriptor.FileItemId,
            files[i].Descriptor.FullPath, Path.Combine(Root, r.Target),
            Path.Combine(Root, r.Target), PreviewState.Valid, false,
            ImmutableArray<PreviewRuleTrace>.Empty, ImmutableArray<AppError>.Empty)).ToImmutableArray();
        var snapshot = new WorkspaceSnapshot("fixture", Guid.NewGuid(), files,
            new RuleSetDefinition(1, Guid.NewGuid(), "test", ImmutableArray<RuleDefinition>.Empty,
                ImmutableArray<RuleSortDefinition>.Empty), "registry-v1", null, Modified);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, changes);
        var preview = new ValidatedPreview(digest, changes,
            new ValidationSummary(true, ImmutableArray<AppError>.Empty));
        var sources = changes.ToDictionary(c => c.OriginalPath, c => c.FileItemId, Paths);
        var rows = changes.Select(c =>
        {
            var unchanged = string.Equals(c.OriginalPath, c.EffectiveTargetPath, StringComparison.Ordinal);
            var dependency = sources.TryGetValue(c.EffectiveTargetPath, out var id) && id != c.FileItemId
                ? ImmutableArray.Create(id) : ImmutableArray<Guid>.Empty;
            var staged = !unchanged && (Paths.Equals(c.OriginalPath, c.EffectiveTargetPath) ||
                dependency.Length > 0);
            return new ExecutionPreflightRow(c.FileItemId, c.OriginalPath, c.EffectiveTargetPath,
                unchanged, staged, dependency, ImmutableArray<AppError>.Empty);
        }).ToImmutableArray();
        var preflight = new ExecutionPreflightResult(digest, rows, ImmutableArray<AppError>.Empty, true);
        var schedule = new ReadOnlyRenameScheduleService().Build(snapshot, preview, preflight);
        Assert.True(schedule.IsValid);
        return new FixtureData(Guid.NewGuid(), snapshot, preview, preflight, schedule);
    }

    private sealed record FixtureData(Guid OperationId, WorkspaceSnapshot Snapshot,
        ValidatedPreview Preview, ExecutionPreflightResult Preflight, ReadOnlyRenameSchedule Schedule);

    private sealed class FakeInspector(ExecutionEvidenceAssessment response) : IReadOnlyExecutionStateInspector
    {
        public Task<ExecutionEvidenceAssessment> InspectAsync(Guid id, CancellationToken ct)
            => Task.FromResult(response);
    }

    private sealed class FakeReader : IWindowsFileIdentityReader
    {
        public Dictionary<string, WindowsIdentityObservation> Values { get; }
        public Dictionary<string, int> Calls { get; } = new(Paths);
        public Func<string, WindowsIdentityObservation?>? SecondOverride { get; set; }
        public FakeReader(Dictionary<string, WindowsIdentityObservation> values) => Values = values;
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            Calls.TryGetValue(path, out var previous);
            Calls[path] = previous + 1;
            if (previous > 0 && SecondOverride?.Invoke(path) is { } changed)
                return ValueTask.FromResult(changed);
            if (Values.TryGetValue(path, out var found)) return ValueTask.FromResult(found);
            // Any unregistered path is only an ancestor of the fixture files.
            if (!path.EndsWith(".txt", StringComparison.OrdinalIgnoreCase))
                return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Present,
                    new WindowsFileIdentity(1, new string('E', 32)), IsDirectory: true));
            return ValueTask.FromResult(new WindowsIdentityObservation(WindowsIdentityStatus.Missing));
        }
    }
}
