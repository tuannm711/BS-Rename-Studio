using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.Collections.Immutable;
using System.Text.Json;
using System.ComponentModel;
using System.IO;
using System.Runtime.CompilerServices;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Desktop.ViewModels;

/// <summary>Workspace screen state. No direct filesystem I/O or persistence adapter access.</summary>
public sealed partial class WorkspaceViewModel : INotifyPropertyChanged
{
    private const int PageSize = 100;
    private readonly WorkspaceCoordinator _coordinator;
    private readonly IPreviewValidationService _preview;
    private readonly IOperationReviewService? _operationReview;
    private WorkspaceSnapshot? _reviewSnapshot;
    private ValidatedPreview? _reviewPreview;
    private int _previewRevision;
    private readonly IMetadataService? _metadata;
    private readonly IRuleCompiler _ruleCompiler;
    private readonly IReadOnlyList<string> _tokenKeys;
    private readonly List<MetadataDisplayRow> _allMetadataRows = new();
    private string _metadataSearch = "";
    private string _metadataState = "All";
    private string _builderTemplate = "{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Counter:000}";
    private string _builderSelectedKey = "Exif.DateTaken";
    private string _builderTokenFormat = "yyyyMMdd";
    private string _builderFallbackKey = "(none)";
    private string _builderFallbackFormat = "";
    private string _builderStatus = "Choose metadata fields, then validate or preview. Files are never changed.";
    private bool _permitGps;
    private bool _showRawInventory;
    private readonly Dictionary<Guid, PreviewChange> _previewResults = new();
    private FileDisplayRow? _selectedFile;
    private AdvancedRuleRow? _selectedRule;
    private string _quickFind = "IMG_";
    private string _quickReplace = "Photo_";
    private CancellationTokenSource? _running;
    private Guid? _activeWorkspaceId;
    private WorkspaceSummary? _selectedWorkspace;
    private bool _isBusy;
    private bool _recursive = true;
    private string _searchText = string.Empty;
    private string _statusMessage = "Choose a folder, files, or saved workspace to begin. Files are never renamed in M1.";
    private long _totalCount;
    private int _offset;

    public WorkspaceViewModel(WorkspaceCoordinator coordinator, IPreviewValidationService preview,
        IMetadataService? metadata = null, IRuleCompiler? ruleCompiler = null,
        IReadOnlyList<string>? tokenKeys = null,
        ITableImportService? tableImporter = null, ITableMappingService? tableMapper = null,
        ITableReportExportService? tableExporter = null,
        IManualTableMappingService? manualTableMapper = null,
        ITableNameTemplateService? tableTemplateService = null,
        ITableSheetCatalogService? tableSheetCatalog = null,
        IOperationReviewService? operationReview = null)
    {
        _coordinator = coordinator ?? throw new ArgumentNullException(nameof(coordinator));
        _tableImporter = tableImporter; _tableMapper = tableMapper; _tableExporter = tableExporter;
        _manualTableMapper = manualTableMapper; _tableTemplateService = tableTemplateService;
        _tableSheetCatalog = tableSheetCatalog;
        _preview = preview ?? throw new ArgumentNullException(nameof(preview));
        _operationReview = operationReview;
        _metadata = metadata;
        _ruleCompiler = ruleCompiler ?? throw new ArgumentNullException(nameof(ruleCompiler));
        _tokenKeys = tokenKeys ?? throw new ArgumentNullException(nameof(tokenKeys));
        if (_tokenKeys.Count == 0 || _tokenKeys.Distinct(StringComparer.Ordinal).Count() != _tokenKeys.Count)
            throw new ArgumentException("Metadata catalog must have distinct entries.", nameof(tokenKeys));
        AdvancedRules.CollectionChanged += AdvancedRulesChanged;
        AddRule("Replace");
    }

