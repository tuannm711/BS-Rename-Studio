#!/usr/bin/env python3
"""Self-tests for the M0 dependency policy; uses isolated temporary copies."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class DependencyVerifierTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="smart-rename-static-")
        self.addCleanup(self.temp.cleanup)
        self.repo = Path(self.temp.name) / "repo"
        shutil.copytree(ROOT, self.repo, ignore=shutil.ignore_patterns(".git", "bin", "obj", "__pycache__"))

    def check(self, expect_pass: bool, expected_text: str) -> None:
        process = subprocess.run(
            [sys.executable, str(self.repo / "build/scripts/verify_dependencies.py")],
            cwd=self.repo, text=True, capture_output=True, check=False,
        )
        if expect_pass:
            self.assertEqual(0, process.returncode, process.stdout + process.stderr)
        else:
            self.assertNotEqual(0, process.returncode, process.stdout + process.stderr)
        self.assertIn(expected_text, process.stdout)

    def test_baseline_passes(self):
        self.check(True, "STATIC ARCHITECTURE GATE: PASS")

    def test_unlisted_project_is_detected(self):
        solution = self.repo / "SmartRenameStudio.slnx"
        solution.write_text(solution.read_text().replace('<Project Path="src/SmartRename.Domain/SmartRename.Domain.csproj" />', ''), encoding="utf-8")
        self.check(False, "Project missing from solution")

    def test_forbidden_reference_detected(self):
        path = self.repo / "src/SmartRename.Desktop/SmartRename.Desktop.csproj"
        contents = path.read_text(encoding="utf-8")
        extra = '<ProjectReference Include="..\\..\\src\\SmartRename.Persistence\\SmartRename.Persistence.csproj" />'
        contents = contents.replace('</ItemGroup>', f'  {extra}\n  </ItemGroup>', 1)
        path.write_text(contents, encoding="utf-8")
        self.check(False, "Layer violation")

    def test_noncentral_package_version_detected(self):
        path = self.repo / "src/SmartRename.Application/SmartRename.Application.csproj"
        contents = path.read_text(encoding="utf-8")
        contents = contents.replace('Include="Microsoft.Extensions.DependencyInjection.Abstractions"', 'Include="Microsoft.Extensions.DependencyInjection.Abstractions" Version="1.0.0"')
        path.write_text(contents, encoding="utf-8")
        self.check(False, "PackageReference version must be centralized")

    def test_entrypoint_file_move_is_detected(self):
        path = self.repo / "src/SmartRename.Cli/Unsafe.cs"
        path.write_text('class Unsafe { void X() { System.IO.File.Move("a", "b"); } }', encoding="utf-8")
        self.check(False, "Direct filesystem mutation forbidden")


if __name__ == "__main__":
    unittest.main(verbosity=2)
