using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Reports are data, never executable spreadsheet formulas. Export is separate from file rename.</summary>
public sealed class SafeCsvMappingReport : ITableReportExportService
{
    public Task ExportXlsxAsync(TableMappingResult result, string destinationFile, CancellationToken ct) =>
        new SafeXlsxMappingReport().ExportXlsxAsync(result, destinationFile, ct);
    public async Task ExportCsvAsync(TableMappingResult result, string destinationFile, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(result);
        ct.ThrowIfCancellationRequested();
        var created = false;
        try
        {
            await using var stream = new FileStream(destinationFile, FileMode.CreateNew, FileAccess.Write,
                FileShare.None, 4096, FileOptions.Asynchronous);
            created = true;
            await using (var writer = new StreamWriter(stream,new UTF8Encoding(true),leaveOpen:true))
            {
                await writer.WriteLineAsync("SourceRow,Key,FileItemId,ProposedName,Status,ErrorCode,Reason");
                foreach (var row in result.Snapshot.Rows)
                {
                    ct.ThrowIfCancellationRequested();
                    var columns = new[]{row.SourceRowNumber.ToString(),row.KeyText,
                        row.FileItemId?.ToString()??"",row.ProposedName??"",row.MatchStatus.ToString(),
                        string.Join(";",row.Issues.Select(i=>i.Code)),row.Explanation};
                    await writer.WriteLineAsync(string.Join(",",columns.Select(SafeField)));
                }
                await writer.FlushAsync(ct);
            }
        }
        catch
        {
            if (created) { try { File.Delete(destinationFile); } catch (IOException) { } catch (UnauthorizedAccessException) { } }
            throw;
        }
    }
    public static string SafeField(string value)
    {
        value ??= "";
        // Protect even when spreadsheet trims leading control/whitespace before interpreting formulas.
        var trimmed = value.TrimStart(' ','\t','\r','\n');
        if ((value.Length > 0 && (value[0] is '\t' or '\r' or '\n')) ||
            (trimmed.Length > 0 && (trimmed[0] is '=' or '+' or '-' or '@')))
            value = "'"+value;
        return '"' + value.Replace("\"","\"\"") + '"';
    }
}
