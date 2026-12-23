using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Mapping;

/// <summary>Overrides are explicit Workspace-relative paths, never fuzzy name suggestions.</summary>
public sealed class ManualTableMappingService : IManualTableMappingService
{
    public TableMappingResult Apply(TableMappingResult previous, IReadOnlyCollection<FileEntry> files,
        IReadOnlyDictionary<int, string> selectedRelativePaths, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(previous);
        ArgumentNullException.ThrowIfNull(files);
        ArgumentNullException.ThrowIfNull(selectedRelativePaths);
        ct.ThrowIfCancellationRequested();
        var byRow = previous.Snapshot.Rows.ToDictionary(r => r.SourceRowNumber);
        foreach (var row in selectedRelativePaths.Keys)
            if (!byRow.ContainsKey(row)) throw new ArgumentException($"Unknown table source row {row}.");
        var pathIndex = files.GroupBy(f => Key(f.RelativePath), StringComparer.OrdinalIgnoreCase)
            .ToDictionary(g => g.Key, g => g.ToArray(), StringComparer.OrdinalIgnoreCase);
        var rows = previous.Snapshot.Rows.Select(r =>
        {
            ct.ThrowIfCancellationRequested();
            if (!selectedRelativePaths.TryGetValue(r.SourceRowNumber, out var relativePath)) return r;
            var key = Key(relativePath);
            if (Path.IsPathRooted(relativePath) || relativePath.Replace('\\', '/').Split('/').Any(p => p is ".." or ".") || key.Length == 0)
                return Reject(r, "MAPPING_MANUAL_PATH_INVALID", "Manual target must be a Workspace-relative path without traversal.");
            if (!pathIndex.TryGetValue(key, out var candidates) || candidates.Length != 1)
                return Reject(r, "MAPPING_MANUAL_NOT_UNIQUE", "Manual relative path does not identify exactly one indexed file.");
            var file = candidates[0];
            if (file.IsReparsePoint)
                return Reject(r, "MAPPING_REPARSE_POINT", "Reparse point targets are blocked.");
            if (!ValidName(r.ProposedName ?? ""))
                return Reject(r, ErrorCodes.FilePathInvalid, "Proposed name is not a valid Windows file name.");
            return r with { FileItemId = file.Descriptor.FileItemId, MatchStatus = MappingMatchStatus.Matched,
                Explanation = "Explicit manual match: " + file.RelativePath,
                Issues = ImmutableArray<AppError>.Empty };
        }).ToArray();
        // A mapping produced from a previous Workspace snapshot must not silently
        // survive a rescan that removed a file or turned it into a reparse point.
        // Validate inherited assignments, not just the newly edited rows, before
        // using FileItemId in target-collision grouping.
        var byId = files.ToDictionary(f => f.Descriptor.FileItemId);
        var checkedRows = rows.Select(r =>
        {
            if (r.MatchStatus != MappingMatchStatus.Matched || r.FileItemId is not Guid id) return r;
            if (!byId.TryGetValue(id, out var file))
                return Reject(r, "MAPPING_WORKSPACE_STALE", "Assigned file is missing from the current Workspace snapshot.");
            if (file.IsReparsePoint)
                return Reject(r, "MAPPING_REPARSE_POINT", "Reparse point targets are blocked.");
            return r;
        }).ToArray();
        var ids = checkedRows.Where(r => r.MatchStatus == MappingMatchStatus.Matched && r.FileItemId.HasValue)
            .GroupBy(r => r.FileItemId!.Value).Where(g => g.Count() > 1)
            .SelectMany(g => g.Select(r => r.SourceRowNumber)).ToHashSet();
        var targets = checkedRows.Where(r => r.MatchStatus == MappingMatchStatus.Matched && r.FileItemId.HasValue)
            .GroupBy(r => (Parent: Path.GetDirectoryName(byId[r.FileItemId!.Value].Descriptor.FullPath) ?? "").ToUpperInvariant()
                + "\u001f" + (r.ProposedName ?? "").Normalize(NormalizationForm.FormC).ToUpperInvariant(), StringComparer.Ordinal)
            .Where(g => g.Count() > 1).SelectMany(g => g.Select(r => r.SourceRowNumber)).ToHashSet();
        var adjusted = checkedRows.Select(r => ids.Contains(r.SourceRowNumber) || targets.Contains(r.SourceRowNumber)
            ? Reject(r, "MAPPING_DUPLICATE", "Manual selection duplicates a file assignment or target name.") : r)
            .ToImmutableArray();
        var source = string.Join("|", selectedRelativePaths.OrderBy(p => p.Key).Select(p => $"{p.Key}:{p.Value}"));
        var hash = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(previous.Snapshot.MappingConfigDigest + "|" + source)));
        var snapshot = new MappingSnapshot(previous.Snapshot.SourceDigest, hash, adjusted);
        return Count(snapshot);
    }

    internal static TableMappingResult Count(MappingSnapshot snapshot) => new(snapshot,
        snapshot.Rows.Count(r => r.MatchStatus == MappingMatchStatus.Matched),
        snapshot.Rows.Count(r => r.MatchStatus == MappingMatchStatus.Unmatched),
        snapshot.Rows.Count(r => r.MatchStatus == MappingMatchStatus.Ambiguous),
        snapshot.Rows.Count(r => r.MatchStatus == MappingMatchStatus.Duplicate),
        snapshot.Rows.Count(r => r.MatchStatus == MappingMatchStatus.Rejected));

    internal static MappingRow Reject(MappingRow row, string code, string explanation) => row with
    {
        FileItemId = null, MatchStatus = MappingMatchStatus.Rejected, Explanation = explanation,
        Issues = ImmutableArray.Create(new AppError(code, ErrorSeverity.Blocking, explanation,
            new ErrorLocation("Mapping", SourceRow: row.SourceRowNumber), "Review the table and match selection."))
    };
    private static string Key(string path) => path.Replace('\\','/').TrimStart('/').Normalize(NormalizationForm.FormC);
    internal static bool ValidName(string name)
    {
        if (string.IsNullOrWhiteSpace(name) || name.Length > 255 || name.EndsWith(' ') || name.EndsWith('.') ||
            name.IndexOfAny(new[] { '<', '>', ':', '"', '/', '\\', '|', '?', '*', '\0' }) >= 0 ||
            name.Any(ch => ch < 32)) return false;
        var stem = name.Split('.')[0].TrimEnd(' ').ToUpperInvariant();
        if (stem is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$") return false;
        // Windows reserves COM¹/COM²/COM³ and LPT¹/LPT²/LPT³ as well
        // as the ordinary numbered device names (Win32 naming rules).
        return !(stem.Length == 4 && (stem.StartsWith("COM",StringComparison.Ordinal) || stem.StartsWith("LPT",StringComparison.Ordinal)) &&
            (stem[3] is >= '1' and <= '9' or '¹' or '²' or '³'));
    }
}
