using System.Text.Json;
using SmartRename.Domain;
using Xunit;

namespace SmartRename.UnitTests;

public sealed class ErrorTaxonomyTests
{
    [Fact]
    public void StructuredError_PreservesCodeLocationAndRemediation()
    {
        var error = new AppError(ErrorCodes.MappingAmbiguous, ErrorSeverity.Blocking,
            "More than one file matches this key.", new ErrorLocation("mapping", SourceRow: 17),
            "Choose an exact relative path.");
        var copy = JsonSerializer.Deserialize<AppError>(JsonSerializer.Serialize(error));

        Assert.NotNull(copy);
        Assert.Equal(ErrorCodes.MappingAmbiguous, copy.Code);
        Assert.Equal(17, copy.Location.SourceRow);
        Assert.Equal(ErrorSeverity.Blocking, copy.Severity);
        Assert.Contains("relative path", copy.Remediation);
    }

    [Theory]
    [InlineData("")]
    [InlineData(" ")]
    public void ErrorCode_CannotBeBlank(string invalidCode)
    {
        Assert.Throws<ArgumentException>(() =>
            new AppError(invalidCode, ErrorSeverity.Blocking, "An error", new ErrorLocation("rule"), "Fix it"));
    }
}
