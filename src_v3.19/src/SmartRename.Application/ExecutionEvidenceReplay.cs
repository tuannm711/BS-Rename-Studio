using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>
/// v2 read-only journal protocol replay. No File, Directory, Win32 or journal writes.
/// The journal's hash chain is separately verified by IOperationJournalReader.
/// Any uncertainty is fail-closed: NEVER infer that a filesystem rename happened.
/// </summary>
public static class ExecutionEvidenceReplay
{
    public const int ProtocolVersion = 2;
    private const int MaxSteps = 10_000;

    public static ExecutionEvidenceAssessment Replay(Guid operationId,
        IReadOnlyList<OperationJournalEvent> events)
    {
        ArgumentNullException.ThrowIfNull(events);
        var problems = ImmutableArray.CreateBuilder<string>();
        if (operationId == Guid.Empty) return Invalid("Empty operation identifier.");
        if (events.Count == 0)
            return Assessment(ExecutionEvidenceDisposition.NoJournal, 0, null, Array.Empty<ExecutionEvidenceStep>());

        var head = events[0];
        if (head.OperationId != operationId || head.Sequence != 1)
            return Invalid("Invalid first event identity or sequence.");
        if (head.EventType != "PlanPrepared")
            return Assessment(ExecutionEvidenceDisposition.UnsupportedProtocol, 0, null,
                Array.Empty<ExecutionEvidenceStep>(), "No v2 PlanPrepared event; legacy/review journal is not execution evidence.");

        if (!TryReadPayload(head.EventJson, out var first) ||
            first.Version != ProtocolVersion || !ValidDigest(first.ScheduleDigest) ||
            first.StepCount is null or < 1 or > MaxSteps || first.StepIndex is not null)
            return Assessment(ExecutionEvidenceDisposition.UnsupportedProtocol, 0, null,
                Array.Empty<ExecutionEvidenceStep>(), "PlanPrepared is not a valid v2 protocol header.");

        var digest = first.ScheduleDigest!;
        var count = first.StepCount!.Value;
        var phases = new ExecutionEvidenceStepPhase[count];
        bool interrupted = false, failed = false, completed = false;
        bool wasRecoveryInspected = false;
        long expectedSequence = 1;
        foreach (var ev in events.Skip(1))
        {
            expectedSequence++;
            if (ev.OperationId != operationId || ev.Sequence != expectedSequence)
            {
                problems.Add("Noncontiguous event sequence or inconsistent operation identifier.");
                break;
            }
            if (!TryReadPayload(ev.EventJson, out var data) ||
                data.Version != ProtocolVersion || data.ScheduleDigest != digest ||
                data.StepCount is not null)
            {
                problems.Add($"Invalid protocol payload at journal sequence {expectedSequence}.");
                break;
            }
            if (completed)
            {
                problems.Add("Event appended after OperationCompleted.");
                break;
            }
            if (ev.EventType == "RecoveryInspected")
            {
                if ((!interrupted && !failed) || data.StepIndex is not null)
                    problems.Add("Recovery inspection must follow a failed/interrupted operation.");
                else wasRecoveryInspected = true;
                if (problems.Count > 0) break;
                continue;
            }
            if (ev.EventType == "OperationInterrupted" && !interrupted)
            {
                if (data.StepIndex is not null) problems.Add("Unexpected step index on interruption.");
                else interrupted = true;
                if (problems.Count > 0) break;
                continue;
            }
            if (interrupted || failed)
            {
                problems.Add("Cannot resume step events after interruption or failure via replay.");
                break;
            }
            if (ev.EventType == "OperationCompleted")
            {
                if (data.StepIndex is not null || phases.Any(p => p != ExecutionEvidenceStepPhase.Verified))
                    problems.Add("OperationCompleted requires all steps previously verified.");
                else completed = true;
                if (problems.Count > 0) break;
                continue;
            }
            if (!IsStepEvent(ev.EventType) || data.StepIndex is null ||
                data.StepIndex < 1 || data.StepIndex > count)
            {
                problems.Add($"Unexpected event type or step index at sequence {expectedSequence}.");
                break;
            }
            var index = data.StepIndex.Value - 1;
            if (phases.Take(index).Any(p => p != ExecutionEvidenceStepPhase.Verified) ||
                phases.Skip(index + 1).Any(p => p != ExecutionEvidenceStepPhase.Pending))
            {
                problems.Add("Out-of-order step event; previous step not verified.");
                break;
            }
            var old = phases[index];
            ExecutionEvidenceStepPhase? next = ev.EventType switch
            {
                "StepIntent" when old == ExecutionEvidenceStepPhase.Pending => ExecutionEvidenceStepPhase.IntentRecorded,
                "StepStarted" when old == ExecutionEvidenceStepPhase.IntentRecorded => ExecutionEvidenceStepPhase.Started,
                "StepApplied" when old == ExecutionEvidenceStepPhase.Started => ExecutionEvidenceStepPhase.Applied,
                "StepVerified" when old == ExecutionEvidenceStepPhase.Applied => ExecutionEvidenceStepPhase.Verified,
                "StepFailed" when old is ExecutionEvidenceStepPhase.Started or ExecutionEvidenceStepPhase.Applied => ExecutionEvidenceStepPhase.Failed,
                _ => null
            };
            if (next is null)
            {
                problems.Add($"Illegal transition {old} -> {ev.EventType} for step {index + 1}.");
                break;
            }
            phases[index] = next.Value;
            if (next == ExecutionEvidenceStepPhase.Failed) failed = true;
        }

        var steps = phases.Select((p, i) => new ExecutionEvidenceStep(i + 1, p)).ToArray();
        if (problems.Count > 0) return Assessment(ExecutionEvidenceDisposition.InvalidJournal, count, digest,
            steps, problems.ToArray());
        if (completed) return Assessment(ExecutionEvidenceDisposition.CompletionRecorded, count, digest, steps);
        if (interrupted) return Assessment(ExecutionEvidenceDisposition.InterruptedNeedsInspection, count, digest, steps);
        if (failed) return Assessment(ExecutionEvidenceDisposition.FailedNeedsInspection, count, digest, steps);
        // RecoveryInspected is deliberately not treated as proof of recovery.
        _ = wasRecoveryInspected;
        if (phases.All(p => p == ExecutionEvidenceStepPhase.Verified))
            return Assessment(ExecutionEvidenceDisposition.AllStepsVerifiedNotCompleted, count, digest, steps);
        var current = phases.First(p => p != ExecutionEvidenceStepPhase.Verified);
        return Assessment(current switch
        {
            ExecutionEvidenceStepPhase.Pending when phases.All(p => p == ExecutionEvidenceStepPhase.Pending) => ExecutionEvidenceDisposition.PreparedOnly,
            ExecutionEvidenceStepPhase.Pending => ExecutionEvidenceDisposition.StepVerifiedAwaitingNext,
            ExecutionEvidenceStepPhase.IntentRecorded => ExecutionEvidenceDisposition.IntentRecorded,
            ExecutionEvidenceStepPhase.Started => ExecutionEvidenceDisposition.NeedsDiskInspectionAfterStart,
            ExecutionEvidenceStepPhase.Applied => ExecutionEvidenceDisposition.NeedsDiskInspectionAfterApply,
            _ => ExecutionEvidenceDisposition.InvalidJournal
        }, count, digest, steps);

        ExecutionEvidenceAssessment Invalid(string message) => Assessment(
            ExecutionEvidenceDisposition.InvalidJournal, 0, null, Array.Empty<ExecutionEvidenceStep>(), message);
        ExecutionEvidenceAssessment Assessment(ExecutionEvidenceDisposition disposition, int steps,
            string? schedule, IReadOnlyList<ExecutionEvidenceStep> state, params string[] issues)
            => new(operationId, disposition, steps, schedule, state.ToImmutableArray(), issues.ToImmutableArray());
    }

