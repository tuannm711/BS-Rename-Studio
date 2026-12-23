using System.Collections.Immutable;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Rules;

/// <summary>Pure read-only preview evaluator. Execute and filesystem operations are NOT implemented here.</summary>
public sealed class DeterministicPreviewService : IPreviewService, IPreviewValidationService
{
    private readonly RuleCompiler _compiler;
    private readonly IMetadataService? _metadata;
    private static readonly StringComparer PathComparer = StringComparer.OrdinalIgnoreCase;

    // Match the conservative Windows destination policy used by table mapping:
    // two target paths that differ only by case or Unicode normalization must not
    // be approved as distinct destinations. This only compares keys; it never
    // silently rewrites the requested filename on disk.
    private static string CollisionKey(string path) => Path.Combine(
        Path.GetDirectoryName(path) ?? string.Empty,
        Path.GetFileName(path).Normalize(NormalizationForm.FormC));
    public DeterministicPreviewService(RuleCompiler compiler, IMetadataService? metadata = null)
    { _compiler = compiler; _metadata = metadata; }

    public async IAsyncEnumerable<PreviewChange> PreviewAsync(WorkspaceSnapshot snapshot,
        [System.Runtime.CompilerServices.EnumeratorCancellation] CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        var program = _compiler.CompileProgram(snapshot.RuleSet);
        var metadataKeys = _compiler.Compile(snapshot.RuleSet).Compiled?.RequiredMetadataKeys ?? ImmutableArray<string>.Empty;
        var ordered = OrderFiles(snapshot.Files, snapshot.RuleSet.Sort);
        var all = new CounterState();
        foreach (var entry in ordered)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var issues = ImmutableArray.CreateBuilder<AppError>();
            issues.AddRange(program.Errors);
            if (entry.IsReparsePoint) issues.Add(RuleCompiler.Error("FILE_REPARSE_UNSUPPORTED", "Reparse points cannot be renamed in this preview.", entry.Descriptor.FileItemId));
            var metadata = ImmutableDictionary<string, MetadataField>.Empty;
            if (metadataKeys.Length > 0 && _metadata is not null && issues.Count == 0)
            {
                try
                {
                    var bundle = await _metadata.GetAsync(entry.Descriptor, metadataKeys.ToHashSet(StringComparer.Ordinal),
                        new MetadataPolicy(), cancellationToken).ConfigureAwait(false);
                    metadata = bundle.Fields.ToImmutableDictionary(f => f.CanonicalKey, StringComparer.Ordinal);
                    issues.AddRange(bundle.Diagnostics.Where(d => d.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal));
                }
                catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested) { throw; }
                catch (Exception ex)
                {
                    issues.Add(RuleCompiler.Error(ErrorCodes.MetadataProviderFailed,
                        $"Metadata provider could not read this file ({ex.GetType().Name}).", entry.Descriptor.FileItemId));
                }
            }
            var path = entry.Descriptor.FullPath;
            var originalName = Path.GetFileName(path);
            var (stem, extension) = NameParts(originalName, entry.Descriptor.IsDirectory);
            var working = stem;
            var currentExtension = extension;
            var trace = ImmutableArray.CreateBuilder<PreviewRuleTrace>();
            var count = all.Next(entry);
            if (issues.Count == 0)
            {
                foreach (var step in program.Steps)
                {
                    cancellationToken.ThrowIfCancellationRequested();
                    var before = working + currentExtension;
                    var explanation = step.Type;
                    try
                    {
                        if (!MatchesScope(step.Scope, entry.Descriptor.IsDirectory) ||
                            (step.Condition is not null && !MatchesCondition(step.Condition, entry, metadata)))
                        {
                            explanation = "Skipped: scope/condition did not match";
                        }
                        else
                        {
                            Apply(step, entry, metadata, step.Type == "sequence" && step.ResetByParent
                                ? all.NextForParent(step.Id, entry) : count, ref working, ref currentExtension);
                        }
                    }
                    catch (RegexMatchTimeoutException)
                    { issues.Add(RuleCompiler.Error("RULE_REGEX_TIMEOUT", "Regex evaluation exceeded the 200 ms limit.", entry.Descriptor.FileItemId)); }
                    catch (MissingTokenException ex)
                    { issues.Add(RuleCompiler.Error(ErrorCodes.MetadataMissing, $"Required token '{ex.Key}' is unavailable.", entry.Descriptor.FileItemId)); }
                    catch (Exception ex) when (ex is ArgumentException or OverflowException or FormatException)
                    { issues.Add(RuleCompiler.Error("RULE_EVALUATION_FAILED", $"Rule '{step.Id}' failed: {ex.Message}", entry.Descriptor.FileItemId)); }
                    trace.Add(new PreviewRuleTrace(step.Id, before, working + currentExtension, explanation));
                    if (issues.Count > 0) break;
                }
            }
            var proposedName = working + currentExtension;
            if (issues.Count == 0) issues.AddRange(WindowsNameValidator.Validate(proposedName, entry.Descriptor.FileItemId));
            var proposedPath = Path.Combine(Path.GetDirectoryName(path) ?? "", proposedName);
            yield return new PreviewChange(entry.Descriptor.FileItemId, path,
                proposedPath, proposedPath, issues.Count > 0 ? PreviewState.Blocked : PreviewState.Valid,
                false, trace.ToImmutable(), issues.ToImmutable());
        }
    }

    public async Task<ValidatedPreview> ValidateAsync(WorkspaceSnapshot snapshot,
        IReadOnlyDictionary<Guid, string>? manualNames, CancellationToken ct)
    {
        var changes = ImmutableArray.CreateBuilder<PreviewChange>();
        await foreach (var result in PreviewAsync(snapshot, ct).ConfigureAwait(false))
        {
            var change = result;
            if (manualNames is not null && manualNames.TryGetValue(change.FileItemId, out var overriddenName))
            {
                var overrideIssues = WindowsNameValidator.Validate(overriddenName, change.FileItemId);
                var newIssues = change.Issues.Where(i => i.Code != "FILE_PATH_INVALID")
                    .Concat(overrideIssues).ToImmutableArray();
                var target = Path.Combine(Path.GetDirectoryName(change.OriginalPath) ?? "", overriddenName);
                change = change with { EffectiveTargetPath = target, HasManualOverride = true,
                    Issues = newIssues, State = newIssues.Any(i => i.Severity >= ErrorSeverity.Blocking) ? PreviewState.Blocked : PreviewState.Valid };
            }
            changes.Add(change);
        }
        var checkedChanges = changes.ToArray();
        var grouped = checkedChanges.GroupBy(c => CollisionKey(c.EffectiveTargetPath), PathComparer);
        var duplicateIds = new HashSet<Guid>();
        foreach (var group in grouped.Where(g => g.Count() > 1))
            foreach (var item in group) duplicateIds.Add(item.FileItemId);
        var sourceGroups = checkedChanges.GroupBy(c => CollisionKey(c.OriginalPath), PathComparer).ToArray();
        var ambiguousSources = sourceGroups.Where(g => g.Count() > 1)
            .Select(g => g.Key).ToHashSet(PathComparer);
        var sources = sourceGroups.Where(g => g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single(), PathComparer);
        for (var i = 0; i < checkedChanges.Length; i++)
        {
            var row = checkedChanges[i];
            var more = ImmutableArray.CreateBuilder<AppError>();
            if (duplicateIds.Contains(row.FileItemId))
                more.Add(RuleCompiler.Error("FILE_BATCH_TARGET_COLLISION", "Multiple files in this batch have the same target path.", row.FileItemId));
            if (ambiguousSources.Contains(CollisionKey(row.OriginalPath)))
                more.Add(RuleCompiler.Error("FILE_BATCH_SOURCE_ALIAS", "Source paths are canonically ambiguous on Windows.", row.FileItemId));
            // A moving source can occupy a different Unicode spelling of its
            // own name, or of another member's source. Reject this unsupported
            // source alias rather than constructing an incomplete dependency graph.
            // Ordinary exact/case-only source dependencies still remain allowed.
            if (!PathComparer.Equals(row.OriginalPath, row.EffectiveTargetPath) &&
                sources.TryGetValue(CollisionKey(row.EffectiveTargetPath), out var aliasSource) &&
                !PathComparer.Equals(aliasSource.OriginalPath, row.EffectiveTargetPath))
                more.Add(RuleCompiler.Error("FILE_TARGET_SOURCE_ALIAS", "Destination aliases an existing source using a different Unicode spelling.", row.FileItemId));
            if (!PathComparer.Equals(CollisionKey(row.OriginalPath), CollisionKey(row.EffectiveTargetPath)) &&
                sources.TryGetValue(CollisionKey(row.EffectiveTargetPath), out var occupying) &&
                PathComparer.Equals(CollisionKey(occupying.OriginalPath), CollisionKey(occupying.EffectiveTargetPath)))
                more.Add(RuleCompiler.Error(ErrorCodes.FileTargetExists, "Target is occupied by an unchanged source in this batch.", row.FileItemId));
            if (more.Count > 0) checkedChanges[i] = row with { State = PreviewState.Blocked, Issues = row.Issues.AddRange(more) };
        }
        var allIssues = checkedChanges.SelectMany(c => c.Issues).ToImmutableArray();
        if (checkedChanges.Length == 0)
            allIssues = allIssues.Add(RuleCompiler.Error("PREVIEW_EMPTY", "Workspace contains no files to preview."));
        var isValid = checkedChanges.Length > 0 && checkedChanges.All(c => c.State == PreviewState.Valid);
        var digest = ValidatedPreviewDigest.Calculate(snapshot, checkedChanges);
        return new ValidatedPreview(digest, checkedChanges.ToImmutableArray(), new ValidationSummary(isValid, allIssues));
    }

    private static List<FileEntry> OrderFiles(ImmutableArray<FileEntry> files, ImmutableArray<RuleSortDefinition> sorts)
    {
        IEnumerable<FileEntry> result = files;
        // Stable, deterministic sort with explicit tie-break regardless of input scan order.
        IOrderedEnumerable<FileEntry>? ordered = null;
        foreach (var s in sorts.IsDefault ? ImmutableArray<RuleSortDefinition>.Empty : sorts)
        {
            Func<FileEntry, object?> selector = s.FieldKey switch
            {
                "File.Name" => f => Path.GetFileName(f.Descriptor.FullPath),
                "File.Parent" => f => Path.GetDirectoryName(f.Descriptor.FullPath),
                "File.Path" => f => f.Descriptor.FullPath,
                "File.SizeBytes" => f => f.Descriptor.SizeBytes,
                "File.ModifiedUtc" => f => f.Descriptor.LastWriteUtc,
                _ => f => f.Descriptor.FullPath
            };
            var comparer = Comparer<object?>.Create((a, b) =>
            {
                if (a is null || b is null)
                    {
                        var missingResult = a is null && b is null ? 0 : a is null
                            ? (s.Missing == MissingSortPolicy.First ? -1 : 1)
                            : (s.Missing == MissingSortPolicy.First ? 1 : -1);
                        return s.Direction == SortDirection.Descending ? -missingResult : missingResult;
                    }
                if (a is string sa && b is string sb) return PathComparer.Compare(sa, sb);
                return Comparer<object>.Default.Compare(a, b);
            });
            if (ordered is null)
                ordered = s.Direction == SortDirection.Ascending ? result.OrderBy(selector, comparer) : result.OrderByDescending(selector, comparer);
            else
                ordered = s.Direction == SortDirection.Ascending ? ordered.ThenBy(selector, comparer) : ordered.ThenByDescending(selector, comparer);
        }
        result = ordered ?? result;
        return result.OrderByIfUnsorted(ordered is null)
            .ThenBy(f => f.Descriptor.FullPath, StringComparer.OrdinalIgnoreCase)
            .ThenBy(f => f.Descriptor.FullPath, StringComparer.Ordinal)
            .ThenBy(f => f.Descriptor.FileItemId).ToList();
    }

    private static (string Stem, string Ext) NameParts(string name, bool isDirectory)
    {
        if (isDirectory) return (name, "");
        var position = name.LastIndexOf('.');
        return position <= 0 ? (name, "") : (name[..position], name[position..]);
    }

    private static bool MatchesScope(RuleTargetScope scope, bool directory) => scope switch
    {
        RuleTargetScope.All => true,
        RuleTargetScope.FilesOnly => !directory,
        RuleTargetScope.DirectoriesOnly => directory,
        _ => false
    };

    private static bool MatchesCondition(RuleCondition condition, FileEntry file,
        ImmutableDictionary<string, MetadataField> metadata)
    {
        var name = Path.GetFileName(file.Descriptor.FullPath);
        var (stem, extension) = NameParts(name, file.Descriptor.IsDirectory);
        var actual = condition.FieldKey switch
        {
            "File.Name" => name,
            "File.Stem" => stem,
            "File.Extension" => extension,
            "File.Parent" => Path.GetFileName(Path.GetDirectoryName(file.Descriptor.FullPath)),
            "File.SizeBytes" => file.Descriptor.SizeBytes?.ToString(CultureInfo.InvariantCulture),
            _ => ReadMetadataToken(condition.FieldKey, null, metadata)
        };
        // Missing metadata must not silently evaluate false, especially for NotEquals.
        if (actual is null && RuleCompiler.IsMetadataKey(condition.FieldKey))
            throw new MissingTokenException(condition.FieldKey);
        if (actual is null) return false;
        var comparison = condition.IgnoreCase ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
        return condition.Operator switch
        {
            RuleConditionOperator.Equals => string.Equals(actual, condition.Value, comparison),
            RuleConditionOperator.NotEquals => !string.Equals(actual, condition.Value, comparison),
            RuleConditionOperator.Contains => actual.Contains(condition.Value, comparison),
            RuleConditionOperator.StartsWith => actual.StartsWith(condition.Value, comparison),
            RuleConditionOperator.EndsWith => actual.EndsWith(condition.Value, comparison),
            RuleConditionOperator.GreaterThan => long.TryParse(actual, NumberStyles.Integer, CultureInfo.InvariantCulture,
                out var more) && more > long.Parse(condition.Value, CultureInfo.InvariantCulture),
            RuleConditionOperator.LessThan => long.TryParse(actual, NumberStyles.Integer, CultureInfo.InvariantCulture,
                out var less) && less < long.Parse(condition.Value, CultureInfo.InvariantCulture),
            _ => false
        };
    }

    private static void Apply(CompiledStep step, FileEntry file, ImmutableDictionary<string, MetadataField> metadata,
        long counter, ref string stem, ref string extension)
    {
        switch (step.Type)
        {
            case "replace": stem = stem.Replace(step.Text, step.Replacement ?? "",
                step.IgnoreCase ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal); break;
            case "regexreplace": case "wildcardreplace":
                stem = step.Regex!.Replace(stem, step.Replacement ?? ""); break;
            case "prefix": stem = step.Text + stem; break;
            case "suffix": stem += step.Text; break;
            case "insert": stem = stem.Insert(Math.Min(step.Position, stem.Length), step.Text); break;
            case "removerange": if (step.Position < stem.Length)
                    stem = stem.Remove(step.Position, Math.Min(step.Length, stem.Length - step.Position)); break;
            case "case": stem = step.Text switch {
                "upper" => stem.ToUpperInvariant(), "lower" => stem.ToLowerInvariant(),
                _ => CultureInfo.InvariantCulture.TextInfo.ToTitleCase(stem.ToLowerInvariant()) }; break;
            case "sequence":
                stem = step.Prefix + stem + step.Suffix + (step.Start + (counter - 1) * step.Step).ToString("D" + step.Width, CultureInfo.InvariantCulture); break;
            case "templatename":
            {
                var value = RenderTemplate(step.TemplateParts, file, metadata, counter);
                if (step.PreserveExtension) stem = value;
                else { (stem, extension) = NameParts(value, file.Descriptor.IsDirectory); }
                break;
            }
            case "setextension": extension = step.Text; break;
            case "sanitizefilename":
                var invalid = "<>:\"/\\|?*";
                foreach (var c in invalid) stem = stem.Replace(c, '_');
                stem = new string(stem.Select(c => c < 32 ? '_' : c).ToArray()).TrimEnd(' ', '.');
                break;
        }
    }

    private static string RenderTemplate(ImmutableArray<TemplatePart> parts, FileEntry file,
        ImmutableDictionary<string, MetadataField> metadata, long counter)
    {
        var result = new StringBuilder();
        foreach (var part in parts)
        {
            if (!part.IsToken) { result.Append(part.Text); continue; }
            var value = ResolveToken(part.Key!, part.Format, file, metadata, counter);
            if (value is null && part.FallbackKey is not null)
                value = ResolveToken(part.FallbackKey, part.FallbackFormat, file, metadata, counter);
            value ??= part.FallbackLiteral;
            if (value is null) throw new MissingTokenException(part.Key!);
            result.Append(value);
            if (result.Length > 8192) throw new ArgumentException("Rendered name exceeds the safe limit.");
        }
        return result.ToString();
    }

    private static string? ResolveToken(string key, string? format, FileEntry file,
        ImmutableDictionary<string, MetadataField> metadata, long counter)
    {
        var name = Path.GetFileName(file.Descriptor.FullPath);
        var (stem, ext) = NameParts(name, file.Descriptor.IsDirectory);
        var parent = Path.GetFileName(Path.GetDirectoryName(file.Descriptor.FullPath));
        return key switch
        {
            "Counter" => counter.ToString("D" + (format?.Length ?? 1), CultureInfo.InvariantCulture),
            "File.Name" => name,
            "File.Stem" => stem,
            "File.Extension" => ext,
            "File.Parent" => parent,
            "File.Path" => file.Descriptor.FullPath,
            "File.SizeBytes" => file.Descriptor.SizeBytes?.ToString(format, CultureInfo.InvariantCulture),
            "File.ModifiedUtc" => file.Descriptor.LastWriteUtc?.ToString(format ?? "yyyyMMdd", CultureInfo.InvariantCulture),
            _ => ReadMetadataToken(key, format, metadata)
        };
    }
    private static string? ReadMetadataToken(string key, string? format, ImmutableDictionary<string, MetadataField> metadata)
    {
        if (!metadata.TryGetValue(key, out var field) || field.State != MetadataState.Present || field.NormalizedValue is not JsonElement value)
            return null;
        if (value.ValueKind == JsonValueKind.Null) return null;
        var str = value.ValueKind == JsonValueKind.String ? value.GetString() : value.ToString();
        if (string.IsNullOrEmpty(str)) return null;
        if (format is null) return str;
        if (field.Kind == MetadataValueKind.LocalDateTime && DateTime.TryParse(str, CultureInfo.InvariantCulture,
            DateTimeStyles.None, out var local)) return local.ToString(format, CultureInfo.InvariantCulture);
        if (field.Kind == MetadataValueKind.Instant && DateTimeOffset.TryParse(str, CultureInfo.InvariantCulture,
            DateTimeStyles.None, out var instant)) return instant.ToString(format, CultureInfo.InvariantCulture);
        if (field.Kind == MetadataValueKind.Integer && long.TryParse(str, NumberStyles.Integer,
            CultureInfo.InvariantCulture, out var integer)) return integer.ToString(format, CultureInfo.InvariantCulture);
        throw new FormatException($"Format is not compatible with metadata type for '{key}'.");
    }

    private sealed class CounterState
    {
        private long _index;
        private readonly Dictionary<string, long> _byParent = new(StringComparer.OrdinalIgnoreCase);
        public long Next(FileEntry file) => ++_index;
        public long NextForParent(string ruleId, FileEntry file)
        {
            var key = ruleId + "|" + Path.GetDirectoryName(file.Descriptor.FullPath);
            var value = _byParent.GetValueOrDefault(key) + 1;
            _byParent[key] = value;
            return value;
        }
    }
    private sealed class MissingTokenException(string key) : Exception { public string Key { get; } = key; }
}

