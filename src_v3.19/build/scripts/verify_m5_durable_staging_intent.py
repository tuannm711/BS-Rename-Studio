#!/usr/bin/env python3
"""Source-boundary checks only. Does NOT compile or execute C# or prove Windows safety."""
from pathlib import Path
import re
ROOT=Path(__file__).resolve().parents[2]
reads={s:(ROOT/s).read_text(encoding='utf8') for s in [
 'src/SmartRename.Domain/DurableStagingIntentModels.cs',
 'src/SmartRename.Domain/PhysicalStagingCandidateDigest.cs',
 'src/SmartRename.Application/DurableStagingIntentService.cs',
 'src/SmartRename.Application/Contracts.cs',
 'src/SmartRename.Persistence/SqliteOperationJournal.cs',
 'src/SmartRename.Filesystem/ReadOnlyPhysicalStagingPreparationService.cs',
 'tests/SmartRename.UnitTests/M5DurableStagingIntentTests.cs',
]}
src=reads['src/SmartRename.Application/DurableStagingIntentService.cs']
models=reads['src/SmartRename.Domain/DurableStagingIntentModels.cs']
journal=reads['src/SmartRename.Persistence/SqliteOperationJournal.cs']
checks={
 'contract_declared': 'interface IDurableStagingIntentService' in reads['src/SmartRename.Application/Contracts.cs'],
 'journal_open': '"PhysicalStageIntentOpened"' in journal,
 'journal_item': '"PhysicalStageCandidateRecorded"' in journal,
 'journal_seal': '"PhysicalStageIntentSealed"' in journal,
 'fresh_separate_id': 'Guid.NewGuid()' in src,
 'read_only_result': 'public bool CanExecuteFileMutation => false;' in models,
 'no_auto_recovery': 'public bool CanAutomaticallyRecover => false;' in models,
 'no_reserved_name_claim': 'public bool HasReservedPhysicalNames => false;' in models,
 'sealing_after_item_loop': src.find('"PhysicalStageIntentSealed"') > src.find('"PhysicalStageCandidateRecorded"'),
 'verify_before_read': src.find('_reader.VerifyAsync') < src.find('_reader.ReadEventsAsync'),
 'partial_is_incomplete': 'StagingIntentStatus.Incomplete' in src,
 'verify_shared_digest': 'PhysicalStagingCandidateDigest.Calculate' in src and 'PhysicalStagingCandidateDigest.Calculate' in reads['src/SmartRename.Filesystem/ReadOnlyPhysicalStagingPreparationService.cs'],
 'unique_slot_check': 'slots.Add(e.SlotId)' in src,
 'unique_temp_path_check': 'targets.Add(e.ProposedTemporaryPath)' in src,
 'reject_rewritten_path': 'Path.GetFullPath(e.ProposedTemporaryPath)' in src,
 'reject_invalid_token': 'name.Substring(11, 32)' in src,
 'no_windows_file_mutation': all(x not in src for x in ('File.Move(', 'SetFileInformationByHandle(', 'File.Delete(', 'Directory.Move(')),
 'no_executable_registration': 'IDurableStagingIntentService' not in (ROOT/'src/SmartRename.Windows/WindowsWorkspaceComposition.cs').read_text(),
 'test_reopen': 'SealedIntent_SurvivesReopeningDatabaseWithoutRenamingFiles' in reads['tests/SmartRename.UnitTests/M5DurableStagingIntentTests.cs'],
 'test_interruption': 'InterruptedRecordingIsIncomplete' in reads['tests/SmartRename.UnitTests/M5DurableStagingIntentTests.cs'],
}
for k,v in checks.items():
 print(('PASS' if v else 'FAIL')+' '+k)
if not all(checks.values()): raise SystemExit(1)
print(f'PASS {len(checks)}/{len(checks)} structural checks (no .NET execution)')
