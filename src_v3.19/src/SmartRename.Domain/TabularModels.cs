using System.Collections.Immutable;

namespace SmartRename.Domain;

public sealed record TableRow(int SourceLine, ImmutableArray<string> Cells)
{
    public string Get(int index) => index >= 0 && index < Cells.Length ? Cells[index] : string.Empty;
}

public sealed record TableDocument(string SourceName, string SourceDigest,
    ImmutableArray<string> Columns, ImmutableArray<TableRow> Rows, string? SheetName = null)
{
    public int ColumnIndex(string name) => Columns.IndexOf(name);
}

public sealed record TableImportOptions(string? SheetName = null, char Delimiter = ',',
    string EncodingName = "utf-8", int MaxRows = 100_000, int MaxColumns = 256,
    bool AllowCachedFormulaValues = false);

public enum TableMatchMode { RelativePath, NameAndParent, UniqueFileName }

public sealed record TableMappingOptions(TableMatchMode MatchMode,
    string KeyColumn, string ProposedNameColumn, string? ParentColumn = null,
    bool IgnoreCase = true, bool TrimWhitespace = true);

public sealed record TableMappingResult(MappingSnapshot Snapshot,
    int Matched, int Unmatched, int Ambiguous, int Duplicate, int Rejected)
{
    public bool HasBlockingIssues => Unmatched + Ambiguous + Duplicate + Rejected > 0;
}
