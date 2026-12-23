using SmartRename.Domain;

namespace SmartRename.Application;

/// <summary>Read-only import. No formulas/macros/external links are evaluated.</summary>
public interface ITableSheetCatalogService
{
    Task<IReadOnlyList<string>> ListSheetsAsync(string path, CancellationToken ct);
}

public interface ITableImportService
{
    Task<TableDocument> ImportAsync(string path, TableImportOptions options, CancellationToken ct);
}

/// <summary>Exact deterministic joins. A mapping never grants permission to modify source files.</summary>
public interface ITableMappingService
{
    TableMappingResult Resolve(TableDocument table, IReadOnlyCollection<FileEntry> files,
        TableMappingOptions options, CancellationToken ct);
}

/// <summary>Manual reassignments must use a full, unambiguous Workspace-relative path.</summary>
public interface IManualTableMappingService
{
    TableMappingResult Apply(TableMappingResult previous, IReadOnlyCollection<FileEntry> files,
        IReadOnlyDictionary<int, string> selectedRelativePaths, CancellationToken ct);
}

public interface ITableNameTemplateService
{
    Task<TableMappingResult> ApplyTemplateAsync(TableDocument table, TableMappingResult mapping,
        IReadOnlyCollection<FileEntry> files, string template, IMetadataService metadata, CancellationToken ct);
}

public interface ITableReportExportService
{
    Task ExportCsvAsync(TableMappingResult result, string destinationFile, CancellationToken ct);
    Task ExportXlsxAsync(TableMappingResult result, string destinationFile, CancellationToken ct);
}
