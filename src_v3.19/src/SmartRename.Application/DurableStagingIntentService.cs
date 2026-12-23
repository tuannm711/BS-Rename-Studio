using System.Collections.Immutable;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>
/// v2.7: journals PHYSICAL STAGING INTENT ONLY; never creates a stage file, locks
/// a name, starts an execution, or automatically recovers anything. Each intent
/// has a fresh separate journal ID, avoiding collisions with the v2 execution replay.
/// If journaling stops before the seal event, inspection returns Incomplete.
/// </summary>
public sealed class DurableStagingIntentService : IDurableStagingIntentService
{
    private const int Version = 1;
    private const int MaximumEntries = 10_000;
    private readonly IOperationJournal _writer;
    private readonly IOperationJournalReader _reader;
    private static readonly StringComparer FileNames = StringComparer.OrdinalIgnoreCase;
    private static readonly JsonSerializerOptions JsonOptions = new() { PropertyNameCaseInsensitive = false };

    public sealed record Open(int ProtocolVersion, string PreviewDigest, string ScheduleDigest,
        string CandidateDigest, int EntryCount);
    public sealed record Entry(int ProtocolVersion, int Index, PhysicalStagingCandidate Candidate);
    public sealed record Seal(int ProtocolVersion, string CandidateDigest, int EntryCount);

    public DurableStagingIntentService(IOperationJournal writer, IOperationJournalReader reader)
    {
        _writer = writer ?? throw new ArgumentNullException(nameof(writer));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
    }

    public async Task<DurableStagingIntentInspection> RecordAsync(ReadOnlyPhysicalStagingPlan plan,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(plan);
        cancellationToken.ThrowIfCancellationRequested();
        if (!ValidPlan(plan)) throw new ArgumentException(
            "Unverified staging candidate inventory; refresh the read-only staging plan.", nameof(plan));

        // Never reuse the execution operation ID. If this process crashes at any append,
        // the hash-chained journal is observable but not sealed and cannot be consumed.
        var intentId = Guid.NewGuid();
        await _writer.AppendEventAsync(intentId, "PhysicalStageIntentOpened",
            JsonSerializer.Serialize(new Open(Version, plan.PreviewDigest, plan.ScheduleDigest,
                plan.CandidateDigest, plan.Candidates.Length)), cancellationToken).ConfigureAwait(false);
        for (var i = 0; i < plan.Candidates.Length; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            await _writer.AppendEventAsync(intentId, "PhysicalStageCandidateRecorded",
                JsonSerializer.Serialize(new Entry(Version, i + 1, plan.Candidates[i])),
                cancellationToken).ConfigureAwait(false);
        }
        await _writer.AppendEventAsync(intentId, "PhysicalStageIntentSealed",
            JsonSerializer.Serialize(new Seal(Version, plan.CandidateDigest, plan.Candidates.Length)),
            cancellationToken).ConfigureAwait(false);
        var inspection = await InspectAsync(intentId, cancellationToken).ConfigureAwait(false);
        if (inspection.Status != StagingIntentStatus.Sealed)
            throw new InvalidDataException("Staging intent journal was not verified after recording.");
        return inspection;
    }

    public async Task<DurableStagingIntentInspection> InspectAsync(Guid intentId,
        CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (intentId == Guid.Empty) return Fail(StagingIntentStatus.Invalid, "Intent ID is empty.");
        // Hash verification precedes parsing any persisted paths. The SHA chain detects
        // accidental corruption, not an adversary with write access to the database.
        var integrity = await _reader.VerifyAsync(intentId, cancellationToken).ConfigureAwait(false);
        if (!integrity.IsValid)
            return Fail(StagingIntentStatus.Invalid, "Operation journal failed integrity validation.");
        var events = await _reader.ReadEventsAsync(intentId, cancellationToken).ConfigureAwait(false);
        if (events.Count == 0) return Fail(StagingIntentStatus.Absent, "No staging-intent journal found.");
        if (events[0].EventType != "PhysicalStageIntentOpened" ||
            !TryParse<Open>(events[0].EventJson, out var start) || start is null ||
            start.ProtocolVersion != Version || !Digest(start.CandidateDigest) ||
            !Digest(start.PreviewDigest) || !Digest(start.ScheduleDigest) ||
            start.EntryCount is < 1 or > MaximumEntries)
            return Fail(StagingIntentStatus.Invalid, "Invalid staging-intent header.");

        var collected = ImmutableArray.CreateBuilder<PhysicalStagingCandidate>();
        var seen = new HashSet<Guid>();
        for (var i = 1; i < events.Count; i++)
        {
            var ev = events[i];
            if (ev.EventType == "PhysicalStageIntentSealed")
            {
                if (i != events.Count - 1 || !TryParse<Seal>(ev.EventJson, out var seal) ||
                    seal is null || seal.ProtocolVersion != Version ||
                    seal.EntryCount != start.EntryCount ||
                    seal.CandidateDigest != start.CandidateDigest ||
                    collected.Count != start.EntryCount)
                    return Fail(StagingIntentStatus.Invalid, "Malformed or premature intent seal.");
                var entries = collected.ToImmutable();
                if (!ValidEntries(entries) || !FileNamesEqualRecalculated(start, entries))
                    return Fail(StagingIntentStatus.Invalid, "Recorded staging entries do not match the sealed digest.");
                return new DurableStagingIntentInspection(intentId, StagingIntentStatus.Sealed,
                    start.CandidateDigest, entries, ImmutableArray<string>.Empty);
            }
            if (ev.EventType != "PhysicalStageCandidateRecorded" ||
                !TryParse<Entry>(ev.EventJson, out var item) || item is null ||
                item.ProtocolVersion != Version || item.Index != collected.Count + 1 ||
                item.Candidate is null || !seen.Add(item.Candidate.SlotId) ||
                collected.Count >= start.EntryCount || !ValidEntry(item.Candidate))
                return Fail(StagingIntentStatus.Invalid, "Invalid or repeated staging intent entry.");
            collected.Add(item.Candidate);
        }
        // A crash before writing the final seal is not an authorization to resume.
        return new DurableStagingIntentInspection(intentId, StagingIntentStatus.Incomplete,
            start.CandidateDigest, collected.ToImmutable(),
            ImmutableArray.Create("Intent was interrupted before the durable seal; no file mutation can be inferred."));

        DurableStagingIntentInspection Fail(StagingIntentStatus status, string reason) =>
            new(intentId, status, null, ImmutableArray<PhysicalStagingCandidate>.Empty,
                ImmutableArray.Create(reason));
    }