    private static bool IsStepEvent(string type) => type is
        "StepIntent" or "StepStarted" or "StepApplied" or "StepVerified" or "StepFailed";

    private static bool ValidDigest(string? digest) => digest is { Length: 64 } &&
        digest.All(ch => ch is >= '0' and <= '9' or >= 'A' and <= 'F');

    private sealed record Payload(int? Version, string? ScheduleDigest, int? StepCount, int? StepIndex);
    private static bool TryReadPayload(string json, out Payload payload)
    {
        payload = new(null, null, null, null);
        try
        {
            using var doc = JsonDocument.Parse(json, new JsonDocumentOptions { MaxDepth = 12 });
            var obj = doc.RootElement;
            if (obj.ValueKind != JsonValueKind.Object) return false;
            if (!obj.TryGetProperty("ProtocolVersion", out var version) || !version.TryGetInt32(out var v) ||
                !obj.TryGetProperty("ScheduleDigest", out var digest) || digest.ValueKind != JsonValueKind.String)
                return false;
            int? count = null, step = null;
            if (obj.TryGetProperty("StepCount", out var c))
            {
                if (!c.TryGetInt32(out var n)) return false;
                count = n;
            }
            if (obj.TryGetProperty("StepIndex", out var s))
            {
                if (!s.TryGetInt32(out var n)) return false;
                step = n;
            }
            payload = new(v, digest.GetString(), count, step);
            return true;
        }
        catch (Exception ex) when (ex is JsonException or InvalidOperationException or FormatException)
        {
            return false;
        }
    }
}

/// <summary>
/// Read-only and fail-closed inspection after a restart. Journal hash integrity is
/// independently checked before protocol replay. Results MUST NOT trigger writes.
/// </summary>
public sealed class ReadOnlyExecutionStateInspector : IReadOnlyExecutionStateInspector
{
    private readonly IOperationJournalReader _reader;
    public ReadOnlyExecutionStateInspector(IOperationJournalReader reader)
        => _reader = reader ?? throw new ArgumentNullException(nameof(reader));

    public async Task<ExecutionEvidenceAssessment> InspectAsync(Guid operationId, CancellationToken cancellationToken)
    {
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID required.", nameof(operationId));
        var integrity = await _reader.VerifyAsync(operationId, cancellationToken).ConfigureAwait(false);
        if (!integrity.IsValid)
            return new(operationId, ExecutionEvidenceDisposition.InvalidJournal, 0, null,
                ImmutableArray<ExecutionEvidenceStep>.Empty,
                integrity.Problems.Add("Tampered or incomplete journal; manual inspection required."));
        try
        {
            var events = await _reader.ReadEventsAsync(operationId, cancellationToken).ConfigureAwait(false);
            return ExecutionEvidenceReplay.Replay(operationId, events);
        }
        catch (Exception ex) when (ex is InvalidDataException or JsonException or FormatException)
        {
            return new(operationId, ExecutionEvidenceDisposition.InvalidJournal, 0, null,
                ImmutableArray<ExecutionEvidenceStep>.Empty,
                ImmutableArray.Create("Journal became invalid during inspection; do not replay automatically."));
        }
    }
}
