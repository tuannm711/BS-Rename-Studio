using System.Collections.ObjectModel;
using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Desktop.ViewModels;

/// <summary>Read-only table mapping workflow; intentionally shares the workspace snapshot.</summary>
public sealed partial class WorkspaceViewModel
{
    private readonly ITableImportService? _tableImporter;
    private readonly ITableMappingService? _tableMapper;
    private readonly ITableReportExportService? _tableExporter;
    private readonly IManualTableMappingService? _manualTableMapper;
    private readonly ITableNameTemplateService? _tableTemplateService;
    private readonly ITableSheetCatalogService? _tableSheetCatalog;
    private string _mappingSourcePath = "";
    public string MappingSourcePath { get => _mappingSourcePath; private set => Set(ref _mappingSourcePath,value); }
    public ObservableCollection<string> MappingSheets { get; } = new();
    private readonly Dictionary<int,string> _manualAssignments = new();
    private string _mappingManualRow = "";
    private string _mappingManualPath = "";
    private string _mappingTemplate = "{Table.NewName}";
    private bool _mappingApplyTemplate;
    private TableDocument? _importedTable;
    private TableMappingResult? _mappingResult;
    private string _mappingKeyColumn = "";
    private string _mappingTargetColumn = "";
    private string _mappingParentColumn = "";
    private TableMatchMode _mappingMode = TableMatchMode.RelativePath;
    private string _mappingCsvDelimiter = ",";
    private string _mappingEncoding = "utf-8";
    private string _mappingSheetName = "";
    private bool _mappingAllowCachedFormulaValues;
    private string _mappingStatus = "Import a CSV/XLSX table, choose match keys, then inspect results. Read-only.";
    private string _importedTableName = "No table imported";

    public string MappingCsvDelimiter { get => _mappingCsvDelimiter; set => Set(ref _mappingCsvDelimiter, value); }
    public string MappingEncoding { get => _mappingEncoding; set => Set(ref _mappingEncoding, value); }
    public string MappingSheetName { get => _mappingSheetName; set => Set(ref _mappingSheetName, value); }
    public bool MappingAllowCachedFormulaValues
    {
        get => _mappingAllowCachedFormulaValues;
        set
        {
            if (!Set(ref _mappingAllowCachedFormulaValues, value)) return;
            // Changing trust policy invalidates the already imported table and its preview.
            _importedTable = null;
            ResetMappingResult();
            MappingColumns.Clear();
            ImportedTableName = "Re-import required after formula trust setting changed";
            MappingStatus = "Formula cache trust changed. Import the selected table again.";
            Notify(nameof(CanResolveMapping));
        }
    }
    public string MappingManualRow { get => _mappingManualRow; set => Set(ref _mappingManualRow,value); }
    public string MappingManualPath { get => _mappingManualPath; set => Set(ref _mappingManualPath,value); }
    public string MappingNameTemplate { get => _mappingTemplate; set { if (Set(ref _mappingTemplate,value)) ResetMappingResult(); } }
    public bool MappingApplyTemplate { get => _mappingApplyTemplate; set { if (Set(ref _mappingApplyTemplate,value)) ResetMappingResult(); } }
    public ObservableCollection<string> MappingColumns { get; } = new();
    public ObservableCollection<MappingDisplayRow> MappingRows { get; } = new();
    public IReadOnlyList<TableMatchMode> MappingModes { get; } = Enum.GetValues<TableMatchMode>();
    public string ImportedTableName { get => _importedTableName; private set => Set(ref _importedTableName, value); }
    public string MappingStatus { get => _mappingStatus; private set => Set(ref _mappingStatus, value); }
    public string MappingKeyColumn { get => _mappingKeyColumn; set { if (Set(ref _mappingKeyColumn, value)) ResetMappingResult(); } }
    public string MappingTargetColumn { get => _mappingTargetColumn; set { if (Set(ref _mappingTargetColumn, value)) ResetMappingResult(); } }
    public string MappingParentColumn { get => _mappingParentColumn; set { if (Set(ref _mappingParentColumn, value)) ResetMappingResult(); } }
    public TableMatchMode MappingMode { get => _mappingMode; set { if (Set(ref _mappingMode, value)) ResetMappingResult(); } }
    public bool CanResolveMapping => CanFilter && _importedTable is not null;
    public bool CanExportMapping => !IsBusy && _mappingResult is not null;

    private void ResetMappingResult()
    {
        ClearReviewablePreview();
        _mappingResult = null;
        _previewResults.Clear();
        foreach (var file in Files) file.PreviewName = "—";
        SelectedTrace.Clear();
        MappingRows.Clear();
        Notify(nameof(CanExportMapping));
    }
    private void ClearMapping()
    {
        _importedTable = null;
        ResetMappingResult();
        MappingColumns.Clear();
        MappingSheets.Clear();
        MappingSourcePath = "";
        _manualAssignments.Clear();
        ImportedTableName = "No table imported";
        MappingStatus = "Workspace changed. Import a table for this Workspace.";
        Notify(nameof(CanResolveMapping));
    }

