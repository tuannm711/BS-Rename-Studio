using System.Collections.Concurrent;
using System.Collections.Immutable;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Metadata;

/// <summary>
/// Deterministic multi-provider, read-only coordinator. Cache uses source fingerprint + requested keys;
/// never caches failed reads, partial reads, or descriptors lacking size/mtime.
/// </summary>
public sealed class NormalizedMetadataService : IMetadataService
{
    private readonly ImmutableArray<IMetadataProvider> _providers;
    private readonly ConcurrentDictionary<string, (MetadataBundle Value, DateTimeOffset Expires)> _cache = new();
    private readonly SemaphoreSlim _concurrency = new(4, 4);
    private const int CacheLimit = 512;

    public NormalizedMetadataService(IEnumerable<IMetadataProvider> providers)
    {
        _providers = providers?.ToImmutableArray() ?? throw new ArgumentNullException(nameof(providers));
        if (_providers.Select(p => p.ProviderId).Distinct(StringComparer.Ordinal).Count() != _providers.Length)
            throw new ArgumentException("Provider IDs must be unique.", nameof(providers));
    }

    public async Task<MetadataBundle> GetAsync(FileDescriptor file, IReadOnlySet<string> requiredKeys,
        MetadataPolicy policy, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(file);
        ArgumentNullException.ThrowIfNull(requiredKeys);
        ArgumentNullException.ThrowIfNull(policy);
        cancellationToken.ThrowIfCancellationRequested();
        var keys = requiredKeys.OrderBy(k => k, StringComparer.Ordinal).ToArray();
        if (keys.Length > 128) throw new ArgumentException("Maximum 128 metadata keys per request.", nameof(requiredKeys));
        var cacheable = file.SizeBytes.HasValue && file.LastWriteUtc.HasValue;
        var cacheKey = cacheable ? $"{MetadataRegistry.Version}|{file.FileItemId}|{file.FullPath}|{file.SizeBytes}|{file.LastWriteUtc:O}|{policy.PermitGps}|{policy.PreferCaptureTimeWithOffset}|{policy.IncludeRawTags}|{string.Join('\u001f', keys)}" : null;
        if (cacheKey is not null && _cache.TryGetValue(cacheKey, out var cached) && cached.Expires > DateTimeOffset.UtcNow)
            return cached.Value;
        await _concurrency.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            // Double-check after entering the bounded provider pool.
            if (cacheKey is not null && _cache.TryGetValue(cacheKey, out cached) && cached.Expires > DateTimeOffset.UtcNow)
                return cached.Value;
            var result = await ReadUncachedAsync(file, keys, policy, cancellationToken).ConfigureAwait(false);
            if (cacheKey is not null && !policy.PermitGps && !policy.IncludeRawTags && !result.Diagnostics.Any(d => d.Severity >= ErrorSeverity.Blocking) &&
                result.Fields.All(f => f.State is MetadataState.Present or MetadataState.Missing or MetadataState.Unsupported))
            {
                if (_cache.Count >= CacheLimit) _cache.Clear();
                _cache[cacheKey] = (result, DateTimeOffset.UtcNow.AddMinutes(2));
            }
            return result;
        }
        finally { _concurrency.Release(); }
    }

    private async Task<MetadataBundle> ReadUncachedAsync(FileDescriptor file, string[] keys,
        MetadataPolicy policy, CancellationToken ct)
    {
        var resolved = new Dictionary<string, MetadataField>(StringComparer.Ordinal);
        var attempted = new HashSet<string>(StringComparer.Ordinal);
        var failed = new HashSet<string>(StringComparer.Ordinal);
        var candidates = new Dictionary<string, List<MetadataField>>(StringComparer.Ordinal);
        var rawInventory = new List<RawMetadataTag>();
        var diagnostics = ImmutableArray.CreateBuilder<AppError>();
        foreach (var key in keys)
        {
            if (!MetadataRegistry.KnownKeys.Contains(key)) resolved[key] = MetadataFields.Unavailable(key, MetadataState.Unsupported);
            else if (MetadataRegistry.GpsKeys.Contains(key) && !policy.PermitGps)
                resolved[key] = MetadataFields.Unavailable(key, MetadataState.AccessDenied, "privacy-policy");
            else if (MetadataRegistry.FileKeys.Contains(key))
            {
                try
                {
                    var local = ReadFileField(file, key);
                    resolved[key] = local ?? MetadataFields.Unavailable(key, MetadataState.Missing, "filesystem");
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    resolved[key] = MetadataFields.Unavailable(key, MetadataState.AccessDenied, "filesystem");
                    diagnostics.Add(MetadataFields.Error(ErrorCodes.MetadataProviderFailed,
                        "Filesystem metadata could not be accessed.", file.FileItemId));
                }
            }
        }
        foreach (var provider in _providers)
        {
            ct.ThrowIfCancellationRequested();
            var remaining = keys.Where(k => !resolved.ContainsKey(k)).ToImmutableArray();
            var supported = provider is IMetadataKeyProvider capability
                ? remaining.Where(k => capability.Supports(file, k)).ToImmutableArray() : remaining;
            // Full inventory requires both explicit switches, never enabled by rule evaluation.
            var includeRaw = RawMetadataPolicy.IsAllowed(policy);
            if (supported.Length == 0 && !includeRaw) continue;
            var request = new MetadataRequest(supported, includeRaw);
            if (!provider.CanRead(file, request)) continue;
            foreach (var key in supported.Where(MetadataRegistry.KnownKeys.Contains)) attempted.Add(key);
            try
            {
                var output = await provider.ReadAsync(file, request, ct).ConfigureAwait(false);
                if (output.FileItemId != file.FileItemId || output.ProviderId != provider.ProviderId)
                    throw new InvalidDataException("Provider returned inconsistent identity.");
                foreach (var field in output.Fields)
                {
                    if (!supported.Contains(field.CanonicalKey, StringComparer.Ordinal) ||
                        !MetadataRegistry.KnownKeys.Contains(field.CanonicalKey) ||
                        (MetadataRegistry.GpsKeys.Contains(field.CanonicalKey) && !policy.PermitGps) ||
                        field.ProviderId != provider.ProviderId || field.State != MetadataState.Present) continue;
                    if (!candidates.TryGetValue(field.CanonicalKey, out var group))
                        candidates[field.CanonicalKey] = group = new List<MetadataField>();
                    group.Add(field);
                }
                if (includeRaw && !output.RawTags.IsDefaultOrEmpty)
                    rawInventory.AddRange(output.RawTags.Where(x => x.ProviderId == provider.ProviderId));
                if (output.Diagnostics.Any(d => d.Severity >= ErrorSeverity.Blocking))
                    foreach (var key in supported) failed.Add(key);
                // Fallback providers may resolve the requested field after a failed reader.
                diagnostics.AddRange(output.Diagnostics.Select(d => d with { Severity = ErrorSeverity.Warning }));
            }
            catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
            catch (Exception ex)
            {
                foreach (var key in supported) failed.Add(key);
                diagnostics.Add(MetadataFields.Error(ErrorCodes.MetadataProviderFailed,
                    $"Provider '{provider.ProviderId}' failed ({ex.GetType().Name}).", file.FileItemId, ErrorSeverity.Warning));
            }
        }
        foreach (var pair in candidates)
        {
            var chosen = MetadataConflictResolver.Resolve(pair.Key, pair.Value, policy);
            resolved[pair.Key] = chosen;
            if (!chosen.Warnings.IsDefaultOrEmpty)
                diagnostics.Add(MetadataFields.Error("METADATA_SOURCE_CONFLICT",
                    $"Conflicting metadata sources for '{pair.Key}'; chosen '{chosen.ProviderId}'.",
                    file.FileItemId, ErrorSeverity.Warning));
        }
        foreach (var key in keys)
        {
            if (resolved.ContainsKey(key)) continue;
            var state = failed.Contains(key) ? MetadataState.ProviderFailed : attempted.Contains(key) ? MetadataState.Missing : MetadataState.Unsupported;
            resolved[key] = MetadataFields.Unavailable(key, state);
            if (state == MetadataState.ProviderFailed)
                diagnostics.Add(MetadataFields.Error(ErrorCodes.MetadataProviderFailed,
                    $"Metadata field '{key}' cannot be resolved because a provider failed.", file.FileItemId));
        }
        return new MetadataBundle(file.FileItemId, MetadataRegistry.Version,
            keys.Select(k => resolved[k]).ToImmutableArray(), diagnostics.ToImmutable())
        {
            RawTags = RawMetadataPolicy.IsAllowed(policy)
                ? RawMetadataPolicy.Sanitize(rawInventory)
                : ImmutableArray<RawMetadataTag>.Empty
        };
    }

    private static MetadataField? ReadFileField(FileDescriptor file, string key)
    {
        var name = Path.GetFileName(file.FullPath);
        var ext = file.IsDirectory ? "" : Path.GetExtension(name);
        return key switch
        {
            "File.Name" => MetadataFields.Of(key, MetadataValueKind.Text, name, "Name", "filesystem"),
            "File.BaseName" => MetadataFields.Of(key, MetadataValueKind.Text,
                file.IsDirectory ? name : Path.GetFileNameWithoutExtension(name), "BaseName", "filesystem"),
            "File.Extension" => MetadataFields.Of(key, MetadataValueKind.Text, ext, "Extension", "filesystem"),
            "File.Parent" => MetadataFields.Of(key, MetadataValueKind.Text,
                Path.GetFileName(Path.GetDirectoryName(file.FullPath)) ?? "", "Parent", "filesystem"),
            "File.SizeBytes" when file.SizeBytes.HasValue => MetadataFields.Of(key, MetadataValueKind.Integer, file.SizeBytes.Value, "SizeBytes", "filesystem", unit: "byte"),
            "File.CreatedUtc" when File.Exists(file.FullPath) || Directory.Exists(file.FullPath) => MetadataFields.Of(key, MetadataValueKind.Instant,
                (file.IsDirectory ? Directory.GetCreationTimeUtc(file.FullPath) : File.GetCreationTimeUtc(file.FullPath)).ToString("O"), "CreationTimeUtc", "filesystem", "UTC"),
            "File.ModifiedUtc" when file.LastWriteUtc.HasValue => MetadataFields.Of(key, MetadataValueKind.Instant,
                file.LastWriteUtc.Value.ToUniversalTime().ToString("O"), "LastWriteUtc", "filesystem", "UTC"),
            // Creation time isn't available in FileDescriptor; don't fabricate it from last-write time.
            _ => null
        };
    }
}
