using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Strict one-to-one mapping. Ambiguous matches never silently pick a candidate.</summary>
public sealed class ExactTableMappingService : ITableMappingService
{
    public TableMappingResult Resolve(TableDocument table, IReadOnlyCollection<FileEntry> files,
        TableMappingOptions options, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(table);
        ArgumentNullException.ThrowIfNull(files);
        ArgumentNullException.ThrowIfNull(options);
        var keyIndex = table.ColumnIndex(options.KeyColumn);
        var targetIndex = table.ColumnIndex(options.ProposedNameColumn);
        var parentIndex = options.MatchMode == TableMatchMode.NameAndParent
            ? table.ColumnIndex(options.ParentColumn ?? "") : -1;
        if (keyIndex < 0 || targetIndex < 0 ||
            (options.MatchMode == TableMatchMode.NameAndParent && parentIndex < 0))
            throw new ArgumentException("Mapping column not found in the imported table.");
        var comparer = options.IgnoreCase ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal;
        string Normalize(string s) => (options.TrimWhitespace ? s.Trim() : s).Normalize(NormalizationForm.FormC)
            .Replace('\\', '/').TrimStart('/');
        string KeyFor(FileEntry f) => options.MatchMode switch
        {
            TableMatchMode.RelativePath => Normalize(f.RelativePath),
            TableMatchMode.NameAndParent => Normalize(Path.GetFileName(f.Descriptor.FullPath)) + "\u001f" +
                Normalize(Path.GetFileName(Path.GetDirectoryName(f.Descriptor.FullPath) ?? "")),
            _ => Normalize(Path.GetFileName(f.Descriptor.FullPath))
        };
        string KeyFor(TableRow r) => options.MatchMode == TableMatchMode.NameAndParent
            ? Normalize(r.Get(keyIndex)) + "\u001f" + Normalize(r.Get(parentIndex)) : Normalize(r.Get(keyIndex));
        var indexed = files.GroupBy(KeyFor, comparer).ToDictionary(g => g.Key, g => g.ToArray(), comparer);
        var result = new List<MappingRow>();
        foreach (var row in table.Rows)
        {
            ct.ThrowIfCancellationRequested();
            var key = KeyFor(row);
            var name = row.Get(targetIndex);
            var issue = ImmutableArray.CreateBuilder<AppError>();
            var status = MappingMatchStatus.Matched;
            Guid? matchId = null;
            string explanation;
            if (key.Length == 0 || string.IsNullOrWhiteSpace(name))
            {
                status = MappingMatchStatus.Rejected;
                explanation = "Required key or target name is empty.";
                issue.Add(Error("MAPPING_REQUIRED_EMPTY", row.SourceLine, explanation));
            }
            else if (!indexed.TryGetValue(key, out var matches))
            {
                status = MappingMatchStatus.Unmatched;
                explanation = "No exact Workspace match for this key.";
                issue.Add(Error(ErrorCodes.MappingUnmatched, row.SourceLine, explanation));
            }
            else if (matches.Length != 1)
            {
                status = MappingMatchStatus.Ambiguous;
                explanation = $"Key identifies {matches.Length} Workspace items; use a more specific key.";
                issue.Add(Error(ErrorCodes.MappingAmbiguous, row.SourceLine, explanation));
            }
            else if (matches[0].IsReparsePoint)
            {
                status = MappingMatchStatus.Rejected;
                explanation = "Reparse points cannot be targeted by this mapping.";
                issue.Add(Error("MAPPING_REPARSE_POINT", row.SourceLine, explanation));
            }
            else if (!IsWindowsName(name))
            {
                status = MappingMatchStatus.Rejected;
                explanation = "Target must be a valid Windows file name, not a path.";
                issue.Add(Error(ErrorCodes.FilePathInvalid, row.SourceLine, explanation));
            }
            else
            {
                matchId = matches[0].Descriptor.FileItemId;
                explanation = "Exactly one Workspace item matched.";
            }
            result.Add(new MappingRow($"row-{row.SourceLine}", row.SourceLine, row.Get(keyIndex),
                matchId, status, name, issue.ToImmutable(), explanation));
        }
        // Duplicate imported row keys, even if the intended names differ, require explicit review.
        var duplicateRowKeys = table.Rows.GroupBy(KeyFor, comparer)
            .Where(g => g.Key.Length > 0 && g.Count() > 1)
            .SelectMany(g => g.Select(r => r.SourceLine)).ToHashSet();
        var duplicateFileIds = result.Where(r => r.FileItemId.HasValue)
            .GroupBy(r => r.FileItemId!.Value).Where(g => g.Count() > 1)
            .SelectMany(g => g.Select(r => r.SourceRowNumber)).ToHashSet();
        var pathsById = files.ToDictionary(f => f.Descriptor.FileItemId, f => f.Descriptor.FullPath);
        // IgnoreCase controls TABLE KEY matching only, not Windows target collisions.
        // Treat target names conservatively using case-insensitive comparison and
        // Unicode NFC even when the caller explicitly requested case-sensitive keys.
        // Otherwise two distinct keys can silently propose Report.txt/report.txt.
        var duplicateTargetRows = result.Where(r => r.MatchStatus == MappingMatchStatus.Matched && r.FileItemId.HasValue)
            .GroupBy(r => (Parent: Path.GetDirectoryName(pathsById[r.FileItemId!.Value]) ?? "",
                    Name: (r.ProposedName ?? "").Normalize(NormalizationForm.FormC)),
                new TargetComparer(StringComparer.OrdinalIgnoreCase))
            .Where(g => g.Count() > 1).SelectMany(g => g.Select(r => r.SourceRowNumber)).ToHashSet();
        var final = result.Select(r =>
        {
            if (!duplicateRowKeys.Contains(r.SourceRowNumber) &&
                !duplicateFileIds.Contains(r.SourceRowNumber) &&
                !duplicateTargetRows.Contains(r.SourceRowNumber)) return r;
            const string message = "Duplicate table key, file match or target in the same directory.";
            return r with { MatchStatus = MappingMatchStatus.Duplicate, FileItemId = null,
                Explanation = message, Issues = r.Issues.Add(Error("MAPPING_DUPLICATE", r.SourceRowNumber, message)) };
        }).ToImmutableArray();
        var configText = string.Join("|", options.MatchMode, options.KeyColumn, options.ProposedNameColumn,
            options.ParentColumn, options.IgnoreCase, options.TrimWhitespace);
        var configHash = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(configText)));
        var snapshot = new MappingSnapshot(table.SourceDigest, configHash, final);
        return new TableMappingResult(snapshot, final.Count(r=>r.MatchStatus==MappingMatchStatus.Matched),
            final.Count(r=>r.MatchStatus==MappingMatchStatus.Unmatched),
            final.Count(r=>r.MatchStatus==MappingMatchStatus.Ambiguous),
            final.Count(r=>r.MatchStatus==MappingMatchStatus.Duplicate),
            final.Count(r=>r.MatchStatus==MappingMatchStatus.Rejected));
    }

    private static AppError Error(string code, int row, string message) =>
        new(code, ErrorSeverity.Blocking, message, new ErrorLocation("Mapping", SourceRow: row),
            "Review mapping key/target column and resolve all mismatches before execution.");

    private static bool IsWindowsName(string s)
    {
        if (s.Length is 0 or > 255 || s.EndsWith('.') || s.EndsWith(' ') ||
            s.IndexOfAny(new[] {'<','>',':','"','/','\\','|','?','*','\0'}) >= 0 ||
            s.Any(c => c < 32)) return false;
        var stem = s.Split('.')[0].TrimEnd(' ');
        if (stem.Equals("CONIN$",StringComparison.OrdinalIgnoreCase) || stem.Equals("CONOUT$",StringComparison.OrdinalIgnoreCase)) return false;
        return !(stem.Equals("CON",StringComparison.OrdinalIgnoreCase) ||
            stem.Equals("PRN",StringComparison.OrdinalIgnoreCase) ||
            stem.Equals("AUX",StringComparison.OrdinalIgnoreCase) ||
            stem.Equals("NUL",StringComparison.OrdinalIgnoreCase) ||
            (stem.Length==4 && (stem.StartsWith("COM",StringComparison.OrdinalIgnoreCase) ||
                stem.StartsWith("LPT",StringComparison.OrdinalIgnoreCase)) &&
                (stem[3] is >= '1' and <= '9' or '¹' or '²' or '³')));
    }

    private sealed class TargetComparer : IEqualityComparer<(string Parent,string Name)>
    {
        private readonly StringComparer _comparer;
        public TargetComparer(StringComparer comparer) => _comparer=comparer;
        public bool Equals((string Parent,string Name) a,(string Parent,string Name) b) =>
            _comparer.Equals(a.Parent,b.Parent)&&_comparer.Equals(a.Name,b.Name);
        public int GetHashCode((string Parent,string Name) x) =>
            HashCode.Combine(_comparer.GetHashCode(x.Parent),_comparer.GetHashCode(x.Name));
    }
}
