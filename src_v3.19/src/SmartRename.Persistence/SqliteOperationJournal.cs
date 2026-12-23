using System.Collections.Immutable;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using Microsoft.Data.Sqlite;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Persistence;

/// <summary>
/// Append-only local SQLite evidence for an operation. It NEVER modifies source files,
/// grants approval, decides recovery, or implies that a filesystem step occurred.
/// Separate from workspace.db: journal schema upgrades cannot alter workspace data.
/// </summary>
public sealed class SqliteOperationJournal : IOperationJournal, IOperationJournalReader
{
    private const int SchemaVersion = 1;
    private const int MaxPayloadBytes = 65536;
    private const string GenesisDigest = "GENESIS";
    private static readonly HashSet<string> AllowedTypes = new(StringComparer.Ordinal)
    {
        "PlanPrepared", "PreflightObserved", "ReviewAcknowledged", "ApprovalRecorded", "StepIntent",
        "StepStarted", "StepApplied", "StepVerified", "StepFailed",
        "OperationInterrupted", "OperationCompleted", "RecoveryInspected",
        "RecoveryApproved", "RecoveryStepApplied", "RecoveryCompleted",
        "PhysicalStageIntentOpened", "PhysicalStageCandidateRecorded", "PhysicalStageIntentSealed"
    };

    private readonly string _connectionString;
    private readonly SemaphoreSlim _initialization = new(1, 1);
    private bool _initialized;

    public SqliteOperationJournal(string databasePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(databasePath);
        _connectionString = new SqliteConnectionStringBuilder
        {
            DataSource = Path.GetFullPath(databasePath),
            Mode = SqliteOpenMode.ReadWriteCreate,
            Pooling = false
        }.ToString();
    }

    public static string DefaultDatabasePath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SmartRenameStudio", "operations.db");

