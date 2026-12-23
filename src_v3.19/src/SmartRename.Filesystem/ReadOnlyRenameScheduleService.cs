using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>
/// Non-mutating, deterministic logical scheduling for same-directory file renames.
/// In a chain A -> B, B -> C, rename B before A. In a cycle A <-> B, stage
/// one file in a symbolic slot, rename B to A and then finalize A to B.
/// This is a graph ordering tool, NOT a checked, authorized execution plan.
/// </summary>
public sealed class ReadOnlyRenameScheduleService : IReadOnlyRenameScheduleService
{
    private static readonly StringComparer WindowsPaths = StringComparer.OrdinalIgnoreCase;
    // Normalize only the filename, never the parent path; distinct Unicode
    // directory names are not conflated by this conservative safety key.
    private static string CollisionKey(string path) => Path.Combine(
        Path.GetDirectoryName(path) ?? string.Empty,
        Path.GetFileName(path).Normalize(NormalizationForm.FormC));

    public ReadOnlyRenameSchedule Build(WorkspaceSnapshot snapshot,
        ValidatedPreview preview, ExecutionPreflightResult preflight)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(preview);
        ArgumentNullException.ThrowIfNull(preflight);
        var issues = ImmutableArray.CreateBuilder<AppError>();
        var changes = preview.Changes.IsDefault ? ImmutableArray<PreviewChange>.Empty : preview.Changes;
        var files = snapshot.Files.IsDefault ? ImmutableArray<FileEntry>.Empty : snapshot.Files;
        var rows = preflight.Rows.IsDefault ? ImmutableArray<ExecutionPreflightRow>.Empty : preflight.Rows;
        var blocks = issues;

        if (!preview.Validation.IsValid || !preflight.CanContinueToApprovalDesign ||
            (!preflight.Issues.IsDefault && preflight.Issues.Any(IsBlocking)) ||
            (!preview.Validation.Issues.IsDefault && preview.Validation.Issues.Any(IsBlocking)) ||
            changes.Any(c => c.State != PreviewState.Valid))
            blocks.Add(Error("M5_SCHEDULE_PREFLIGHT_BLOCKED", "Preview or read-only preflight is blocked."));
        if (snapshot.WorkspaceId == Guid.Empty || string.IsNullOrWhiteSpace(snapshot.SnapshotDigest) ||
            !string.Equals(preview.SnapshotDigest, preflight.PreviewDigest, StringComparison.Ordinal) ||
            !string.Equals(ValidatedPreviewDigest.Calculate(snapshot, changes),
                preview.SnapshotDigest, StringComparison.Ordinal))
            blocks.Add(Error("M5_SCHEDULE_STALE", "Workspace, preview or preflight does not match."));
        if (changes.Length != rows.Length || changes.Length != files.Length || changes.Length > 10000 || changes.Length == 0)
            blocks.Add(Error("M5_SCHEDULE_COUNT", "Snapshot and preflight item counts must match and fit the review limit."));
        if (DuplicateIds(changes.Select(x => x.FileItemId)) ||
            DuplicateIds(rows.Select(x => x.FileItemId)) ||
            DuplicateIds(files.Select(x => x.Descriptor.FileItemId)))
            blocks.Add(Error("M5_SCHEDULE_DUPLICATE_ID", "Duplicate or empty item identity."));

        var byFile = files.GroupBy(x => x.Descriptor.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());
        var byRow = rows.GroupBy(x => x.FileItemId)
            .Where(g => g.Key != Guid.Empty && g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single());

