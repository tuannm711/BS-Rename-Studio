"""M5 v1.7 static contract and SQLite schema test; NOT a C# build/test."""
from pathlib import Path
import sqlite3
import tempfile
import re
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
read = lambda name: (ROOT / name).read_text(encoding="utf-8")
impl = read("src/SmartRename.Persistence/SqliteOperationJournal.cs")
contracts = read("src/SmartRename.Application/Contracts.cs")
models = read("src/SmartRename.Domain/OperationJournalModels.cs")
tests = read("tests/SmartRename.UnitTests/M5OperationJournalTests.cs")
runner = read("build/scripts/verify-current-windows.ps1")
source_files = [impl, read("src/SmartRename.Persistence/SqliteWorkspaceRepository.cs")]
checks = {
    "read + write journal contracts are separate": "interface IOperationJournalReader" in contracts and "interface IOperationJournal" in contracts,
    "journal implements both contracts": "IOperationJournal, IOperationJournalReader" in impl,
    "journal stored separately from workspace": '"operations.db"' in impl and '"workspace.db"' not in impl,
    "journal uses SQLite WAL plus FULL synchronous": "PRAGMA journal_mode=WAL" in impl and "PRAGMA synchronous=FULL" in impl,
    "event append uses transaction commit": "BeginTransactionAsync" in impl and "await tx.CommitAsync" in impl,
    "read and audit replay reject broken sequence": "Non-contiguous sequence" in impl and "PreviousDigest" in models,
    "durable head guards last event truncation": "OperationHeads" in impl and "Journal tail was removed" in impl,
    "event payload requires valid bounded JSON": "MaxPayloadBytes = 65536" in impl and "JsonDocument.Parse" in impl,
    "unknown event types rejected": "AllowedTypes.Contains(eventType)" in impl,
    "journal has no source-file changes": not any(x in impl for x in ["File.Move(", "File.Delete(", "File.Copy(", "Directory.Move(", "Directory.Delete(", "File.WriteAll", "File.Create(", "File.OpenWrite("]),
    "existing executor remains unimplemented": "class FileMutationExecutor" not in "\n".join(source_files) and "interface IOperationExecutor" in contracts,
    "journal failure / tamper xUnit cases authored": all(x in tests for x in ["JournalPersistsAfterRestart", "InvalidEventsRejected", "MutatedJournalCannotBeRead", "DeletedTailIsDetected", "ConcurrentAppends", "CancellationDoesNotWrite", "NewerDatabaseVersion"]),
    "Windows verifier includes M5 gate": "'verify_m5_journal.py'" in runner,
    "ADR-023 exists": (ROOT / "docs/architecture/adr/ADR-023-m5-durable-journal-before-execution.md").is_file(),
}
for csproj in ROOT.rglob("*.csproj"):
    ET.parse(csproj)
checks["all project XML valid"] = True

# Run *the actual SQL migration text* through SQLite with an isolated temp DB.
match = re.search(r'(CREATE TABLE OperationEvents \(.*?PRAGMA user_version=1;)', impl, re.S)
if match:
    with tempfile.TemporaryDirectory(prefix="srs-journal-schema-") as td:
        db = Path(td) / "test-operations.db"
        con = sqlite3.connect(str(db))
        try:
            con.execute("PRAGMA journal_mode=WAL")
            con.execute("PRAGMA synchronous=FULL")
            con.executescript(match.group(1))
            version = con.execute("PRAGMA user_version").fetchone()[0]
            con.execute("INSERT INTO OperationEvents VALUES (?,?,?,?,?,?,?)", ("op",1,"PlanPrepared","{}","2026-10-31T00:00:00+00:00","GENESIS","ABC"))
            con.execute("INSERT INTO OperationHeads VALUES (?,?,?,?)", ("op",1,"ABC","2026-10-31T00:00:00+00:00"))
            con.commit()
            rejected_sequence = False
            try:
                con.execute("INSERT INTO OperationEvents VALUES (?,?,?,?,?,?,?)", ("op",1,"StepIntent","{}","2026-10-31T00:00:00+00:00","ABC","DEF"))
            except sqlite3.IntegrityError:
                rejected_sequence = True
            # A read-only test of the two-table journal schema; the C# append implementation is NOT executed here.
            checks["SQL migration executes and rejects duplicate seq"] = version == 1 and rejected_sequence
            checks["journal head table exists"] = con.execute("SELECT LastSequence FROM OperationHeads WHERE OperationId='op'").fetchone() == (1,)
        finally:
            con.close()
else:
    checks["SQL migration executes and rejects duplicate seq"] = False
    checks["journal head table exists"] = False

for name, ok in checks.items():
    print(("PASS" if ok else "FAIL") + ": " + name)
if not all(checks.values()):
    raise SystemExit("M5 v1.7 static/SQLite-source checks failed")
print(f"M5 v1.7 STATIC + SQL SCHEMA CHECK PASS ({len(checks)} checks). C# runtime NOT tested.")
