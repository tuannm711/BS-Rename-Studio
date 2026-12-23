"""v3.10 regression: inspect C# guard placement and exercise SQLite transaction semantics.
This is not a .NET/Windows build or execution of the C# repository.
"""
from pathlib import Path
import json
import sqlite3
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs'


def section(source, start, stop):
    return source.split(start, 1)[1].split(stop, 1)[0]


class RootGuardTests(unittest.TestCase):
    def test_csharp_root_change_and_index_clear_share_transaction(self):
        source = SOURCE.read_text(encoding='utf-8')
        code = section(source, 'public async Task SaveWorkspaceAsync(',
                       'public async Task<WorkspaceRecord?> LoadWorkspaceAsync')
        for token in ('BeginTransactionAsync', 'SELECT RootPathsJson',
                      'DELETE FROM FileItems WHERE WorkspaceId=$id',
                      'transaction.CommitAsync'):
            self.assertIn(token, code)
        self.assertLess(code.index('SELECT RootPathsJson'),
                        code.index('DELETE FROM FileItems WHERE WorkspaceId=$id'))
        self.assertLess(code.index('DELETE FROM FileItems WHERE WorkspaceId=$id'),
                        code.index('transaction.CommitAsync'))
        self.assertIn('!string.Equals(previousRoots, newRootsJson', code)

    def test_csharp_index_write_rechecks_roots_inside_write_transaction(self):
        source = SOURCE.read_text(encoding='utf-8')
        code = section(source, 'public async Task ReplaceFileEntriesAsync(',
                       'private static void ValidateWorkspace(')
        for token in ('BeginTransactionAsync', 'SELECT RootPathsJson',
                      'JsonSerializer.Serialize(workspace.RootPaths)',
                      'throw new InvalidOperationException(', 'DELETE FROM FileItems'):
            self.assertIn(token, code)
        self.assertLess(code.index('BeginTransactionAsync'), code.index('SELECT RootPathsJson'))
        self.assertLess(code.index('SELECT RootPathsJson'), code.index('DELETE FROM FileItems'))

    def test_xunit_covers_root_invalidation_and_unchanged_roots(self):
        code = (ROOT / 'tests/SmartRename.UnitTests/M1WorkspacePersistenceTests.cs').read_text()
        self.assertIn('ChangingWorkspaceRoots_ClearsOldIndexAtomically', code)
        self.assertIn('ChangingRulesWithoutChangingRoots_PreservesIndex', code)

    def _setup(self, db_path):
        db = sqlite3.connect(db_path, isolation_level=None, timeout=2)
        db.execute('PRAGMA journal_mode=WAL')
        db.executescript('CREATE TABLE Workspaces(id TEXT PRIMARY KEY, roots TEXT NOT NULL, name TEXT NOT NULL);'
                         'CREATE TABLE FileItems(ws TEXT NOT NULL, path TEXT NOT NULL);')
        db.execute('INSERT INTO Workspaces VALUES (?,?,?)', ('w', json.dumps(['old']), 'Original'))
        db.execute('INSERT INTO FileItems VALUES (?,?)', ('w', 'old/image.jpg'))
        return db

    def test_sqlite_root_change_clears_old_rows_atomically(self):
        with tempfile.TemporaryDirectory(prefix='srs-v310-') as td:
            db = self._setup(str(Path(td) / 'index.sqlite'))
            try:
                db.execute('BEGIN IMMEDIATE')
                previous = db.execute('SELECT roots FROM Workspaces WHERE id=?', ('w',)).fetchone()[0]
                new = json.dumps(['new'])
                db.execute('UPDATE Workspaces SET roots=?, name=? WHERE id=?', (new, 'Changed', 'w'))
                if previous != new:
                    db.execute('DELETE FROM FileItems WHERE ws=?', ('w',))
                db.execute('COMMIT')
                self.assertEqual(json.dumps(['new']), db.execute('SELECT roots FROM Workspaces').fetchone()[0])
                self.assertEqual(0, db.execute('SELECT COUNT(*) FROM FileItems').fetchone()[0])
            finally:
                db.close()

    def test_sqlite_same_roots_preserves_items(self):
        with tempfile.TemporaryDirectory(prefix='srs-v310-') as td:
            db = self._setup(str(Path(td) / 'index.sqlite'))
            try:
                db.execute('BEGIN IMMEDIATE')
                old = db.execute('SELECT roots FROM Workspaces WHERE id=?', ('w',)).fetchone()[0]
                new = json.dumps(['old'])
                db.execute('UPDATE Workspaces SET roots=?, name=? WHERE id=?', (new, 'Rules updated', 'w'))
                if old != new:
                    db.execute('DELETE FROM FileItems WHERE ws=?', ('w',))
                db.execute('COMMIT')
                self.assertEqual(('old/image.jpg',), db.execute('SELECT path FROM FileItems').fetchone())
            finally:
                db.close()

    def test_sqlite_rollback_does_not_leave_new_roots_with_old_index(self):
        with tempfile.TemporaryDirectory(prefix='srs-v310-') as td:
            db = self._setup(str(Path(td) / 'index.sqlite'))
            try:
                db.execute('BEGIN IMMEDIATE')
                db.execute('UPDATE Workspaces SET roots=? WHERE id=?', (json.dumps(['new']), 'w'))
                db.execute('DELETE FROM FileItems WHERE ws=?', ('w',))
                db.execute('ROLLBACK')
                self.assertEqual(json.dumps(['old']), db.execute('SELECT roots FROM Workspaces').fetchone()[0])
                self.assertEqual(1, db.execute('SELECT COUNT(*) FROM FileItems').fetchone()[0])
            finally:
                db.close()

    def test_stale_writer_is_rejected_after_root_switch(self):
        with tempfile.TemporaryDirectory(prefix='srs-v310-') as td:
            path = str(Path(td) / 'index.sqlite')
            reader = self._setup(path)
            writer = sqlite3.connect(path, isolation_level=None, timeout=2)
            try:
                stale_roots = reader.execute('SELECT roots FROM Workspaces WHERE id=?', ('w',)).fetchone()[0]
                writer.execute('BEGIN IMMEDIATE')
                writer.execute('UPDATE Workspaces SET roots=? WHERE id=?', (json.dumps(['new']), 'w'))
                writer.execute('DELETE FROM FileItems WHERE ws=?', ('w',))
                writer.execute('COMMIT')
                reader.execute('BEGIN IMMEDIATE')
                live_roots = reader.execute('SELECT roots FROM Workspaces WHERE id=?', ('w',)).fetchone()[0]
                self.assertNotEqual(stale_roots, live_roots)  # Fail closed; no DELETE/INSERT.
                reader.execute('ROLLBACK')
                self.assertEqual(0, writer.execute('SELECT COUNT(*) FROM FileItems').fetchone()[0])
            finally:
                reader.close()
                writer.close()


if __name__ == '__main__':
    unittest.main(verbosity=2)