    public event PropertyChangedEventHandler? PropertyChanged;
    public ObservableCollection<WorkspaceSummary> Workspaces { get; } = new();
    public ObservableCollection<FileDisplayRow> Files { get; } = new();
    public ObservableCollection<AdvancedRuleRow> AdvancedRules { get; } = new();
    public ObservableCollection<string> SelectedTrace { get; } = new();
    public ObservableCollection<MetadataDisplayRow> MetadataRows { get; } = new();
    public IReadOnlyList<string> MetadataStates { get; } = new[]
    { "All", "Present", "Missing", "Unsupported", "AccessDenied", "ProviderFailed", "Malformed", "Timeout", "Encrypted" };
    public string MetadataSearch { get => _metadataSearch; set { if (Set(ref _metadataSearch, value)) FilterMetadata(); } }
    public string MetadataStateFilter { get => _metadataState; set { if (Set(ref _metadataState, value)) FilterMetadata(); } }
    public bool PermitGps
    {
        get => _permitGps;
        set
        {
            if (Set(ref _permitGps, value))
            {
                // Revocation immediately clears sensitive in-memory UI rows and disables inventory.
                if (!value) { _showRawInventory = false; Notify(nameof(ShowRawInventory)); }
                ClearMetadata();
            }
        }
    }
    public bool ShowRawInventory
    {
        get => _showRawInventory;
        set
        {
            if (Set(ref _showRawInventory, value && PermitGps)) ClearMetadata();
        }
    }
    public IReadOnlyList<string> BuilderFields => _tokenKeys;
    public IReadOnlyList<string> BuilderFallbackFields => new[] { "(none)" }.Concat(_tokenKeys).ToArray();
    public string BuilderSelectedKey
    {
        get => _builderSelectedKey;
        set
        {
            if (Set(ref _builderSelectedKey, value)) BuilderTokenFormat = value switch
            {
                "Exif.DateTaken" or "Office.Created" or "File.ModifiedUtc" or "File.CreatedUtc" => "yyyyMMdd",
                "Audio.Track" => "00",
                "Counter" => "000",
                _ => ""
            };
        }
    }
    public string BuilderTokenFormat { get => _builderTokenFormat; set => Set(ref _builderTokenFormat, value); }
    public string BuilderFallbackKey
    {
        get => _builderFallbackKey;
        set
        {
            if (Set(ref _builderFallbackKey, value)) BuilderFallbackFormat = value switch
            {
                "Exif.DateTaken" or "Office.Created" or "File.ModifiedUtc" or "File.CreatedUtc" => "yyyyMMdd",
                "Audio.Track" => "00",
                "Counter" => "000",
                _ => ""
            };
        }
    }
    public string BuilderFallbackFormat { get => _builderFallbackFormat; set => Set(ref _builderFallbackFormat, value); }
    public string BuilderTemplate { get => _builderTemplate; set { if (Set(ref _builderTemplate, value)) { InvalidatePreview(); BuilderStatus = "Formula changed; validate or preview again."; } } }
    public string BuilderStatus { get => _builderStatus; private set => Set(ref _builderStatus, value); }
    public IReadOnlyList<string> AdvancedRuleTypes { get; } = new[]
    { "Replace", "RegexReplace", "WildcardReplace", "Prefix", "Suffix", "Insert", "RemoveRange",
      "Case", "Sequence", "TemplateName", "SanitizeFileName", "SetExtension" };
    public IReadOnlyList<RuleTargetScope> ScopeOptions { get; } = Enum.GetValues<RuleTargetScope>();
    public IReadOnlyList<RuleConditionOperator> ConditionOperators { get; } = Enum.GetValues<RuleConditionOperator>();
    public FileDisplayRow? SelectedFile
    {
        get => _selectedFile;
        set { if (Set(ref _selectedFile, value)) { RefreshTrace(); ClearMetadata(); } }
    }
    public AdvancedRuleRow? SelectedRule { get => _selectedRule; set => Set(ref _selectedRule, value); }

    public WorkspaceSummary? SelectedWorkspace
    {
        get => _selectedWorkspace;
        set => Set(ref _selectedWorkspace, value);
    }
    public bool Recursive { get => _recursive; set => Set(ref _recursive, value); }
    public string SearchText { get => _searchText; set => Set(ref _searchText, value); }
    public string QuickFind { get => _quickFind; set { if (Set(ref _quickFind, value)) InvalidatePreview(); } }
    public string QuickReplace { get => _quickReplace; set { if (Set(ref _quickReplace, value)) InvalidatePreview(); } }
    public bool CanPreview => CanFilter;
    public bool CanReview => CanFilter && _operationReview is not null &&
        _reviewSnapshot is not null && _reviewPreview is not null;
    public bool IsBusy { get => _isBusy; private set { if (Set(ref _isBusy, value)) { Notify(nameof(CanStart)); Notify(nameof(CanCancel)); Notify(nameof(CanFilter)); Notify(nameof(CanPreview)); Notify(nameof(CanBack)); Notify(nameof(CanNext)); Notify(nameof(CanResolveMapping)); Notify(nameof(CanExportMapping)); Notify(nameof(CanReview)); } } }
    public bool CanStart => !IsBusy;
    public bool CanCancel => IsBusy && _running is not null;
    public bool CanFilter => !IsBusy && _activeWorkspaceId.HasValue;
    public bool CanBack => CanFilter && _offset > 0;
    public bool CanNext => CanFilter && _offset + PageSize < _totalCount;
    public string StatusMessage { get => _statusMessage; private set => Set(ref _statusMessage, value); }
    public string PageStatus => _totalCount == 0 ? "0 items" : $"{_offset + 1:N0}–{Math.Min(_offset + PageSize, _totalCount):N0} of {_totalCount:N0}";
    public Guid? ActiveWorkspaceId => _activeWorkspaceId;

