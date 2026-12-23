using SmartRename.Application;
using SmartRename.Domain;
namespace SmartRename.Metadata;

/// <summary>Advertises explicit canonical capabilities so missing and unsupported are never conflated.</summary>
public interface IMetadataKeyProvider : IMetadataProvider
{
    IReadOnlySet<string> SupportedKeys { get; }
    bool Supports(FileDescriptor file, string canonicalKey) => SupportedKeys.Contains(canonicalKey);
}
