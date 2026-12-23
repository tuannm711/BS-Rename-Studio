#!/usr/bin/env python3
"""M0 static architecture gate. It cannot replace a .NET compile/test run.

Checks the solution manifest, project graph, layer policies, package references,
critical repository files and forbidden direct filesystem mutations in entrypoints.
Only standard Python is required. Run from any working directory.
"""
from __future__ import annotations

from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "src"
TESTS = ROOT / "tests"
errors: list[str] = []


def fail(message: str) -> None:
    errors.append(message)


def parse_xml(path: Path) -> ET.Element | None:
    try:
        return ET.parse(path).getroot()
    except (ET.ParseError, OSError) as exc:
        fail(f"Invalid XML: {path.relative_to(ROOT)}: {exc}")
        return None


projects = sorted((*SRC.glob("*/*.csproj"), *TESTS.glob("*/*.csproj")))
names = {project.stem: project for project in projects}
if len(names) != len(projects):
    fail("Duplicate project stem detected")
if len(projects) != 15:
    fail(f"M0 manifest expects 15 projects, found {len(projects)}")

solution = parse_xml(ROOT / "SmartRenameStudio.slnx")
if solution is not None:
    listed_paths = set()
    for element in solution.iter("Project"):
        raw_path = element.attrib.get("Path", "")
        candidate = (ROOT / raw_path.replace("\\", "/")).resolve()
        listed_paths.add(candidate)
        if not candidate.is_file():
            fail(f"Solution references missing project: {raw_path}")
    for project in projects:
        if project.resolve() not in listed_paths:
            fail(f"Project missing from solution: {project.relative_to(ROOT)}")
    if len(listed_paths) != len(projects):
        fail("Solution manifest has duplicate or extra project entries")

central = parse_xml(ROOT / "Directory.Packages.props")
central_packages = {}
if central is not None:
    for element in central.iter("PackageVersion"):
        name, version = element.attrib.get("Include"), element.attrib.get("Version")
        if not name or not version:
            fail("PackageVersion missing Include or Version")
        elif name in central_packages:
            fail(f"Duplicate central version entry: {name}")
        else:
            central_packages[name] = version

references: dict[str, list[str]] = {}
for project in projects:
    xml = parse_xml(project)
    if xml is None:
        continue
    links = []
    for element in xml.iter("ProjectReference"):
        raw_path = element.attrib.get("Include", "")
        target_path = (project.parent / raw_path.replace("\\", "/")).resolve()
        if not target_path.is_file():
            fail(f"Missing project reference: {project.stem} -> {raw_path}")
        elif target_path.stem not in names:
            fail(f"Unknown project reference: {project.stem} -> {raw_path}")
        else:
            links.append(target_path.stem)
    references[project.stem] = links
    for element in xml.iter("PackageReference"):
        name = element.attrib.get("Include")
        if element.attrib.get("Version") is not None:
            fail(f"PackageReference version must be centralized: {project.stem}: {name}")
        if name not in central_packages:
            fail(f"Package missing central version: {project.stem}: {name}")
    target_frameworks = [element.text for element in xml.iter("TargetFramework")]
    expected = "net10.0-windows" if project.stem == "SmartRename.Desktop" else "net10.0"
    if target_frameworks != [expected]:
        fail(f"Unexpected TargetFramework: {project.stem} expected {expected}")
    if project.stem == "SmartRename.Desktop":
        if not any(e.tag == "UseWPF" and e.text == "true" for e in xml.iter()):
            fail("Desktop project requires UseWPF=true")

# Boundary policy: adapters implement Application contracts; no adapter-to-adapter
# coupling except Metadata.* -> Metadata and the Windows composition boundary.
# Desktop references Windows as a facade, not concrete filesystem/database adapters.
for module, dependencies in references.items():
    allowed: set[str] | None
    if module == "SmartRename.Domain":
        allowed = set()
    elif module == "SmartRename.Application":
        allowed = {"SmartRename.Domain"}
    elif module == "SmartRename.Desktop":
        allowed = {"SmartRename.Domain", "SmartRename.Application", "SmartRename.Windows"}
    elif module == "SmartRename.Cli":
        allowed = {"SmartRename.Domain", "SmartRename.Application"}
    elif module == "SmartRename.Windows":
        allowed = {"SmartRename.Domain", "SmartRename.Application", "SmartRename.Filesystem", "SmartRename.Persistence", "SmartRename.Rules",
                   "SmartRename.Metadata", "SmartRename.Metadata.ExifTool", "SmartRename.Metadata.Ffprobe",
                   "SmartRename.Metadata.Documents", "SmartRename.Mapping"}
    elif module.startswith("SmartRename.Metadata."):
        allowed = {"SmartRename.Domain", "SmartRename.Application", "SmartRename.Metadata"}
        if "SmartRename.Metadata" not in dependencies:
            fail(f"Metadata adapter must reference registry module: {module}")
    elif module.startswith("SmartRename.") and not module.endswith("Tests"):
        allowed = {"SmartRename.Domain", "SmartRename.Application"}
    else:
        allowed = None  # tests may reference production assemblies
    if allowed is not None:
        unexpected = set(dependencies) - allowed
        if unexpected:
            fail(f"Layer violation: {module} -> {', '.join(sorted(unexpected))}")

active: set[str] = set()
done: set[str] = set()


def visit(name: str) -> None:
    if name in active:
        fail(f"Circular project reference: {name}")
        return
    if name in done:
        return
    active.add(name)
    for dependency in references.get(name, ()):
        visit(dependency)
    active.remove(name)
    done.add(name)


for name in references:
    visit(name)

# This is intentionally limited to code and to direct mutations. Application
# or UI must not use System.IO file-mutation APIs. Domain is data only.
unsafe_mutation = re.compile(
    r"\b(?:System\.IO\.)?(?:File|Directory)\s*\.\s*"
    r"(?:Move|Copy|Delete|Replace|Create|CreateDirectory|WriteAllBytes|"
    r"WriteAllText|WriteAllLines|AppendAllText|AppendAllLines|OpenWrite)\s*\("
)
for module in ("SmartRename.Desktop", "SmartRename.Cli", "SmartRename.Application", "SmartRename.Domain"):
    directory = SRC / module
    for source in directory.rglob("*.cs"):
        for line_number, line in enumerate(source.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith(("//", "*", "///")):
                continue
            if unsafe_mutation.search(line):
                fail(f"Direct filesystem mutation forbidden: {source.relative_to(ROOT)}:{line_number}")

required = [
    "AGENTS.md", ".github/workflows/ci-windows.yml", "README.md",
    "docs/work-tracking/current-work.md", "docs/work-tracking/work-debt.md",
    "docs/product/functional-spec-v0.2.md", "docs/product/technical-spec-v0.3.md",
    "docs/architecture/adr/ADR-009-plan-approval.md",
    "tests/SmartRename.UnitTests/DomainRoundTripTests.cs",
    "tests/SmartRename.ContractTests/DependencyPolicyTests.cs",
]
for path in required:
    if not (ROOT / path).is_file():
        fail(f"Missing required file: {path}")

if errors:
    print("STATIC ARCHITECTURE GATE: FAIL")
    for error in errors:
        print(f"FAIL: {error}")
    sys.exit(1)

print("STATIC ARCHITECTURE GATE: PASS")
print(f"Projects: {len(projects)}; references: {sum(map(len, references.values()))}; central packages: {len(central_packages)}")
print("Verified: .slnx inventory, references, cycles, layers, NuGet central versions, UI mutation policy, required files")
print("NOTE: This is not a dotnet restore/build/test and does NOT complete M0.")
