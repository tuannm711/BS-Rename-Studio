using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

public sealed class TableImportDispatcher : ITableImportService, ITableSheetCatalogService
{
    private readonly ITableImportService _csv = new CsvTableImportService();
    private readonly ITableImportService _xlsx = new XlsxTableImportService();
    public Task<IReadOnlyList<string>> ListSheetsAsync(string path,CancellationToken ct) =>
        Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".xlsx" or ".xlsm" => XlsxTableImportService.ListSheetNamesAsync(path,ct),
            ".csv" => Task.FromResult<IReadOnlyList<string>>(Array.Empty<string>()),
            _ => throw new NotSupportedException("Sheet listing supports CSV, XLSX and XLSM only.")
        };
    public Task<TableDocument> ImportAsync(string path, TableImportOptions options, CancellationToken ct) =>
        Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".csv" => _csv.ImportAsync(path,options,ct),
            ".xlsx" or ".xlsm" => _xlsx.ImportAsync(path,options,ct),
            ".xls" => throw new NotSupportedException("Legacy binary .xls is not supported yet; save as .xlsx without macros before import."),
            _ => throw new NotSupportedException("Select CSV, XLSX or XLSM source.")
        };
}
