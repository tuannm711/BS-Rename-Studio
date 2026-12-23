"""v3.9 atomic Workspace index read gate.

Static C# contract checks plus real SQLite WAL transaction concurrency fixture.
This does not compile C# or validate Windows runtime behavior.
"""
from pathlib import Path
import sqlite3
import tempfile

ROOT = Path(__file__).resolve().parents[2]

def source_checks(root=ROOT):
    files = {
        'contract': root/'src/SmartRename.Application/WorkspaceContracts.cs',
        'coordinator': root/'src/SmartRename.Application/WorkspaceCoordinator.cs',
        'repository': root/'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
        'models': root/'src/SmartRename.Domain/WorkspaceModels.cs',
        'tests': root/'tests/SmartRename.UnitTests/M1WorkspacePersistenceTests.cs',
    }
    s={k:v.read_text(encoding='utf-8') for k,v in files.items()}
    method=s['repository'].split('public async Task<WorkspaceIndexRead?> ReadIndexSnapshotAsync',1)[1].split('/// <summary>SQLite-side paging',1)[0]
    preview=s['coordinator'].split('public async Task<WorkspaceSnapshot> CreatePreviewSnapshotAsync',1)[1].split('private async Task<IReadOnlyCollection<FileEntry>>',1)[0]
    checks={
        'Single atomic repository read contract': 'Task<WorkspaceIndexRead?> ReadIndexSnapshotAsync' in s['contract'],
        'Snapshot carries both workspace header and rows': 'record WorkspaceIndexRead(WorkspaceRecord Workspace, ImmutableArray<FileEntry> Files)' in s['models'],
        'Coordinator uses atomic read and no split header/row reads': '_repository.ReadIndexSnapshotAsync(workspaceId, 10_000, ct)' in preview and '_repository.LoadWorkspaceAsync' not in preview and '_repository.EnumerateFileEntriesAsync' not in preview,
        'Transaction opened before header and row reads': 'BeginTransactionAsync' in method and method.index('BeginTransactionAsync') < method.index('SELECT Name, RootPathsJson') < method.index('SELECT EntryJson'),
        'Both SQL commands bound to same transaction': 'header.Transaction = (SqliteTransaction)transaction' in method and 'listing.Transaction = (SqliteTransaction)transaction' in method,
        'Bounded selection and limit+1 overrun rejection': 'LIMIT $limit' in method and 'maximumEntries + 1' in method and 'entries.Count == maximumEntries' in method,
        'Correct canonical ordering': 'ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY' in method,
        'Transaction commits only after reading all rows': method.index('await transaction.CommitAsync') > method.index('while (await fileReader.ReadAsync'),
        'C# xUnit candidate tests for atomic read': all(x in s['tests'] for x in ['AtomicIndexRead_BindsHeaderAndRows_AndKeepsStableOrder','AtomicIndexRead_RejectsOverflowWithoutMutatingExistingRows','AtomicIndexRead_MissingWorkspace_ReturnsNull']),
    }
    return checks

def sqlite_wal_concurrency_fixture():
    with tempfile.TemporaryDirectory(prefix='srs-v39-') as d:
        path=str(Path(d)/'demo.sqlite')
        setup=sqlite3.connect(path)
        setup.execute('PRAGMA journal_mode=WAL')
        setup.executescript('CREATE TABLE Workspaces (WorkspaceId TEXT PRIMARY KEY, Roots TEXT);'
                            'CREATE TABLE FileItems (WorkspaceId TEXT, RelativePath TEXT, Marker TEXT);'
                            "INSERT INTO Workspaces VALUES ('ws','old-root');"
                            "INSERT INTO FileItems VALUES ('ws','old.txt','OLD');")
        setup.close()
        r=sqlite3.connect(path,timeout=3,isolation_level=None)
        w=sqlite3.connect(path,timeout=3,isolation_level=None)
        try:
            r.execute('BEGIN')
            old_header=r.execute("SELECT Roots FROM Workspaces WHERE WorkspaceId='ws'").fetchone()[0]
            w.execute('BEGIN IMMEDIATE')
            w.execute("UPDATE Workspaces SET Roots='new-root' WHERE WorkspaceId='ws'")
            w.execute("DELETE FROM FileItems WHERE WorkspaceId='ws'")
            w.execute("INSERT INTO FileItems VALUES ('ws','new.txt','NEW')")
            w.commit()
            old_items=r.execute("SELECT Marker FROM FileItems WHERE WorkspaceId='ws'").fetchall()
            r.commit()
            r.execute('BEGIN')
            new_header=r.execute("SELECT Roots FROM Workspaces WHERE WorkspaceId='ws'").fetchone()[0]
            new_items=r.execute("SELECT Marker FROM FileItems WHERE WorkspaceId='ws'").fetchall()
            r.commit()
            # To show the original split-read hazard, simulate reading header in
            # one connection, and subsequently reading the rows in another.
            return (old_header,old_items,new_header,new_items)==('old-root',[('OLD',)],'new-root',[('NEW',)])
        finally: r.close();w.close()


def main():
    checks=source_checks()
    checks['Real SQLite WAL prevents mixed header and row generations']=sqlite_wal_concurrency_fixture()
    for k,good in checks.items():print(('PASS' if good else 'FAIL')+' '+k)
    return 0 if all(checks.values()) else 1

if __name__=='__main__':raise SystemExit(main())
