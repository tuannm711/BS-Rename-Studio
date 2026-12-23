using System.Collections.Immutable;
using System.IO.Compression;
using System.Xml;
using System.Xml.Linq;
using System.Globalization;
using SmartRename.Domain;
using SmartRename.Metadata;

namespace SmartRename.Metadata.Documents;

/// <summary>Reads OOXML core properties only. Never extracts arbitrary ZIP entries or executes macros.</summary>
public sealed class OfficeMetadataProvider : IMetadataKeyProvider
{
    private static readonly HashSet<string> Extensions = new(StringComparer.OrdinalIgnoreCase)
    { ".docx", ".xlsx", ".pptx", ".docm", ".xlsm", ".pptm", ".dotx", ".xltx", ".potx" };
    private const int MaxCoreXmlBytes = 1_048_576;
    private static readonly XNamespace Dc = "http://purl.org/dc/elements/1.1/";
    private static readonly XNamespace Dcterms = "http://purl.org/dc/terms/";
    public string ProviderId => "office-ooxml";
    public IReadOnlySet<string> SupportedKeys => MetadataRegistry.OfficeKeys;
    public bool CanRead(FileDescriptor file, MetadataRequest request) =>
        !file.IsDirectory && Extensions.Contains(Path.GetExtension(file.FullPath)) &&
        request.CanonicalKeys.Any(k => SupportedKeys.Contains(k));

    public async Task<MetadataReadResult> ReadAsync(FileDescriptor file, MetadataRequest request, CancellationToken ct)
    {
        if (!CanRead(file, request)) return Empty(file);
        try
        {
            using var zip = ZipFile.OpenRead(file.FullPath);
            var entry = zip.GetEntry("docProps/core.xml");
            if (entry is null) return Empty(file);
            if (entry.Length > MaxCoreXmlBytes) return Error(file, "OOXML core properties exceed safe size limit.");
            await using var stream = entry.Open();
            using var limited = new MemoryStream();
            var buffer = new byte[8192];
            int read;
            while ((read = await stream.ReadAsync(buffer, ct).ConfigureAwait(false)) > 0)
            {
                if (limited.Length + read > MaxCoreXmlBytes) return Error(file, "OOXML core properties exceed safe size limit.");
                limited.Write(buffer, 0, read);
            }
            limited.Position = 0;
            return ParseCoreXml(file, request, limited);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or InvalidDataException or XmlException or NotSupportedException)
        { return Error(file, $"OOXML core properties could not be read ({ex.GetType().Name})."); }
    }

    public static MetadataReadResult ParseCoreXml(FileDescriptor file, MetadataRequest request, Stream xml)
    {
        try
        {
            using var reader = XmlReader.Create(xml, new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit,
                XmlResolver = null, MaxCharactersInDocument = MaxCoreXmlBytes, IgnoreComments = true });
            var document = XDocument.Load(reader);
            var core = document.Root;
            var results = ImmutableArray.CreateBuilder<MetadataField>();
            foreach (var key in request.CanonicalKeys.Distinct(StringComparer.Ordinal))
            {
                var value = key switch
                {
                    "Office.Author" => core?.Element(Dc + "creator")?.Value,
                    "Office.Title" => core?.Element(Dc + "title")?.Value,
                    "Office.Created" => core?.Element(Dcterms + "created")?.Value,
                    _ => null
                };
                if (string.IsNullOrWhiteSpace(value)) continue;
                if (key == "Office.Created")
                {
                    var hasOffset = value.EndsWith('Z', StringComparison.OrdinalIgnoreCase) ||
                        System.Text.RegularExpressions.Regex.IsMatch(value, @"[+-]\d\d:\d\d$");
                    if (hasOffset && DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture,
                        DateTimeStyles.RoundtripKind, out var date))
                        results.Add(MetadataFields.Of(key, MetadataValueKind.Instant,
                            date.ToString("O", CultureInfo.InvariantCulture), "dcterms:created", "office-ooxml", "offset-known"));
                    else if (DateTime.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.None, out var local))
                        results.Add(MetadataFields.Of(key, MetadataValueKind.LocalDateTime,
                            local.ToString("yyyy-MM-ddTHH:mm:ss", CultureInfo.InvariantCulture), "dcterms:created", "office-ooxml", "unspecified-local-time"));
                }
                else results.Add(MetadataFields.Of(key, MetadataValueKind.Text, value,
                    key == "Office.Author" ? "dc:creator" : "dc:title", "office-ooxml"));
            }
            var rawTags = request.IncludeRawTags && core is not null
                ? core.Elements().Take(256)
                    .Select(element => new RawMetadataTag("office-ooxml", element.Name.ToString(), element.Value))
                    .ToImmutableArray()
                : ImmutableArray<RawMetadataTag>.Empty;
            return new MetadataReadResult("office-ooxml", file.FileItemId,
                results.ToImmutable(), ImmutableArray<AppError>.Empty) { RawTags = rawTags };
        }
        catch (XmlException) { return Error(file, "OOXML core properties contain invalid XML."); }
    }
    private static MetadataReadResult Empty(FileDescriptor f) => new("office-ooxml", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray<AppError>.Empty);
    private static MetadataReadResult Error(FileDescriptor f, string message) => new("office-ooxml", f.FileItemId,
        ImmutableArray<MetadataField>.Empty, ImmutableArray.Create(MetadataFields.Error(ErrorCodes.MetadataProviderFailed, message, f.FileItemId)));
}
