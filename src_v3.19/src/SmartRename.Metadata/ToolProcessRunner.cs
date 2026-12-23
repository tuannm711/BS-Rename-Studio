using System.Diagnostics;
using System.Text;

namespace SmartRename.Metadata;

/// <summary>Runs trusted, explicitly configured command-line metadata readers without a shell.
/// Bounded output, linked timeout/cancellation, and process-tree termination.</summary>
public sealed class ToolProcessRunner
{
    public sealed record Output(int ExitCode, string Stdout, string Stderr);
    public async Task<Output> RunAsync(string executable, IEnumerable<string> args,
        TimeSpan timeout, CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(executable)) throw new ArgumentException("Tool executable is required.", nameof(executable));
        var psi = new ProcessStartInfo(executable)
        {
            UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true,
            CreateNoWindow = true, StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8
        };
        foreach (var arg in args) psi.ArgumentList.Add(arg);
        using var proc = new Process { StartInfo = psi };
        using var linked = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        linked.CancelAfter(timeout);
        if (!proc.Start()) throw new InvalidOperationException("Metadata tool did not start.");
        try
        {
            var stdout = ReadLimitedAsync(proc.StandardOutput, 2_000_000, linked.Token);
            var stderr = ReadLimitedAsync(proc.StandardError, 64_000, linked.Token);
            var wait = proc.WaitForExitAsync(linked.Token);
            await Task.WhenAll(stdout, stderr, wait).ConfigureAwait(false);
            return new Output(proc.ExitCode, await stdout.ConfigureAwait(false), await stderr.ConfigureAwait(false));
        }
        catch (OperationCanceledException) when (!cancellationToken.IsCancellationRequested)
        { throw new TimeoutException("Metadata reader exceeded its time limit."); }
        finally
        {
            if (!proc.HasExited)
            {
                try { proc.Kill(entireProcessTree: true); } catch (InvalidOperationException) { }
                catch (System.ComponentModel.Win32Exception) { }
            }
        }
    }

    private static async Task<string> ReadLimitedAsync(StreamReader reader, int maxCharacters, CancellationToken ct)
    {
        var buffer = new char[4096];
        var text = new StringBuilder();
        while (true)
        {
            var count = await reader.ReadAsync(buffer.AsMemory(), ct).ConfigureAwait(false);
            if (count == 0) return text.ToString();
            if (text.Length + count > maxCharacters) throw new InvalidDataException("Metadata reader output exceeded size limit.");
            text.Append(buffer, 0, count);
        }
    }
}
