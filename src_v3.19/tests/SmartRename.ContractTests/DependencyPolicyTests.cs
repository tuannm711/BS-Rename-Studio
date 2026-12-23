using System.Xml.Linq;
using Xunit;

namespace SmartRename.ContractTests;

public sealed class DependencyPolicyTests
{
    [Fact]
    public void ProductionProjectReferences_HaveNoCycles_AndStayInAllowedLayers()
    {
        DirectoryInfo? dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null && !File.Exists(Path.Combine(dir.FullName, "SmartRenameStudio.slnx")))
            dir = dir.Parent;
        Assert.NotNull(dir);

        var projects = Directory.EnumerateFiles(Path.Combine(dir.FullName, "src"), "*.csproj", SearchOption.AllDirectories)
            .ToDictionary(p => Path.GetFileNameWithoutExtension(p), p => p);
        var graph = new Dictionary<string, string[]>();
        foreach (var (name, path) in projects)
        {
            var xdoc = XDocument.Load(path);
            graph[name] = xdoc.Descendants("ProjectReference")
                .Select(e => Path.GetFileNameWithoutExtension((string?)e.Attribute("Include") ?? string.Empty))
                .ToArray();
            Assert.All(graph[name], target => Assert.True(projects.ContainsKey(target), $"Missing reference {target}"));
        }
        Assert.Empty(graph["SmartRename.Domain"]);
        Assert.Equal(new[] { "SmartRename.Domain" }, graph["SmartRename.Application"]);
        Assert.DoesNotContain(graph["SmartRename.Desktop"], p => p.StartsWith("SmartRename.Metadata.", StringComparison.Ordinal));
        var visited = new HashSet<string>();
        var active = new HashSet<string>();
        void Visit(string name)
        {
            Assert.True(active.Add(name), $"Cycle at {name}");
            if (visited.Add(name))
                foreach (string dep in graph[name]) Visit(dep);
            active.Remove(name);
        }
        foreach (string name in graph.Keys) if (!visited.Contains(name)) Visit(name);
    }
}
