#!/usr/bin/env python3
"""v3.14 structural guard + independent, NON-C# Unicode occupancy reference cases.
Does not compile or execute the application. False PASS is a release blocker.
"""
from pathlib import Path
import unicodedata

BASE = Path(__file__).resolve().parents[2]
SOURCES = {
    "preview": BASE / "src/SmartRename.Rules/DeterministicPreviewService.cs",
    "preflight": BASE / "src/SmartRename.Filesystem/ReadOnlyExecutionPreflightService.cs",
    "schedule": BASE / "src/SmartRename.Filesystem/ReadOnlyRenameScheduleService.cs",
    "m2tests": BASE / "tests/SmartRename.UnitTests/M2RulesPreviewTests.cs",
    "m5tests": BASE / "tests/SmartRename.UnitTests/M5ReadOnlyPreflightTests.cs",
    "scheduletests": BASE / "tests/SmartRename.UnitTests/M5ReadOnlyRenameScheduleTests.cs",
}
GUARDS = (
    ("preview", "FILE_TARGET_SOURCE_ALIAS"),
    ("preview", "FILE_BATCH_SOURCE_ALIAS"),
    ("preview", "sourceGroups.Where(g => g.Count() == 1)"),
    ("preflight", "M5_SOURCE_TARGET_UNICODE_ALIAS"),
    ("preflight", "M5_SOURCE_ALIAS"),
    ("preflight", "canonicalSources.TryGetValue(CollisionKey(change.EffectiveTargetPath)"),
    ("schedule", "M5_SCHEDULE_UNICODE_ALIAS"),
    ("schedule", "M5_SCHEDULE_SOURCE_ALIAS"),
    ("schedule", "sourcesByAlias.TryGetValue(CollisionKey(row.TargetPath)"),
    ("m2tests", "MovingSourceCannotBeReusedThroughDifferentUnicodeSpelling"),
    ("m2tests", "SelfUnicodeNormalizationRenameDoesNotPretendToBeAnOrdinaryFreeTarget"),
    ("m5tests", "MovingUnicodeSourceAliasIsBlockedEvenWhenTargetIsReportedMissing"),
    ("m5tests", "SelfUnicodeSourceAliasIsBlockedAtPreflight"),
    ("scheduletests", "InjectedPreflightCannotHideMovingSourceUnicodeAlias"),
    ("scheduletests", "OrdinaryExactSpellingDependencyRemainsSupported"),
)

def collision_key(path):
    # Model of Windows path policy: preserve parent string, NFC only basename.
    parent, _, basename = path.rpartition("\\")
    return parent.casefold(), unicodedata.normalize("NFC", basename).casefold()

def aliases_source_differently(sources, target):
    if not sources: return False
    target_key = collision_key(target)
    matches = [source for source in sources if collision_key(source) == target_key]
    return bool(matches and not any(source.casefold() == target.casefold() for source in matches))

def run():
    checked = 0
    for component, guard in GUARDS:
        assert guard in SOURCES[component].read_text(encoding="utf-8"), f"guard missing: {component} {guard}"
        checked += 1
    cases = [
        ("NFC moving occupied", [r"C:\batch\Café.txt", r"C:\batch\Other.txt"], r"C:\batch\Cafe\u0301.txt", True),
        ("NFD self alias", [r"C:\batch\Café.txt"], r"C:\batch\Cafe\u0301.txt", True),
        ("exact moving occupied", [r"C:\batch\Café.txt"], r"C:\batch\Café.txt", False),
        ("case-only occupancy", [r"C:\batch\Report.TXT"], r"C:\batch\report.txt", False),
        ("other folder", [r"C:\batch\A\Café.txt"], r"C:\batch\B\Cafe\u0301.txt", False),
        ("distinct Unicode parent", [r"C:\batch\Café\A.txt"], r"C:\batch\Cafe\u0301\A.txt", False),
        ("free target", [r"C:\batch\Other.txt"], r"C:\batch\New.txt", False),
    ]
    for label, sources, target, expected in cases:
        sources = [p.replace(r"\u0301", "\u0301") for p in sources]
        target = target.replace(r"\u0301", "\u0301")
        actual = aliases_source_differently(sources, target)
        assert actual == expected, f"reference policy disagrees: {label} {actual} != {expected}"
        checked += 1
    print(f"v3.14 unicode source-alias: {checked}/{checked} source/reference checks PASS (NOT C# compiled)")

if __name__ == "__main__": run()
