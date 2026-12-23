using System.Collections.Generic;
using SmartRename.Application;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.ContractTests;

public sealed class M0InterfaceSafetyTests
{
    [Fact]
    public void FileScanner_ExposesStreamingAndCancellation()
    {
        var scan = typeof(IFileScanner).GetMethod(nameof(IFileScanner.EnumerateAsync));
        Assert.NotNull(scan);
        Assert.Equal(typeof(IAsyncEnumerable<FileEntry>), scan.ReturnType);
        Assert.Equal(typeof(CancellationToken), scan.GetParameters()[1].ParameterType);
    }

    [Fact]
    public void ExecutorAndRecovery_MustCarryCancellationTokens()
    {
        var execute = typeof(IOperationExecutor).GetMethod(nameof(IOperationExecutor.ExecuteAsync));
        var inspect = typeof(IRecoveryService).GetMethod(nameof(IRecoveryService.InspectAsync));
        var apply = typeof(IRecoveryService).GetMethod(nameof(IRecoveryService.ApplyAsync));
        Assert.NotNull(execute);
        Assert.NotNull(inspect);
        Assert.NotNull(apply);
        Assert.Equal(typeof(CancellationToken), execute.GetParameters()[1].ParameterType);
        Assert.Equal(typeof(CancellationToken), inspect.GetParameters()[1].ParameterType);
        Assert.Equal(typeof(CancellationToken), apply.GetParameters()[1].ParameterType);
        Assert.Equal(typeof(ApprovedRecoveryPlan), apply.GetParameters()[0].ParameterType);
    }

    [Fact]
    public void MetadataProvider_ExposesReadOnlyAndCancellationContract()
    {
        var provider = typeof(IMetadataProvider);
        var reader = provider.GetMethod(nameof(IMetadataProvider.ReadAsync));
        Assert.NotNull(reader);
        Assert.Equal(typeof(Task<MetadataReadResult>), reader.ReturnType);
        Assert.Equal(typeof(CancellationToken), reader.GetParameters()[2].ParameterType);
        Assert.DoesNotContain(provider.GetMethods(), method =>
            method.Name.StartsWith("Write", StringComparison.OrdinalIgnoreCase) ||
            method.Name.StartsWith("Set", StringComparison.OrdinalIgnoreCase));
    }
}
