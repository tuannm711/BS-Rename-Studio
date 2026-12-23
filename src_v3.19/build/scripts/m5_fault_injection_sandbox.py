#!/usr/bin/env python3
"""M5 v2.9: sandbox-only crash-injection reference tests.

NOT the C# execution engine; NO WPF/CLI wiring. This script creates its OWN
TemporaryDirectory and performs hard-link/unlink operations ONLY on its fixtures.
It never accepts a workspace path or a target path from the command line.
The hard-link sequence is a test surrogate for an OS no-replace rename, NOT a
replacement for Windows handle-bound rename and NOT proof of production safety.
"""
from __future__ import annotations
import hashlib
import json
import os
import sqlite3
import stat
import tempfile
import unittest
import uuid
from pathlib import Path

class Interrupted(Exception):
    pass

class RefJournal:
    def __init__(self, root: Path):
        self.db = sqlite3.connect(str(root / 'reference-journal.sqlite'))
        self.db.execute('''CREATE TABLE IF NOT EXISTS events (
          pos INTEGER PRIMARY KEY AUTOINCREMENT,
          operation TEXT NOT NULL, step INTEGER NOT NULL,
          phase TEXT NOT NULL, payload TEXT NOT NULL,
          previous TEXT NOT NULL, digest TEXT NOT NULL)''')
        self.db.commit()

    def append(self, operation: str, step: int, phase: str, payload: dict):
        previous = self.db.execute('SELECT digest FROM events ORDER BY pos DESC LIMIT 1').fetchone()
        prev = previous[0] if previous else '0' * 64
        body = json.dumps(payload, sort_keys=True, separators=(',', ':'))
        digest = hashlib.sha256(f'{prev}|{operation}|{step}|{phase}|{body}'.encode()).hexdigest()
        with self.db:
            self.db.execute('INSERT INTO events(operation,step,phase,payload,previous,digest) VALUES(?,?,?,?,?,?)',
                            (operation, step, phase, body, prev, digest))

    def verify(self) -> bool:
        prev = '0' * 64
        for op, step, phase, body, before, digest in self.db.execute(
                'SELECT operation,step,phase,payload,previous,digest FROM events ORDER BY pos'):
            computed = hashlib.sha256(f'{prev}|{op}|{step}|{phase}|{body}'.encode()).hexdigest()
            if before != prev or digest != computed:
                return False
            prev = digest
        return True

    def last_phase(self, step: int) -> str | None:
        row = self.db.execute('SELECT phase FROM events WHERE step=? ORDER BY pos DESC LIMIT 1',(step,)).fetchone()
        return row[0] if row else None

    def close(self):
        self.db.close()

class Sandbox:
    def __init__(self, root: Path):
        self.root = root
        self.work = root / 'fixture'
        self.work.mkdir()
        self.operation = str(uuid.uuid4())
        self.journal = RefJournal(root)

    def path(self, name: str) -> Path:
        if not name or name in ('.', '..') or '/' in name or '\\' in name or '\x00' in name:
            raise ValueError('Only a single sandbox filename is accepted')
        return self.work / name

    def seed(self, name: str, content: bytes):
        self.path(name).write_bytes(content)

    def apply(self, number: int, source: str, target: str, inject: str | None = None):
        src, dst = self.path(source), self.path(target)
        if not src.is_file() or src.is_symlink() or dst.exists() or dst.is_symlink():
            raise FileExistsError('Stale source or occupied target: no mutation')
        identity = hashlib.sha256(src.read_bytes()).hexdigest()
        payload = {'source': source, 'target': target, 'sha256': identity}
        self.journal.append(self.operation, number, 'StepIntent', payload)
        self.journal.append(self.operation, number, 'StepStarted', payload)
        if inject == 'before_link': raise Interrupted('before_link')
        # Atomic no-replace target claim in a same-filesystem test fixture;
        # intentionally NOT the Windows production rename operation.
        os.link(src, dst, follow_symlinks=False)
        if inject == 'after_link': raise Interrupted('after_link')
        os.unlink(src)
        if inject == 'after_unlink': raise Interrupted('after_unlink')
        self.journal.append(self.operation, number, 'StepApplied', payload)
        if inject == 'after_applied': raise Interrupted('after_applied')
        if not dst.is_file() or src.exists() or hashlib.sha256(dst.read_bytes()).hexdigest() != identity:
            raise AssertionError('Post-operation observation is inconsistent')
        self.journal.append(self.operation, number, 'StepVerified', payload)

    def reconcile(self, number: int, source: str, target: str) -> str:
        if not self.journal.verify(): return 'JOURNAL_CORRUPT_STOP'
        src, dst = self.path(source), self.path(target)
        a, b = src.exists(), dst.exists()
        if a and b:
            if os.stat(src).st_ino == os.stat(dst).st_ino:
                return 'BOTH_NAMES_SAME_FILE_MANUAL_REVIEW'
            return 'CONFLICT_MANUAL_REVIEW'
        if a and not b: return 'SOURCE_PRESENT_MANUAL_REVIEW'
        if b and not a: return 'TARGET_PRESENT_MANUAL_REVIEW'
        return 'FILE_MISSING_MANUAL_REVIEW'

    def close(self): self.journal.close()

class FaultInjectionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='srs-m5-v29-SANDBOX-')
        self.fixture = Sandbox(Path(self.temp.name))
        self.fixture.seed('A.txt', b'A-original-byte-content')
        self.fixture.seed('B.txt', b'B-original-byte-content')

    def tearDown(self):
        self.fixture.close()
        self.temp.cleanup()

    def test_swap_reversible_file_identity_contents(self):
        f = self.fixture
        f.apply(1,'A.txt','stage.tmp')
        f.apply(2,'B.txt','A.txt')
        f.apply(3,'stage.tmp','B.txt')
        self.assertEqual(f.path('A.txt').read_bytes(), b'B-original-byte-content')
        self.assertEqual(f.path('B.txt').read_bytes(), b'A-original-byte-content')
        self.assertFalse(f.path('stage.tmp').exists())
        self.assertTrue(f.journal.verify())
        self.assertEqual(f.journal.last_phase(3), 'StepVerified')

    def test_three_cycle_preserves_all_contents(self):
        f = self.fixture
        f.seed('C.txt',b'C-original-byte-content')
        f.apply(1,'A.txt','stage.tmp')
        f.apply(2,'C.txt','A.txt')
        f.apply(3,'B.txt','C.txt')
        f.apply(4,'stage.tmp','B.txt')
        self.assertEqual({x.name:x.read_bytes() for x in f.work.iterdir()}, {
            'A.txt':b'C-original-byte-content', 'B.txt':b'A-original-byte-content', 'C.txt':b'B-original-byte-content'})

    def test_occupied_target_never_overwrites_or_writes_journal(self):
        f = self.fixture
        with self.assertRaises(FileExistsError): f.apply(1, 'A.txt', 'B.txt')
        self.assertEqual(f.path('A.txt').read_bytes(),b'A-original-byte-content')
        self.assertEqual(f.path('B.txt').read_bytes(),b'B-original-byte-content')
        self.assertIsNone(f.journal.last_phase(1))

    def test_crash_before_link_requires_review(self):
        f=self.fixture
        with self.assertRaises(Interrupted): f.apply(1,'A.txt','stage.tmp','before_link')
        self.assertEqual(f.reconcile(1,'A.txt','stage.tmp'), 'SOURCE_PRESENT_MANUAL_REVIEW')
        self.assertEqual(f.journal.last_phase(1),'StepStarted')

    def test_crash_after_link_creates_ambiguous_two_names(self):
        f=self.fixture
        with self.assertRaises(Interrupted): f.apply(1,'A.txt','stage.tmp','after_link')
        self.assertEqual(f.reconcile(1,'A.txt','stage.tmp'),'BOTH_NAMES_SAME_FILE_MANUAL_REVIEW')
        self.assertEqual(f.path('A.txt').read_bytes(),f.path('stage.tmp').read_bytes())
        self.assertEqual(f.journal.last_phase(1),'StepStarted')

    def test_crash_after_unlink_requires_review_before_resume(self):
        f=self.fixture
        with self.assertRaises(Interrupted): f.apply(1,'A.txt','stage.tmp','after_unlink')
        self.assertEqual(f.reconcile(1,'A.txt','stage.tmp'),'TARGET_PRESENT_MANUAL_REVIEW')
        self.assertEqual(f.journal.last_phase(1),'StepStarted')

    def test_crash_after_applied_still_requires_review(self):
        f=self.fixture
        with self.assertRaises(Interrupted): f.apply(1,'A.txt','stage.tmp','after_applied')
        self.assertEqual(f.reconcile(1,'A.txt','stage.tmp'),'TARGET_PRESENT_MANUAL_REVIEW')
        self.assertEqual(f.journal.last_phase(1),'StepApplied')

    def test_journal_tamper_fails_closed(self):
        f=self.fixture
        f.apply(1,'A.txt','stage.tmp')
        f.journal.db.execute("UPDATE events SET payload='{}' WHERE phase='StepStarted'")
        f.journal.db.commit()
        self.assertEqual(f.reconcile(1,'A.txt','stage.tmp'),'JOURNAL_CORRUPT_STOP')

    def test_symlink_target_is_not_overwritten(self):
        f=self.fixture
        try: os.symlink(f.path('B.txt'), f.path('stage.tmp'))
        except (OSError, NotImplementedError): self.skipTest('Symlink creation is unavailable')
        with self.assertRaises(FileExistsError): f.apply(1,'A.txt','stage.tmp')
        self.assertEqual(f.path('B.txt').read_bytes(), b'B-original-byte-content')

    def test_symlink_source_is_denied(self):
        f=self.fixture
        try: os.symlink(f.path('A.txt'), f.path('source-link'))
        except (OSError, NotImplementedError): self.skipTest('Symlink creation is unavailable')
        with self.assertRaises(FileExistsError): f.apply(1,'source-link','stage.tmp')
        self.assertFalse(f.path('stage.tmp').exists())

    def test_path_escape_is_denied(self):
        f=self.fixture
        for escape in ('../elsewhere','../../sensitive','a/b','a\\b',''):
            with self.assertRaises(ValueError): f.path(escape)

    def test_cannot_reuse_old_target_after_collision(self):
        f=self.fixture
        f.apply(1,'A.txt','stage.tmp')
        with self.assertRaises(FileExistsError): f.apply(2,'B.txt','stage.tmp')
        self.assertEqual(f.path('B.txt').read_bytes(),b'B-original-byte-content')

if __name__ == '__main__':
    unittest.main(verbosity=2)
