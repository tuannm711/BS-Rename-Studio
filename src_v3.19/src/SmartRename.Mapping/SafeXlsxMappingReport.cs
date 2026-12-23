using System.Globalization;
using System.IO.Compression;
using System.Text;
using System.Xml;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Strict OOXML report writer. Every value uses inlineStr, never executable spreadsheet formulae.</summary>
public sealed class SafeXlsxMappingReport
{
    private static readonly string[] Headers =
    { "SourceRow", "Key", "FileItemId", "ProposedName", "Status", "ErrorCode", "Reason" };

    public async Task ExportXlsxAsync(TableMappingResult result, string destinationFile, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(result);
        if (!string.Equals(Path.GetExtension(destinationFile), ".xlsx", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("The mapping report must have .xlsx extension.", nameof(destinationFile));
        if (result.Snapshot.Rows.Length > 1_048_575)
            throw new InvalidDataException("XLSX worksheet limit of 1,048,576 rows exceeded.");
        ct.ThrowIfCancellationRequested();
        var created = false;
        try
        {
            await using var file = new FileStream(destinationFile, FileMode.CreateNew, FileAccess.Write,
                FileShare.None, 65536, FileOptions.Asynchronous);
            created = true;
            using (var zip = new ZipArchive(file, ZipArchiveMode.Create, leaveOpen: true))
            {
                WriteStatic(zip, "[Content_Types].xml", """
                    <?xml version="1.0" encoding="utf-8"?>
                    <Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
                      <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
                      <Default Extension="xml" ContentType="application/xml"/>
                      <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
                      <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
                    </Types>
                    """);
                WriteStatic(zip, "_rels/.rels", """
                    <?xml version="1.0" encoding="utf-8"?>
                    <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                      <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
                    </Relationships>
                    """);
                WriteStatic(zip, "xl/workbook.xml", """
                    <?xml version="1.0" encoding="utf-8"?>
                    <workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                              xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
                      <sheets><sheet name="Mapping Report" sheetId="1" r:id="rId1"/></sheets>
                    </workbook>
                    """);
                WriteStatic(zip, "xl/_rels/workbook.xml.rels", """
                    <?xml version="1.0" encoding="utf-8"?>
                    <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                      <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
                    </Relationships>
                    """);
                using var output = zip.CreateEntry("xl/worksheets/sheet1.xml", CompressionLevel.Fastest).Open();
                using var xml = XmlWriter.Create(output, new XmlWriterSettings
                {
                    Encoding = new UTF8Encoding(false), CloseOutput = false, CheckCharacters = true,
                    ConformanceLevel = ConformanceLevel.Document
                });
                xml.WriteStartDocument();
                xml.WriteStartElement("worksheet", "http://schemas.openxmlformats.org/spreadsheetml/2006/main");
                xml.WriteStartElement("sheetData");
                WriteRow(xml, 1, Headers);
                var index = 2;
                foreach (var item in result.Snapshot.Rows)
                {
                    ct.ThrowIfCancellationRequested();
                    WriteRow(xml, index++, new[] { item.SourceRowNumber.ToString(CultureInfo.InvariantCulture),
                        item.KeyText, item.FileItemId?.ToString() ?? "", item.ProposedName ?? "",
                        item.MatchStatus.ToString(), string.Join(";", item.Issues.Select(i => i.Code)), item.Explanation });
                }
                xml.WriteEndElement();
                xml.WriteEndElement();
                xml.WriteEndDocument();
            }
            await file.FlushAsync(ct);
        }
        catch
        {
            // Only remove the report created by this writer, never a preexisting file.
            if (created) { try { File.Delete(destinationFile); } catch (IOException) { } catch (UnauthorizedAccessException) { } }
            throw;
        }
    }

    private static void WriteStatic(ZipArchive zip, string path, string contents)
    {
        using var writer = new StreamWriter(zip.CreateEntry(path, CompressionLevel.Fastest).Open(), new UTF8Encoding(false));
        writer.Write(contents);
    }

    private static void WriteRow(XmlWriter writer, int row, IReadOnlyList<string> values)
    {
        writer.WriteStartElement("row");
        writer.WriteAttributeString("r", row.ToString(CultureInfo.InvariantCulture));
        for (var col = 0; col < values.Count; col++)
        {
            var value = values[col] ?? "";
            // Excel maximum of 32767 UTF-16 code units in one cell; never truncate identifiers silently.
            if (value.Length > 32767 || !XmlConvert.VerifyXmlChars(value).Equals(value, StringComparison.Ordinal))
                throw new InvalidDataException("Report cell contains too many or invalid XML characters.");
            writer.WriteStartElement("c");
            writer.WriteAttributeString("r", $"{(char)('A' + col)}{row}");
            writer.WriteAttributeString("t", "inlineStr");
            writer.WriteStartElement("is");
            writer.WriteStartElement("t");
            writer.WriteAttributeString("xml", "space", "http://www.w3.org/XML/1998/namespace", "preserve");
            writer.WriteString(value); // =, +, @ and - remain literal text, never f elements.
            writer.WriteEndElement(); writer.WriteEndElement(); writer.WriteEndElement();
        }
        writer.WriteEndElement();
    }
}
