"""M5 v1.8 source-level and API contract checks; NOT a C# runtime validation."""
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
read = lambda path: (ROOT / path).read_text(encoding="utf-8")
review = read("src/SmartRename.Application/ReadOnlyOperationReviewService.cs")
contracts = read("src/SmartRename.Application/Contracts.cs")
models = read("src/SmartRename.Domain/OperationReviewModels.cs")
digest = read("src/SmartRename.Domain/ValidatedPreviewDigest.cs")
preview = read("src/SmartRename.Rules/DeterministicPreviewService.cs")
journal = read("src/SmartRename.Persistence/SqliteOperationJournal.cs")
tests = read("tests/SmartRename.UnitTests/M5ReadOnlyReviewTests.cs")
windows = read("build/scripts/verify-current-windows.ps1")
checks = {
    "separate read-only review contract": "interface IOperationReviewService" in contracts and "Task<OperationReviewDraft> PrepareAsync" in contracts,
    "review cannot return ApprovedOperationPlan": "ApprovedOperationPlan" not in contracts[contracts.index("public interface IOperationReviewService"):contracts.index("public interface IOperationPlanner")],
    "review binds preview to snapshot fingerprint": "ValidatedPreviewDigest.Calculate(snapshot, changes)" in review and "M5_REVIEW_SNAPSHOT_STALE" in review,
    "rules use same digest calculator": "ValidatedPreviewDigest.Calculate(snapshot, checkedChanges)" in preview,
    "digest includes snapshot and final target": "snapshot.SnapshotDigest" in digest and "c.EffectiveTargetPath" in digest,
    "preflight is re-invoked for each draft": "_preflight.InspectAsync(snapshot, preview" in review,
    "preflight paths verified per row": "M5_REVIEW_PREFLIGHT_MISMATCH" in review and "change.EffectiveTargetPath" in review,
    "manifest includes paths and staging": "writer.Write(row.SourcePath)" in review and "writer.Write(row.TargetPath)" in review and "writer.Write(row.RequiresTemporaryStaging)" in review and "dependency.ToByteArray()" in review,
    "single-use pending and short expiry": "_pending.Remove(reviewId);  // single use" in review and "draft.ExpiresAtUtc" in review,
    "prior workspace review invalidated": "snapshot.WorkspaceId).Select" in review,
    "explicit consent, staging consent": "if (!userConfirmed)" in review and "!stagingAcknowledged" in review,
    "journal contains no user file paths": 'EventJson = JsonSerializer.Serialize' not in review and 'ReadOnly = true' in review and 'ExecutionAuthorized = false' in review,
    "journal allowlists review event": '"ReviewAcknowledged"' in journal,
    "no filesystem mutation APIs in review": not any(term in review for term in ("File.Move(", "File.Delete(", "File.Copy(", "Directory.Move(", "File.WriteAll", "File.Create(", "File.OpenWrite(")),
    "review cases include stale/consent/staging/expiry": all(s in tests for s in (
        "ExactPreview_CanBeReviewedAndAcknowledgedOnce", "ChangedWorkspaceOrTamperedPreview",
        "ForgedManifestAndAbsentUserConsent", "StagingNeedsSeparateAcknowledgement",
        "ExpiredReviewCannotBeAcknowledged", "BlockedPreflightIsNotReviewable",
        "JournalFailureCannotClaimReviewRecorded", "NewReviewForSameWorkspaceInvalidatesOldReview",
        "PreflightPathMismatchIsRejected")),
    "Windows verifier includes v1.8 gate": "'verify_m5_review.py'" in windows,
    "architecture ADR exists": (ROOT / "docs/architecture/adr/ADR-024-m5-readonly-review-acknowledgement.md").is_file(),
}
for path in ROOT.rglob("*.csproj"):
    ET.parse(path)
checks["all csproj XML parse"] = True
for label, passed in checks.items():
    print(("PASS" if passed else "FAIL") + ": " + label)
if not all(checks.values()):
    raise SystemExit("M5 v1.8 review static checks failed")
print(f"M5 v1.8 STATIC CHECK PASS ({len(checks)} checks); C# runtime NOT tested.")
