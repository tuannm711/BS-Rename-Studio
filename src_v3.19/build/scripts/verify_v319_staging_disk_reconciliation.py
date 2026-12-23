"""Candidate staging-path boundary checks (static; NOT C# or Win32 acceptance)."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SERVICE = ROOT / 'src/SmartRename.Filesystem/ReadOnlyStagingDiskReconciliationService.cs'
MODEL = ROOT / 'src/SmartRename.Domain/ReadOnlyStagingDiskReconciliationModels.cs'
TESTS = ROOT / 'tests/SmartRename.UnitTests/M5StagingDiskReconciliationTests.cs'

REQUIRED = {
    'journal integrity': '_inspector.InspectAsync(operationId',
    'prefix independent rehearsal': '_rehearsal.Inspect(snapshot, preview, preflight, schedule, evidence)',
    'inspect sealed stage intent': '_intents.InspectAsync(stagingIntentId',
    'require sealed status': 'intent.Status != StagingIntentStatus.Sealed',
    'bind all candidates': '!intent.Entries.SequenceEqual(candidates.Candidates)',
    'recompute candidate digest': 'PhysicalStagingCandidateDigest.Calculate(',
    'require step sequence': 'stage[0].Sequence != c.StageStepSequence',
    'require correct File ID': 'source.FileSystemIdentity, c.ExpectedSourceIdentity',
    'reject stage collisions': 'monitored.Contains(c.ProposedTemporaryPath)',
    'reject same-directory violations': 'Path.GetDirectoryName(c.ProposedTemporaryPath)',
    'simulate verified prefix only': 'schedule.Steps.Take(proof.VerifiedForwardSteps)',
    'simulate physical stage path': 'c.ProposedTemporaryPath',
    'reject foreign occupancy': 'occupied.ContainsKey(to)',
    'two parent observations': 'p2 = await ObserveAsync(orderedParents',
    'two file observations': 'f2 = await ObserveAsync(orderedPaths',
    'deny parent reparse': 'a.IsReparsePoint',
    'deny leaf reparse': '!a.IsDirectory && !a.IsReparsePoint',
    'check stable Windows File ID': 'a.Identity.StableDisplay, source!.FileSystemIdentity',
    'check file metadata': 'a.LastWriteUtc == source.LastWriteUtc',
    'require unused candidate missing': 'a.Status == WindowsIdentityStatus.Missing',
    'diagnostic only': 'issues.Count == 0)',
}
FLAGS = ['HasVerifiedExecutedStageBinding => false', 'HasHeldFileLocks => false',
         'IsAtomicDiskSnapshot => false', 'CanExecuteFileMutation => false',
         'CanAutomaticallyUndo => false', 'CanAutomaticallyResume => false',
         'CanAutomaticallyRecover => false']
CASES = ['Swap_AfterVerifiedStage_DetectsFileAtCandidatePath',
         'Swap_AfterCompletePrefix_RequiresCandidateToBeMissingAgain',
         'ChangedStageIdentity_FailsClosed', 'MissingStageFile_FailsClosed',
         'UnsealedOrChangedIntent_RejectsBeforeAnyDiskProbing',
         'CandidatePathCollisionWithSource_IsRejected',
         'ObservationChangesBetweenPasses_FailsClosed',
         'UnverifiedStartedStep_RejectsBeforeDiskProbing',
         'PreparedOnly_RequiresCandidateNameToBeUnoccupied',
         'ParentReparsePoint_RejectsPositiveObservation']
FORBIDDEN = ['File.Move(', 'File.Delete(', 'File.WriteAll', 'Directory.Move(',
             'SetFileInformationByHandle(', 'AppendEventAsync(', 'CanExecuteFileMutation => true']

def check(service: str, model: str, tests: str) -> list[str]:
    problems = [f'missing: {name}' for name, token in REQUIRED.items() if token not in service]
    problems.extend(f'mutation or write forbidden: {token}' for token in FORBIDDEN if token in service)
    problems.extend(f'missing fail-closed flag: {flag}' for flag in FLAGS if flag not in model)
    problems.extend(f'missing xUnit regression: {case}' for case in CASES if case not in tests)
    return problems

if __name__ == '__main__':
    result = check(SERVICE.read_text(), MODEL.read_text(), TESTS.read_text())
    if result:
        for issue in result: print('FAIL:', issue)
        raise SystemExit(1)
    print(f'PASS: {len(REQUIRED)} staging reconciliation source invariants; '
          f'{len(FLAGS)} fail-closed flags; {len(CASES)} xUnit test cases written (NOT RUN)')
