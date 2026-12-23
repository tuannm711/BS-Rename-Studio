using System.Collections.Immutable;
using System.Security.Cryptography;
using System.Text;

namespace SmartRename.Domain;

/// <summary>Canonical digest shared by read-only stage planning and durable intent evidence.</summary>
public static class PhysicalStagingCandidateDigest
{
    public static string Calculate(string preview, string schedule,
        ImmutableArray<PhysicalStagingCandidate> candidates)
    {
        using var stream = new MemoryStream();
        using (var writer = new BinaryWriter(stream, Encoding.UTF8, leaveOpen: true))
        {
            writer.Write("SmartRename-StagingCandidates-v1");
            writer.Write(preview);
            writer.Write(schedule);
            writer.Write(candidates.Length);
            foreach (var c in candidates)
            {
                writer.Write(c.SlotId.ToByteArray());
                writer.Write(c.FileItemId.ToByteArray());
                writer.Write(c.SourcePath);
                writer.Write(c.ProposedTemporaryPath);
                writer.Write(c.ExpectedSourceIdentity);
                writer.Write(c.StageStepSequence);
                writer.Write(c.FinalizeStepSequence);
            }
        }
        return Convert.ToHexString(SHA256.HashData(stream.ToArray()));
    }
}
