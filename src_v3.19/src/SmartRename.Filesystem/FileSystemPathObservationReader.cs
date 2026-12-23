using SmartRename.Application;
using SmartRename.Domain;

namespace SmartRename.Filesystem;

/// <summary>Reads attributes only. Does not open file content or change disk state.</summary>
public sealed class FileSystemPathObservationReader : IPathObservationReader
{
    public ValueTask<PathObservation> ReadAsync(string absolutePath, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        try
        {
            var attributes = File.GetAttributes(absolutePath);
            var isDirectory = (attributes & FileAttributes.Directory) != 0;
            var isReparse = (attributes & FileAttributes.ReparsePoint) != 0;
            // Do not follow a reparse point to fetch further metadata.
            if (isReparse)
                return ValueTask.FromResult(new PathObservation(PathObservationStatus.Present,
                    IsDirectory: isDirectory, IsReparsePoint: true));
            var stamp = File.GetLastWriteTimeUtc(absolutePath);
            long? size = isDirectory ? null : new FileInfo(absolutePath).Length;
            return ValueTask.FromResult(new PathObservation(PathObservationStatus.Present,
                IsDirectory: isDirectory, SizeBytes: size, LastWriteUtc: new DateTimeOffset(stamp)));
        }
        catch (FileNotFoundException)
        { return ValueTask.FromResult(new PathObservation(PathObservationStatus.Missing)); }
        catch (DirectoryNotFoundException)
        { return ValueTask.FromResult(new PathObservation(PathObservationStatus.Missing)); }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException or
            System.Security.SecurityException or NotSupportedException or ArgumentException)
        {
            return ValueTask.FromResult(new PathObservation(PathObservationStatus.Unavailable,
                FailureKind: ex.GetType().Name));
        }
    }
}
