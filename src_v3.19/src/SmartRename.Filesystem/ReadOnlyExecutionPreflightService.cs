using System.Collections.Immutable;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// M5 preflight proof-of-design; read-only and intentionally NOT an IOperationPlanner.
/// Detects direct filesystem problems and dependencies without granting file-write rights.
/// Path observations are never sufficient for TOCTOU-safe execution.
/// </summary>
public sealed class ReadOnlyExecutionPreflightService : IExecutionPreflightService
{
    private readonly IPathObservationReader _reader;
    private static readonly StringComparer Paths = StringComparer.OrdinalIgnoreCase; // Windows policy
    // Defensive duplicate-target check must agree with M2 and M4 even when
    // passed a preconstructed/incorrectly validated preview from another caller.
    // This is a comparison key only; do not normalize the actual disk path.
    private static string CollisionKey(string path) => Path.Combine(
        Path.GetDirectoryName(path) ?? string.Empty,
        Path.GetFileName(path).Normalize(NormalizationForm.FormC));

    public ReadOnlyExecutionPreflightService(IPathObservationReader reader) =>
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));

    public async Task<ExecutionPreflightResult> InspectAsync(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, CancellationToken ct)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        var summaryIssues = ImmutableArray.CreateBuilder<AppError>();
        var files = snapshot.Files.IsDefault ? ImmutableArray<FileEntry>.Empty : snapshot.Files;
        var changes = preview.Changes.IsDefault ? ImmutableArray<PreviewChange>.Empty : preview.Changes;
        if (!preview.Validation.IsValid || changes.Length == 0)
            summaryIssues.Add(Error("M5_PREVIEW_NOT_VALID", "A valid, nonempty preview is required before preflight."));
        if (string.IsNullOrWhiteSpace(preview.SnapshotDigest))
            summaryIssues.Add(Error("M5_PREVIEW_DIGEST_MISSING", "Preview digest is required."));

        var fileIds = files.GroupBy(f => f.Descriptor.FileItemId).ToArray();
        if (fileIds.Any(g => g.Count() != 1))
            summaryIssues.Add(Error("M5_WORKSPACE_DUPLICATE_ID", "Workspace contains duplicate file identities."));
        var byId = fileIds.Where(g => g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        if (changes.GroupBy(c => c.FileItemId).Any(g => g.Count() != 1))
            summaryIssues.Add(Error("M5_PREVIEW_DUPLICATE_ID", "Preview contains duplicate file identities."));
        var active = changes.Where(c => !Paths.Equals(c.OriginalPath, c.EffectiveTargetPath) ||
            !StringComparer.Ordinal.Equals(c.OriginalPath, c.EffectiveTargetPath)).ToArray();
        var sourceCounts = active.GroupBy(c => c.OriginalPath, Paths).ToArray();
        var targetCounts = active.GroupBy(c => CollisionKey(c.EffectiveTargetPath), Paths).ToArray();
        var duplicateSources = sourceCounts.Where(g => g.Count() > 1).Select(g => g.Key).ToHashSet(Paths);
        var duplicateTargets = targetCounts.Where(g => g.Count() > 1).Select(g => g.Key).ToHashSet(Paths);
        // A preconstructed preview can falsely claim validity. An unchanged source
        // still owns its canonical destination even if the proposed spelling uses
        // a different Unicode normalization form that the file reader reports missing.
        var unchangedSources = changes.Where(c => StringComparer.Ordinal.Equals(c.OriginalPath, c.EffectiveTargetPath))
            .Select(c => CollisionKey(c.OriginalPath)).ToHashSet(Paths);
        var canonicalSourceGroups = changes.GroupBy(c => CollisionKey(c.OriginalPath), Paths).ToArray();
        var ambiguousSourceKeys = canonicalSourceGroups.Where(g => g.Count() > 1)
            .Select(g => g.Key).ToHashSet(Paths);
        var canonicalSources = canonicalSourceGroups.Where(g => g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single(), Paths);
        var moveBySource = sourceCounts.Where(g => g.Count() == 1).ToDictionary(g => g.Key, g => g.Single(), Paths);
        var result = ImmutableArray.CreateBuilder<ExecutionPreflightRow>();
        var cache = new Dictionary<string, PathObservation>(Paths);

        async ValueTask<PathObservation> Observe(string path)
        {
            if (cache.TryGetValue(path, out var known)) return known;
            var observation = await _reader.ReadAsync(path, ct).ConfigureAwait(false);
            cache.Add(path, observation);
            return observation;
        }

        foreach (var change in changes.OrderBy(c => c.OriginalPath, Paths).ThenBy(c => c.FileItemId))
        {
            ct.ThrowIfCancellationRequested();
            var rowIssues = ImmutableArray.CreateBuilder<AppError>();
            rowIssues.AddRange(change.Issues.Where(i => i.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal));
            if (change.State != PreviewState.Valid)
                rowIssues.Add(Error("M5_ROW_PREVIEW_BLOCKED", "Preview row is not valid.", change.FileItemId));
            if (!byId.TryGetValue(change.FileItemId, out var entry) ||
                !Paths.Equals(entry.Descriptor.FullPath, change.OriginalPath))
                rowIssues.Add(Error("M5_SNAPSHOT_MISMATCH", "File ID/path does not match this workspace snapshot.", change.FileItemId));

            var noop = StringComparer.Ordinal.Equals(change.OriginalPath, change.EffectiveTargetPath);
            var caseOnly = !noop && Paths.Equals(change.OriginalPath, change.EffectiveTargetPath);
            if (duplicateSources.Contains(change.OriginalPath) || duplicateTargets.Contains(CollisionKey(change.EffectiveTargetPath)))
                rowIssues.Add(Error("M5_DUPLICATE_PATH", "Source or target is duplicated in the batch.", change.FileItemId));
            if (ambiguousSourceKeys.Contains(CollisionKey(change.OriginalPath)))
                rowIssues.Add(Error("M5_SOURCE_ALIAS", "Source paths are canonically ambiguous on Windows.", change.FileItemId));
            if (!caseOnly && !noop &&
                canonicalSources.TryGetValue(CollisionKey(change.EffectiveTargetPath), out var aliasSource) &&
                !Paths.Equals(aliasSource.OriginalPath, change.EffectiveTargetPath))
                rowIssues.Add(Error("M5_SOURCE_TARGET_UNICODE_ALIAS", "Target aliases an indexed source using a different Unicode spelling.", change.FileItemId));
            if (!noop && unchangedSources.Contains(CollisionKey(change.EffectiveTargetPath)))
                rowIssues.Add(Error("M5_TARGET_OCCUPIED", "Target is canonically equivalent to an unchanged source.", change.FileItemId));
            // Identical paths are inert; a workspace may contain thousands of unchanged folders.
            if (noop)
            {
                result.Add(new ExecutionPreflightRow(change.FileItemId, change.OriginalPath,
                    change.EffectiveTargetPath, true, false, ImmutableArray<Guid>.Empty, rowIssues.ToImmutable()));
                continue;
            }
            var safePaths = TryNormalize(change.OriginalPath, change.EffectiveTargetPath, out var source, out var target);
            if (!safePaths)
                rowIssues.Add(Error("M5_PATH_INVALID", "A source or target path is invalid or is not absolute.", change.FileItemId));

            var dependencies = ImmutableArray.CreateBuilder<Guid>();
            if (safePaths)
            {
                // This milestone supports inspection of SAME-DIRECTORY rename only.
                if (!Paths.Equals(Path.GetDirectoryName(source), Path.GetDirectoryName(target)))
                    rowIssues.Add(Error("M5_MOVE_UNSUPPORTED", "Moving across folders is not yet supported by M5 preflight.", change.FileItemId));
                if (entry is not null)
                {
                    if (entry.IsReparsePoint)
                        rowIssues.Add(Error("M5_REPARSE_UNSAFE", "Workspace entry is a reparse point.", change.FileItemId));
                    if (!IsWithinRoot(source, entry.RootPath))
                        rowIssues.Add(Error("M5_ROOT_ESCAPE", "Source is not within its workspace root.", change.FileItemId));
                    // No directory rename until nested-entry dependency graph and journal are implemented.
                    if (entry.Descriptor.IsDirectory)
                        rowIssues.Add(Error("M5_DIRECTORY_UNSUPPORTED", "Directory rename requires separate dependency handling.", change.FileItemId));
                }
                // Include all path ancestors: junction/symlink parents must never be silently followed.
                var volumeRoot = Path.GetPathRoot(source);
                var current = Path.GetDirectoryName(source);
                while (current is not null)
                {
                    var parent = await Observe(current).ConfigureAwait(false);
                    if (parent.Status != PathObservationStatus.Present || parent.IsReparsePoint || !parent.IsDirectory)
                    {
                        rowIssues.Add(Error("M5_UNSAFE_PARENT", "A parent folder is missing, inaccessible or a reparse point.", change.FileItemId));
                        break;
                    }
                    // Do not attempt to inspect a non-filesystem UNC server component.
                    if (volumeRoot is not null && Paths.Equals(
                            Path.TrimEndingDirectorySeparator(current),
                            Path.TrimEndingDirectorySeparator(volumeRoot))) break;
                    var next = Path.GetDirectoryName(current);
                    if (next is null || Paths.Equals(next, current)) break;
                    current = next;
                }
                var observedSource = await Observe(source).ConfigureAwait(false);
                if (observedSource.Status != PathObservationStatus.Present)
                    rowIssues.Add(Error("M5_SOURCE_NOT_AVAILABLE", "Source file is missing or cannot be read.", change.FileItemId));
                else if (observedSource.IsReparsePoint || observedSource.IsDirectory)
                    rowIssues.Add(Error("M5_SOURCE_UNSAFE", "Source is a reparse point or unsupported directory.", change.FileItemId));
                else if (entry is not null &&
                         ((entry.Descriptor.SizeBytes is long sz && observedSource.SizeBytes != sz) ||
                          (entry.Descriptor.LastWriteUtc is DateTimeOffset modified && observedSource.LastWriteUtc != modified)))
                    rowIssues.Add(Error("M5_SOURCE_CHANGED", "Source size or modified timestamp differs from scan.", change.FileItemId));

                if (!noop && !caseOnly)
                {
                    var observedTarget = await Observe(target).ConfigureAwait(false);
                    if (observedTarget.Status == PathObservationStatus.Unavailable)
                        rowIssues.Add(Error("M5_TARGET_UNAVAILABLE", "Cannot determine whether target exists.", change.FileItemId));
                    else if (observedTarget.Status == PathObservationStatus.Present)
                    {
                        // No-op entries are occupants and cannot free their path.
                        if (moveBySource.TryGetValue(target, out var occupant) &&
                            !Paths.Equals(occupant.OriginalPath, occupant.EffectiveTargetPath))
                            dependencies.Add(occupant.FileItemId);
                        else
                            rowIssues.Add(Error("M5_TARGET_OCCUPIED", "A file or folder already occupies the target.", change.FileItemId));
                    }
                }
            }
            // A case-only change on case-insensitive Windows requires staging or specialized execution.
            var staging = caseOnly;
            result.Add(new ExecutionPreflightRow(change.FileItemId, change.OriginalPath,
                change.EffectiveTargetPath, noop, staging, dependencies.ToImmutable(), rowIssues.ToImmutable()));
        }
        var rows = result.ToArray();
        var index = rows.Select((r, i) => (r, i))
            .GroupBy(pair => pair.r.FileItemId)
            .Where(g => g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single().i);
        // Functional graph: at most one dependency per row. Mark only cycle members.
        var processed = new HashSet<Guid>();
        foreach (var start in rows)
        {
            var seen = new Dictionary<Guid, int>();
            var chain = new List<Guid>();
            var node = start.FileItemId;
            while (!processed.Contains(node) && index.TryGetValue(node, out var currentIndex))
            {
                if (seen.TryGetValue(node, out var at))
                {
                    foreach (var id in chain.Skip(at))
                    {
                        var idx = index[id];
                        rows[idx] = rows[idx] with { RequiresTemporaryStaging = true };
                    }
                    break;
                }
                seen[node] = chain.Count;
                chain.Add(node);
                var current = rows[currentIndex];
                if (current.DependsOnFileItemIds.Length != 1) break;
                node = current.DependsOnFileItemIds[0];
            }
            processed.UnionWith(chain);
        }
        var issues = summaryIssues.ToImmutable().AddRange(rows.SelectMany(r => r.Issues));
        var ready = issues.All(i => i.Severity is not (ErrorSeverity.Blocking or ErrorSeverity.Fatal)) &&
            rows.Any(r => !r.IsNoOp);
        return new ExecutionPreflightResult(preview.SnapshotDigest, rows.ToImmutableArray(), issues, ready);
    }

    private static bool TryNormalize(string source, string target, out string normalizedSource, out string normalizedTarget)
    {
        normalizedSource = normalizedTarget = string.Empty;
        try
        {
            if (!Path.IsPathFullyQualified(source) || !Path.IsPathFullyQualified(target)) return false;
            normalizedSource = Path.GetFullPath(source);
            normalizedTarget = Path.GetFullPath(target);
            return string.Equals(source, normalizedSource, StringComparison.Ordinal) &&
                string.Equals(target, normalizedTarget, StringComparison.Ordinal);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool IsWithinRoot(string source, string root)
    {
        try
        {
            var normalized = Path.GetFullPath(root);
            var relative = Path.GetRelativePath(normalized, source);
            return !relative.Equals("..", StringComparison.Ordinal) &&
                !relative.StartsWith(".." + Path.DirectorySeparatorChar, StringComparison.Ordinal) &&
                !Path.IsPathRooted(relative);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static AppError Error(string code, string message, Guid? id = null) =>
        new(code, ErrorSeverity.Blocking, message,
            new ErrorLocation("M5.Preflight", id), "Refresh workspace and preview; investigate the reported conflict.");
}
