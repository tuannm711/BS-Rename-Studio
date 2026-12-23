using System.Collections.Immutable;

namespace SmartRename.Domain;

public enum PreviewState { Valid, Warning, Blocked, Stale }

public sealed record PreviewRuleTrace(
    string RuleId,
    string BeforeName,
    string AfterName,
    string Explanation);

public sealed record PreviewChange(
    Guid FileItemId,
    string OriginalPath,
    string CalculatedTargetPath,
    string EffectiveTargetPath,
    PreviewState State,
    bool HasManualOverride,
    ImmutableArray<PreviewRuleTrace> Trace,
    ImmutableArray<AppError> Issues);

public sealed record ValidatedPreview(
    string SnapshotDigest,
    ImmutableArray<PreviewChange> Changes,
    ValidationSummary Validation);
