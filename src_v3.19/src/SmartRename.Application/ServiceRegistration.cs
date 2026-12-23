using Microsoft.Extensions.DependencyInjection;

namespace SmartRename.Application;

public static class ServiceRegistration
{
    /// <summary>
    /// Registers only REAL M0 services. Scanner, metadata, preview and executor
    /// deliberately have no fake registrations until their milestones are implemented.
    /// Composition root will validate required dependencies per enabled feature.
    /// </summary>
    public static IServiceCollection AddSmartRenameApplication(this IServiceCollection services)
    {
        ArgumentNullException.ThrowIfNull(services);
        services.AddSingleton<IClock, SystemClock>();
        return services;
    }
}

internal sealed class SystemClock : IClock
{
    public DateTimeOffset UtcNow => DateTimeOffset.UtcNow;
}
