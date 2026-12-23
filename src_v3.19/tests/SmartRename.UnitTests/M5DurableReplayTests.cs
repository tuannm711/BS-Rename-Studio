using System.Text.Json;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5DurableReplayTests
{
    private const string Digest = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    private static string Payload(int? step = null, int? total = null, string? digest = null)
    {
        var d = new Dictionary<string, object> {
            ["ProtocolVersion"] = 2, ["ScheduleDigest"] = digest ?? Digest
        };
        if (total.HasValue) d["StepCount"] = total.Value;
        if (step.HasValue) d["StepIndex"] = step.Value;
        return JsonSerializer.Serialize(d);
    }

    private static ExecutionEvidenceAssessment Replay(params (string type, string json)[] raw)
    {
        var id = Guid.NewGuid();
        var events = raw.Select((x, index) => new OperationJournalEvent(id, index + 1,
            x.type, x.json, DateTimeOffset.UtcNow, "unused", "unused")).ToArray();
        return ExecutionEvidenceReplay.Replay(id, events);
    }

    [Fact]
    public void PlanIsOnlyReadOnlyEvidence()
    {
        var state = Replay(("PlanPrepared", Payload(total: 2)));
        Assert.Equal(ExecutionEvidenceDisposition.PreparedOnly, state.Disposition);
        Assert.False(state.CanAutomaticallyResume);
        Assert.False(state.CanAutomaticallyUndo);
        Assert.Equal(2, state.ExpectedSteps);
    }

    [Fact]
    public void IntentCanBeReplayedButStartCannotBeAssumedSafe()
    {
        var intent = Replay(("PlanPrepared", Payload(total: 1)),
            ("StepIntent", Payload(step: 1)));
        Assert.Equal(ExecutionEvidenceDisposition.IntentRecorded, intent.Disposition);
        var uncertain = Replay(("PlanPrepared", Payload(total: 1)),
            ("StepIntent", Payload(step: 1)), ("StepStarted", Payload(step: 1)));
        Assert.Equal(ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart, uncertain.Disposition);
    }

    [Fact]
    public void AppliedWithoutVerifiedRequiresDiskInspection()
    {
        var state = Replay(("PlanPrepared", Payload(total: 1)),
            ("StepIntent", Payload(step: 1)), ("StepStarted", Payload(step: 1)),
            ("StepApplied", Payload(step: 1)));
        Assert.Equal(ExecutionEvidenceDisposition.NeedsDiskInspectionAfterApply, state.Disposition);
    }

    [Fact]
    public void CompletedRequiresEveryStepVerifiedAndTerminal()
    {
        var steps = new List<(string, string)> { ("PlanPrepared", Payload(total: 2)) };
        for (var i = 1; i <= 2; i++)
            foreach (var name in new[] { "StepIntent", "StepStarted", "StepApplied", "StepVerified" })
                steps.Add((name, Payload(step: i)));
        Assert.Equal(ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted,
            Replay(steps.ToArray()).Disposition);
        steps.Add(("OperationCompleted", Payload()));
        Assert.Equal(ExecutionEvidenceDisposition.CompletionRecorded, Replay(steps.ToArray()).Disposition);
        steps.Add(("StepIntent", Payload(step: 1)));
        Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal, Replay(steps.ToArray()).Disposition);
    }

    [Fact]
    public void OutOfOrderDuplicateOrMismatchedScheduleIsInvalid()
    {
        Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal,
            Replay(("PlanPrepared", Payload(total: 2)), ("StepApplied", Payload(step: 1))).Disposition);
        Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal,
            Replay(("PlanPrepared", Payload(total: 2)), ("StepIntent", Payload(step: 2))).Disposition);
        Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal,
            Replay(("PlanPrepared", Payload(total: 1)), ("StepIntent", Payload(step: 1)),
                ("StepIntent", Payload(step: 1))).Disposition);
        Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal,
            Replay(("PlanPrepared", Payload(total: 1)),
                ("StepIntent", Payload(step: 1, digest: new string('B', 64)))).Disposition);
    }

    [Fact]
    public void LegacyOrUnknownVersionNeverInterpretedAsReady()
    {
        Assert.Equal(ExecutionEvidenceDisposition.UnsupportedProtocol,
            Replay(("ReviewAcknowledged", "{}" )).Disposition);
        Assert.Equal(ExecutionEvidenceDisposition.UnsupportedProtocol,
            Replay(("PlanPrepared", "{}" )).Disposition);
    }

    [Fact]
    public void FailedAndInterruptedNeverAutomaticallyResume()
    {
        var steps = new[] { ("PlanPrepared", Payload(total: 1)),
            ("StepIntent", Payload(step: 1)), ("StepStarted", Payload(step: 1)) };
        var failed = Replay(steps.Append(("StepFailed", Payload(step: 1))).ToArray());
        Assert.Equal(ExecutionEvidenceDisposition.FailedNeedsInspection, failed.Disposition);
        Assert.False(failed.CanAutomaticallyResume);
        var interrupted = Replay(steps.Append(("OperationInterrupted", Payload())).ToArray());
        Assert.Equal(ExecutionEvidenceDisposition.InterruptedNeedsInspection, interrupted.Disposition);
        var failureThenInterruption = Replay(steps
            .Append(("StepFailed", Payload(step: 1)))
            .Append(("OperationInterrupted", Payload())).ToArray());
        Assert.Equal(ExecutionEvidenceDisposition.InterruptedNeedsInspection,
            failureThenInterruption.Disposition);
    }

    [Fact]
    public void ReportsMalformedPlanRatherThanThrowing()
    {
        Assert.Equal(ExecutionEvidenceDisposition.UnsupportedProtocol,
            Replay(("PlanPrepared", Payload(total: 0))).Disposition);
        Assert.Equal(ExecutionEvidenceDisposition.UnsupportedProtocol,
            Replay(("PlanPrepared", "{invalid")).Disposition);
    }

    [Fact]
    public async Task SqliteJournalAfterRestartIsInspectedReadOnly()
    {
        var dir = Path.Combine(Path.GetTempPath(), "SRS-Replay-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(dir);
        try
        {
            var path = Path.Combine(dir, "operations.db");
            var id = Guid.NewGuid();
            var writer = new SqliteOperationJournal(path);
            await writer.AppendEventAsync(id, "PlanPrepared", Payload(total: 1), default);
            await writer.AppendEventAsync(id, "StepIntent", Payload(step: 1), default);
            await writer.AppendEventAsync(id, "StepStarted", Payload(step: 1), default);
            var inspector = new ReadOnlyExecutionStateInspector(new SqliteOperationJournal(path));
            var state = await inspector.InspectAsync(id, default);
            Assert.Equal(ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart, state.Disposition);
            Assert.False(state.CanAutomaticallyUndo);
        }
        finally { Directory.Delete(dir, recursive: true); }
    }

    [Fact]
    public async Task SqliteTamperCannotBeReplayed()
    {
        var dir = Path.Combine(Path.GetTempPath(), "SRS-Replay-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(dir);
        try
        {
            var path = Path.Combine(dir, "operations.db");
            var id = Guid.NewGuid();
            var journal = new SqliteOperationJournal(path);
            await journal.AppendEventAsync(id, "PlanPrepared", Payload(total: 1), default);
            await using (var connection = new Microsoft.Data.Sqlite.SqliteConnection($"Data Source={path}"))
            {
                await connection.OpenAsync();
                await using var cmd = connection.CreateCommand();
                cmd.CommandText = "UPDATE OperationEvents SET EventJson='{}' WHERE OperationId=$id";
                cmd.Parameters.AddWithValue("$id", id.ToString("D"));
                await cmd.ExecuteNonQueryAsync();
            }
            var state = await new ReadOnlyExecutionStateInspector(new SqliteOperationJournal(path))
                .InspectAsync(id, default);
            Assert.Equal(ExecutionEvidenceDisposition.InvalidJournal, state.Disposition);
        }
        finally { Directory.Delete(dir, recursive: true); }
    }
}
