using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>RFC-4180 style CSV parser. Keeps original cell text, including leading zeroes.</summary>
public sealed class CsvTableImportService : ITableImportService
{
    public async Task<TableDocument> ImportAsync(string path, TableImportOptions options, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (options.MaxRows is < 1 or > 1_000_000 || options.MaxColumns is < 1 or > 4096)
            throw new ArgumentOutOfRangeException(nameof(options), "Row/column limits outside supported bounds.");
        if (options.Delimiter is '\r' or '\n' or '"') throw new ArgumentException("Invalid delimiter.");
        if (!string.Equals(Path.GetExtension(path), ".csv", StringComparison.OrdinalIgnoreCase))
            throw new NotSupportedException("CSV import expects .csv. Use the XLSX reader for .xlsx/.xlsm.");
        var encoding = Encoding.GetEncoding(options.EncodingName,
            EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback);
        await using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read,
            64 * 1024, FileOptions.Asynchronous | FileOptions.SequentialScan);
        if (stream.Length > 128L * 1024 * 1024)
            throw new InvalidDataException("CSV exceeds the 128 MiB candidate import limit.");
        var digest = Convert.ToHexString(await SHA256.HashDataAsync(stream, ct));
        stream.Position = 0;
        using var reader = new StreamReader(stream, encoding, detectEncodingFromByteOrderMarks: true, bufferSize: 65536, leaveOpen: true);
        var raw = await ParseAsync(reader, options, ct);
        if (raw.Count == 0) throw new InvalidDataException("CSV has no header row.");
        var headers = raw[0].Cells;
        if (headers.Length == 0 || headers.Any(string.IsNullOrWhiteSpace) ||
            headers.Distinct(StringComparer.OrdinalIgnoreCase).Count() != headers.Length)
            throw new InvalidDataException("CSV requires nonblank unique column headers.");
        return new TableDocument(Path.GetFileName(path), digest, headers,
            raw.Skip(1).ToImmutableArray());
    }

    private static Task<List<TableRow>> ParseAsync(TextReader input, TableImportOptions options, CancellationToken ct)
    {
        var rows = new List<TableRow>();
        var cells = new List<string>();
        var field = new StringBuilder();
        var inQuotes = false;
        var afterQuote = false;
        var fieldStarted = false;
        var line = 1;
        var recordLine = 1;
        var next = -2;
        int Read() { if (next != -2) { var c = next; next = -2; return c; } return input.Read(); }
        void EmitCell()
        {
            if (cells.Count >= options.MaxColumns) throw new InvalidDataException("Too many CSV columns.");
            cells.Add(field.ToString()); field.Clear(); fieldStarted = false; afterQuote = false;
        }
        void EmitRow()
        {
            EmitCell();
            if (rows.Count >= options.MaxRows + 1) throw new InvalidDataException("CSV exceeds configured row limit.");
            rows.Add(new TableRow(recordLine, cells.ToImmutableArray()));
            cells.Clear(); recordLine = line;
        }
        while (true)
        {
            ct.ThrowIfCancellationRequested();
            var c = Read();
            if (c == -1)
            {
                if (inQuotes) throw new InvalidDataException($"Unterminated CSV quote at line {recordLine}.");
                if (fieldStarted || afterQuote || cells.Count > 0 || field.Length > 0) EmitRow();
                break;
            }
            if (c == '\r')
            {
                var following = Read(); if (following != '\n') next = following;
                c = '\n';
            }
            if (c == '\n') line++;
            if (inQuotes)
            {
                if (c == '"')
                {
                    var following = Read();
                    if (following == '"') field.Append('"');
                    else { inQuotes = false; afterQuote = true; next = following; }
                }
                else field.Append((char)c);
            }
            else if (afterQuote)
            {
                if (c == options.Delimiter) EmitCell();
                else if (c == '\n') EmitRow();
                else throw new InvalidDataException($"Unexpected character after closing quote at line {line}.");
            }
            else if (c == options.Delimiter) EmitCell();
            else if (c == '\n')
            {
                if (fieldStarted || cells.Count > 0 || field.Length > 0) EmitRow();
                else recordLine = line;
            }
            else if (c == '"' && !fieldStarted && field.Length == 0) { inQuotes = true; fieldStarted = true; }
            else if (c == '"') throw new InvalidDataException($"Unexpected quote in unquoted CSV field at line {line}.");
            else { field.Append((char)c); fieldStarted = true; }
            if (field.Length > 1_000_000) throw new InvalidDataException("CSV field exceeds the 1 MiB limit.");
            // This stays cancellable for large source tables; no UI thread work is done here.
            
        }
        var count = rows[0].Cells.Length;
        if (rows.Any(row => row.Cells.Length != count))
            throw new InvalidDataException("CSV has rows with inconsistent column counts.");
        return Task.FromResult(rows);
    }
}
