#!/usr/bin/env python3
"""M5 v2.4 source-only contract checks. NOT C# compilation or state-machine tests."""
from pathlib import Path
import sys
r = Path(__file__).resolve().parents[2]
read = lambda p: (r / p).read_text(encoding='utf-8')
code = read('src/SmartRename.Application/ExecutionEvidenceReplay.cs')
model = read('src/SmartRename.Domain/DurableExecutionReplayModels.cs')
tests = read('tests/SmartRename.UnitTests/M5DurableReplayTests.cs')
contracts = read('src/SmartRename.Application/Contracts.cs')
ps = read('build/scripts/verify-current-windows.ps1')
checks = {
    'read-only replay source exists': 'static class ExecutionEvidenceReplay' in code,
    'schema v2 required': 'ProtocolVersion = 2' in code and 'PlanPrepared' in code,
    'strict transitions intent/start/apply/verify': all(x in code for x in ['"StepIntent" when old == ExecutionEvidenceStepPhase.Pending', '"StepStarted" when old == ExecutionEvidenceStepPhase.IntentRecorded', '"StepApplied" when old == ExecutionEvidenceStepPhase.Started', '"StepVerified" when old == ExecutionEvidenceStepPhase.Applied']),
    'bounds step count': 'MaxSteps = 10_000' in code,
    'digest consistency check': 'data.ScheduleDigest != digest' in code,
    'completed requires verified': 'phases.Any(p => p != ExecutionEvidenceStepPhase.Verified)' in code,
    'reports restart ambiguity': 'NeedsDiskInspectionAfterStart' in code and 'NeedsDiskInspectionAfterApply' in code,
    'no automatic resume/undo': 'public bool CanAutomaticallyResume => false' in model and 'public bool CanAutomaticallyUndo => false' in model,
    'integrity verified before read': 'await _reader.VerifyAsync' in code and 'await _reader.ReadEventsAsync' in code,
    'read-only interface available': 'interface IReadOnlyExecutionStateInspector' in contracts,
    'no filesystem mutations or journal appends in replay': all(x not in code for x in ['File.Move(', 'File.Delete(', 'Directory.Move(', 'SetFileInformationByHandle(', '.AppendEventAsync(', 'CreateFile(']),
    'not registered as executor': 'ExecutionEvidenceReplay' not in read('src/SmartRename.Application/ServiceRegistration.cs'),
    'tests cover crash ambiguity + damaged journal': 'SqliteJournalAfterRestartIsInspectedReadOnly' in tests and 'SqliteTamperCannotBeReplayed' in tests,
    'tests cover transition order + completion': 'OutOfOrderDuplicateOrMismatchedScheduleIsInvalid' in tests and 'CompletedRequiresEveryStepVerifiedAndTerminal' in tests,
    'Windows gate includes v2.4': 'verify_m5_durable_replay.py' in ps,
}
for name, passed in checks.items():
    print(('PASS' if passed else 'FAIL') + ': ' + name)
print(f'v2.4 static checks: {sum(checks.values())}/{len(checks)} (NO .NET build or xUnit executed)')
sys.exit(0 if all(checks.values()) else 1)
