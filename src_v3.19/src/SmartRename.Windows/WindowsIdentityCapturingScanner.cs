using System.Runtime.CompilerServices;
using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Windows;

/// <summary>
/// Enriches a read-only Workspace scan with the Windows file ID observed from a
/// transient, read-attributes-only handle. All files remain indexable even when
/// the filesystem does not support this observation; null means NOT VERIFIED.
/// Neither this field nor a later read-only audit authorizes file mutation.
/// </summary>
public sealed class WindowsIdentityCapturingScanner : IFileScanner
{
    private readonly IFileScanner _inner;
    private readonly IWindowsFileIdentityReader _reader;

    public WindowsIdentityCapturingScanner(IFileScanner inner, IWindowsFileIdentityReader reader)
    {
        _inner = inner ?? throw new ArgumentNullException(nameof(inner));
        _reader = reader ?? throw new ArgumentNullException(nameof(reader));
    }

    public async IAsyncEnumerable<FileEntry> EnumerateAsync(ScanOptions options,
        [EnumeratorCancellation] CancellationToken cancellationToken)
    {
        await foreach (var entry in _inner.EnumerateAsync(options, cancellationToken)
            .WithCancellation(cancellationToken).ConfigureAwait(false))
        {
            cancellationToken.ThrowIfCancellationRequested();
            // Never preserve an unverified ID supplied by another scanner.
            var descriptor = entry.Descriptor with { FileSystemIdentity = null };
            if (!entry.IsReparsePoint)
            {
                // Double observations reduce transient scan races, but do not
                // establish a lock; every later operation must re-open and verify.
                var first = await _reader.ObserveAsync(descriptor.FullPath, cancellationToken)
                    .ConfigureAwait(false);
                if (Consistent(descriptor, first))
                {
                    var second = await _reader.ObserveAsync(descriptor.FullPath, cancellationToken)
                        .ConfigureAwait(false);
                    if (Consistent(descriptor, second) && Same(first, second))
                        descriptor = descriptor with { FileSystemIdentity = first.Identity!.StableDisplay };
                }
            }
            yield return entry with { Descriptor = descriptor };
        }
    }

    private static bool Consistent(FileDescriptor descriptor, WindowsIdentityObservation observed) =>
        observed.Status == WindowsIdentityStatus.Present && observed.Identity is not null &&
        observed.Identity.FileId128Hex.Length == 32 &&
        observed.Identity.FileId128Hex.Any(c => c != '0') &&
        !observed.IsReparsePoint && observed.IsDirectory == descriptor.IsDirectory &&
        (!descriptor.SizeBytes.HasValue || descriptor.SizeBytes == observed.SizeBytes) &&
        (!descriptor.LastWriteUtc.HasValue || descriptor.LastWriteUtc == observed.LastWriteUtc);

    private static bool Same(WindowsIdentityObservation first, WindowsIdentityObservation second) =>
        first.Identity == second.Identity && first.Status == second.Status &&
        first.IsDirectory == second.IsDirectory && first.IsReparsePoint == second.IsReparsePoint &&
        first.SizeBytes == second.SizeBytes && first.LastWriteUtc == second.LastWriteUtc;
}
