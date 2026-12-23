using System.Windows;
using SmartRename.Domain;

namespace SmartRename.Desktop;

/// <summary>
/// Local-only presentation of a read-only review draft. Confirmation is deliberately
/// delegated to the application service; this window cannot authorize file writes.
/// </summary>
public partial class OperationReviewWindow : Window
{
    private readonly OperationReviewDraft _draft;
    private readonly bool _requiresStaging;

    public bool TemporaryStagingAcknowledged =>
        _requiresStaging && ConfirmStaging.IsChecked == true;

    public OperationReviewWindow(OperationReviewDraft draft)
    {
        _draft = draft ?? throw new ArgumentNullException(nameof(draft));
        InitializeComponent();
        _requiresStaging = draft.Rows.Any(r => r.RequiresTemporaryStaging);
        ProposedChanges.ItemsSource = draft.Rows;
        ReviewIssues.ItemsSource = draft.Issues;
        ConfirmStaging.Visibility = _requiresStaging ? Visibility.Visible : Visibility.Collapsed;
        ConfirmReview.IsEnabled = draft.IsReviewable;
        ConfirmStaging.IsEnabled = draft.IsReviewable;
        ReviewStatus.Text = draft.IsReviewable
            ? $"{draft.Rows.Length:N0} proposed changes. Review ALL paths before acknowledging."
            : "Review BLOCKED. Resolve the issues below, then generate a new preview.";
        ManifestLabel.Text = draft.IsReviewable
            ? $"Manifest SHA-256: {draft.ManifestDigest}"
            : "No valid manifest or approval is available.";
        ExpirationLabel.Text = draft.IsReviewable
            ? $"Expires at {draft.ExpiresAtUtc:yyyy-MM-dd HH:mm:ss} UTC. " +
              "The filesystem may change after this preview; it has not been locked."
            : "This review has blocking issues. Closing will not record anything.";
    }

    private void Consent_Changed(object sender, RoutedEventArgs e)
    {
        if (RecordButton is null) return;
        RecordButton.IsEnabled = _draft.IsReviewable && ConfirmReview.IsChecked == true &&
            (!_requiresStaging || ConfirmStaging.IsChecked == true) &&
            DateTimeOffset.UtcNow < _draft.ExpiresAtUtc;
    }

    private void Record_Click(object sender, RoutedEventArgs e)
    {
        // Service repeats consent and expiry validation, and records only journal evidence.
        if (ConfirmReview.IsChecked != true ||
            (_requiresStaging && ConfirmStaging.IsChecked != true) ||
            !_draft.IsReviewable || DateTimeOffset.UtcNow >= _draft.ExpiresAtUtc)
        {
            MessageBox.Show(this, "Review expired or consent is incomplete. Start a new review.",
                "Review cannot be recorded", MessageBoxButton.OK, MessageBoxImage.Warning);
            RecordButton.IsEnabled = false;
            return;
        }
        DialogResult = true;
    }

    private void Close_Click(object sender, RoutedEventArgs e) => DialogResult = false;
}
