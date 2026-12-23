"""v3.11 targeted source gate + SQLite reference regression. Not a C# build."""
from pathlib import Path
import hashlib
import sqlite3
import struct
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


def stamp(connection):
    roots = connection.execute("SELECT roots FROM ws WHERE id=1").fetchone()[0]
    h = hashlib.sha256()
    for value in [roots, *(r[0] for r in connection.execute(
        "SELECT entry FROM fileitems WHERE workspace=1 ORDER BY relative COLLATE BINARY, path COLLATE BINARY, item COLLATE BINARY"))]:
        encoded = value.encode("utf-8")
        h.update(struct.pack('<I', len(encoded)))
        h.update(encoded)
    return h.hexdigest()


class IndexCasTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='srs-index-cas-')
        db = str(Path(self.temp.name) / 'db.sqlite')
        self.a = sqlite3.connect(db, isolation_level=None, timeout=5)
        self.b = sqlite3.connect(db, isolation_level=None, timeout=5)
        self.a.execute('PRAGMA journal_mode=WAL')
        self.a.executescript('''
            CREATE TABLE ws (id INTEGER PRIMARY KEY, roots TEXT NOT NULL);
            CREATE TABLE fileitems (workspace INTEGER, relative TEXT, path TEXT, item TEXT, entry TEXT);
            INSERT INTO ws VALUES (1, '["rootA"]');
        ''')

    def tearDown(self):
        self.a.close()
        self.b.close()
        self.temp.cleanup()

    def replace(self, conn, expected, name):
        conn.execute('BEGIN IMMEDIATE')
        try:
            if stamp(conn) != expected:
                raise RuntimeError('stale index rejected')
            conn.execute('DELETE FROM fileitems WHERE workspace=1')
            conn.execute('INSERT INTO fileitems VALUES (1,?,?,?,?)', (name, 'rootA/'+name, 'id-'+name, name))
            conn.commit()
        except:
            conn.rollback()
            raise

    def test_older_rescan_rejected_and_newer_kept(self):
        old = stamp(self.a)
        self.replace(self.b, old, 'newer.txt')
        with self.assertRaisesRegex(RuntimeError, 'stale index'):
            self.replace(self.a, old, 'older.txt')
        self.assertEqual([('newer.txt',)], self.a.execute('SELECT relative FROM fileitems').fetchall())

    def test_identical_index_stamp_is_stable(self):
        old = stamp(self.a)
        self.assertEqual(old, stamp(self.b))
        self.replace(self.b, old, 'same.txt')
        self.assertEqual(stamp(self.a), stamp(self.b))

    def test_root_change_rejects_old_scan(self):
        old = stamp(self.a)
        self.b.execute("UPDATE ws SET roots='[\"rootB\"]' WHERE id=1")
        with self.assertRaisesRegex(RuntimeError, 'stale index'):
            self.replace(self.a, old, 'old-root.txt')
        self.assertEqual([], self.a.execute('SELECT entry FROM fileitems').fetchall())

    def test_duplicate_delimiter_does_not_collide(self):
        self.a.execute("INSERT INTO fileitems VALUES (1, 'a','rootA/a','id-a','ab')")
        d1 = stamp(self.a)
        self.a.execute("UPDATE fileitems SET entry='a'")
        self.a.execute("INSERT INTO fileitems VALUES (1, 'b','rootA/b','id-b','b')")
        self.assertNotEqual(d1, stamp(self.a))

    def test_sources_are_wired_to_cas(self):
        coordinator = (ROOT/'src/SmartRename.Application/WorkspaceCoordinator.cs').read_text()
        repo = (ROOT/'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs').read_text()
        contract = (ROOT/'src/SmartRename.Application/WorkspaceContracts.cs').read_text()
        self.assertIn('ReadIndexStampAsync(workspaceId, ct)', coordinator)
        self.assertIn('ReplaceFileEntriesIfUnchangedAsync(workspaceId, entries, expected, ct)', coordinator)
        self.assertIn('ComputeStampAsync(connection, (SqliteTransaction)transaction', repo)
        self.assertIn('IndexDigest', repo)
        self.assertIn('ReplaceFileEntriesIfUnchangedAsync', contract)


if __name__ == '__main__':
    unittest.main(verbosity=2)