    public Task SelectTableSourceAsync(string path) => RunUiOperationAsync(async ct =>
    {
        if (_tableSheetCatalog is null) throw new InvalidOperationException("Sheet reader not configured.");
        var names = await _tableSheetCatalog.ListSheetsAsync(path,ct);
        ResetMappingResult();
        _importedTable = null;
        MappingColumns.Clear();
        _manualAssignments.Clear();
        MappingSheets.Clear();
        foreach (var sheet in names) MappingSheets.Add(sheet);
        MappingSourcePath = path;
        MappingSheetName = names.FirstOrDefault() ?? "";
        ImportedTableName = "Source selected: " + Path.GetFileName(path);
        MappingStatus = names.Count > 0 ? "Select a sheet, then import. No file changes." :
            "CSV selected. Click Import selected table.";
        Notify(nameof(CanResolveMapping));
    });

    public Task ImportSelectedTableAsync() =>
        string.IsNullOrWhiteSpace(MappingSourcePath)
        ? Task.CompletedTask : ImportTableAsync(MappingSourcePath);

    public Task ImportTableAsync(string path) => RunUiOperationAsync(async ct =>
    {
        if (_tableImporter is null) { MappingStatus = "Table reader is not configured."; return; }
        MappingStatus = "Reading table (no formulas or macros are executed)…";
        if (MappingCsvDelimiter.Length != 1 || MappingCsvDelimiter[0] is '\n' or '\r' or '"')
            throw new ArgumentException("CSV delimiter must be one character other than quote/newline.");
        var options = new TableImportOptions(
            string.IsNullOrWhiteSpace(MappingSheetName) ? null : MappingSheetName.Trim(),
            MappingCsvDelimiter[0], MappingEncoding.Trim(),
            AllowCachedFormulaValues: MappingAllowCachedFormulaValues);
        var imported = await Task.Run(() => _tableImporter.ImportAsync(path, options, ct), ct);
        ResetMappingResult();
        _manualAssignments.Clear();
        _importedTable = imported;
        MappingColumns.Clear();
        foreach (var name in imported.Columns) MappingColumns.Add(name);
        MappingKeyColumn = imported.Columns.FirstOrDefault(c => c.Equals("RelativePath", StringComparison.OrdinalIgnoreCase))
            ?? imported.Columns.FirstOrDefault() ?? "";
        MappingTargetColumn = imported.Columns.FirstOrDefault(c => c.Equals("NewName", StringComparison.OrdinalIgnoreCase))
            ?? imported.Columns.Skip(1).FirstOrDefault() ?? MappingKeyColumn;
        MappingParentColumn = imported.Columns.FirstOrDefault(c => c.Equals("ParentFolder", StringComparison.OrdinalIgnoreCase)) ?? "";
        ImportedTableName = $"{imported.SourceName} ({imported.Rows.Length:N0} rows; {imported.SheetName ?? "CSV"})";
        MappingStatus = MappingAllowCachedFormulaValues
            ? "Table loaded using optional formula-cache trust. Cached values may be stale; verify every preview. No files changed."
            : "Table loaded. Formula cells were not permitted. Choose columns and click Match / Preview. No files changed.";
        Notify(nameof(CanResolveMapping));
    });

