using System.Collections.Immutable;
using System.Runtime.CompilerServices;
using SmartRename.Application;
using SmartRename.Domain;
using SmartRename.Filesystem;
using SmartRename.Persistence;
using SmartRename.Windows;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class M5ScanIdentityTests
{
    private static readonly DateTimeOffset Stamp = new(2026, 10, 31, 8, 0, 0, TimeSpan.Zero);
    private static readonly string PathA = Path.GetFullPath(Path.Combine(Path.GetTempPath(), "srs-identity-A.txt"));
    private static readonly WindowsFileIdentity Id = new(0x42, "00000000000000000000000000ABCDEF");
    private static FileEntry Entry(bool reparse = false) => new(new FileDescriptor(Guid.NewGuid(),
        PathA, false, 12, Stamp, "stale-from-untrusted-inner-scanner"),
        Path.GetDirectoryName(PathA)!, Path.GetFileName(PathA), reparse);
    private static WindowsIdentityObservation Observed(WindowsFileIdentity? id = null) => new(
        WindowsIdentityStatus.Present, id ?? Id, false, false, 12, Stamp);

    [Fact]
    public async Task StableWindowsIdentity_IsCapturedAndPreservedByWorkspaceJson()
    {
        var entry = Entry();
        var scanner = new WindowsIdentityCapturingScanner(new InMemoryScanner(entry),
            new FakeIdentityReader(Observed(), Observed()));
        var observed = await ReadOne(scanner);
        Assert.Equal(Id.StableDisplay, observed.Descriptor.FileSystemIdentity);
        var json = System.Text.Json.JsonSerializer.Serialize(observed);
        Assert.Equal(Id.StableDisplay,
            System.Text.Json.JsonSerializer.Deserialize<FileEntry>(json)!.Descriptor.FileSystemIdentity);
        Assert.Equal("stale-from-untrusted-inner-scanner", entry.Descriptor.FileSystemIdentity);
    }

    [Fact]
    public async Task ChangedIdBetweenTwoHandleReads_LeavesNoVerifiedBaseline()
    {
        var scanner = new WindowsIdentityCapturingScanner(new InMemoryScanner(Entry()),
            new FakeIdentityReader(Observed(), Observed(new WindowsFileIdentity(0x42,
                "00000000000000000000000000001234"))));
        Assert.Null((await ReadOne(scanner)).Descriptor.FileSystemIdentity);
    }

    [Theory]
    [InlineData(true, false)]
    [InlineData(false, true)]
    public async Task ReparseOrUnavailable_LeavesNoVerifiedBaseline(bool isReparse, bool unsupported)
    {
        var fake = new FakeIdentityReader(unsupported
            ? new WindowsIdentityObservation(WindowsIdentityStatus.Unsupported) : Observed(), Observed());
        var scanner = new WindowsIdentityCapturingScanner(new InMemoryScanner(Entry(isReparse)), fake);
        Assert.Null((await ReadOne(scanner)).Descriptor.FileSystemIdentity);
        Assert.Equal(isReparse ? 0 : 1, fake.ReadCount);
    }

    [Fact]
    public async Task ChangedFileProperties_LeavesNoVerifiedBaseline()
    {
        var scanner = new WindowsIdentityCapturingScanner(new InMemoryScanner(Entry()),
            new FakeIdentityReader(Observed() with { SizeBytes = 99 }));
        Assert.Null((await ReadOne(scanner)).Descriptor.FileSystemIdentity);
    }

    [Fact]
    public async Task Cancellation_IsNotSwallowed()
    {
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        var scanner = new WindowsIdentityCapturingScanner(new InMemoryScanner(Entry()),
            new FakeIdentityReader(Observed()));
        await Assert.ThrowsAnyAsync<OperationCanceledException>(async () =>
        {
            await foreach (var _ in scanner.EnumerateAsync(new ScanOptions(
                ImmutableArray.Create(PathA), false), cts.Token)) { }
        });
    }

    [Fact]
    public void NativeStandardInfo_HasWin32BooleanByteLayout()
    {
        var standardInfo = typeof(WindowsHandleIdentityReader).GetNestedType(
            "NativeFileStandardInfo", System.Reflection.BindingFlags.NonPublic);
        Assert.NotNull(standardInfo);
        Assert.Equal(24, System.Runtime.InteropServices.Marshal.SizeOf(standardInfo));
    }

    [Fact]
    public async Task NativeCaptureOnWindows_IntegratesWithSafeScanner()
    {
        if (!OperatingSystem.IsWindows()) return;
        var folder = Path.Combine(Path.GetTempPath(), "srs-scan-id-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(folder);
        try
        {
            var file = Path.Combine(folder, "sample.txt");
            await System.IO.File.WriteAllTextAsync(file, "example");
            var scanner = new WindowsIdentityCapturingScanner(new SafeFileScanner(),
                new WindowsHandleIdentityReader());
            var items = new List<FileEntry>();
            await foreach (var entry in scanner.EnumerateAsync(new ScanOptions(
                ImmutableArray.Create(file), false), default)) items.Add(entry);
            Assert.Single(items);
            var id = await new WindowsHandleIdentityReader().ObserveAsync(file, default);
            Assert.Equal(WindowsIdentityStatus.Present, id.Status);
            Assert.Equal(id.Identity!.StableDisplay, items[0].Descriptor.FileSystemIdentity);
        }
        finally { Directory.Delete(folder, true); }
    }

    private static async Task<FileEntry> ReadOne(IFileScanner scanner)
    {
        var files = new List<FileEntry>();
        await foreach (var entry in scanner.EnumerateAsync(new ScanOptions(
            ImmutableArray.Create(PathA), false), default)) files.Add(entry);
        return Assert.Single(files);
    }

    private sealed class InMemoryScanner(FileEntry file) : IFileScanner
    {
        public async IAsyncEnumerable<FileEntry> EnumerateAsync(ScanOptions options,
            [EnumeratorCancellation] CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            yield return file;
            await Task.CompletedTask;
        }
    }

    private sealed class FakeIdentityReader(params WindowsIdentityObservation[] observations) : IWindowsFileIdentityReader
    {
        public int ReadCount { get; private set; }
        public ValueTask<WindowsIdentityObservation> ObserveAsync(string path, CancellationToken ct)
        {
            ct.ThrowIfCancellationRequested();
            var ix = Math.Min(ReadCount++, observations.Length - 1);
            return ValueTask.FromResult(observations[ix]);
        }
    }
}
