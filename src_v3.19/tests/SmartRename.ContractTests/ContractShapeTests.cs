using SmartRename.Application;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.ContractTests;

public sealed class ContractShapeTests
{
    [Fact]
    public void ExecutionContract_RequiresExplicitlyApprovedPlan()
    {
        var method = typeof(IOperationExecutor).GetMethod(nameof(IOperationExecutor.ExecuteAsync));
        Assert.NotNull(method);
        Assert.Equal(typeof(ApprovedOperationPlan), method.GetParameters()[0].ParameterType);
        Assert.Equal(typeof(Task<OperationResult>), method.ReturnType);
    }

    [Fact]
    public void MetadataProviderContract_IsReadOnly()
    {
        var names = typeof(IMetadataProvider).GetMethods().Select(m => m.Name).ToArray();
        Assert.Contains(nameof(IMetadataProvider.ReadAsync), names);
        Assert.DoesNotContain(names, n => n.StartsWith("Write", StringComparison.Ordinal));
    }

    [Fact]
    public void Preview_UsesWorkspaceSnapshotContract()
    {
        var method = typeof(IPreviewService).GetMethod(nameof(IPreviewService.PreviewAsync));
        Assert.NotNull(method);
        Assert.Equal(typeof(WorkspaceSnapshot), method.GetParameters()[0].ParameterType);
    }
}
