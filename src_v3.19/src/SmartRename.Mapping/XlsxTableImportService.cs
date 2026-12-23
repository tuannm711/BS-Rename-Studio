using System.Collections.Immutable;
using System.Globalization;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Xml;
using System.Xml.Linq;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Bounded OOXML reader: uses cached formula values; never evaluates code, links or macros.</summary>
public sealed class XlsxTableImportService : ITableImportService
{
    private static readonly XNamespace Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private static readonly XNamespace Rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private static readonly XNamespace PackageRel = "http://schemas.openxmlformats.org/package/2006/relationships";

    public static async Task<IReadOnlyList<string>> ListSheetNamesAsync(string path, CancellationToken ct)
    {
        if (Path.GetExtension(path).ToLowerInvariant() is not (".xlsx" or ".xlsm"))
            throw new NotSupportedException("Only XLSX/XLSM workbooks have named sheets.");
        await using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read,
            32 * 1024, FileOptions.Asynchronous | FileOptions.SequentialScan);
        if (stream.Length > 128L * 1024 * 1024)
            throw new InvalidDataException("Workbook exceeds 128 MiB input limit.");
        ct.ThrowIfCancellationRequested();
        using var archive = new ZipArchive(stream, ZipArchiveMode.Read, leaveOpen: true);
        ValidateArchive(archive);
        var workbook = ReadXml(archive,"xl/workbook.xml");
        var names = workbook.Descendants(Main + "sheet")
            .Select(e => (string?)e.Attribute("name") ?? "")
            .Where(n => n.Length > 0).ToArray();
        if (names.Length == 0 || names.Length > 1024 || names.Distinct(StringComparer.Ordinal).Count() != names.Length)
            throw new InvalidDataException("Workbook sheet list is missing or invalid.");
        return names;
    }

    public async Task<TableDocument> ImportAsync(string path, TableImportOptions options, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (options.MaxRows is < 1 or > 1_000_000 || options.MaxColumns is < 1 or > 4096)
            throw new ArgumentOutOfRangeException(nameof(options));
        if (Path.GetExtension(path).ToLowerInvariant() is not (".xlsx" or ".xlsm"))
            throw new NotSupportedException("This reader supports .xlsx/.xlsm only; legacy .xls needs a separate adapter.");
        await using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read,
            64 * 1024, FileOptions.Asynchronous | FileOptions.SequentialScan);
        if (stream.Length > 128L * 1024 * 1024)
            throw new InvalidDataException("Excel source exceeds the 128 MiB candidate limit.");
        var digest = Convert.ToHexString(await SHA256.HashDataAsync(stream, ct));
        stream.Position = 0;
        using var archive = new ZipArchive(stream, ZipArchiveMode.Read, leaveOpen: true);
        ValidateArchive(archive);
        var workbook = ReadXml(archive, "xl/workbook.xml");
        var relationships = ReadXml(archive, "xl/_rels/workbook.xml.rels");
        var sheets = workbook.Descendants(Main + "sheet").ToArray();
        if (sheets.Length == 0) throw new InvalidDataException("XLSX has no worksheets.");
        var selected = options.SheetName is null ? sheets[0] : sheets.FirstOrDefault(s =>
            string.Equals((string?)s.Attribute("name"), options.SheetName, StringComparison.Ordinal));
        if (selected is null) throw new InvalidDataException("Selected worksheet does not exist.");
        var relationshipId = (string?)selected.Attribute(Rel + "id")
            ?? throw new InvalidDataException("Worksheet relation is missing.");
        var relationship = relationships.Descendants(PackageRel + "Relationship")
            .FirstOrDefault(e => (string?)e.Attribute("Id") == relationshipId)
            ?? throw new InvalidDataException("Worksheet relation is invalid.");
        if ((string?)relationship.Attribute("TargetMode") == "External")
            throw new InvalidDataException("External worksheet targets are not supported.");
        var target = (string?)relationship.Attribute("Target") ?? "";
        var entryPath = target.StartsWith('/') ? target.TrimStart('/') :
            "xl/" + target.TrimStart('/');
        // Reject traversal, external links and unexpected parts.
        var parts = entryPath.Replace('\\','/').Split('/');
        if (parts.Any(p => p is ".." or ".") || !entryPath.StartsWith("xl/worksheets/", StringComparison.Ordinal))
            throw new InvalidDataException("Unsafe or unsupported worksheet relationship.");
        var shared = archive.GetEntry("xl/sharedStrings.xml") is null
            ? Array.Empty<string>() : ReadXml(archive, "xl/sharedStrings.xml")
                .Descendants(Main + "si").Select(si => string.Concat(si.Descendants(Main+"t").Select(t=>t.Value))).ToArray();
        var numberFormats = ReadNumberFormats(archive);
        var sheetXml = ReadXml(archive, entryPath);
        var parsed = new List<TableRow>();
        var previousLine = 0;
        foreach (var row in sheetXml.Descendants(Main + "sheetData").Elements(Main + "row"))
        {
            ct.ThrowIfCancellationRequested();
            var line = (int?)row.Attribute("r") ?? previousLine + 1;
            if (line <= previousLine || line > 1_048_576)
                throw new InvalidDataException("Worksheet rows must be increasing and within Excel limits.");
            previousLine = line;
            var cells = new string[options.MaxColumns];
            var seenColumns = new HashSet<int>();
            var maxIndex = -1;
            foreach (var cell in row.Elements(Main + "c"))
            {
                var position = (string?)cell.Attribute("r") ?? "";
                var col = ColumnIndex(position);
                if (col < 0 || col >= options.MaxColumns) throw new InvalidDataException("Worksheet column limit exceeded.");
                if (!string.Equals(position, ColumnLetters(col) + line.ToString(CultureInfo.InvariantCulture), StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException($"Cell coordinate '{position}' is inconsistent with row {line}.");
                if (!seenColumns.Add(col)) throw new InvalidDataException($"Duplicate cell coordinate '{position}'.");
                var value = CellText(cell, shared, numberFormats, options.AllowCachedFormulaValues);
                if (value.Length > 1_000_000) throw new InvalidDataException("Worksheet cell exceeds the 1 MiB text limit.");
                cells[col] = value;
                maxIndex = Math.Max(maxIndex,col);
            }
            if (maxIndex < 0) continue;
            parsed.Add(new TableRow(line, cells.Take(maxIndex+1).Select(v=>v??"").ToImmutableArray()));
            if (parsed.Count > options.MaxRows+1) throw new InvalidDataException("Worksheet row limit exceeded.");
        }
        if (parsed.Count == 0) throw new InvalidDataException("Worksheet does not contain a header.");
        var headers = parsed[0].Cells;
        if (headers.Any(string.IsNullOrWhiteSpace) || headers.Distinct(StringComparer.OrdinalIgnoreCase).Count() != headers.Length)
            throw new InvalidDataException("Worksheet header must contain distinct, nonempty column names.");
        var rows = parsed.Skip(1).Select(r=>new TableRow(r.SourceLine,
            Enumerable.Range(0,headers.Length).Select(r.Get).ToImmutableArray())).ToImmutableArray();
        if (parsed.Skip(1).Any(r=>r.Cells.Length > headers.Length && r.Cells.Skip(headers.Length).Any(v=>!string.IsNullOrEmpty(v))))
            throw new InvalidDataException("Data exists outside selected header columns.");
        return new TableDocument(Path.GetFileName(path),digest,headers,rows,(string?)selected.Attribute("name"));
    }

    private static XDocument ReadXml(ZipArchive archive, string name)
    {
        var entry = archive.GetEntry(name) ?? throw new InvalidDataException($"Missing OOXML part: {name}.");
        if (entry.Length > 96L*1024*1024) throw new InvalidDataException("OOXML part exceeds 96 MiB safety limit.");
        using var stream = entry.Open();
        using var xml = XmlReader.Create(stream, new XmlReaderSettings {
            DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, MaxCharactersInDocument = 100_000_000 });
        return XDocument.Load(xml);
    }

    // Reject suspicious archive structures before opening any XML. Legitimate file-based
    // workbooks can still be large; the conservative cap is explicit in the UI contract.
    private static void ValidateArchive(ZipArchive archive)
    {
        if (archive.Entries.Count > 10_000)
            throw new InvalidDataException("Workbook has too many OOXML archive entries.");
        var seenParts = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        long totalXmlLength = 0;
        foreach (var entry in archive.Entries)
        {
            var name = entry.FullName.Replace('\\', '/');
            if (name.StartsWith('/') || name.Split('/').Any(p => p is "." or ".."))
                throw new InvalidDataException("Unsafe OOXML archive part path.");
            if (name.EndsWith(".xml", StringComparison.OrdinalIgnoreCase) ||
                name.EndsWith(".rels", StringComparison.OrdinalIgnoreCase))
            {
                if (!seenParts.Add(name)) throw new InvalidDataException("Duplicate OOXML archive part.");
                if (entry.Length > 96L * 1024 * 1024)
                    throw new InvalidDataException("An OOXML XML part exceeds the 96 MiB safety limit.");
                totalXmlLength = checked(totalXmlLength + entry.Length);
                if (totalXmlLength > 256L * 1024 * 1024)
                    throw new InvalidDataException("Workbook XML exceeds the 256 MiB decompressed safety limit.");
            }
        }
    }

    private static string ColumnLetters(int column)
    {
        var result = "";
        for (var index = column + 1; index > 0; index = (index - 1) / 26)
            result = (char)('A' + (index - 1) % 26) + result;
        return result;
    }

    private static int ColumnIndex(string reference)
    {
        var match = Regex.Match(reference, "^[A-Za-z]+");
        if (!match.Success || match.Length > 4) return -1;
        var index = 0;
        foreach (var c in match.Value.ToUpperInvariant()) index = checked(index*26+c-'A'+1);
        return index-1;
    }

    private static string CellText(XElement cell, string[] shared, IReadOnlyDictionary<int,string> numberFormats,
        bool allowCachedFormulaValues)
    {
        var formula = cell.Element(Main + "f");
        if (formula is not null && !allowCachedFormulaValues)
            throw new InvalidDataException($"Cell {(string?)cell.Attribute("r") ?? "?"} contains a formula. " +
                "Save formula cells as values, or explicitly enable cached formula import; no formulas are executed.");
        var value = (string?)cell.Element(Main+"v");
        if (formula is not null && value is null)
            throw new InvalidDataException("Formula cell has no cached value; formulas are never evaluated.");
        var type = (string?)cell.Attribute("t") ?? "";
        var inline = cell.Element(Main+"is");
        if (type == "inlineStr") return inline is null ? "" : string.Concat(inline.Descendants(Main+"t").Select(t=>t.Value));
        if (value is null) return "";
        if (type == "s")
        {
            if (!int.TryParse(value, out var index) || index < 0 || index >= shared.Length)
                throw new InvalidDataException("Invalid shared string index.");
            return shared[index];
        }
        if (type == "b") return value == "1" ? "TRUE" : "FALSE";
        if (type is "str" or "e") return value;
        if (int.TryParse((string?)cell.Attribute("s"), out var style) &&
            numberFormats.TryGetValue(style,out var format) && Regex.IsMatch(format, "^0{2,16}$") &&
            decimal.TryParse(value,NumberStyles.Number,CultureInfo.InvariantCulture,out var number) &&
            number == decimal.Truncate(number))
            return number.ToString(new string('0',format.Length),CultureInfo.InvariantCulture);
        return value;
    }

    private static Dictionary<int,string> ReadNumberFormats(ZipArchive archive)
    {
        if (archive.GetEntry("xl/styles.xml") is null) return new();
        var styles = ReadXml(archive,"xl/styles.xml");
        var custom = styles.Descendants(Main+"numFmt").ToDictionary(
            e => (int)e.Attribute("numFmtId")!, e => (string?)e.Attribute("formatCode")??"");
        var result = new Dictionary<int,string>();
        var xfs = styles.Descendants(Main+"cellXfs").Elements(Main+"xf").ToArray();
        for(var i=0;i<xfs.Length;i++)
        {
            var formatId = (int?)xfs[i].Attribute("numFmtId") ?? 0;
            if (custom.TryGetValue(formatId,out var fmt)) result[i]=fmt;
        }
        return result;
    }
}
