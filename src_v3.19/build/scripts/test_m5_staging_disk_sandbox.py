"""Sandbox-only real filesystem exercises for the v3.19 staging hypothesis.

Uses temporary Linux/POSIX files and inode numbers as a *reference model*,
not Windows File IDs, not an invocation of the C# implementation and not
permission for the application to change user files.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import unittest

class StagingHypothesisSandboxTests(unittest.TestCase):
    def setUp(self):
        self.folder = TemporaryDirectory(prefix='smart-rename-sandbox-')
        self.addCleanup(self.folder.cleanup)
        self.root = Path(self.folder.name)
        self.a, self.b, self.t = (self.root / n for n in ['A.txt','B.txt','.srs-stage-candidate.tmp'])
        self.a.write_text('original-A')
        self.b.write_text('original-B')
        self.ids = {'A': self.a.stat().st_ino, 'B': self.b.stat().st_ino}
        self.plans = [(self.a,self.t,'A'), (self.b,self.a,'B'), (self.t,self.b,'A')]

    def attest(self, verified, sealed=True, path_map=None):
        if not sealed: return False
        expected = {self.a: 'A', self.b:'B'}
        for source, target, owner in self.plans[:verified]:
            if expected.get(source) != owner or target in expected: return False
            expected.pop(source)
            expected[target] = owner
        if path_map:
            expected = {path_map.get(p,p): k for p,k in expected.items()}
        for path in [self.a,self.b,self.t]:
            a = path.stat().st_ino if path.exists() else None
            b = path.stat().st_ino if path.exists() else None
            wanted = self.ids[expected[path]] if path in expected else None
            if a != b or a != wanted: return False
        return True

    def advance(self, count):
        for source,target,_ in self.plans[:count]:
            self.assertFalse(target.exists())
            os.rename(source,target)

    def test_prepared_only(self):
        self.assertTrue(self.attest(0))

    def test_verified_stage(self):
        self.advance(1)
        self.assertTrue(self.attest(1))
        self.assertEqual('original-A', self.t.read_text())
        self.assertFalse(self.a.exists())

    def test_verified_direct_following_stage(self):
        self.advance(2)
        self.assertTrue(self.attest(2))
        self.assertEqual('original-B', self.a.read_text())

    def test_verified_finalize(self):
        self.advance(3)
        self.assertTrue(self.attest(3))
        self.assertFalse(self.t.exists())
        self.assertEqual('original-A', self.b.read_text())

    def test_wrong_prefix(self):
        self.advance(1)
        self.assertFalse(self.attest(0))
        self.assertFalse(self.attest(2))

    def test_mismatched_stage_id(self):
        self.advance(1)
        replacement = self.root / "foreign-created-before-remove.txt"
        replacement.write_text("replacement")
        self.assertNotEqual(replacement.stat().st_ino, self.ids["A"])
        os.replace(replacement, self.t)
        self.assertFalse(self.attest(1))

    def test_missing_stage_path(self):
        self.advance(1)
        self.t.unlink()
        self.assertFalse(self.attest(1))

    def test_foreign_file_at_unused_stage(self):
        self.t.write_text('unrelated')
        self.assertFalse(self.attest(0))

    def test_foreign_file_at_target(self):
        self.advance(1)
        self.a.write_text('unrelated')
        self.assertFalse(self.attest(1))

    def test_unchanged_sealed_flag_is_required(self):
        for count in range(4):
            self.assertFalse(self.attest(count, sealed=False))

    def test_wrong_candidate_binding(self):
        self.advance(1)
        self.assertFalse(self.attest(1, path_map={self.t:self.b}))

    def test_external_move_after_stage(self):
        self.advance(1)
        os.rename(self.t, self.a)
        self.assertFalse(self.attest(1))

    def test_incomplete_move_does_not_look_complete(self):
        self.advance(2)
        self.assertFalse(self.attest(3))

if __name__ == '__main__': unittest.main()