    public Task ResolveTableMappingAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null || _importedTable is null || _tableMapper is null) return;
        var tableAtStart = _importedTable;
        var templateAtStart = MappingNameTemplate;
        var useTemplate = MappingApplyTemplate;
        var assignmentsAtStart = _manualAssignments.ToDictionary(x => x.Key,x => x.Value);
        var workspaceAtStart = _activeWorkspaceId.Value;
        var options = new TableMappingOptions(MappingMode, MappingKeyColumn, MappingTargetColumn,
            MappingMode == TableMatchMode.NameAndParent ? MappingParentColumn : null);
        ResetMappingResult();
        var revision = _previewRevision;
        MappingStatus = "Matching imported rows to indexed files (read-only)…";
        var emptyRuleSet = new RuleSetDefinition(1, Guid.NewGuid(), "Mapping base preview",
            ImmutableArray<RuleDefinition>.Empty, ImmutableArray<RuleSortDefinition>.Empty);
        var snapshot = await _coordinator.CreatePreviewSnapshotAsync(workspaceAtStart,emptyRuleSet,ct);
        var result = await Task.Run(() => _tableMapper.Resolve(tableAtStart, snapshot.Files, options, ct),ct);
        if (assignmentsAtStart.Count > 0)
        {
            if (_manualTableMapper is null) throw new InvalidOperationException("Manual mapper is not configured.");
            result = _manualTableMapper.Apply(result,snapshot.Files,assignmentsAtStart,ct);
        }
        if (useTemplate)
        {
            if (_tableTemplateService is null || _metadata is null)
                throw new InvalidOperationException("Template metadata provider is not configured.");
            result = await _tableTemplateService.ApplyTemplateAsync(tableAtStart,result,snapshot.Files,
                templateAtStart,_metadata,ct);
        }
        if (_activeWorkspaceId != workspaceAtStart || !ReferenceEquals(tableAtStart,_importedTable) ||
            templateAtStart != MappingNameTemplate || useTemplate != MappingApplyTemplate ||
            assignmentsAtStart.Count != _manualAssignments.Count ||
            assignmentsAtStart.Any(x => !_manualAssignments.TryGetValue(x.Key,out var updated) || x.Value != updated) ||
            options != new TableMappingOptions(MappingMode,MappingKeyColumn,MappingTargetColumn,
                MappingMode == TableMatchMode.NameAndParent ? MappingParentColumn : null))
        { MappingStatus = "Source, Workspace or mapping settings changed; stale result discarded."; return; }
        MappingRows.Clear();
        foreach (var row in result.Snapshot.Rows.Take(2000)) MappingRows.Add(new MappingDisplayRow(row));
        var manualNames = result.Snapshot.Rows.Where(r => r.MatchStatus == MappingMatchStatus.Matched && r.FileItemId.HasValue)
            .ToDictionary(r => r.FileItemId!.Value,r => r.ProposedName!);
        var validation = await _preview.ValidateAsync(snapshot,manualNames,ct);
        if (_activeWorkspaceId != workspaceAtStart || !ReferenceEquals(tableAtStart,_importedTable) ||
            revision != _previewRevision)
        { ResetMappingResult(); MappingStatus = "Workspace or mapping changed during preview; discarded."; return; }
        _mappingResult = result;
        SetPreview(snapshot, validation);
        MappingStatus = $"Matched {result.Matched:N0}, unmatched {result.Unmatched:N0}, ambiguous {result.Ambiguous:N0}, " +
            $"duplicate {result.Duplicate:N0}, rejected {result.Rejected:N0}. " +
            $"Preview blocked: {validation.Changes.Count(c=>c.State==PreviewState.Blocked):N0}. " +
            "Showing up to 2,000 mapping rows. Disk conflicts are NOT checked; execution disabled.";
        Notify(nameof(CanExportMapping));
        StatusMessage = MappingStatus;
    });

    public async Task ApplyManualMappingAsync()
    {
        if (!int.TryParse(MappingManualRow,System.Globalization.NumberStyles.None,
                System.Globalization.CultureInfo.InvariantCulture,out var row) || row < 2 ||
            string.IsNullOrWhiteSpace(MappingManualPath))
        { MappingStatus = "Enter a table row number and exact Workspace-relative path."; return; }
        if (_importedTable is null || !_importedTable.Rows.Any(r=>r.SourceLine==row))
        { MappingStatus = "Table row does not exist."; return; }
        _manualAssignments[row] = MappingManualPath;
        await ResolveTableMappingAsync();
    }

    public async Task PreviewTableTemplateAsync()
    {
        MappingApplyTemplate = true;
        await ResolveTableMappingAsync();
    }

    public Task ExportTableMappingAsync(string path) => RunUiOperationAsync(async ct =>
    {
        if (_tableExporter is null || _mappingResult is null) return;
        var result = _mappingResult;
        if (string.Equals(Path.GetExtension(path),".xlsx",StringComparison.OrdinalIgnoreCase))
            await _tableExporter.ExportXlsxAsync(result,path,ct);
        else if (string.Equals(Path.GetExtension(path),".csv",StringComparison.OrdinalIgnoreCase))
            await _tableExporter.ExportCsvAsync(result,path,ct);
        else throw new ArgumentException("Select CSV or XLSX for export.");
        MappingStatus = "Mapping report exported as text-only cells (formula injection protected). No files renamed.";
        StatusMessage = MappingStatus;
    });
}

public sealed class MappingDisplayRow
{
    public MappingDisplayRow(MappingRow row)
    {
        Row = row.SourceRowNumber;
        Key = row.KeyText;
        ProposedName = row.ProposedName ?? "";
        Status = row.MatchStatus.ToString();
        Explanation = row.Explanation;
        Errors = string.Join("; ",row.Issues.Select(i=>i.Code));
    }
    public int Row { get; }
    public string Key { get; }
    public string ProposedName { get; }
    public string Status { get; }
    public string Explanation { get; }
    public string Errors { get; }
}
