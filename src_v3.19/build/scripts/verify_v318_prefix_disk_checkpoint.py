"""Source boundary guard for v3.18, not a C# compiler or Windows test."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SERVICE = ROOT / 'src/SmartRename.Filesystem/ReadOnlyVerifiedPrefixDiskCheckpointService.cs'
MODEL = ROOT / 'src/SmartRename.Domain/VerifiedPrefixDiskCheckpointModels.cs'
TESTS = ROOT / 'tests/SmartRename.UnitTests/M5VerifiedPrefixDiskCheckpointTests.cs'


def check(service: str, model: str, tests: str) -> list[str]:
    requirements = {
        'journal inspector': '_inspector.InspectAsync(operationId',
        'rebuild logical prefix': '_rehearsal.Inspect(snapshot, preview, preflight, schedule, evidence)',
        'reject symbolic staging': 'M5_CHECKPOINT_PHYSICAL_STAGE_UNBOUND',
        'validate Windows File ID': 'ValidId(item.Descriptor.FileSystemIdentity)',
        'reject alias identity': 'baselineIds.Add(item.Descriptor.FileSystemIdentity!)',
        'reject case alias': 'M5_CHECKPOINT_SOURCE_UNSAFE_OR_AMBIGUOUS',
        'reject parent junction': 'M5_CHECKPOINT_PARENT_UNSAFE',
        'two parent probes': 'secondParents = await ObserveAllAsync',
        'two file probes': 'secondFiles = await ObserveAllAsync',
        'compare independent observations': 'a == b && (hasExpected',
        'reject foreign target': 'a.Status == WindowsIdentityStatus.Missing',
        'check reparse leaf': '!a.IsDirectory && !a.IsReparsePoint',
        'check metadata drift': 'a.LastWriteUtc == scanned.LastWriteUtc',
        'return diagnostic only': 'issues.Count == 0)',
    }
    problems = [f'Missing guard: {name}' for name, needle in requirements.items() if needle not in service]
    no_write = ['File.Move(', 'File.Delete(', 'Directory.Move(', 'Directory.Delete(',
                'File.WriteAll', 'SetFileInformationByHandle(', 'IOperationExecutor', 'IRecoveryService']
    problems += [f'Forbidden mutation in checkpoint: {token}' for token in no_write if token in service]
    for flag in ['CanExecuteFileMutation => false', 'CanAutomaticallyUndo => false',
                 'CanAutomaticallyResume => false', 'CanAutomaticallyRecover => false',
                 'HasHeldFileLocks => false', 'IsAtomicDiskSnapshot => false']:
        if flag not in model: problems.append(f'Missing fail-closed flag: {flag}')
    for case in ['PreparedOnly_ObservesOriginalIdentityWithoutGrantingUndo',
                 'VerifiedChainPrefix_MatchesBothMovedAndNotYetMovedFiles',
                 'ReplacedFileId_RefusesCheckpoint',
                 'UnrelatedOccupantAtTarget_RefusesCheckpoint',
                 'ParentBecomesReparsePoint_RefusesCheckpoint',
                 'ChangingObservationBetweenPasses_RefusesCheckpoint',
                 'VerifiedPhysicalStagingCannotBeReconstructedFromSymbolicSlot',
                 'JournalWithUncertainStepCannotAttestCheckpoint',
                 'DuplicateBaselineIdentityCannotPass']:
        if case not in tests: problems.append(f'Missing C# regression case: {case}')
    return problems


def main():
    problems = check(SERVICE.read_text(encoding='utf-8'),
                     MODEL.read_text(encoding='utf-8'), TESTS.read_text(encoding='utf-8'))
    for issue in problems:
        print('FAIL:', issue)
    if problems: raise SystemExit(1)
    print('PASS: v3.18 prefix disk checkpoint source boundaries and 9 C# regressions present')

if __name__ == '__main__':
    main()
