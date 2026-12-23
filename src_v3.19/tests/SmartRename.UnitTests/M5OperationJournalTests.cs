using System.Globalization;
using Microsoft.Data.Sqlite;
using SmartRename.Persistence;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Tests write only disposable SQLite databases under a test-owned temp directory.</summary>
public sealed class M5OperationJournalTests
{
    [Fact]
    public async Task JournalPersistsAfterRestartAndSequencesEvents()
    {
        using var env = new TempDatabase();
        var id = Guid.NewGuid();
        var first = new SqliteOperationJournal(env.Path);
        await first.AppendEventAsync(id, "PlanPrepared", "{\"plan\":1}", default);
        await first.AppendEventAsync(id, "PreflightObserved", "{\"ready\":false}", default);
        var reopened = new SqliteOperationJournal(env.Path);
        var saved = await reopened.ReadEventsAsync(id, default);
        Assert.Equal(2, saved.Count);
        Assert.Equal(new long[] { 1, 2 }, saved.Select(x => x.Sequence));
        Assert.Equal("{\"plan\":1}", saved[0].EventJson);
        Assert.Equal(saved[0].Digest, saved[1].PreviousDigest);
        Assert.True((await reopened.VerifyAsync(id, default)).IsValid);
        Assert.Contains(id, await reopened.ListOperationIdsAsync(default));
    }

    [Fact]
    public async Task InvalidEventsRejectedBeforeWrite()
    {
        using var env = new TempDatabase();
        var journal = new SqliteOperationJournal(env.Path);
        var id = Guid.NewGuid();
        await Assert.ThrowsAsync<ArgumentException>(() => journal.AppendEventAsync(id, "UntrustedCommand", "{}", default));
        await Assert.ThrowsAsync<ArgumentException>(() => journal.AppendEventAsync(id, "PlanPrepared", "[]", default));
        await Assert.ThrowsAnyAsync<Exception>(() => journal.AppendEventAsync(id, "PlanPrepared", "{broken", default));
        await Assert.ThrowsAsync<ArgumentException>(() => journal.AppendEventAsync(Guid.Empty, "PlanPrepared", "{}", default));
        Assert.Empty(await journal.ListOperationIdsAsync(default));
    }

    [Fact]
    public async Task MutatedJournalCannotBeReadOrExtended()
    {
        using var env = new TempDatabase();
        var id = Guid.NewGuid();
        var journal = new SqliteOperationJournal(env.Path);
        await journal.AppendEventAsync(id, "PlanPrepared", "{\"version\":1}", default);
        await journal.AppendEventAsync(id, "PreflightObserved", "{\"ok\":true}", default);
        await using (var connection = Open(env.Path))
        {
            await connection.OpenAsync();
            await using var command = connection.CreateCommand();
            command.CommandText = "UPDATE OperationEvents SET EventJson='{\"forged\":true}' WHERE OperationId=$id AND Sequence=1";
            command.Parameters.AddWithValue("$id", id.ToString("D"));
            await command.ExecuteNonQueryAsync();
        }
        var audit = await journal.VerifyAsync(id, default);
        Assert.False(audit.IsValid);
        Assert.NotEmpty(audit.Problems);
        await Assert.ThrowsAsync<InvalidDataException>(() => journal.ReadEventsAsync(id, default));
        await Assert.ThrowsAsync<InvalidDataException>(() => journal.AppendEventAsync(id, "StepIntent", "{}", default));
    }

    [Fact]
    public async Task DeletedTailIsDetectedByTheSeparateHeadRecord()
    {
        using var env = new TempDatabase();
        var id = Guid.NewGuid();
        var journal = new SqliteOperationJournal(env.Path);
        await journal.AppendEventAsync(id, "PlanPrepared", "{}", default);
        await journal.AppendEventAsync(id, "PreflightObserved", "{}", default);
        await using (var connection = Open(env.Path))
        {
            await connection.OpenAsync();
            await using var command = connection.CreateCommand();
            command.CommandText = "DELETE FROM OperationEvents WHERE OperationId=$id AND Sequence=2;";
            command.Parameters.AddWithValue("$id", id.ToString("D"));
            await command.ExecuteNonQueryAsync();
        }
        Assert.False((await journal.VerifyAsync(id, default)).IsValid);
        await Assert.ThrowsAsync<InvalidDataException>(() =>
            journal.AppendEventAsync(id, "StepIntent", "{}", default));
    }

    [Fact]
    public async Task ConcurrentAppendsDoNotReuseSequences()
    {
        using var env = new TempDatabase();
        var id = Guid.NewGuid();
        var journal = new SqliteOperationJournal(env.Path);
        var tasks = Enumerable.Range(0, 12)
            .Select(i => journal.AppendEventAsync(id, "PreflightObserved", "{\"index\":" + i.ToString(CultureInfo.InvariantCulture) + "}", default));
        await Task.WhenAll(tasks);
        var events = await journal.ReadEventsAsync(id, default);
        Assert.Equal(12, events.Count);
        Assert.Equal(Enumerable.Range(1, 12).Select(i => (long)i), events.Select(e => e.Sequence));
    }

    [Fact]
    public async Task CancellationDoesNotWriteAnEvent()
    {
        using var env = new TempDatabase();
        var journal = new SqliteOperationJournal(env.Path);
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            journal.AppendEventAsync(Guid.NewGuid(), "PlanPrepared", "{}", cts.Token));
        Assert.Empty(await journal.ListOperationIdsAsync(default));
    }

    [Fact]
    public async Task NewerDatabaseVersionIsRefusedWithoutMutation()
    {
        using var env = new TempDatabase();
        await using (var connection = Open(env.Path))
        {
            await connection.OpenAsync();
            await using var command = connection.CreateCommand();
            command.CommandText = "PRAGMA user_version=99;";
            await command.ExecuteNonQueryAsync();
        }
        var journal = new SqliteOperationJournal(env.Path);
        await Assert.ThrowsAsync<NotSupportedException>(() => journal.InitializeAsync(default));
        await using var check = Open(env.Path);
        await check.OpenAsync();
        await using var get = check.CreateCommand();
        get.CommandText = "PRAGMA user_version;";
        Assert.Equal(99L, Convert.ToInt64(await get.ExecuteScalarAsync()));
    }

    private static SqliteConnection Open(string path) => new(new SqliteConnectionStringBuilder
    {
        DataSource = path, Mode = SqliteOpenMode.ReadWriteCreate, Pooling = false
    }.ToString());

    private sealed class TempDatabase : IDisposable
    {
        private readonly string _dir = System.IO.Path.Combine(
            System.IO.Path.GetTempPath(), "SRS-M5-Journal-" + Guid.NewGuid().ToString("N"));
        public string Path => System.IO.Path.Combine(_dir, "operations.db");
        public TempDatabase() => Directory.CreateDirectory(_dir);
        public void Dispose() => Directory.Delete(_dir, recursive: true);
    }
}
