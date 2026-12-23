using System.Collections.Immutable;

namespace SmartRename.Domain;

/// <summary>
/// Diagnostic consistency ONLY. Consistent evidence is not an approved operation,
/// stable handle, reserved temporary name, filesystem transaction, or permission to execute.
/// </summary>
public sealed record ReadOnlyExecutionReadinessReport(
    Guid StagingIntentId,
    string PreviewDigest,
    string ScheduleDigest,
    string CandidateDigest,
    ImmutableArray<AppError> Issues,
    bool EvidenceConsistent)
{
    public bool CanExecuteFileMutation => false;
    public bool HasReservedPhysicalNames => false;
    public bool CanAutomaticallyRecover => false;
}
