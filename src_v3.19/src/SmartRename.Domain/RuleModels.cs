using System.Collections.Immutable;
using System.Text.Json;

namespace SmartRename.Domain;

/// <summary>Rule is declarative data; it cannot execute arbitrary .NET code.</summary>
public sealed record RuleDefinition(
    string Id,
    string Type,
    bool Enabled,
    JsonElement Settings,
    RuleCondition? Condition = null,
    RuleTargetScope Scope = RuleTargetScope.All);

/// <summary>Declarative rule filter; no expressions or executable code.</summary>
public sealed record RuleCondition(
    string FieldKey,
    RuleConditionOperator Operator,
    string Value,
    bool IgnoreCase = true);

public enum RuleConditionOperator { Equals, NotEquals, Contains, StartsWith, EndsWith, GreaterThan, LessThan }
public enum RuleTargetScope { All, FilesOnly, DirectoriesOnly }

public sealed record RuleSetDefinition(
    int SchemaVersion,
    Guid RuleSetId,
    string Name,
    ImmutableArray<RuleDefinition> Rules,
    ImmutableArray<RuleSortDefinition> Sort);

public sealed record RuleSortDefinition(
    string FieldKey,
    SortDirection Direction,
    MissingSortPolicy Missing);
public enum SortDirection { Ascending, Descending }
public enum MissingSortPolicy { First, Last }

public sealed record CompiledRuleSet(
    string RulesDigest,
    ImmutableArray<string> RequiredMetadataKeys);

public sealed record RuleCompileResult(
    CompiledRuleSet? Compiled,
    ImmutableArray<AppError> Errors)
{
    public bool Success => Compiled is not null && Errors.All(e => e.Severity is not (ErrorSeverity.Blocking or ErrorSeverity.Fatal));
}