    public async Task InitializeAsync(CancellationToken cancellationToken)
    {
        await _initialization.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (_initialized) return;
            var databasePath = new SqliteConnectionStringBuilder(_connectionString).DataSource;
            Directory.CreateDirectory(Path.GetDirectoryName(databasePath)!);
            await using var connection = await OpenConnectionAsync(cancellationToken).ConfigureAwait(false);
            await using var command = connection.CreateCommand();
            command.CommandText = "PRAGMA user_version;";
            var version = Convert.ToInt32(
                await command.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false),
                CultureInfo.InvariantCulture);
            if (version != 0 && version != SchemaVersion)
                throw new NotSupportedException($"Operation journal schema {version} is not supported; no migration performed.");
            if (version == 0)
            {
                // Never assume an unversioned existing DB belongs to this application.
                await using var check = connection.CreateCommand();
                check.CommandText = "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%';";
                var tables = Convert.ToInt64(
                    await check.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false),
                    CultureInfo.InvariantCulture);
                if (tables != 0)
                    throw new InvalidDataException("Unversioned operation database contains existing tables; refusing ownership.");
                // Only change journal mode after proving this DB is empty and unowned.
                await SetWalAsync(connection, cancellationToken).ConfigureAwait(false);
                await using var tx = (SqliteTransaction)await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
                await using var setup = connection.CreateCommand();
                setup.Transaction = tx;
                setup.CommandText = """
                    CREATE TABLE OperationEvents (
                        OperationId TEXT NOT NULL,
                        Sequence INTEGER NOT NULL CHECK (Sequence > 0),
                        EventType TEXT NOT NULL,
                        EventJson TEXT NOT NULL,
                        RecordedAtUtc TEXT NOT NULL,
                        PreviousDigest TEXT NOT NULL,
                        Digest TEXT NOT NULL,
                        PRIMARY KEY (OperationId, Sequence)
                    );
                    CREATE TABLE OperationHeads (
                        OperationId TEXT PRIMARY KEY NOT NULL,
                        LastSequence INTEGER NOT NULL CHECK (LastSequence > 0),
                        LastDigest TEXT NOT NULL,
                        UpdatedAtUtc TEXT NOT NULL
                    );
                    PRAGMA user_version=1;
                    """;
                await setup.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false);
                await tx.CommitAsync(cancellationToken).ConfigureAwait(false);
            }
            else
            {
                await SetWalAsync(connection, cancellationToken).ConfigureAwait(false);
            }
            _initialized = true;
        }
        finally { _initialization.Release(); }
    }

    public async Task AppendEventAsync(Guid operationId, string eventType, string eventJson, CancellationToken cancellationToken)
    {
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID is required.", nameof(operationId));
        ValidateEvent(eventType, eventJson);
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenConnectionAsync(cancellationToken).ConfigureAwait(false);
        // Serialized SQLite writer lock: concurrent appenders cannot reuse the same sequence.
        await using var tx = (SqliteTransaction)await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var prior = await ReadFromConnectionAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
        var head = await ReadHeadAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
        var integrity = Audit(operationId, prior, head);
        if (!integrity.IsValid)
            throw new InvalidDataException("Operation journal failed integrity verification; append refused.");
        var sequence = (long)prior.Count + 1;
        var previousDigest = prior.Count == 0 ? GenesisDigest : prior[^1].Digest;
        var recorded = DateTimeOffset.UtcNow;
        var digest = ComputeDigest(operationId, sequence, eventType, eventJson, recorded, previousDigest);
        await using var insert = connection.CreateCommand();
        insert.Transaction = tx;
        insert.CommandText = """
            INSERT INTO OperationEvents(OperationId, Sequence, EventType, EventJson,
                RecordedAtUtc, PreviousDigest, Digest)
            VALUES ($id, $seq, $type, $json, $time, $prev, $digest);
            """;
        insert.Parameters.AddWithValue("$id", operationId.ToString("D"));
        insert.Parameters.AddWithValue("$seq", sequence);
        insert.Parameters.AddWithValue("$type", eventType);
        insert.Parameters.AddWithValue("$json", eventJson);
        insert.Parameters.AddWithValue("$time", recorded.ToString("O", CultureInfo.InvariantCulture));
        insert.Parameters.AddWithValue("$prev", previousDigest);
        insert.Parameters.AddWithValue("$digest", digest);
        await insert.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false);
        await using (var updateHead = connection.CreateCommand())
        {
            updateHead.Transaction = tx;
            updateHead.CommandText = sequence == 1
                ? "INSERT INTO OperationHeads(OperationId, LastSequence, LastDigest, UpdatedAtUtc) VALUES ($id,$seq,$digest,$time);"
                : "UPDATE OperationHeads SET LastSequence=$seq, LastDigest=$digest, UpdatedAtUtc=$time WHERE OperationId=$id AND LastSequence=$prior AND LastDigest=$prev;";
            updateHead.Parameters.AddWithValue("$id", operationId.ToString("D"));
            updateHead.Parameters.AddWithValue("$seq", sequence);
            updateHead.Parameters.AddWithValue("$digest", digest);
            updateHead.Parameters.AddWithValue("$time", recorded.ToString("O", CultureInfo.InvariantCulture));
            if (sequence != 1)
            {
                updateHead.Parameters.AddWithValue("$prior", sequence - 1);
                updateHead.Parameters.AddWithValue("$prev", previousDigest);
            }
            if (await updateHead.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false) != 1)
                throw new InvalidDataException("Journal head changed during append; rollback required.");
        }
        // SQLite WAL + FULL synchronous is the durability boundary for evidence, not filesystem changes.
        await tx.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    public async Task<IReadOnlyList<OperationJournalEvent>> ReadEventsAsync(Guid operationId, CancellationToken cancellationToken)
    {
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID is required.", nameof(operationId));
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenConnectionAsync(cancellationToken).ConfigureAwait(false);
        await using var tx = (SqliteTransaction)await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var events = await ReadFromConnectionAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
        var head = await ReadHeadAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
        if (!Audit(operationId, events, head).IsValid)
            throw new InvalidDataException("Operation journal is damaged; replay refused.");
        await tx.CommitAsync(cancellationToken).ConfigureAwait(false);
        return events;
    }

    public async Task<OperationJournalIntegrity> VerifyAsync(Guid operationId, CancellationToken cancellationToken)
    {
        if (operationId == Guid.Empty) throw new ArgumentException("Operation ID is required.", nameof(operationId));
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenConnectionAsync(cancellationToken).ConfigureAwait(false);
        await using var tx = (SqliteTransaction)await connection.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            var events = await ReadFromConnectionAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
            var head = await ReadHeadAsync(connection, tx, operationId, cancellationToken).ConfigureAwait(false);
            var integrity = Audit(operationId, events, head);
            await tx.CommitAsync(cancellationToken).ConfigureAwait(false);
            return integrity;
        }
        catch (Exception ex) when (ex is FormatException or OverflowException or InvalidCastException)
        {
            // A malformed persisted timestamp/type must be reported as failed integrity,
            // not as an unhandled parsing error to the recovery interface.
            return new OperationJournalIntegrity(operationId, false, 0,
                ImmutableArray.Create("Malformed journal record; manual review required."));
        }
    }

    public async Task<IReadOnlyList<Guid>> ListOperationIdsAsync(CancellationToken cancellationToken)
    {
        await InitializeAsync(cancellationToken).ConfigureAwait(false);
        await using var connection = await OpenConnectionAsync(cancellationToken).ConfigureAwait(false);
        await using var command = connection.CreateCommand();
        command.CommandText = "SELECT DISTINCT OperationId FROM OperationEvents ORDER BY OperationId;";
        var ids = new List<Guid>();
        await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
        while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
            ids.Add(Guid.Parse(reader.GetString(0)));
        return ids;
    }

    private static async Task SetWalAsync(SqliteConnection connection, CancellationToken ct)
    {
        await using var command = connection.CreateCommand();
        command.CommandText = "PRAGMA journal_mode=WAL;";
        var mode = Convert.ToString(await command.ExecuteScalarAsync(ct).ConfigureAwait(false), CultureInfo.InvariantCulture);
        if (!StringComparer.OrdinalIgnoreCase.Equals(mode, "wal"))
            throw new InvalidDataException("Operation journal must use WAL mode.");
    }

    private async Task<SqliteConnection> OpenConnectionAsync(CancellationToken cancellationToken)
    {
        var connection = new SqliteConnection(_connectionString);
        try
        {
            await connection.OpenAsync(cancellationToken).ConfigureAwait(false);
            await using var pragma = connection.CreateCommand();
            pragma.CommandText = "PRAGMA busy_timeout=5000; PRAGMA synchronous=FULL;";
            await pragma.ExecuteNonQueryAsync(cancellationToken).ConfigureAwait(false);
            return connection;
        }
        catch { await connection.DisposeAsync().ConfigureAwait(false); throw; }
    }

    private static async Task<List<OperationJournalEvent>> ReadFromConnectionAsync(SqliteConnection connection,
        SqliteTransaction? tx, Guid operationId, CancellationToken cancellationToken)
    {
        await using var command = connection.CreateCommand();
        command.Transaction = tx;
        command.CommandText = """
            SELECT Sequence, EventType, EventJson, RecordedAtUtc, PreviousDigest, Digest
            FROM OperationEvents WHERE OperationId=$id ORDER BY Sequence;
            """;
        command.Parameters.AddWithValue("$id", operationId.ToString("D"));
        var events = new List<OperationJournalEvent>();
        await using var reader = await command.ExecuteReaderAsync(cancellationToken).ConfigureAwait(false);
        while (await reader.ReadAsync(cancellationToken).ConfigureAwait(false))
        {
            events.Add(new OperationJournalEvent(operationId, reader.GetInt64(0), reader.GetString(1),
                reader.GetString(2), DateTimeOffset.Parse(reader.GetString(3), CultureInfo.InvariantCulture,
                    DateTimeStyles.RoundtripKind), reader.GetString(4), reader.GetString(5)));
        }
        return events;
    }

    private static async Task<(long Sequence, string Digest)?> ReadHeadAsync(SqliteConnection connection,
        SqliteTransaction? tx, Guid operationId, CancellationToken ct)
    {
        await using var command = connection.CreateCommand();
        command.Transaction = tx;
        command.CommandText = "SELECT LastSequence, LastDigest FROM OperationHeads WHERE OperationId=$id;";
        command.Parameters.AddWithValue("$id", operationId.ToString("D"));
        await using var reader = await command.ExecuteReaderAsync(ct).ConfigureAwait(false);
        if (!await reader.ReadAsync(ct).ConfigureAwait(false)) return null;
        return (reader.GetInt64(0), reader.GetString(1));
    }

    private static OperationJournalIntegrity Audit(Guid operationId, IReadOnlyList<OperationJournalEvent> events,
        (long Sequence, string Digest)? head)
    {
        var errors = ImmutableArray.CreateBuilder<string>();
        var previous = GenesisDigest;
        var expectedSequence = 1L;
        if (events.Count == 0 && head is not null)
            errors.Add("Journal head exists but all events are missing.");
        if (events.Count > 0 && head is null)
            errors.Add("Journal events exist without durable head.");
        if (head is not null && head.Value.Sequence != events.Count)
            errors.Add("Journal tail was removed or head sequence is inconsistent.");
        if (head is not null && events.Count > 0 &&
            !StringComparer.Ordinal.Equals(head.Value.Digest, events[^1].Digest))
            errors.Add("Journal head digest does not match last event.");
        foreach (var item in events)
        {
            if (item.Sequence != expectedSequence)
                errors.Add($"Non-contiguous sequence at event {expectedSequence}.");
            if (!StringComparer.Ordinal.Equals(item.PreviousDigest, previous))
                errors.Add($"Broken previous digest at event {expectedSequence}.");
            if (!AllowedTypes.Contains(item.EventType))
                errors.Add($"Unknown event type at event {expectedSequence}.");
            try { ValidateJson(item.EventJson); }
            catch (Exception ex) when (ex is ArgumentException or JsonException)
            { errors.Add($"Invalid payload at event {expectedSequence}."); }
            var expected = ComputeDigest(operationId, item.Sequence, item.EventType, item.EventJson,
                item.RecordedAtUtc, item.PreviousDigest);
            if (!StringComparer.Ordinal.Equals(item.Digest, expected))
                errors.Add($"Invalid digest at event {expectedSequence}.");
            previous = item.Digest;
            expectedSequence++;
            if (errors.Count >= 16) break;
        }
        return new OperationJournalIntegrity(operationId, errors.Count == 0, events.Count, errors.ToImmutable());
    }

    private static void ValidateEvent(string eventType, string eventJson)
    {
        if (string.IsNullOrWhiteSpace(eventType) || !AllowedTypes.Contains(eventType))
            throw new ArgumentException("Unknown operation event type.", nameof(eventType));
        ValidateJson(eventJson);
    }

    private static void ValidateJson(string eventJson)
    {
        if (string.IsNullOrWhiteSpace(eventJson) ||
            Encoding.UTF8.GetByteCount(eventJson) > MaxPayloadBytes)
            throw new ArgumentException("Event JSON must be nonempty and at most 64 KiB.", nameof(eventJson));
        using var json = JsonDocument.Parse(eventJson, new JsonDocumentOptions { MaxDepth = 32 });
        if (json.RootElement.ValueKind != JsonValueKind.Object)
            throw new ArgumentException("Event JSON must be an object.", nameof(eventJson));
    }

    private static string ComputeDigest(Guid id, long sequence, string eventType, string eventJson,
        DateTimeOffset recorded, string previousDigest)
    {
        // BinaryWriter emits length-prefixed strings; plain concatenation could be ambiguous.
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write(id.ToByteArray());
            writer.Write(sequence);
            writer.Write(eventType);
            writer.Write(eventJson);
            writer.Write(recorded.ToUniversalTime().ToString("O", CultureInfo.InvariantCulture));
            writer.Write(previousDigest);
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