    public Task InitializeAsync() => RunUiOperationAsync(async ct =>
    {
        await RefreshWorkspacesAsync(ct);
        StatusMessage = "Ready. Import a folder or select a saved workspace.";
    });

    public Task ImportAsync(IReadOnlyCollection<string> roots) => RunUiOperationAsync(async ct =>
    {
        if (roots.Count == 0) return;
        StatusMessage = "Scanning selected paths (read-only)…";
        var progress = new Progress<int>(n => StatusMessage = $"Scanning… {n:N0} indexed entries");
        var result = await _coordinator.CreateFromPathsAsync(roots, Recursive, progress, ct);
        ClearMapping();
        InvalidatePreview();
        _activeWorkspaceId = result.WorkspaceId;
        _offset = 0;
        SearchText = string.Empty;
        await RefreshWorkspacesAsync(ct);
        await RefreshPageCoreAsync(ct);
        StatusMessage = $"Saved workspace with {result.FileCount:N0} indexed entries. Original files were not modified.";
    });

    public Task OpenWorkspaceAsync(WorkspaceSummary? summary)
    {
        if (summary is null || summary.WorkspaceId == _activeWorkspaceId) return Task.CompletedTask;
        return RunUiOperationAsync(async ct =>
        {
            StatusMessage = "Opening saved workspace…";
            var workspace = await _coordinator.LoadAsync(summary.WorkspaceId, ct);
            if (workspace is null) throw new FileNotFoundException("Workspace no longer exists.");
            ClearMapping();
            InvalidatePreview();
            _activeWorkspaceId = workspace.WorkspaceId;
            _offset = 0;
            SearchText = string.Empty;
            await RefreshPageCoreAsync(ct);
            StatusMessage = $"Opened '{workspace.Name}'. This is an indexed snapshot; choose Rescan to refresh.";
        });
    }

