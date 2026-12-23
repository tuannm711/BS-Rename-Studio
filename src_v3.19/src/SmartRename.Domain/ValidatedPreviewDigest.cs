using System.Collections.Immutable;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace SmartRename.Domain;

/// <summary>
/// Shared preview content fingerprint used by the rules and read-only review layers.
/// This is a consistency check, NOT a signature, nor proof of filesystem identity.
/// Keep its input serialization identical to legacy M2 preview hashes.
/// </summary>
public static class ValidatedPreviewDigest
{
    public static string Calculate(WorkspaceSnapshot snapshot, IReadOnlyList<PreviewChange> changes)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        ArgumentNullException.ThrowIfNull(changes);
        var sb = new StringBuilder();
        sb.Append(snapshot.SnapshotDigest).Append('|').Append(snapshot.WorkspaceId).Append('|')
            .Append(snapshot.RegistryVersion).Append('|').Append(snapshot.MappingDigest).Append('|')
            .Append(JsonSerializer.Serialize(snapshot.RuleSet)).Append('\n');
        var files = snapshot.Files.IsDefault ? ImmutableArray<FileEntry>.Empty : snapshot.Files;
        foreach (var file in files.OrderBy(f => f.Descriptor.FullPath, StringComparer.OrdinalIgnoreCase))
            sb.Append(file.Descriptor.FileItemId).Append('|').Append(file.Descriptor.FullPath).Append('|')
                .Append(file.Descriptor.SizeBytes).Append('|')
                .Append(file.Descriptor.LastWriteUtc?.ToString("O", CultureInfo.InvariantCulture))
                .Append('|').Append(file.Descriptor.FileSystemIdentity).Append('\n');
        foreach (var c in changes)
            sb.Append(c.FileItemId).Append('|').Append(c.CalculatedTargetPath).Append('|')
                .Append(c.EffectiveTargetPath).Append('|').Append(c.State).Append('|')
                .Append(c.HasManualOverride).Append('\n');
        return Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(sb.ToString())));
    }
}
