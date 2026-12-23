#!/usr/bin/env python3
"""Checks M2 v0.8 source wiring; DOES NOT validate C# build, runtime, or actual WPF visual layout."""
from pathlib import Path
import re
import xml.etree.ElementTree as ET
root=Path(__file__).resolve().parents[2]
issues=[]
ui=root/'src/SmartRename.Desktop/MainWindow.xaml'
vm=root/'src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs'
code=root/'src/SmartRename.Desktop/MainWindow.xaml.cs'
rule=root/'src/SmartRename.Rules/RuleCompiler.cs'
engine=root/'src/SmartRename.Rules/DeterministicPreviewService.cs'
domain=root/'src/SmartRename.Domain/RuleModels.cs'
model=root/'src/SmartRename.Desktop/ViewModels/AdvancedRuleRow.cs'
tests=root/'tests/SmartRename.UnitTests/M2AdvancedRulesTests.cs'
for f in (ui,vm,code,rule,engine,domain,model,tests):
    if not f.is_file(): issues.append(f'Missing {f.relative_to(root)}')
if not issues:
    try:
        root_element=ET.parse(ui).getroot()
    except ET.ParseError as e:
        issues.append(f'WPF XAML is not well-formed XML: {e}')
    else:
        onclick=set()
        for element in root_element.iter():
            for key,val in element.attrib.items():
                if key in ('Click','Loaded','Drop','DragOver','SelectionChanged'):
                    onclick.add(val)
        cpp=code.read_text(encoding='utf-8')
        for handler in onclick:
            if not re.search(r'\b'+re.escape(handler)+r'\s*\(',cpp):
                issues.append('No code-behind method for '+handler)
        for marker in ('AdvancedRules','SelectedRule','SelectedTrace','ConditionField','ConditionValue',
                       'ConditionOperator','Scope','PreviewAdvanced_Click','AdvancedUp_Click'):
            if marker not in ui.read_text(encoding='utf-8'):
                issues.append('XAML missing '+marker)
    for f,required in {
        vm:('AdvancedRulesChanged','PreviewAdvancedAsync','SetPreview(snapshot, validated)','InvalidatePreview()',
            'RefreshTrace()', 'AdvancedRules.Move(old, next)'),
        engine:('MatchesScope','MatchesCondition','MissingTokenException','Skipped: scope/condition'),
        rule:('condition.FieldKey','condition.Operator','RuleTargetScope'),
        domain:('RuleConditionOperator','RuleTargetScope','RuleCondition? Condition'),
        model:('ToDefinition()','Clone()','RuleTargetScope','Enabled'),
        tests:('RuleOrderAffectsResultsAndTraceShowsEachStep','MetadataConditionMissingBlocksInsteadOfSkipping',
               'DirectoryOnlyScopeDoesNotTouchFile','DisabledRuleDoesNotEvaluateOrGenerateTrace'),
    }.items():
        source=f.read_text(encoding='utf-8')
        for marker in required:
            if marker not in source: issues.append(f'Missing {marker} in {f.name}')
    for module in ('src/SmartRename.Rules', 'src/SmartRename.Desktop/ViewModels'):
        for f in (root/module).glob('*.cs'):
            source=f.read_text(encoding='utf-8')
            for forbidden in ('File.Move(', 'File.Copy(', 'File.Delete(', 'Directory.Move(', 'Directory.Delete(', 'Process.Start('):
                if forbidden in source: issues.append(f'Unsafe mutation reference in {f.name}: {forbidden}')
print('M2 ADVANCED UI STATIC GATE:', 'FAIL' if issues else 'PASS')
for i in issues: print('FAIL:',i)
print('NOTICE: Static check only. Windows dotnet restore/build/test and interactive UI verification remain required.')
raise SystemExit(bool(issues))
