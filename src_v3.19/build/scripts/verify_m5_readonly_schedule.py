#!/usr/bin/env python3
"""Source contract checks for v2.0 logical scheduling. NOT C# compilation or tests."""
from pathlib import Path
import re
root=Path(__file__).resolve().parents[2]
read=lambda p:(root/p).read_text(encoding='utf-8')
model=read('src/SmartRename.Domain/ReadOnlyRenameScheduleModels.cs')
service=read('src/SmartRename.Filesystem/ReadOnlyRenameScheduleService.cs')
contracts=read('src/SmartRename.Application/Contracts.cs')
tests=read('tests/SmartRename.UnitTests/M5ReadOnlyRenameScheduleTests.cs')
checks={
 'symbolic slot model defined': all(x in model for x in ('LogicalRenameKind','StageInReservedSlot','FinalizeReservedSlot','TemporarySlotId')),
 'scheduler only reads preview and preflight': all(x in service for x in ('ValidatedPreviewDigest.Calculate','CanContinueToApprovalDesign','M5_SCHEDULE_STALE','M5_SCHEDULE_PREFLIGHT_BLOCKED')),
 'source, target and dependencies re-validated': all(x in service for x in ('M5_SCHEDULE_DEPENDENCY_MISMATCH','M5_SCHEDULE_DUPLICATE_PATH','M5_SCHEDULE_STATIONARY_OCCUPANT','M5_SCHEDULE_ROW_UNSAFE')),
 'no-op entries do not take scheduling steps': 'if (!noop) active.Add(row);' in service,
 'cycle pivot is selected by traversing graph': all(x in service for x in ('FindCyclePivot','trail.Skip(first)','occupied.TryGetValue(row.TargetPath')),
 'staging requires preflight disclosure': 'M5_SCHEDULE_STAGING_UNDECLARED' in service,
 'schedule has bounded steps': all(x in service for x in ('maxSteps = active.Count * 2','steps.Count > maxSteps')),
 'digest versions and ordered content': all(x in service for x in ('SmartRename-LogicalSchedule-v1','SHA256.HashData','writer.Write(s.Sequence)')),
 'no filesystem writes or native execution': not re.search(r'\b(?:File|Directory)\s*\.\s*(?:Move|Copy|Delete|Create|Write|Replace)\s*\(',service),
 'no authorized operation types or journal write': not any(x in service for x in ('ApprovedOperationPlan','IOperationExecutor','AppendEventAsync','FileStream','CreateFileW')),
 'read-only interface included': 'IReadOnlyRenameScheduleService' in contracts,
 'test scenarios included': all(x in tests for x in ('TwoFileSwap_','ThreeWayCycle_','Chain_','CaseOnly_','StationaryOccupant_','DuplicateTarget_','TamperedPreviewDigest_','UndeclaredStaging_','DependencyMismatches_','UnchangedFolderInWorkspace_')),
 'source tests remain explicitly unexecuted': 'Source candidate' in read('docs/work-tracking/m5-logical-schedule-v2.0-progress.md'),
}
for name,ok in checks.items(): print(f"{'PASS' if ok else 'FAIL'}: {name}")
print(f'Source-only scheduling checks {sum(checks.values())}/{len(checks)}; NO C# compilation or runtime verification')
if not all(checks.values()): raise SystemExit(1)
