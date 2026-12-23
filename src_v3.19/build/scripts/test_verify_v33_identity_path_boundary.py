"""Mutation checks for the v3.3 source policy, NOT native functionality tests."""
from pathlib import Path
import importlib.util
import unittest

spec = importlib.util.spec_from_file_location('v33_checker', Path(__file__).with_name('verify_v33_identity_path_boundary.py'))
mod=importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
root=Path(__file__).resolve().parents[2]
native=(root/'src/SmartRename.Windows/WindowsHandleIdentityReader.cs').read_text(encoding='utf-8')
tests=(root/'tests/SmartRename.UnitTests/M5FileIdentityAuditTests.cs').read_text(encoding='utf-8')
ci=(root/'build/scripts/verify-current-windows.ps1').read_text(encoding='utf-8')

class MutationPolicyTests(unittest.TestCase):
    def test_current_source_passes(self):
        self.assertTrue(all(mod.audit(native,tests,ci).values()))
    def test_removing_ads_gate_fails(self):
        changed=native.replace("path.IndexOf(':', 2) >= 0", 'false')
        self.assertFalse(mod.audit(changed,tests,ci)['rejects alternate data streams'])
    def test_removing_dos_alias_gate_fails(self):
        changed=native.replace('IsDosDeviceAlias(c)', 'false')
        self.assertFalse(mod.audit(changed,tests,ci)['rejects reserved device components'])
    def test_removing_fullpath_gate_fails(self):
        changed=native.replace('Path.GetFullPath(path)', 'path')
        self.assertFalse(mod.audit(changed,tests,ci)['requires canonical absolute path'])
    def test_removing_ci_gate_fails(self):
        changed=ci.replace('verify_v33_identity_path_boundary.py','omitted.py')
        self.assertFalse(mod.audit(native,tests,changed)['CI executes new static guard'])

if __name__=='__main__': unittest.main()