        var active = new List<ExecutionPreflightRow>();
        foreach (var change in changes)
        {
            if (!byFile.TryGetValue(change.FileItemId, out var entry) ||
                !byRow.TryGetValue(change.FileItemId, out var row))
            {
                blocks.Add(Error("M5_SCHEDULE_ITEM_MISSING", "An item is missing from snapshot or preflight."));
                continue;
            }
            var noop = string.Equals(change.OriginalPath, change.EffectiveTargetPath, StringComparison.Ordinal);
            if (!string.Equals(change.OriginalPath, entry.Descriptor.FullPath, StringComparison.Ordinal) ||
                !string.Equals(change.OriginalPath, row.SourcePath, StringComparison.Ordinal) ||
                !string.Equals(change.EffectiveTargetPath, row.TargetPath, StringComparison.Ordinal) ||
                row.IsNoOp != noop ||
                (!noop && (entry.IsReparsePoint || entry.Descriptor.IsDirectory)) ||
                (!row.Issues.IsDefault && row.Issues.Any(IsBlocking)) ||
                (!change.Issues.IsDefault && change.Issues.Any(IsBlocking)) ||
                !IsCanonicalSameDirectoryFileRename(change.OriginalPath, change.EffectiveTargetPath, noop))
                blocks.Add(Error("M5_SCHEDULE_ROW_UNSAFE", "Item or path differs from the preview, or is not a safe file rename."));
            if (!noop) active.Add(row);
        }
        if (active.Count == 0)
            blocks.Add(Error("M5_SCHEDULE_EMPTY", "At least one file must change names."));
        // An unchanged workspace file never vacates its name. A forged or stale
        // preflight must not cause a plan to target that occupied name.
        var stationary = changes.Where(c => string.Equals(c.OriginalPath,
            c.EffectiveTargetPath, StringComparison.Ordinal))
            .Select(c => c.OriginalPath).ToHashSet(WindowsPaths);
        if (active.Any(r => stationary.Contains(r.TargetPath)))
            blocks.Add(Error("M5_SCHEDULE_STATIONARY_OCCUPANT", "A destination is held by an unchanged workspace file."));
        if (DuplicatePaths(active.Select(x => x.SourcePath)) ||
            DuplicatePaths(active.Select(x => x.TargetPath)))
            blocks.Add(Error("M5_SCHEDULE_DUPLICATE_PATH", "Multiple changed files have the same source or destination."));
        // Defense in depth: do not trust a caller-injected preflight that omits
        // a Unicode source-alias collision. Literal spelling, not normalized
        // equality, is required to free an occupied source during scheduling.
        var sourceAliases = changes.GroupBy(c => CollisionKey(c.OriginalPath), WindowsPaths).ToArray();
        if (sourceAliases.Any(g => g.Count() > 1))
            blocks.Add(Error("M5_SCHEDULE_SOURCE_ALIAS", "Source paths are canonically ambiguous."));
        var sourcesByAlias = sourceAliases.Where(g => g.Count() == 1)
            .ToDictionary(g => g.Key, g => g.Single(), WindowsPaths);
        if (active.Any(row =>
            sourcesByAlias.TryGetValue(CollisionKey(row.TargetPath), out var source) &&
            !WindowsPaths.Equals(row.TargetPath, source.OriginalPath) &&
            !WindowsPaths.Equals(row.SourcePath, row.TargetPath)))
            blocks.Add(Error("M5_SCHEDULE_UNICODE_ALIAS", "Destination aliases a source with a different Unicode spelling."));

        // Reject any inconsistent dependency representation, including cycles with
        // missing edges. Dependencies mean the current occupant must move first.
        var occupants = active.GroupBy(x => x.SourcePath, WindowsPaths)
            .Where(g => g.Count() == 1).ToDictionary(g => g.Key, g => g.Single().FileItemId, WindowsPaths);
        foreach (var row in active)
        {
            var expected = occupants.TryGetValue(row.TargetPath, out var occupyingId) && occupyingId != row.FileItemId
                ? ImmutableArray.Create(occupyingId) : ImmutableArray<Guid>.Empty;
            var actual = row.DependsOnFileItemIds.IsDefault
                ? ImmutableArray<Guid>.Empty : row.DependsOnFileItemIds;
            if (actual.Length != expected.Length || actual.Distinct().Count() != actual.Length ||
                actual.Except(expected).Any() || expected.Except(actual).Any())
                blocks.Add(Error("M5_SCHEDULE_DEPENDENCY_MISMATCH", "Dependency graph differs from the observed paths."));
        }
        if (blocks.Count > 0)
            return Rejected(preview.SnapshotDigest, blocks.ToImmutable());

        // No physical temp name is produced here; a GUID identifies an abstract slot.
        var pending = active.ToDictionary(r => r.FileItemId, r => r);
        var currentLocations = active.ToDictionary(r => r.FileItemId, r => r.SourcePath);
        var occupied = new Dictionary<string, Guid>(occupants, WindowsPaths);
        var staged = new HashSet<Guid>();
        var steps = ImmutableArray.CreateBuilder<LogicalRenameStep>();
        var maxSteps = active.Count * 2;
        while (pending.Count > 0 && steps.Count <= maxSteps)
        {
            var ordered = pending.Values.OrderBy(r => r.SourcePath, WindowsPaths)
                .ThenBy(r => r.SourcePath, StringComparer.Ordinal)
                .ThenBy(r => r.FileItemId).ToArray();
            var ready = ordered.FirstOrDefault(r => !occupied.ContainsKey(r.TargetPath));
            if (ready is not null)
            {
                var id = ready.FileItemId;
                var fromSlot = staged.Contains(id);
                var source = fromSlot ? null : currentLocations[id];
                if (source is not null) occupied.Remove(source);
                occupied.Add(ready.TargetPath, id);
                steps.Add(new LogicalRenameStep(steps.Count + 1, id,
                    fromSlot ? LogicalRenameKind.FinalizeReservedSlot : LogicalRenameKind.RenameDirect,
                    source, ready.TargetPath, fromSlot ? id : null));
                pending.Remove(id);
                continue;
            }

            // Every remaining node is blocked by an occupied target. Break ONE
            // cycle by staging a deterministic source; case-only renames also stage.
            var pivot = FindCyclePivot(ordered, pending, occupied, staged);
            if (pivot is null)
                return Rejected(preview.SnapshotDigest, ImmutableArray.Create(
                    Error("M5_SCHEDULE_UNRESOLVABLE", "Unable to resolve rename dependency graph.")));
            if (!pivot.RequiresTemporaryStaging)
                return Rejected(preview.SnapshotDigest, ImmutableArray.Create(
                    Error("M5_SCHEDULE_STAGING_UNDECLARED", "Preflight did not disclose required temporary staging.")));
            var path = currentLocations[pivot.FileItemId];
            if (!occupied.Remove(path))
                return Rejected(preview.SnapshotDigest, ImmutableArray.Create(
                    Error("M5_SCHEDULE_OCCUPANCY", "Source occupancy changed during schedule construction.")));
            staged.Add(pivot.FileItemId);
            steps.Add(new LogicalRenameStep(steps.Count + 1, pivot.FileItemId,
                LogicalRenameKind.StageInReservedSlot, path, null, pivot.FileItemId));
        }
        if (pending.Count != 0 || steps.Count > maxSteps)
            return Rejected(preview.SnapshotDigest, ImmutableArray.Create(
                Error("M5_SCHEDULE_UNRESOLVABLE", "Logical rename schedule exceeded bounded steps.")));