    public Task RescanAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) return;
        StatusMessage = "Refreshing the file index (read-only)…";
        var progress = new Progress<int>(n => StatusMessage = $"Scanning… {n:N0} entries");
        var result = await _coordinator.RescanAsync(_activeWorkspaceId.Value, Recursive, progress, ct);
        ClearMapping();
        InvalidatePreview();
        _offset = 0;
        await RefreshWorkspacesAsync(ct);
        await RefreshPageCoreAsync(ct);
        StatusMessage = $"Rescan complete: {result.FileCount:N0} entries. No source files were changed.";
    });

    public Task ApplyFilterAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) return;
        _offset = 0;
        await RefreshPageCoreAsync(ct);
        StatusMessage = $"Filter applied (exact-case substring). {PageStatus}.";
    });

    public Task MovePageAsync(int direction) => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) return;
        _offset = Math.Max(0, _offset + Math.Sign(direction) * PageSize);
        await RefreshPageCoreAsync(ct);
        StatusMessage = PageStatus;
    });

    public Task PreviewQuickReplaceAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) return;
        StatusMessage = "Evaluating read-only preview; source files will not be changed…";
        var revision = _previewRevision;
        var workspaceId = _activeWorkspaceId.Value;
        var requestedFind = QuickFind;
        var requestedReplacement = QuickReplace;
        var definition = new RuleSetDefinition(1, Guid.Parse("f298497a-4af5-4cda-bab3-13551691c5a1"), "Quick replace (preview only)",
            ImmutableArray.Create(new RuleDefinition("quick-replace", "Replace", true,
                JsonSerializer.SerializeToElement(new { find = requestedFind, replacement = requestedReplacement }))),
            ImmutableArray<RuleSortDefinition>.Empty);
        var snapshot = await _coordinator.CreatePreviewSnapshotAsync(_activeWorkspaceId.Value, definition, ct);
        var validated = await _preview.ValidateAsync(snapshot, null, ct);
        if (_activeWorkspaceId != workspaceId || revision != _previewRevision)
        { StatusMessage = "Preview inputs changed during processing; stale result discarded."; return; }
        SetPreview(snapshot, validated);
        var blocked = validated.Changes.Count(c => c.State == PreviewState.Blocked);
        StatusMessage = $"Read-only preview: {validated.Changes.Length:N0} entries, {blocked:N0} blocked; " +
            "the Preview target column shows the current page. Disk conflicts and execution are not yet checked.";
    });

    public void AddRule(string type = "Replace")
    {
        var row = new AdvancedRuleRow { Type = type };
        AdvancedRules.Add(row);
        SelectedRule = row;
    }
    public void DuplicateRule()
    {
        if (SelectedRule is null) return;
        var index = AdvancedRules.IndexOf(SelectedRule);
        var copy = SelectedRule.Clone();
        AdvancedRules.Insert(index + 1, copy);
        SelectedRule = copy;
    }
    public void RemoveRule()
    {
        if (SelectedRule is null) return;
        var old = AdvancedRules.IndexOf(SelectedRule);
        AdvancedRules.Remove(SelectedRule);
        SelectedRule = AdvancedRules.Count == 0 ? null : AdvancedRules[Math.Min(old, AdvancedRules.Count - 1)];
    }
    public void MoveRule(int direction)
    {
        if (SelectedRule is null) return;
        var old = AdvancedRules.IndexOf(SelectedRule);
        var next = old + Math.Sign(direction);
        if (next < 0 || next >= AdvancedRules.Count) return;
        AdvancedRules.Move(old, next);
    }
    private void AdvancedRulesChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        if (e.OldItems is not null)
            foreach (AdvancedRuleRow row in e.OldItems) row.PropertyChanged -= AdvancedRuleChanged;
        if (e.NewItems is not null)
            foreach (AdvancedRuleRow row in e.NewItems) row.PropertyChanged += AdvancedRuleChanged;
        InvalidatePreview();
    }
    private void AdvancedRuleChanged(object? sender, PropertyChangedEventArgs e) => InvalidatePreview();

    public Task PreviewAdvancedAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) return;
        if (AdvancedRules.Count == 0) { StatusMessage = "Add at least one rule before preview."; return; }
        var revision = _previewRevision;
        var workspaceId = _activeWorkspaceId.Value;
        var definitions = AdvancedRules.Select(r => r.ToDefinition()).ToImmutableArray();
        var rules = new RuleSetDefinition(1, Guid.Parse("f93e1b65-f41d-4dde-bcae-a00f82abbf27"),
            "Advanced pipeline (preview only)", definitions, ImmutableArray<RuleSortDefinition>.Empty);
        StatusMessage = "Validating advanced rules against indexed files…";
        var snapshot = await _coordinator.CreatePreviewSnapshotAsync(_activeWorkspaceId.Value, rules, ct);
        var validated = await _preview.ValidateAsync(snapshot, null, ct);
        if (_activeWorkspaceId != workspaceId || revision != _previewRevision)
        { StatusMessage = "Advanced rules changed during processing; stale preview discarded."; return; }
        SetPreview(snapshot, validated);
        var blocked = validated.Changes.Count(c => c.State == PreviewState.Blocked);
        StatusMessage = $"Advanced preview: {validated.Changes.Length:N0} entries, {blocked:N0} blocked. " +
            "Trace is available by selecting a file. Preview does not authorize execution.";
    });

    /// <summary>Compiles using the same production Rule Compiler used by Advanced Rename.</summary>
    private RuleSetDefinition CreateBuilderRuleSet()
    {
        var rule = new RuleDefinition("builder-template", "TemplateName", true,
            JsonSerializer.SerializeToElement(new { template = BuilderTemplate, preserveOriginalExtension = true }),
            null, RuleTargetScope.FilesOnly);
        return new RuleSetDefinition(1, Guid.Parse("5b03c0fe-a902-4102-9f1d-0f5ae05d0b02"),
            "Metadata builder preview (read-only)", ImmutableArray.Create(rule),
            ImmutableArray<RuleSortDefinition>.Empty);
    }

    private bool ValidateBuilderInternal()
    {
        var result = _ruleCompiler.Compile(CreateBuilderRuleSet());
        if (!result.Success)
        {
            BuilderStatus = string.Join(" | ", result.Errors.Select(e => e.Message));
            return false;
        }
        var unregistered = result.Compiled!.RequiredMetadataKeys
            .Where(key => !_tokenKeys.Contains(key, StringComparer.Ordinal)).ToArray();
        if (unregistered.Length > 0)
        {
            BuilderStatus = "Unsupported metadata keys: " + string.Join(", ", unregistered);
            return false;
        }
        if (result.Compiled.RequiredMetadataKeys.Any(key => key.StartsWith("Exif.GPS", StringComparison.Ordinal)))
        {
            BuilderStatus = "GPS fields are denied in rename preview. Choose a non-GPS field.";
            return false;
        }
        BuilderStatus = $"Valid formula. {result.Compiled!.RequiredMetadataKeys.Length} metadata fields required; extension is preserved.";
        return true;
    }

    public void ValidateBuilder() => ValidateBuilderInternal();

    /// <summary>Inserts only catalog-listed keys. All input is also validated by RuleCompiler.</summary>
    public void InsertBuilderToken()
    {
        if (!_tokenKeys.Contains(BuilderSelectedKey, StringComparer.Ordinal))
        { BuilderStatus = "Select a registered field before inserting."; return; }
        if (BuilderFallbackKey != "(none)" && !_tokenKeys.Contains(BuilderFallbackKey, StringComparer.Ordinal))
        { BuilderStatus = "Fallback must be a registered field."; return; }
        static bool Safe(string format) => format.Length <= 64 &&
            format.IndexOfAny(new[] { '{', '}', '|', '/', '\\' }) < 0;
        if (!Safe(BuilderTokenFormat) || !Safe(BuilderFallbackFormat))
        { BuilderStatus = "Format contains invalid characters or exceeds 64 characters."; return; }
        var primary = BuilderSelectedKey + (string.IsNullOrEmpty(BuilderTokenFormat) ? "" : ":" + BuilderTokenFormat);
        var fallback = BuilderFallbackKey == "(none)" ? "" : "|" + BuilderFallbackKey +
            (string.IsNullOrEmpty(BuilderFallbackFormat) ? "" : ":" + BuilderFallbackFormat);
        var token = "{" + primary + fallback + "}";
        if (BuilderTemplate.Length + token.Length > 4096)
        { BuilderStatus = "Formula exceeds 4096 characters."; return; }
        var candidate = BuilderTemplate + token;
        var original = BuilderTemplate;
        BuilderTemplate = candidate;
        if (!ValidateBuilderInternal())
        {
            var diagnostic = BuilderStatus;
            BuilderTemplate = original;
            BuilderStatus = diagnostic + " (insertion reverted)";
        }
    }

    public void UseBuilderPreset(string preset)
    {
        BuilderTemplate = preset switch
        {
            "photo" => "{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Exif.CameraModel|'Camera'}_{Counter:000}",
            "audio" => "{Audio.Artist|'UnknownArtist'}_{Audio.Track:00|Counter:000}_{Audio.Title|File.Stem}",
            "document" => "{Office.Created:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Office.Title|File.Stem}",
            _ => BuilderTemplate
        };
        ValidateBuilderInternal();
    }

    public bool AddBuilderToAdvanced()
    {
        if (!ValidateBuilderInternal()) return false;
        AddRule("TemplateName");
        SelectedRule!.First = BuilderTemplate;
        SelectedRule.Scope = RuleTargetScope.FilesOnly;
        BuilderStatus = "Added a TemplateName rule to Advanced Rename. Preview the pipeline to combine it with other rules.";
        return true;
    }

    public Task PreviewBuilderAsync() => RunUiOperationAsync(async ct =>
    {
        if (_activeWorkspaceId is null) { BuilderStatus = "Open a Workspace first."; return; }
        if (!ValidateBuilderInternal()) return;
        StatusMessage = "Evaluating metadata template preview (read-only)…";
        var requestedTemplate = BuilderTemplate;
        var revision = _previewRevision;
        var workspaceId = _activeWorkspaceId.Value;
        var snapshot = await _coordinator.CreatePreviewSnapshotAsync(workspaceId, CreateBuilderRuleSet(), ct);
        var validated = await _preview.ValidateAsync(snapshot, null, ct);
        if (!string.Equals(requestedTemplate, BuilderTemplate, StringComparison.Ordinal) ||
            _activeWorkspaceId != workspaceId || revision != _previewRevision)
        {
            BuilderStatus = "Formula or Workspace changed during preview; stale results discarded.";
            return;
        }
        SetPreview(snapshot, validated);
        var blocked = validated.Changes.Count(c => c.State == PreviewState.Blocked);
        BuilderStatus = $"Preview: {validated.Changes.Length:N0} files/folders, {blocked:N0} blocked. Select a row for the rule trace.";
        StatusMessage = BuilderStatus + " No source files were modified; disk conflicts were not checked.";
    });

    private void SetPreview(WorkspaceSnapshot snapshot, ValidatedPreview preview)
    {
        _reviewSnapshot = snapshot;
        _reviewPreview = preview;
        Notify(nameof(CanReview));
        _previewResults.Clear();
        foreach (var change in preview.Changes) _previewResults[change.FileItemId] = change;
        foreach (var row in Files) ApplyPreviewToRow(row);
        RefreshTrace();
    }
    private void ApplyPreviewToRow(FileDisplayRow row)
    {
        if (_previewResults.TryGetValue(row.FileItemId, out var change))
            row.PreviewName = (change.State == PreviewState.Blocked ? "⚠ " : "") +
                Path.GetFileName(change.EffectiveTargetPath);
        else row.PreviewName = "—";
    }
    private void InvalidatePreview()
    {
        ResetMappingResult();
        _previewResults.Clear();
        foreach (var row in Files) row.PreviewName = "—";
        SelectedTrace.Clear();
    }
    /// <summary>
    /// A read-only operation review must never outlive the preview it was created from.
    /// The UI can only acknowledge a freshly prepared review, not perform file operations.
    /// </summary>
    public async Task<OperationReviewDraft?> PrepareReadOnlyReviewAsync()
    {
        OperationReviewDraft? draft = null;
        await RunUiOperationAsync(async ct =>
        {
            if (_operationReview is null || _reviewSnapshot is null || _reviewPreview is null ||
                _activeWorkspaceId != _reviewSnapshot.WorkspaceId)
            { StatusMessage = "Generate a new preview before reviewing the plan."; return; }
            var currentSnapshot = _reviewSnapshot;
            var currentPreview = _reviewPreview;
            var revision = _previewRevision;
            StatusMessage = "Rechecking file paths and preparing read-only review…";
            var prepared = await _operationReview.PrepareAsync(currentSnapshot, currentPreview, ct);
            if (_activeWorkspaceId != currentSnapshot.WorkspaceId || revision != _previewRevision ||
                !ReferenceEquals(_reviewSnapshot, currentSnapshot) ||
                !ReferenceEquals(_reviewPreview, currentPreview))
            { StatusMessage = "Inputs changed during review; discard this review and preview again."; return; }
            draft = prepared;
            StatusMessage = prepared.IsReviewable
                ? $"Read-only review ready: {prepared.Rows.Length:N0} proposed changes. No file writes authorized."
                : $"Review blocked: {string.Join(", ", prepared.Issues.Select(x => x.Code))}.";
        });
        return draft;
    }

    public async Task<ReviewAcknowledgementResult?> AcknowledgeReadOnlyReviewAsync(
        OperationReviewDraft draft, bool stagingAcknowledged)
    {
        ReviewAcknowledgementResult? result = null;
        await RunUiOperationAsync(async ct =>
        {
            if (_operationReview is null || !draft.IsReviewable ||
                _reviewSnapshot is null || _reviewPreview is null ||
                _reviewSnapshot.WorkspaceId != draft.WorkspaceId ||
                _reviewPreview.SnapshotDigest != draft.PreviewDigest)
            { StatusMessage = "Review is stale or blocked; regenerate preview."; return; }
            result = await _operationReview.AcknowledgeAsync(draft.ReviewId, draft.ManifestDigest,
                userConfirmed: true, stagingAcknowledged: stagingAcknowledged,
                cancellationToken: ct);
            StatusMessage = result.Status == ReviewAcknowledgementStatus.Recorded
                ? "Review acknowledgement recorded locally. No files were renamed. This does NOT authorize execution."
                : $"Review acknowledgement not recorded: {result.Status}. No files changed.";
            // Recording an acknowledgement never grants a reusable permission.
            ClearReviewablePreview();
        });
        return result;
    }

    private void ClearReviewablePreview()
    {
        _previewRevision++;
        _reviewSnapshot = null;
        _reviewPreview = null;
        Notify(nameof(CanReview));
    }

    private void RefreshTrace()
    {
        SelectedTrace.Clear();
        if (SelectedFile is null || !_previewResults.TryGetValue(SelectedFile.FileItemId, out var change)) return;
        foreach (var trace in change.Trace)
            SelectedTrace.Add($"{trace.RuleId}: {trace.BeforeName} → {trace.AfterName} ({trace.Explanation})");
        foreach (var issue in change.Issues)
            SelectedTrace.Add($"⚠ {issue.Code}: {issue.Message}");
        if (change.Trace.Length == 0 && change.Issues.Length == 0)
            SelectedTrace.Add("No active transformations for this file.");
    }

    /// <summary>On-demand inspection; GPS is denied until the user opts in explicitly.</summary>
    public Task InspectSelectedMetadataAsync() => RunUiOperationAsync(async ct =>
    {
        var selected = SelectedFile;
        if (selected is null) { StatusMessage = "Select a file first."; return; }
        if (selected.IsReparsePoint) { StatusMessage = "Reparse-point metadata is not inspected."; return; }
        if (_metadata is null) { StatusMessage = "Metadata reader is not configured."; return; }
        ClearMetadata();
        StatusMessage = "Reading selected file metadata (read-only)…";
        var all = new HashSet<string>(StringComparer.Ordinal)
        {
            "File.Name", "File.BaseName", "File.Extension", "File.Parent", "File.SizeBytes",
            "File.CreatedUtc", "File.ModifiedUtc", "Exif.DateTaken", "Exif.CameraMake",
            "Exif.CameraModel", "Exif.ISO", "Exif.GPSLatitude", "Exif.GPSLongitude",
            "Audio.Artist", "Audio.Album", "Audio.Title", "Audio.Track", "Audio.Duration",
            "Video.Width", "Video.Height", "Video.Fps", "Video.Codec", "Video.Duration",
            "Pdf.Author", "Pdf.Title", "Pdf.Pages", "Office.Author", "Office.Title", "Office.Created"
        };
        var gpsConsentAtStart = PermitGps;
        var rawConsentAtStart = ShowRawInventory;
        var bundle = await _metadata.GetAsync(selected.Descriptor, all,
            new MetadataPolicy(gpsConsentAtStart, IncludeRawTags: rawConsentAtStart), ct);
        // Consent, raw-mode or selection changes while awaiting a provider must discard the result.
        if (SelectedFile?.FileItemId != selected.FileItemId || gpsConsentAtStart != PermitGps ||
            rawConsentAtStart != ShowRawInventory)
        {
            StatusMessage = "Selection or GPS consent changed; stale metadata result discarded.";
            return;
        }
        foreach (var field in bundle.Fields)
            if (field.State != MetadataState.Unsupported &&
                (PermitGps || !field.CanonicalKey.StartsWith("Exif.GPS", StringComparison.Ordinal) ||
                 field.State == MetadataState.AccessDenied))
                _allMetadataRows.Add(new MetadataDisplayRow(field));
        if (gpsConsentAtStart && rawConsentAtStart)
            foreach (var rawTag in bundle.RawTags)
                _allMetadataRows.Add(new MetadataDisplayRow(rawTag));
        FilterMetadata();
        StatusMessage = $"Metadata inspection: {_allMetadataRows.Count(x => x.State == MetadataState.Present)} present, " +
            $"{_allMetadataRows.Count(x => x.State is MetadataState.Missing or MetadataState.ProviderFailed)} missing/failed; " +
            $"{bundle.Diagnostics.Count(d => d.Severity >= ErrorSeverity.Blocking)} blocking errors; " +
            $"{bundle.Fields.Count(f => !f.Warnings.IsDefaultOrEmpty)} conflicting fields. " +
            $"Raw inventory: {(rawConsentAtStart ? bundle.RawTags.Length.ToString() : "off")}. No source changes.";
    });

    private void ClearMetadata()
    {
        _allMetadataRows.Clear();
        MetadataRows.Clear();
    }

    private void FilterMetadata()
    {
        MetadataRows.Clear();
        foreach (var row in _allMetadataRows)
        {
            if (MetadataStateFilter != "All" && row.State.ToString() != MetadataStateFilter) continue;
            if (!string.IsNullOrWhiteSpace(MetadataSearch) &&
                !new[] { row.Key, row.Value, row.Source, row.RawTag, row.RawValue, row.Warning }
                    .Any(x => x.Contains(MetadataSearch, StringComparison.OrdinalIgnoreCase))) continue;
            MetadataRows.Add(row);
        }
    }

    public void Cancel() => _running?.Cancel();

    private async Task RefreshWorkspacesAsync(CancellationToken ct)
    {
        var items = await _coordinator.ListAsync(ct);
        Workspaces.Clear();
        foreach (var workspace in items) Workspaces.Add(workspace);
        SelectedWorkspace = Workspaces.FirstOrDefault(w => w.WorkspaceId == _activeWorkspaceId);
    }

    private async Task RefreshPageCoreAsync(CancellationToken ct)
    {
        if (_activeWorkspaceId is null) return;
        var page = await _coordinator.ReadPageAsync(_activeWorkspaceId.Value,
            new FilePageRequest(_offset, PageSize, SearchText), ct);
        // If the filter reduces the number of matches, reset the offset before displaying.
        if (_offset > 0 && _offset >= page.TotalCount)
        {
            _offset = Math.Max(0, ((int)Math.Min(int.MaxValue, Math.Max(0L, page.TotalCount - 1)) / PageSize) * PageSize);
            page = await _coordinator.ReadPageAsync(_activeWorkspaceId.Value,
                new FilePageRequest(_offset, PageSize, SearchText), ct);
        }
        Files.Clear();
        foreach (var item in page.Items)
        {
            var row = new FileDisplayRow(item);
            ApplyPreviewToRow(row);
            Files.Add(row);
        }
        SelectedFile = null;
        _totalCount = page.TotalCount;
        Notify(nameof(PageStatus)); Notify(nameof(CanNext)); Notify(nameof(CanBack)); Notify(nameof(CanFilter));
    }

    private async Task RunUiOperationAsync(Func<CancellationToken, Task> action)
    {
        if (IsBusy) return;
        using var cts = new CancellationTokenSource();
        _running = cts;
        IsBusy = true;
        Notify(nameof(CanCancel));
        try { await action(cts.Token); }
        catch (OperationCanceledException) when (cts.IsCancellationRequested)
        { StatusMessage = "Cancelled. Existing Workspace index was preserved if it was a rescan."; }
        catch (Exception ex)
        { StatusMessage = $"Error ({ex.GetType().Name}): {ex.Message}"; }
        finally
        {
            _running = null;
            IsBusy = false;
            Notify(nameof(CanCancel));
        }
    }

    private bool Set<T>(ref T field, T value, [CallerMemberName] string? name = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return false;
        field = value;
        Notify(name);
        return true;
    }
    private void Notify(string? name) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public sealed class FileDisplayRow : INotifyPropertyChanged
{
    private string _previewName = "—";
    public event PropertyChangedEventHandler? PropertyChanged;
    public Guid FileItemId { get; }
    public string PreviewName
    {
        get => _previewName;
        set { if (_previewName == value) return; _previewName = value; PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(PreviewName))); }
    }
    public FileDisplayRow(FileEntry entry)
    {
        FileItemId = entry.Descriptor.FileItemId;
        Descriptor = entry.Descriptor;
        IsReparsePoint = entry.IsReparsePoint;
        Name = Path.GetFileName(entry.Descriptor.FullPath);
        RelativePath = entry.RelativePath;
        Kind = entry.IsReparsePoint ? "Link / junction" : entry.Descriptor.IsDirectory ? "Folder" : "File";
        Size = entry.Descriptor.SizeBytes is long bytes ? $"{bytes:N0} B" : "—";
        LastModified = entry.Descriptor.LastWriteUtc?.ToLocalTime().ToString("yyyy-MM-dd HH:mm") ?? "—";
        FullPath = entry.Descriptor.FullPath;
    }
    public string Name { get; }
    public string RelativePath { get; }
    public string Kind { get; }
    public string Size { get; }
    public string LastModified { get; }
    public string FullPath { get; }
    public FileDescriptor Descriptor { get; }
    public bool IsReparsePoint { get; }
}


