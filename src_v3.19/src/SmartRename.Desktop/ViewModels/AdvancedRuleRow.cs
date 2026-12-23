using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Text.Json;
using SmartRename.Domain;

namespace SmartRename.Desktop.ViewModels;

/// <summary>Editable UI state; converted to a declarative rule before read-only preview.</summary>
public sealed class AdvancedRuleRow : INotifyPropertyChanged
{
    private string _type = "Replace";
    private string _first = "IMG_";
    private string _second = "Photo_";
    private string _third = "3";
    private bool _enabled = true;
    private RuleTargetScope _scope = RuleTargetScope.All;
    private string _conditionField = "";
    private RuleConditionOperator _conditionOperator = RuleConditionOperator.Contains;
    private string _conditionValue = "";

    public string Id { get; } = "rule-" + Guid.NewGuid().ToString("N");
    public event PropertyChangedEventHandler? PropertyChanged;
    public bool Enabled { get => _enabled; set => Set(ref _enabled, value); }
    public string Type { get => _type; set { if (Set(ref _type, value)) Changed(nameof(Guidance)); } }
    public string First { get => _first; set => Set(ref _first, value); }
    public string Second { get => _second; set => Set(ref _second, value); }
    public string Third { get => _third; set => Set(ref _third, value); }
    public RuleTargetScope Scope { get => _scope; set => Set(ref _scope, value); }
    public string ConditionField { get => _conditionField; set => Set(ref _conditionField, value); }
    public RuleConditionOperator ConditionOperator { get => _conditionOperator; set => Set(ref _conditionOperator, value); }
    public string ConditionValue { get => _conditionValue; set => Set(ref _conditionValue, value); }

    public string Guidance => Type switch
    {
        "Replace" or "RegexReplace" or "WildcardReplace" => "A = find / pattern; B = replacement",
        "Prefix" or "Suffix" => "A = text to insert",
        "Insert" => "A = text; B = zero-based position",
        "RemoveRange" => "A = zero-based position; B = length",
        "Case" => "A = upper, lower or title",
        "Sequence" => "A = start number; B = prefix; C = padding width (1–12)",
        "TemplateName" => "A = filename template, e.g. {File.Parent}_{Counter:000}",
        "SetExtension" => "A = new extension including dot (e.g. .jpg)",
        "SanitizeFileName" => "No parameters (unsafe characters replaced)",
        _ => "Select a supported rule type"
    };

    public AdvancedRuleRow Clone() => new()
    {
        Type = Type, First = First, Second = Second, Third = Third,
        Enabled = Enabled, Scope = Scope, ConditionField = ConditionField,
        ConditionOperator = ConditionOperator, ConditionValue = ConditionValue
    };

    public RuleDefinition ToDefinition()
    {
        // Disabled rules must not parse invalid, unused parameters.
        if (!Enabled) return new RuleDefinition(Id, Type, false, JsonSerializer.SerializeToElement(new Dictionary<string, string>()), null, Scope);
        // Field-specific settings, never arbitrary runtime expressions or code execution.
        object settings = Type switch
        {
            "Replace" or "RegexReplace" or "WildcardReplace" => new { find = First, replacement = Second },
            "Prefix" or "Suffix" => new { text = First },
            "Insert" => new { text = First, position = ParseInt(Second, "position") },
            "RemoveRange" => new { position = ParseInt(First, "position"), length = ParseInt(Second, "length") },
            "Case" => new { mode = First },
            "Sequence" => new { start = ParseInt(First, "start"), prefix = Second, width = ParseInt(Third, "width") },
            "TemplateName" => new { template = First, preserveOriginalExtension = true },
            "SetExtension" => new { extension = First },
            "SanitizeFileName" => new Dictionary<string, string>(),
            _ => throw new ArgumentException($"Unsupported rule type: {Type}")
        };
        RuleCondition? condition = null;
        if (!string.IsNullOrWhiteSpace(ConditionField))
            condition = new RuleCondition(ConditionField.Trim(), ConditionOperator, ConditionValue);
        return new RuleDefinition(Id, Type, Enabled, JsonSerializer.SerializeToElement(settings), condition, Scope);
    }

    private static int ParseInt(string value, string name) =>
        int.TryParse(value, System.Globalization.NumberStyles.Integer, System.Globalization.CultureInfo.InvariantCulture, out var number)
            ? number : throw new ArgumentException($"Rule {name} must be an integer.");

    private bool Set<T>(ref T field, T value, [CallerMemberName] string? name = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return false;
        field = value; Changed(name); return true;
    }
    private void Changed(string? name) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}