        var schedule = steps.ToImmutable();
        return new ReadOnlyRenameSchedule(preview.SnapshotDigest, Digest(schedule), schedule,
            ImmutableArray<AppError>.Empty, true);
    }

    private static ExecutionPreflightRow? FindCyclePivot(
        ExecutionPreflightRow[] ordered,
        Dictionary<Guid, ExecutionPreflightRow> pending,
        Dictionary<string, Guid> occupied,
        HashSet<Guid> staged)
    {
        // Following current target occupants eventually enters a cycle when
        // no target is free. Only stage a cycle member, never a chain ancestor.
        foreach (var start in ordered)
        {
            var visited = new Dictionary<Guid, int>();
            var trail = new List<Guid>();
            var id = start.FileItemId;
            while (pending.TryGetValue(id, out var row) && !staged.Contains(id))
            {
                if (visited.TryGetValue(id, out var first))
                {
                    var cycle = trail.Skip(first)
                        .Select(x => pending[x])
                        .OrderBy(r => r.SourcePath, WindowsPaths)
                        .ThenBy(r => r.SourcePath, StringComparer.Ordinal)
                        .ThenBy(r => r.FileItemId).ToArray();
                    return cycle.FirstOrDefault();
                }
                visited[id] = trail.Count;
                trail.Add(id);
                if (!occupied.TryGetValue(row.TargetPath, out id)) break;
            }
        }
        return null;
    }

    private static bool IsCanonicalSameDirectoryFileRename(string source, string target, bool noop)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(source) || string.IsNullOrWhiteSpace(target) ||
                !Path.IsPathFullyQualified(source) || !Path.IsPathFullyQualified(target) ||
                !string.Equals(source, Path.GetFullPath(source), StringComparison.Ordinal) ||
                !string.Equals(target, Path.GetFullPath(target), StringComparison.Ordinal)) return false;
            var parentA = Path.GetDirectoryName(source);
            var parentB = Path.GetDirectoryName(target);
            return !string.IsNullOrWhiteSpace(parentA) &&
                WindowsPaths.Equals(parentA, parentB) &&
                (noop || !string.Equals(source, target, StringComparison.Ordinal));
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        { return false; }
    }

    private static bool DuplicateIds(IEnumerable<Guid> ids)
    {
        var array = ids.ToArray();
        return array.Any(id => id == Guid.Empty) || array.Distinct().Count() != array.Length;
    }
    private static bool DuplicatePaths(IEnumerable<string> paths)
    {
        var array = paths.ToArray();
        return array.Any(string.IsNullOrWhiteSpace) || array.Distinct(WindowsPaths).Count() != array.Length;
    }
    private static bool IsBlocking(AppError e) => e.Severity is ErrorSeverity.Blocking or ErrorSeverity.Fatal;
    private static AppError Error(string code, string message) => new(code,
        ErrorSeverity.Blocking, message, new ErrorLocation("M5.Schedule"),
        "Refresh workspace and preflight; resolve the reported issue before preparing another review.");
    private static ReadOnlyRenameSchedule Rejected(string digest, ImmutableArray<AppError> issues) =>
        new(digest, string.Empty, ImmutableArray<LogicalRenameStep>.Empty, issues, false);

    private static string Digest(ImmutableArray<LogicalRenameStep> steps)
    {
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-LogicalSchedule-v1");
            writer.Write(steps.Length);
            foreach (var s in steps)
            {
                writer.Write(s.Sequence);
                writer.Write(s.FileItemId.ToByteArray());
                writer.Write((int)s.Kind);
                writer.Write(s.SourcePath ?? string.Empty);
                writer.Write(s.TargetPath ?? string.Empty);
                writer.Write(s.TemporarySlotId?.ToByteArray() ?? new byte[16]);
            }
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
