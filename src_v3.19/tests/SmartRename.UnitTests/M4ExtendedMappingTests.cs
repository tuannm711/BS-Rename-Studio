using System.Collections.Immutable;
using System.IO.Compression;
using System.Text.Json;
using System.Xml.Linq;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Mapping;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M4ExtendedMappingTests
{
    private static FileEntry Entry(string rel, Guid? id=null)
    {
        const string root = "C:/workspace";
        var path = Path.Combine(root,rel.Replace('/',Path.DirectorySeparatorChar));
        return new FileEntry(new FileDescriptor(id ?? Guid.NewGuid(),path,false,512,
            DateTimeOffset.Parse("2026-10-01T12:00:00+00:00"),null),root,rel,false);
    }
    private static TableDocument Table(params (int row,string key,string target)[] rows) =>
        new("mapping.csv","digest",ImmutableArray.Create("RelativePath","NewName","Code"),
            rows.Select(r=>new TableRow(r.row,ImmutableArray.Create(r.key,r.target,"0001"))).ToImmutableArray());
    private static TableMappingResult Map(TableDocument table,params FileEntry[] files) =>
        new ExactTableMappingService().Resolve(table,files,
            new TableMappingOptions(TableMatchMode.RelativePath,"RelativePath","NewName"),CancellationToken.None);

    [Fact]
    public async Task XlsxReportIsValidPackageWithLiteralFormulaAndLeadingZero()
    {
        var f=Entry("album/source.jpg");
        var result=Map(Table((2,"album/source.jpg","=HYPERLINK(\"bad\")")),f);
        // A dangerous-looking name is a report value, never an executable XLSX formula.
        var path=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".xlsx");
        try
        {
            await new SafeXlsxMappingReport().ExportXlsxAsync(result,path,CancellationToken.None);
            using var archive=ZipFile.OpenRead(path);
            foreach(var part in new[]{"[Content_Types].xml","_rels/.rels","xl/workbook.xml",
                "xl/_rels/workbook.xml.rels","xl/worksheets/sheet1.xml"})
                Assert.NotNull(archive.GetEntry(part));
            using var reader=new StreamReader(archive.GetEntry("xl/worksheets/sheet1.xml")!.Open());
            var doc=XDocument.Parse(await reader.ReadToEndAsync());
            var main=XNamespace.Get("http://schemas.openxmlformats.org/spreadsheetml/2006/main");
            Assert.Empty(doc.Descendants(main+"f"));
            Assert.All(doc.Descendants(main+"c"),c=>Assert.Equal("inlineStr",(string?)c.Attribute("t")));
            Assert.Contains(doc.Descendants(main+"t"),t=>t.Value=="=HYPERLINK(\"bad\")");
            Assert.Contains(doc.Descendants(main+"t"),t=>t.Value=="0001" || t.Value=="album/source.jpg");
        }
        finally {File.Delete(path);}
    }

    [Fact]
    public async Task XlsxNeverOverwritesExistingDocument()
    {
        var f=Entry("A/file.jpg");
        var path=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".xlsx");
        try
        {
            await File.WriteAllTextAsync(path,"ORIGINAL-CONTENT");
            await Assert.ThrowsAsync<IOException>(()=>new SafeXlsxMappingReport().ExportXlsxAsync(
                Map(Table((2,"A/file.jpg","changed.jpg")),f),path,CancellationToken.None));
            Assert.Equal("ORIGINAL-CONTENT",await File.ReadAllTextAsync(path));
        }
        finally {File.Delete(path);}
    }

    [Fact]
    public void ManualMappingRequiresUnambiguousRelativePath()
    {
        var files=new[]{Entry("A/photo.jpg"),Entry("B/photo.jpg")};
        var original=new ExactTableMappingService().Resolve(Table((2,"photo.jpg","ok.jpg")),files,
            new TableMappingOptions(TableMatchMode.UniqueFileName,"RelativePath","NewName"),CancellationToken.None);
        Assert.Equal(1,original.Ambiguous);
        var corrected=new ManualTableMappingService().Apply(original,files,
            new Dictionary<int,string>{{2,"B/photo.jpg"}},CancellationToken.None);
        Assert.Equal(1,corrected.Matched);
        Assert.Equal(files[1].Descriptor.FileItemId,corrected.Snapshot.Rows[0].FileItemId);
    }

    [Fact]
    public void ManualMappingRejectsTwoRowsSelectingOneFile()
    {
        var file=Entry("A/photo.jpg");
        var table=Table((2,"a.jpg","one.jpg"),(3,"b.jpg","two.jpg"));
        var baseMap=Map(table,file);
        var adjusted=new ManualTableMappingService().Apply(baseMap,new[]{file},
            new Dictionary<int,string>{{2,"A/photo.jpg"},{3,"A/photo.jpg"}},CancellationToken.None);
        Assert.Equal(0,adjusted.Matched);
        Assert.All(adjusted.Snapshot.Rows,r=>Assert.Null(r.FileItemId));
    }

    [Theory]
    [InlineData("../private/file.jpg")]
    [InlineData("./file.jpg")]
    [InlineData("missing/path.jpg")]
    public void ManualMappingNeverAcceptsUnsafeOrMissingPaths(string path)
    {
        var file=Entry("A/photo.jpg");
        var result=new ManualTableMappingService().Apply(Map(Table((2,"bad","new.jpg")),file),
            new[]{file},new Dictionary<int,string>{{2,path}},CancellationToken.None);
        Assert.Equal(MappingMatchStatus.Rejected,result.Snapshot.Rows[0].MatchStatus);
    }

    [Fact]
    public async Task TableColumnTemplateReplacesFilenameWithoutWritingFile()
    {
        var root=Path.Combine(Path.GetTempPath(),"srs-m4-test-"+Guid.NewGuid());
        Directory.CreateDirectory(root);
        try
        {
            var original=Path.Combine(root,"old.jpg");
            await System.IO.File.WriteAllTextAsync(original,"original bytes must remain");
            var file=new FileEntry(new FileDescriptor(Guid.NewGuid(),original,false,26,
                DateTimeOffset.UtcNow,null),root,"old.jpg",false);
            var table=Table((2,"old.jpg","unused.jpg"));
            var result=await new TableMetadataTemplateService().ApplyTemplateAsync(table,Map(table,file),
                new[]{file},"{Table.Code}_{File.Stem}.jpg",new FakeMetadata(),CancellationToken.None);
            Assert.Equal("0001_old.jpg",Assert.Single(result.Snapshot.Rows).ProposedName);
            Assert.Equal(1,result.Matched);
            Assert.Equal("original bytes must remain",await System.IO.File.ReadAllTextAsync(original));
            Assert.False(System.IO.File.Exists(Path.Combine(root,"0001_old.jpg")));
        }
        finally { Directory.Delete(root,true); }
    }

    [Fact]
    public async Task MissingMetadataFallbackUsesFilesystemDateWithoutGuessing()
    {
        var file=Entry("A/old.jpg");
        var table=Table((2,"A/old.jpg","unused.jpg"));
        var result=await new TableMetadataTemplateService().ApplyTemplateAsync(table,Map(table,file),
            new[]{file},"{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}.jpg",
            new FakeMetadata(),CancellationToken.None);
        Assert.Equal("20261001.jpg",Assert.Single(result.Snapshot.Rows).ProposedName);
    }

    [Fact]
    public async Task GpsTokensRejectedEvenIfProviderSupportsThem()
    {
        var file=Entry("A/old.jpg");var table=Table((2,"A/old.jpg","unused.jpg"));
        await Assert.ThrowsAsync<ArgumentException>(()=>new TableMetadataTemplateService().ApplyTemplateAsync(
            table,Map(table,file),new[]{file},"{Exif.GPSLatitude}.jpg",new FakeMetadata(),CancellationToken.None));
    }

    [Fact]
    public async Task WorkbookSheetListShowsAllNamedSheets()
    {
        var path=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".xlsx");
        try
        {
            using(var archive=ZipFile.Open(path,ZipArchiveMode.Create))
            {
                using var writer=new StreamWriter(archive.CreateEntry("xl/workbook.xml").Open());
                writer.Write("""<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="Ảnh"/><sheet name="Video"/></sheets></workbook>""");
            }
            var sheets=await XlsxTableImportService.ListSheetNamesAsync(path,CancellationToken.None);
            Assert.Equal(new[]{"Ảnh","Video"},sheets);
        }
        finally { System.IO.File.Delete(path); }
    }

    private sealed class FakeMetadata : IMetadataService
    {
        public Task<MetadataBundle> GetAsync(FileDescriptor file,IReadOnlySet<string> keys,MetadataPolicy policy,CancellationToken ct) =>
            Task.FromResult(new MetadataBundle(file.FileItemId,"v1",keys.Select(k=>new MetadataField(
                k,MetadataValueKind.LocalDateTime,null,null,"", "fake",MetadataState.Missing,null,null,
                ImmutableArray<string>.Empty)).ToImmutableArray(),ImmutableArray<AppError>.Empty));
    }
}
