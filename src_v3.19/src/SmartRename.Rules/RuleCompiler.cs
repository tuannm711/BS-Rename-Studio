using System.Collections.Immutable;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Rules;

/// <summary>Strict, bounded compiler for declarative rename rules. Never executes user code.</summary>
public sealed class RuleCompiler : IRuleCompiler
{
    private static readonly TimeSpan RegexTimeout = TimeSpan.FromMilliseconds(200);
    internal const int MaxRules = 128;
    internal const int MaxTemplateLength = 4096;

    public RuleCompileResult Compile(RuleSetDefinition definition)
    {
        var result = CompileProgram(definition);
        if (result.Errors.Length != 0)
            return new RuleCompileResult(null, result.Errors);
        return new RuleCompileResult(new CompiledRuleSet(result.Digest,
            result.Steps.SelectMany(s => s.TemplateParts)
                .Where(t => t.IsToken)
                .SelectMany(t => new[] { t.Key, t.FallbackKey })
                .Concat(result.Steps.Select(s => s.Condition?.FieldKey))
                .Where(k => k is not null && IsMetadataKey(k))
                .Select(k => k!)
                .Distinct(StringComparer.Ordinal)
                .OrderBy(k => k, StringComparer.Ordinal).ToImmutableArray()), ImmutableArray<AppError>.Empty);
    }

