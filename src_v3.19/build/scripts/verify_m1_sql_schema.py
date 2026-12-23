"""Validate M1 C# SQLite migration SQL using Python's real sqlite3 engine.

This is SQL/structural verification, not a C# build or live repository test.
"""
from pathlib import Path
import sqlite3
import re
import tempfile

root = Path(__file__).resolve().parents[2]
source = (root / 'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs').read_text(encoding='utf-8')
m = re.search(r'const string migration = """\s*(.*?)\s*""";', source, re.S)
assert m, 'Migration SQL not found'
sql = m.group(1)
with tempfile.TemporaryDirectory() as tmp:
    db = Path(tmp) / 'm1.db'
    con = sqlite3.connect(db)
    con.execute('PRAGMA foreign_keys=ON')
    con.executescript(sql)
    version = con.execute('PRAGMA user_version').fetchone()[0]
    assert version == 1, version
    for table in ('Workspaces', 'FileItems'):
        assert con.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?", (table,)).fetchone()
    con.execute('INSERT INTO Workspaces VALUES (?,?,?,?,?)', ('ws','Workspace','[]','{}','2026-10-31T00:00:00Z'))
    con.execute('INSERT INTO FileItems VALUES (?,?,?,?,?,?,?)', ('ws','id1','C:/files/a.txt','a.txt',0,0,'{}'))
    con.commit()
    try:
        with con:
            con.execute('DELETE FROM FileItems WHERE WorkspaceId=?', ('ws',))
            con.execute('INSERT INTO FileItems VALUES (?,?,?,?,?,?,?)', ('ws','same','C:/files/b.txt','b.txt',0,0,'{}'))
            con.execute('INSERT INTO FileItems VALUES (?,?,?,?,?,?,?)', ('ws','same','C:/files/c.txt','c.txt',0,0,'{}'))
        raise AssertionError('Expected uniqueness violation')
    except sqlite3.IntegrityError:
        pass
    assert con.execute('SELECT FileItemId FROM FileItems').fetchone()[0] == 'id1', 'Rollback failed'
    try:
        with con:
            con.execute('INSERT INTO FileItems VALUES (?,?,?,?,?,?,?)', ('missing','foreign','C:/x.txt','x.txt',0,0,'{}'))
        raise AssertionError('Expected FK constraint')
    except sqlite3.IntegrityError:
        pass
    con.close()
print('M1 SQLite SQL verification: PASS (schema v1, tables, unique rollback, foreign key).')
print('NOTE: C# SDK compilation, repository tests, Windows WPF and filesystem scanner are unverified.')