internal static class SortExtensions
{
    public static IOrderedEnumerable<FileEntry> OrderByIfUnsorted(this IEnumerable<FileEntry> files, bool unsorted) =>
        unsorted ? files.OrderBy(f => f.Descriptor.FullPath, StringComparer.OrdinalIgnoreCase)
            : (IOrderedEnumerable<FileEntry>)files;
}

/// <summary>Conservative Windows filename checks; never alters the filename implicitly.</summary>
internal static class WindowsNameValidator
{
    private static readonly HashSet<string> Reserved = new(StringComparer.OrdinalIgnoreCase)
    { "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
      "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "CONIN$", "CONOUT$",
      "COM¹", "COM²", "COM³", "LPT¹", "LPT²", "LPT³" };
    public static ImmutableArray<AppError> Validate(string name, Guid id)
    {
        var invalid = string.IsNullOrWhiteSpace(name) || name is "." or ".." || name.Length > 255 ||
            name.EndsWith(' ') || name.EndsWith('.') ||
            name.Any(c => c < 32 || "<>:\"/\\|?*".Contains(c));
        var basename = name.Split('.')[0].TrimEnd(' ');
        invalid |= Reserved.Contains(basename);
        return invalid ? ImmutableArray.Create(RuleCompiler.Error(ErrorCodes.FilePathInvalid,
            "Target filename is empty, reserved, contains forbidden characters, or exceeds 255 UTF-16 units.", id))
            : ImmutableArray<AppError>.Empty;
    }
}
