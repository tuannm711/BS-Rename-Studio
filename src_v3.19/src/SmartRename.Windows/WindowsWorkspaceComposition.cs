using SmartRename.Application;
using SmartRename.Filesystem;
using SmartRename.Persistence;
using SmartRename.Rules;
using SmartRename.Metadata;
using SmartRename.Metadata.ExifTool;
using SmartRename.Metadata.Ffprobe;
using SmartRename.Metadata.Documents;
using SmartRename.Mapping;

namespace SmartRename.Windows;

/// <summary>Only composition boundary knows concrete filesystem and SQLite adapters.</summary>
public static class WindowsWorkspaceComposition
{
    public static IMetadataService CreateMetadata() => new NormalizedMetadataService(new IMetadataProvider[]
    {
        new ExifToolMetadataProvider(), new FfprobeMetadataProvider(), new OfficeMetadataProvider()
    });

    /// <summary>UI catalog comes from the exact same canonical registry as the providers.</summary>
    public static IReadOnlyList<string> GetTemplateTokenKeys() =>
        MetadataRegistry.KnownKeys
            .Concat(new[] { "File.Stem", "File.Path", "Counter" })
            .Distinct(StringComparer.Ordinal)
            .OrderBy(k => k, StringComparer.Ordinal)
            .ToArray();

    public static ITableImportService CreateTableImporter() => new TableImportDispatcher();
    public static ITableSheetCatalogService CreateTableSheetCatalog() => new TableImportDispatcher();
    public static ITableMappingService CreateTableMapper() => new ExactTableMappingService();
    public static ITableReportExportService CreateTableExporter() => new SafeCsvMappingReport();
    public static IManualTableMappingService CreateManualTableMapper() => new ManualTableMappingService();
    public static ITableNameTemplateService CreateTableTemplateService() => new TableMetadataTemplateService();

    public static IRuleCompiler CreateRuleCompiler() => new RuleCompiler();

    public static IPreviewValidationService CreatePreview(IMetadataService? metadata = null) =>
        new DeterministicPreviewService(new RuleCompiler(), metadata ?? CreateMetadata());

    /// <summary>Wires a read-only preflight and journal-based review. No file executor is registered.</summary>
    /// <summary>Read-only Windows identity audit. NOT an execution authorization.</summary>
    public static IReadOnlyFileIdentityAuditService CreateReadOnlyIdentityAudit() =>
        new ReadOnlyFileIdentityAuditService(new WindowsHandleIdentityReader(),
            new ReadOnlyExecutionPreflightService(new FileSystemPathObservationReader()),
            new ReadOnlyRenameScheduleService());

    public static IOperationReviewService CreateReadOnlyReview() =>
        new ReadOnlyOperationReviewService(
            new ReadOnlyExecutionPreflightService(new FileSystemPathObservationReader()),
            new SqliteOperationJournal(SqliteOperationJournal.DefaultDatabasePath),
            new SystemWorkspaceClock());

    public static WorkspaceCoordinator CreateDefault() =>
        new(new SqliteWorkspaceRepository(SqliteWorkspaceRepository.DefaultDatabasePath),
            new WindowsIdentityCapturingScanner(new SafeFileScanner(), new WindowsHandleIdentityReader()),
            new SystemWorkspaceClock());

    private sealed class SystemWorkspaceClock : IClock
    {
        public DateTimeOffset UtcNow => DateTimeOffset.UtcNow;
    }
}