    internal RuleProgram CompileProgram(RuleSetDefinition definition)
    {
        ArgumentNullException.ThrowIfNull(definition);
        var issues = ImmutableArray.CreateBuilder<AppError>();
        var steps = ImmutableArray.CreateBuilder<CompiledStep>();
        if (definition.SchemaVersion != 1)
            issues.Add(Error("RULE_SCHEMA_UNSUPPORTED", "Only rule schema 1 is supported."));
        if (definition.Rules.IsDefault || definition.Sort.IsDefault)
            issues.Add(Error("RULE_SCHEMA_INVALID", "Rules and sort must be initialized arrays."));
        else
        {
            if (definition.Rules.Length > MaxRules)
                issues.Add(Error("RULE_LIMIT_EXCEEDED", "Too many rules in one pipeline."));
            var ids = new HashSet<string>(StringComparer.Ordinal);
            foreach (var rule in definition.Rules.Take(MaxRules))
            {
                if (string.IsNullOrWhiteSpace(rule.Id) || !ids.Add(rule.Id))
                {
                    issues.Add(Error("RULE_ID_DUPLICATE", "Rule identifiers must be nonempty and unique."));
                    continue;
                }
                if (!rule.Enabled) continue;
                try { steps.Add(CompileStep(rule)); }
                catch (Exception ex) when (ex is ArgumentException or JsonException or RegexParseException)
                { issues.Add(Error("RULE_INVALID_SETTINGS", $"Rule '{rule.Id}' is invalid: {ex.Message}")); }
            }
            foreach (var sort in definition.Sort)
                if (sort.FieldKey is not ("File.Name" or "File.Parent" or "File.ModifiedUtc" or "File.SizeBytes" or "File.Path"))
                    issues.Add(Error("RULE_SORT_UNSUPPORTED", $"Sort key '{sort.FieldKey}' is not yet supported in M2."));
        }
        var json = JsonSerializer.Serialize(definition);
        var digest = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(json)));
        return new RuleProgram(digest, steps.ToImmutable(), issues.ToImmutable());
    }

    private static CompiledStep CompileStep(RuleDefinition rule)
    {
        if (rule.Settings.ValueKind != JsonValueKind.Object) throw new ArgumentException("Settings must be an object.");
        var type = (rule.Type ?? throw new ArgumentException("Rule type cannot be null.")).Trim().ToLowerInvariant();
        var settings = rule.Settings;
        var text = type switch
        {
            "replace" or "regexreplace" or "wildcardreplace" => Required(settings, "find"),
            "prefix" or "suffix" or "insert" => Required(settings, "text", allowEmpty: true),
            "templatename" => Required(settings, "template"),
            "setextension" => Required(settings, "extension"),
            "case" => Required(settings, "mode"),
            _ => ""
        };
        string? replacement = type is "replace" or "regexreplace" or "wildcardreplace"
            ? Required(settings, "replacement", allowEmpty: true) : null;
        Regex? regex = null;
        if (type is "regexreplace" or "wildcardreplace")
        {
            if (text.Length > 2048) throw new ArgumentException("Pattern exceeds the 2048-character limit.");
            var pattern = type == "regexreplace" ? text : "^" + Regex.Escape(text).Replace(@"\*", ".*").Replace(@"\?", ".") + "$";
            regex = new Regex(pattern, RegexOptions.CultureInvariant |
                (Bool(settings, "ignoreCase") ? RegexOptions.IgnoreCase : RegexOptions.None), RegexTimeout);
        }
        if (type == "setextension" && (!text.StartsWith('.') || text.Length > 32 || text.IndexOfAny("<>:\"/\\|?*".ToCharArray()) >= 0))
            throw new ArgumentException("Extension must start with a dot and contain no path characters.");
        if (type == "case" && text is not ("upper" or "lower" or "title"))
            throw new ArgumentException("Case mode must be upper, lower, or title.");
        var position = Number(settings, "position", 0);
        var length = Number(settings, "length", 0);
        var start = Number(settings, "start", 1);
        var step = Number(settings, "step", 1);
        var width = Number(settings, "width", 3);
        if (type is "insert" or "removerange" && position < 0) throw new ArgumentException("Position must be >= 0.");
        if (type == "removerange" && length <= 0) throw new ArgumentException("Length must be > 0.");
        if (type == "sequence" && (step <= 0 || width is < 1 or > 12 || start < 0))
            throw new ArgumentException("Sequence start/step/width values are invalid.");
        if (!Enum.IsDefined(rule.Scope))
            throw new ArgumentException("Unknown target scope.");
        if (rule.Condition is { } condition)
        {
            if (condition.Value is null || condition.Value.Length > 2048 ||
                string.IsNullOrWhiteSpace(condition.FieldKey) || condition.FieldKey.Length > 128)
                throw new ArgumentException("Condition requires a value of at most 2048 characters.");
            if (condition.FieldKey is not ("File.Name" or "File.Stem" or "File.Extension" or
                "File.Parent" or "File.SizeBytes") && (!IsMetadataKey(condition.FieldKey) ||
                    condition.FieldKey.EndsWith('.', StringComparison.Ordinal) ||
                    !Regex.IsMatch(condition.FieldKey, @"^[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9.]*$")))
                throw new ArgumentException("Unsupported condition field.");
            if (!Enum.IsDefined(condition.Operator))
                throw new ArgumentException("Unknown condition operator.");
            if (condition.Operator is RuleConditionOperator.GreaterThan or RuleConditionOperator.LessThan)
            {
                if (condition.FieldKey != "File.SizeBytes" ||
                    !long.TryParse(condition.Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out _))
                    throw new ArgumentException("Numeric comparisons require File.SizeBytes and an integer value.");
            }
        }
        var parts = type == "templatename" ? TemplateParser.Parse(text) : ImmutableArray<TemplatePart>.Empty;
        if (type is not ("replace" or "regexreplace" or "wildcardreplace" or "prefix" or "suffix"
            or "insert" or "removerange" or "case" or "sequence" or "templatename"
            or "sanitizefilename" or "setextension"))
            throw new ArgumentException($"Unsupported rule type '{rule.Type}'.");
        return new CompiledStep(rule.Id, type, text, replacement, position, length, start, step, width,
            Bool(settings, "ignoreCase"), Bool(settings, "resetByParent"),
            Bool(settings, "preserveOriginalExtension", true),
            settings.TryGetProperty("prefix", out _) ? Required(settings, "prefix", true) : "",
            settings.TryGetProperty("suffix", out _) ? Required(settings, "suffix", true) : "",
            regex, parts, rule.Condition, rule.Scope);
    }

    private static string Required(JsonElement settings, string name, bool allowEmpty = false)
    {
        if (!settings.TryGetProperty(name, out var prop) || prop.ValueKind != JsonValueKind.String)
            throw new ArgumentException($"'{name}' must be a string.");
        var value = prop.GetString()!;
        if ((!allowEmpty && value.Length == 0) || value.Length > MaxTemplateLength)
            throw new ArgumentException($"'{name}' is empty or exceeds the length limit.");
        return value;
    }
    private static bool Bool(JsonElement settings, string name, bool fallback = false) =>
        settings.TryGetProperty(name, out var x) ? x.ValueKind switch
        {
            JsonValueKind.True => true, JsonValueKind.False => false,
            _ => throw new ArgumentException($"'{name}' must be boolean.")
        } : fallback;
    private static int Number(JsonElement settings, string name, int fallback) =>
        settings.TryGetProperty(name, out var x) && x.ValueKind == JsonValueKind.Number && x.TryGetInt32(out var n) ? n :
        settings.TryGetProperty(name, out _) ? throw new ArgumentException($"'{name}' must be integer.") : fallback;
    internal static bool IsMetadataKey(string key) =>
        key.StartsWith("Exif.", StringComparison.Ordinal) || key.StartsWith("Audio.", StringComparison.Ordinal) ||
        key.StartsWith("Video.", StringComparison.Ordinal) || key.StartsWith("Pdf.", StringComparison.Ordinal) ||
        key.StartsWith("Office.", StringComparison.Ordinal);
    internal static AppError Error(string code, string message, Guid? fileId = null) =>
        new(code, ErrorSeverity.Blocking, message, new ErrorLocation("Rules", fileId), "Review the rule or input metadata and refresh preview.");
}