    private static bool FileNamesEqualRecalculated(Open start,
        ImmutableArray<PhysicalStagingCandidate> entries) =>
        string.Equals(PhysicalStagingCandidateDigest.Calculate(start.PreviewDigest,
            start.ScheduleDigest, entries), start.CandidateDigest, StringComparison.Ordinal);

    private static bool ValidPlan(ReadOnlyPhysicalStagingPlan plan) => plan.IsValid &&
        plan.Issues.IsEmpty && Digest(plan.PreviewDigest) && Digest(plan.ScheduleDigest) &&
        Digest(plan.CandidateDigest) && plan.Candidates is { IsDefault: false, IsEmpty: false } &&
        plan.Candidates.Length <= MaximumEntries && ValidEntries(plan.Candidates) &&
        string.Equals(PhysicalStagingCandidateDigest.Calculate(plan.PreviewDigest,
            plan.ScheduleDigest, plan.Candidates), plan.CandidateDigest, StringComparison.Ordinal);

    private static bool ValidEntries(ImmutableArray<PhysicalStagingCandidate> entries)
    {
        var slots = new HashSet<Guid>();
        var targets = new HashSet<string>(FileNames);
        return entries.All(e => ValidEntry(e) && slots.Add(e.SlotId) &&
            targets.Add(e.ProposedTemporaryPath));
    }

    private static bool ValidEntry(PhysicalStagingCandidate e)
    {
        if (e.SlotId == Guid.Empty || e.FileItemId == Guid.Empty ||
            e.StageStepSequence < 1 || e.FinalizeStepSequence <= e.StageStepSequence ||
            e.ExpectedSourceIdentity is not { Length: 49 } ||
            e.ExpectedSourceIdentity[16] != ':' ||
            e.ExpectedSourceIdentity.Where((_, i) => i != 16)
                .Any(c => c is not (>= '0' and <= '9' or >= 'A' and <= 'F')) ||
            string.IsNullOrWhiteSpace(e.SourcePath) ||
            string.IsNullOrWhiteSpace(e.ProposedTemporaryPath) ||
            e.ProposedTemporaryPath.Length > 240)
            return false;
        try
        {
            if (!Path.IsPathFullyQualified(e.SourcePath) ||
                !Path.IsPathFullyQualified(e.ProposedTemporaryPath) ||
                !string.Equals(e.SourcePath, Path.GetFullPath(e.SourcePath), StringComparison.Ordinal) ||
                !string.Equals(e.ProposedTemporaryPath, Path.GetFullPath(e.ProposedTemporaryPath), StringComparison.Ordinal) ||
                !FileNames.Equals(Path.GetDirectoryName(e.SourcePath),
                    Path.GetDirectoryName(e.ProposedTemporaryPath))) return false;
            var name = Path.GetFileName(e.ProposedTemporaryPath);
            if (!name.StartsWith(".srs-stage-", StringComparison.Ordinal) ||
                !name.EndsWith(".tmp", StringComparison.Ordinal) || name.Length != 47)
                return false;
            var token = name.Substring(11, 32);
            return token.All(c => c is >= '0' and <= '9' or >= 'a' and <= 'f') &&
                !FileNames.Equals(e.SourcePath, e.ProposedTemporaryPath);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool Digest(string? value) => value is { Length: 64 } &&
        value.All(c => c is >= '0' and <= '9' or >= 'A' and <= 'F');

    private static bool TryParse<T>(string json, out T? value) where T : class
    {
        try
        {
            value = JsonSerializer.Deserialize<T>(json, JsonOptions);
            return value is not null;
        }
        catch (Exception ex) when (ex is JsonException or NotSupportedException or ArgumentException)
        { value = null; return false; }
    }
}
