"""M5 read-only source/contract verification, not a C# execution or Windows build test."""
from pathlib import Path
import xml.etree.ElementTree as ET
r=Path(__file__).resolve().parents[2]
read=lambda p:(r/p).read_text(encoding='utf-8')
service=read('src/SmartRename.Filesystem/ReadOnlyExecutionPreflightService.cs')
probe=read('src/SmartRename.Filesystem/FileSystemPathObservationReader.cs')
contract=read('src/SmartRename.Application/Contracts.cs')
domain=read('src/SmartRename.Domain/ExecutionPreflightModels.cs')
tests=read('tests/SmartRename.UnitTests/M5ReadOnlyPreflightTests.cs')
checks={
  'preflight contract kept distinct from executor': 'interface IExecutionPreflightService' in contract and 'interface IOperationExecutor' in contract,
  'read-only result is not ApprovedOperationPlan': 'ExecutionPreflightResult' in domain and 'ApprovedOperationPlan' not in domain,
  'source mutation forbidden in preflight files': not any(x in service+'\n'+probe for x in ['File.Move(', 'File.Delete(', 'File.Copy(', 'Directory.Move(', 'Directory.Delete(', 'File.WriteAll', 'File.Create(', 'File.OpenWrite(']),
  'source fingerprint check': 'M5_SOURCE_CHANGED' in service and 'LastWriteUtc' in service and 'SizeBytes' in service,
  'filesystem unavailable blocks': 'M5_TARGET_UNAVAILABLE' in service and 'PathObservationStatus.Unavailable' in probe,
  'reparse detection': 'M5_UNSAFE_PARENT' in service and 'FileAttributes.ReparsePoint' in probe,
  'external collision detection': 'M5_TARGET_OCCUPIED' in service,
  'dependency cycle + case-only staging': 'RequiresTemporaryStaging' in service and 'processed.UnionWith(chain)' in service,
  'unchanged folders skipped': 'if (noop)' in service,
  'cross-folder operations not silently allowed': 'M5_MOVE_UNSUPPORTED' in service and 'M5_DIRECTORY_UNSUPPORTED' in service,
  'does not issue approval or plan': 'ApprovedOperationPlan' not in service and 'OperationPlan(' not in service,
  'tests cover occupied, cycle, stale, symlink, directory, no-op': all(x in tests for x in ['SwapCycle_', 'TargetOccupiedOutsideBatch_', 'ChangedSourceSize_', 'ReparsePointParent_', 'UnchangedFolder_', 'DirectoryRename_']),
  'all project files parse': all(ET.parse(f) is not None for f in r.rglob('*.csproj')),
  'ADR and progress recorded': (r/'docs/architecture/adr/ADR-022-m5-readonly-execution-preflight.md').is_file() and (r/'docs/work-tracking/m5-preflight-v1.6-progress.md').is_file(),
}
for name,passed in checks.items(): print(('PASS' if passed else 'FAIL')+': '+name)
assert all(checks.values()), 'M5 static validation failed'
print(f'M5 STATIC SOURCE CHECK PASS ({len(checks)} checks). C# build/xUnit and WPF NOT run.')
