using System.IO.Compression;
using SmartRename.Domain;
using SmartRename.Mapping;
using Xunit;

namespace SmartRename.UnitTests;

/// <summary>Regression coverage for untrusted XLSX input, formula policy and cell addressing.</summary>
public sealed class M4FormulaSafetyTests
{
    private const string Namespace = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private static string WrapRows(string rows) =>
        $"<worksheet xmlns=\"{Namespace}\"><sheetData>{rows}</sheetData></worksheet>";
    private static string Header =
        "<row r='1'><c r='A1' t='inlineStr'><is><t>RelativePath</t></is></c>" +
        "<c r='B1' t='inlineStr'><is><t>NewName</t></is></c></row>";

    private static string CreateWorkbook(string sheet, Action<ZipArchive>? extra = null)
    {
        var path = Path.Combine(Path.GetTempPath(), "srs-m4-" + Guid.NewGuid() + ".xlsx");
        using (var archive = ZipFile.Open(path, ZipArchiveMode.Create))
        {
            Put(archive, "xl/workbook.xml",
                $"<workbook xmlns='{Namespace}' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'>" +
                "<sheets><sheet name='Sheet1' sheetId='1' r:id='rId1'/></sheets></workbook>");
            Put(archive, "xl/_rels/workbook.xml.rels",
                "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>" +
                "<Relationship Id='rId1' Target='worksheets/sheet1.xml' " +
                "Type='http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet'/>" +
                "</Relationships>");
            Put(archive, "xl/worksheets/sheet1.xml", WrapRows(sheet));
            extra?.Invoke(archive);
        }
        return path;
    }

    private static void Put(ZipArchive archive, string entry, string data)
    {
        using var writer = new StreamWriter(archive.CreateEntry(entry).Open());
        writer.Write(data);
    }

    [Fact]
    public async Task CachedFormulaIsRejectedByDefaultEvenIfValueIsPresent()
    {
        var path = CreateWorkbook(Header +
            "<row r='2'><c r='A2' t='inlineStr'><is><t>photo.jpg</t></is></c>" +
            "<c r='B2' t='str'><f>CONCAT(\"new\",\".jpg\")</f><v>new.jpg</v></c></row>");
        try
        {
            var ex = await Assert.ThrowsAsync<InvalidDataException>(() =>
                new XlsxTableImportService().ImportAsync(path, new TableImportOptions(), CancellationToken.None));
            Assert.Contains("formula", ex.Message, StringComparison.OrdinalIgnoreCase);
        }
        finally { File.Delete(path); }
    }

    [Fact]
    public async Task ExplicitFormulaOptInOnlyReadsCachedValueWithoutEvaluatingFormula()
    {
        var path = CreateWorkbook(Header +
            "<row r='2'><c r='A2' t='inlineStr'><is><t>photo.jpg</t></is></c>" +
            "<c r='B2' t='str'><f>CONCAT(\"new\",\".jpg\")</f><v>new.jpg</v></c></row>");
        try
        {
            var result = await new XlsxTableImportService().ImportAsync(path,
                new TableImportOptions(AllowCachedFormulaValues: true), CancellationToken.None);
            Assert.Equal("new.jpg", Assert.Single(result.Rows).Get(1));
        }
        finally { File.Delete(path); }
    }

    [Fact]
    public async Task FormulaWithoutCachedValueFailsEvenWithOptIn()
    {
        var path = CreateWorkbook(Header +
            "<row r='2'><c r='A2' t='inlineStr'><is><t>photo.jpg</t></is></c>" +
            "<c r='B2'><f>NOW()</f></c></row>");
        try
        {
            await Assert.ThrowsAsync<InvalidDataException>(() =>
                new XlsxTableImportService().ImportAsync(path,
                    new TableImportOptions(AllowCachedFormulaValues: true), CancellationToken.None));
        }
        finally { File.Delete(path); }
    }

    [Theory]
    [InlineData("<row r='2'><c r='A2' t='inlineStr'><is><t>a</t></is></c><c r='A2' t='inlineStr'><is><t>b</t></is></c></row>")]
    [InlineData("<row r='2'><c r='A3' t='inlineStr'><is><t>a</t></is></c></row>")]
    [InlineData("<row r='2'><c r='A2' t='inlineStr'><is><t>a</t></is></c></row><row r='2'><c r='B2' t='inlineStr'><is><t>b</t></is></c></row>")]
    public async Task RejectsDuplicateAndInconsistentCellCoordinates(string body)
    {
        var path = CreateWorkbook(Header + body);
        try
        {
            await Assert.ThrowsAsync<InvalidDataException>(() =>
                new XlsxTableImportService().ImportAsync(path, new TableImportOptions(), CancellationToken.None));
        }
        finally { File.Delete(path); }
    }

    [Fact]
    public async Task DuplicateOoxmlPartsAreRejectedBeforeParsing()
    {
        var path = CreateWorkbook(Header,
            archive => Put(archive, "xl/worksheets/sheet1.xml", WrapRows(Header)));
        try
        {
            await Assert.ThrowsAsync<InvalidDataException>(() =>
                new XlsxTableImportService().ImportAsync(path, new TableImportOptions(), CancellationToken.None));
        }
        finally { File.Delete(path); }
    }
}
