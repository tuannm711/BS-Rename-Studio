using System.Collections.Immutable;

namespace SmartRename.Domain;

public enum ErrorSeverity { Info, Warning, Blocking, Fatal }

public static class ErrorCodes
{
    public const string MappingAmbiguous = "MAPPING_AMBIGUOUS";
    public const string MappingUnmatched = "MAPPING_UNMATCHED";
    public const string FilePathInvalid = "FILE_PATH_INVALID";
    public const string FileTargetExists = "FILE_TARGET_EXISTS";
    public const string FileSourceChanged = "FILE_SOURCE_CHANGED";
    public const string MetadataMissing = "METADATA_MISSING";
    public const string MetadataProviderFailed = "METADATA_PROVIDER_FAILED";
    public const string RuleUnknownToken = "RULE_UNKNOWN_TOKEN";
    public const string PreviewStale = "PREVIEW_STALE";
    public const string RecoveryRequiresReview = "RECOVERY_REQUIRES_REVIEW";
}

public sealed record ErrorLocation(
    string Scope,
    Guid? FileItemId = null,
    string? FieldKey = null,
    int? SourceRow = null,
    int? Offset = null);

/// <summary>Message and remediation are safely displayable; raw private paths are not required.</summary>
public sealed record AppError
{
    public string Code { get; init; }
    public ErrorSeverity Severity { get; init; }
    public string Message { get; init; }
    public ErrorLocation Location { get; init; }
    public string Remediation { get; init; }

    public AppError(string code, ErrorSeverity severity, string message, ErrorLocation location, string remediation)
    {
        Code = string.IsNullOrWhiteSpace(code) ? throw new ArgumentException("Error code is required.", nameof(code)) : code;
        Severity = severity;
        Message = string.IsNullOrWhiteSpace(message) ? throw new ArgumentException("Message is required.", nameof(message)) : message;
        Location = location ?? throw new ArgumentNullException(nameof(location));
        Remediation = string.IsNullOrWhiteSpace(remediation) ? throw new ArgumentException("Remediation is required.", nameof(remediation)) : remediation;
    }
}

public sealed record ValidationSummary(
    bool IsValid,
    ImmutableArray<AppError> Issues);
