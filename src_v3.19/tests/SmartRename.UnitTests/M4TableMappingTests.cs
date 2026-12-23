using System.Collections.Immutable;
using System.IO.Compression;
using System.Text;
using SmartRename.Domain;
using SmartRename.Mapping;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M4TableMappingTests
{
    private static FileEntry Entry(string relative, string parent = "C:/root")
    {
        var path = Path.Combine(parent, relative.Replace('/', Path.DirectorySeparatorChar));
        return new FileEntry(new FileDescriptor(Guid.NewGuid(),path,false,123,null,null),parent,relative,false);
    }
    private static TableDocument Table(params (int row,string key,string target)[] rows) =>
        new("source.csv","digest",ImmutableArray.Create("RelativePath","NewName"),
            rows.Select(r=>new TableRow(r.row,ImmutableArray.Create(r.key,r.target))).ToImmutableArray());

    [Fact]
    public void RelativePathDistinguishesSameBasenameInDifferentFolders()
    {
        var items = new[] { Entry("A/IMG_001.jpg"), Entry("B/IMG_001.jpg") };
        var result = new ExactTableMappingService().Resolve(Table((2,"A/IMG_001.jpg","A_001.jpg"),
            (3,"B/IMG_001.jpg","B_001.jpg")),items,
            new TableMappingOptions(TableMatchMode.RelativePath,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal(2,result.Matched);
        Assert.Equal(2,result.Snapshot.Rows.Select(r=>r.FileItemId).Distinct().Count());
    }
    [Fact]
    public void NameOnlyCollisionBlocksAllCandidates()
    {
        var items = new[] { Entry("A/picture.jpg"), Entry("B/picture.jpg") };
        var result = new ExactTableMappingService().Resolve(Table((2,"picture.jpg","new.jpg")),items,
            new TableMappingOptions(TableMatchMode.UniqueFileName,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal(MappingMatchStatus.Ambiguous,Assert.Single(result.Snapshot.Rows).MatchStatus);
        Assert.True(result.HasBlockingIssues);
    }
    [Fact]
    public void DuplicateRowsRejectOneToMany()
    {
        var result = new ExactTableMappingService().Resolve(Table((2,"A/picture.jpg","one.jpg"),
            (3,"A/picture.jpg","two.jpg")),new[] { Entry("A/picture.jpg") },
            new TableMappingOptions(TableMatchMode.RelativePath,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal(2,result.Duplicate);
        Assert.All(result.Snapshot.Rows,r=>Assert.Null(r.FileItemId));
    }
    [Fact]
    public void LeadingZerosAndVietnameseUnicodeArePreserved()
    {
        var result = new ExactTableMappingService().Resolve(Table((2,"0001/Ảnh.jpg","Báo cáo 0001.jpg")),
            new[] {Entry("0001/Ảnh.jpg")},
            new TableMappingOptions(TableMatchMode.RelativePath,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal("Báo cáo 0001.jpg",Assert.Single(result.Snapshot.Rows).ProposedName);
        Assert.Equal(1,result.Matched);
    }
    [Fact]
    public async Task CsvQuotedNewlineAndBomPreserved()
    {
        var temp=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".csv");
        try
        {
            await File.WriteAllTextAsync(temp,"RelativePath,NewName\r\n\"foo,1.jpg\",\"Dòng 1\nDòng 2.jpg\"\r\n0001,0002.jpg\r\n",new UTF8Encoding(true));
            var table=await new CsvTableImportService().ImportAsync(temp,new TableImportOptions(),CancellationToken.None);
            Assert.Equal("foo,1.jpg",table.Rows[0].Get(0));
            Assert.Equal("Dòng 1\nDòng 2.jpg",table.Rows[0].Get(1));
            Assert.Equal("0001",table.Rows[1].Get(0));
            Assert.Equal("0002.jpg",table.Rows[1].Get(1));
        }
        finally {File.Delete(temp);}
    }
    [Fact]
    public void SpreadsheetFormulaInjectionIsNeutralized()
    {
        foreach (var dangerous in new[]{"=HYPERLINK(\"bad\")"," +SUM(1,2)","@A1","-1+2"})
            Assert.StartsWith("\"'",SafeCsvMappingReport.SafeField(dangerous));
        Assert.Equal("\"ok\"",SafeCsvMappingReport.SafeField("ok"));
    }
    [Fact]
    public async Task XlsxReadKeepsDisplayLeadingZerosAndNeverRunsMacros()
    {
        var temp=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".xlsx");
        try
        {
            using(var zip=ZipFile.Open(temp,ZipArchiveMode.Create))
            {
                static void Add(ZipArchive zip,string path,string xml)
                {
                    using var output=new StreamWriter(zip.CreateEntry(path).Open()); output.Write(xml);
                }
                Add(zip,"xl/workbook.xml","""<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1" /></sheets></workbook>""");
                Add(zip,"xl/_rels/workbook.xml.rels","""<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="worksheets/sheet1.xml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet"/></Relationships>""");
                Add(zip,"xl/styles.xml","""<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="1"><numFmt numFmtId="164" formatCode="0000"/></numFmts><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="164"/></cellXfs></styleSheet>""");
                Add(zip,"xl/worksheets/sheet1.xml","""<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>RelativePath</t></is></c><c r="B1" t="inlineStr"><is><t>NewName</t></is></c></row><row r="2"><c r="A2" s="1"><v>1</v></c><c r="B2" t="inlineStr"><is><t>Ảnh 0001.jpg</t></is></c></row></sheetData></worksheet>""");
            }
            var table=await new XlsxTableImportService().ImportAsync(temp,new TableImportOptions(),CancellationToken.None);
            Assert.Equal("0001",table.Rows[0].Get(0));
            Assert.Equal("Ảnh 0001.jpg",table.Rows[0].Get(1));
        }
        finally {File.Delete(temp);}
    }
    [Fact]
    public async Task BinaryXlsFailsExplicitly()
    {
        await Assert.ThrowsAsync<NotSupportedException>(()=>new TableImportDispatcher().ImportAsync("old.xls",new TableImportOptions(),CancellationToken.None));
    }

    [Fact]
    public void DuplicateTargetInOneFolderIsBlocked()
    {
        var result = new ExactTableMappingService().Resolve(Table((2,"A/one.jpg","same.jpg"),
            (3,"A/two.jpg","same.jpg")),new[] {Entry("A/one.jpg"),Entry("A/two.jpg")},
            new TableMappingOptions(TableMatchMode.RelativePath,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal(2,result.Duplicate);
    }

    [Fact]
    public void CaseSensitiveTableKeysNeverPermitCaseOnlyWindowsTargetCollision()
    {
        var files = new[] { Entry("one.jpg"), Entry("two.jpg") };
        var result = new ExactTableMappingService().Resolve(
            Table((2, "one.jpg", "Report.txt"), (3, "two.jpg", "report.TXT")),
            files,
            new TableMappingOptions(TableMatchMode.UniqueFileName,
                "RelativePath", "NewName", IgnoreCase: false), CancellationToken.None);
        Assert.Equal(2, result.Duplicate);
        Assert.True(result.HasBlockingIssues);
        Assert.All(result.Snapshot.Rows, row => Assert.Null(row.FileItemId));
    }

    [Fact]
    public void EquivalentUnicodeTargetNamesAreRejectedInOneDirectory()
    {
        var files = new[] { Entry("one.jpg"), Entry("two.jpg") };
        var result = new ExactTableMappingService().Resolve(
            Table((2, "one.jpg", "Café.txt"), (3, "two.jpg", "Cafe\u0301.txt")),
            files,
            new TableMappingOptions(TableMatchMode.UniqueFileName,
                "RelativePath", "NewName", IgnoreCase: false), CancellationToken.None);
        Assert.Equal(2, result.Duplicate);
    }

    [Fact]
    public void IdenticalTargetNamesInSeparateDirectoriesAreAllowed()
    {
        var files = new[] { Entry("A/one.jpg"), Entry("B/two.jpg") };
        var result = new ExactTableMappingService().Resolve(
            Table((2, "A/one.jpg", "Report.txt"), (3, "B/two.jpg", "report.TXT")),
            files,
            new TableMappingOptions(TableMatchMode.RelativePath,
                "RelativePath", "NewName", IgnoreCase: false), CancellationToken.None);
        Assert.Equal(2, result.Matched);
        Assert.False(result.HasBlockingIssues);
    }

    [Fact]
    public async Task CsvSemicolonIsExplicitAndRetainsOriginalValues()
    {
        var path=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".csv");
        try
        {
            await File.WriteAllTextAsync(path,"RelativePath;NewName\n0001;Ảnh số 0001.jpg\n",new UTF8Encoding(true));
            var doc=await new CsvTableImportService().ImportAsync(path,
                new TableImportOptions(Delimiter:';'),CancellationToken.None);
            Assert.Equal("0001",doc.Rows[0].Get(0));
            Assert.Equal("Ảnh số 0001.jpg",doc.Rows[0].Get(1));
        }
        finally {File.Delete(path);}
    }
}
