using System.Collections.Immutable;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Read-only, declarative table + normalized metadata name builder; no scripting or filesystem mutation.</summary>
public sealed class TableMetadataTemplateService : ITableNameTemplateService
{
    private static readonly Regex Tokens = new(@"\{([^{}]{1,160})\}", RegexOptions.Compiled | RegexOptions.CultureInvariant,
        TimeSpan.FromMilliseconds(100));
    private static readonly string[] MetadataPrefixes = { "Exif.", "Audio.", "Video.", "Pdf.", "Office." };

    public async Task<TableMappingResult> ApplyTemplateAsync(TableDocument table, TableMappingResult mapping,
        IReadOnlyCollection<FileEntry> files, string template, IMetadataService metadata, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(table);
        ArgumentNullException.ThrowIfNull(mapping);
        ArgumentNullException.ThrowIfNull(files);
        ArgumentNullException.ThrowIfNull(metadata);
        if (string.IsNullOrWhiteSpace(template) || template.Length > 4096)
            throw new ArgumentException("Template must contain 1–4096 characters.", nameof(template));
        if (table.SourceDigest != mapping.Snapshot.SourceDigest)
            throw new ArgumentException("Source table changed; rebuild the mapping first.", nameof(mapping));
        var tokens = Tokens.Matches(template).Cast<Match>().ToArray();
        if (tokens.Length > 64 || template.Count(c => c is '{' or '}') != tokens.Length * 2)
            throw new ArgumentException("Malformed template braces or too many fields.");
        var parsed = tokens.Select(m => (Match: m, Expressions: m.Groups[1].Value.Split('|', 2))).ToArray();
        var requested = new HashSet<string>(StringComparer.Ordinal);
        foreach (var token in parsed)
            foreach (var piece in token.Expressions)
            {
                var (key, _) = ParseKey(piece.Trim());
                if (key.StartsWith("Table.",StringComparison.Ordinal))
                {
                    if (table.ColumnIndex(key[6..]) < 0)
                        throw new ArgumentException($"Missing table column '{key[6..]}'.");
                }
                else if (key.StartsWith("Exif.GPS",StringComparison.Ordinal))
                    throw new ArgumentException("GPS metadata is disabled for table rename templates.");
                else if (MetadataPrefixes.Any(p => key.StartsWith(p,StringComparison.Ordinal)))
                    requested.Add(key);
                else if (key is not ("File.Stem" or "File.Name" or "File.Parent" or "File.ModifiedUtc") &&
                         !key.StartsWith("'",StringComparison.Ordinal))
                    throw new ArgumentException($"Unsupported template key '{key}'.");
            }
        var bySource = table.Rows.ToDictionary(r => r.SourceLine);
        var byId = files.ToDictionary(f => f.Descriptor.FileItemId);
        var updated = ImmutableArray.CreateBuilder<MappingRow>();
        foreach (var row in mapping.Snapshot.Rows)
        {
            ct.ThrowIfCancellationRequested();
            if (row.MatchStatus != MappingMatchStatus.Matched || row.FileItemId is not Guid id)
            { updated.Add(row); continue; }
            if (!bySource.TryGetValue(row.SourceRowNumber, out var tableRow) || !byId.TryGetValue(id, out var file))
            { updated.Add(ManualTableMappingService.Reject(row, "MAPPING_STALE", "Table or Workspace snapshot is stale.")); continue; }
            try
            {
                var fields = ImmutableDictionary<string, MetadataField>.Empty;
                if (requested.Count > 0)
                {
                    var bundle = await metadata.GetAsync(file.Descriptor, requested, new MetadataPolicy(PermitGps: false), ct);
                    if (bundle.Diagnostics.Any(d => d.Severity >= ErrorSeverity.Blocking))
                        throw new InvalidDataException("Metadata provider reported a blocking error.");
                    fields = bundle.Fields.ToImmutableDictionary(f => f.CanonicalKey, StringComparer.Ordinal);
                }
                var sb = new StringBuilder();
                var offset = 0;
                foreach (var token in parsed)
                {
                    sb.Append(template.AsSpan(offset, token.Match.Index - offset));
                    string? value = null;
                    foreach (var piece in token.Expressions)
                    {
                        var (key, format) = ParseKey(piece.Trim());
                        value = Resolve(key, format, table, tableRow, file, fields);
                        if (value is not null) break;
                    }
                    if (value is null) throw new InvalidDataException($"Template value missing: {token.Expressions[0]}.");
                    sb.Append(value);
                    offset = token.Match.Index + token.Match.Length;
                    if (sb.Length > 8192) throw new InvalidDataException("Template output too long.");
                }
                sb.Append(template.AsSpan(offset));
                var proposed = sb.ToString();
                if (!ManualTableMappingService.ValidName(proposed))
                    throw new InvalidDataException("Template produced invalid Windows filename.");
                updated.Add(row with { ProposedName = proposed, Explanation = "Mapped with table + metadata template." });
            }
            catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
            catch (Exception ex) when (ex is InvalidDataException or FormatException or ArgumentException
                or IOException or UnauthorizedAccessException or System.Xml.XmlException or JsonException)
            { updated.Add(ManualTableMappingService.Reject(row,"MAPPING_TEMPLATE_FAILED",ex.Message)); }
        }
        var digest = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(mapping.Snapshot.MappingConfigDigest + "|template|" + template)));
        var candidate = ManualTableMappingService.Count(new MappingSnapshot(mapping.Snapshot.SourceDigest,digest,updated.ToImmutable()));
        return new ManualTableMappingService().Apply(candidate,files,new Dictionary<int,string>(),ct);
    }

    private static (string Key, string? Format) ParseKey(string expression)
    {
        if (expression.StartsWith("'",StringComparison.Ordinal) && expression.EndsWith("'",StringComparison.Ordinal))
            return (expression,null);
        var index = expression.IndexOf(':');
        var key = (index < 0 ? expression : expression[..index]).Trim();
        var fmt = index < 0 ? null : expression[(index+1)..];
        if (key.Length == 0 || fmt?.Length > 64 || fmt == "" || fmt?.IndexOfAny("{}|/\\".ToCharArray()) >= 0)
            throw new ArgumentException("Invalid template key or format.");
        return (key,fmt);
    }

    private static string? Resolve(string key, string? format, TableDocument table, TableRow row,
        FileEntry file, ImmutableDictionary<string, MetadataField> metadata)
    {
        if (key.StartsWith("'",StringComparison.Ordinal)) return key[1..^1];
        var name = Path.GetFileName(file.Descriptor.FullPath);
        var raw = key switch
        {
            "File.Name" => name,
            "File.Stem" => file.Descriptor.IsDirectory ? name : Path.GetFileNameWithoutExtension(name),
            "File.Parent" => Path.GetFileName(Path.GetDirectoryName(file.Descriptor.FullPath)),
            "File.ModifiedUtc" => file.Descriptor.LastWriteUtc?.ToString(format ?? "yyyyMMdd",CultureInfo.InvariantCulture),
            _ when key.StartsWith("Table.",StringComparison.Ordinal) => row.Get(table.ColumnIndex(key[6..])),
            _ => null
        };
        if (raw is not null)
        {
            if (format is not null && key != "File.ModifiedUtc") throw new FormatException($"{key} does not support formatting.");
            return string.IsNullOrEmpty(raw) ? null : raw;
        }
        if (!metadata.TryGetValue(key,out var field) || field.State != MetadataState.Present || field.NormalizedValue is not JsonElement value || value.ValueKind == JsonValueKind.Null)
            return null;
        var text = value.ValueKind == JsonValueKind.String ? value.GetString() : value.ToString();
        if (string.IsNullOrEmpty(text)) return null;
        if (format is null) return text;
        if (field.Kind == MetadataValueKind.LocalDateTime && DateTime.TryParse(text,CultureInfo.InvariantCulture,DateTimeStyles.None,out var local))
            return local.ToString(format,CultureInfo.InvariantCulture);
        if (field.Kind == MetadataValueKind.Instant && DateTimeOffset.TryParse(text,CultureInfo.InvariantCulture,DateTimeStyles.None,out var instant))
            return instant.ToString(format,CultureInfo.InvariantCulture);
        if (field.Kind == MetadataValueKind.Integer && long.TryParse(text,NumberStyles.Integer,CultureInfo.InvariantCulture,out var number))
            return number.ToString(format,CultureInfo.InvariantCulture);
        throw new FormatException($"Unsupported format for {key}.");
    }
}