internal sealed record RuleProgram(string Digest, ImmutableArray<CompiledStep> Steps, ImmutableArray<AppError> Errors);
internal sealed record CompiledStep(string Id, string Type, string Text, string? Replacement,
    int Position, int Length, int Start, int Step, int Width, bool IgnoreCase,
    bool ResetByParent, bool PreserveExtension, string Prefix, string Suffix,
    Regex? Regex, ImmutableArray<TemplatePart> TemplateParts,
    RuleCondition? Condition, RuleTargetScope Scope);

internal sealed record TemplatePart(bool IsToken, string Text, string? Key, string? Format,
    string? FallbackKey, string? FallbackFormat, string? FallbackLiteral);

internal static class TemplateParser
{
    public static ImmutableArray<TemplatePart> Parse(string template)
    {
        if (template.Length > RuleCompiler.MaxTemplateLength) throw new ArgumentException("Template is too long.");
        var parts = ImmutableArray.CreateBuilder<TemplatePart>();
        var literal = new StringBuilder();
        void Flush()
        {
            if (literal.Length > 0) { parts.Add(new TemplatePart(false, literal.ToString(), null, null, null, null, null)); literal.Clear(); }
        }
        for (var i = 0; i < template.Length; i++)
        {
            var c = template[i];
            if (i + 1 < template.Length && ((c == '{' && template[i + 1] == '{') || (c == '}' && template[i + 1] == '}')))
            { literal.Append(c); i++; continue; }
            if (c == '}') throw new ArgumentException($"Unexpected closing brace at offset {i}.");
            if (c != '{') { literal.Append(c); continue; }
            Flush();
            var end = template.IndexOf('}', i + 1);
            if (end < 0) throw new ArgumentException($"Unclosed token at offset {i}.");
            var token = template[(i + 1)..end];
            var pipe = token.IndexOf('|');
            var primary = (pipe < 0 ? token : token[..pipe]).Trim();
            var fallback = pipe < 0 ? null : token[(pipe + 1)..].Trim();
            if (fallback is not null && fallback.Length == 0) throw new ArgumentException("Empty fallback.");
            var (key, format) = ParseExpression(primary);
            string? fallbackKey = null, fallbackFormat = null, fallbackLiteral = null;
            if (fallback is not null)
            {
                var quoted = fallback.Length >= 2 && fallback[0] == '\'' && fallback[^1] == '\'';
                if (quoted) fallbackLiteral = fallback[1..^1];
                else if (LooksLikeToken(fallback)) { (fallbackKey, fallbackFormat) = ParseExpression(fallback); }
                else fallbackLiteral = fallback; // explicit bare fallback string supported for presets
            }
            parts.Add(new TemplatePart(true, "", key, format, fallbackKey, fallbackFormat, fallbackLiteral));
            i = end;
        }
        Flush();
        return parts.ToImmutable();
    }
    private static bool LooksLikeToken(string key) => key == "Counter" || key.StartsWith("Counter:", StringComparison.Ordinal) || key.Contains('.');
    private static (string Key, string? Format) ParseExpression(string expression)
    {
        var colon = expression.IndexOf(':');
        var key = (colon < 0 ? expression : expression[..colon]).Trim();
        var format = colon < 0 ? null : expression[(colon + 1)..];
        ValidateKey(key, format);
        return (key, format);
    }
    private static void ValidateKey(string key, string? format)
    {
        if (key is not ("Counter" or "File.Name" or "File.Stem" or "File.Extension" or
            "File.Parent" or "File.Path" or "File.ModifiedUtc" or "File.SizeBytes") &&
            (!RuleCompiler.IsMetadataKey(key) || key.EndsWith(".", StringComparison.Ordinal) ||
             !Regex.IsMatch(key, @"^[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9.]*$")))
            throw new ArgumentException($"Unknown token '{key}'.");
        if (format == "") throw new ArgumentException("Empty format.");
        if (format is not null && (format.Length > 64 || format.IndexOfAny("{}|/\\".ToCharArray()) >= 0))
            throw new ArgumentException("Invalid format specification.");
        if (key == "Counter" && format is not null && !Regex.IsMatch(format, @"^0{1,12}$"))
            throw new ArgumentException("Counter format must be 1–12 zero characters.");
        if (key is "File.Name" or "File.Stem" or "File.Extension" or "File.Parent" or "File.Path" && format is not null)
            throw new ArgumentException("String tokens do not support date/number format.");
    }
}