public sealed class MetadataDisplayRow
{
    public MetadataDisplayRow(RawMetadataTag raw)
    {
        Key = "Raw: " + raw.Tag;
        State = MetadataState.Present;
        Value = raw.Value;
        Source = raw.ProviderId;
        RawTag = raw.Tag;
        RawValue = raw.Value;
        Timezone = "";
        Warning = "";
    }
    public MetadataDisplayRow(MetadataField field)
    {
        Key = field.CanonicalKey;
        State = field.State;
        Value = field.State == MetadataState.AccessDenied ?
            (field.ProviderId == "privacy-policy" ? "GPS disabled by privacy settings" : "Access denied") :
            field.State == MetadataState.Present ? field.NormalizedValue?.ToString() ?? "" : field.State.ToString();
        Source = field.ProviderId;
        RawTag = field.State == MetadataState.Present ? field.RawTag : "";
        RawValue = field.State == MetadataState.Present ? field.RawValue ?? "" : "";
        Timezone = field.TimezoneSemantics ?? "";
        Warning = field.Warnings.IsDefaultOrEmpty ? "" : string.Join("; ", field.Warnings);
    }
    public string Key { get; }
    public MetadataState State { get; }
    public string Value { get; }
    public string Source { get; }
    public string RawTag { get; }
    public string RawValue { get; }
    public string Timezone { get; }
    public string Warning { get; }
}
