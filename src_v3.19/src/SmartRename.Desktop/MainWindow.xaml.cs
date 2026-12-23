using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;
using SmartRename.Desktop.ViewModels;
using SmartRename.Domain;
using SmartRename.Windows;

namespace SmartRename.Desktop;

public partial class MainWindow : Window
{
    private readonly WorkspaceViewModel _viewModel;

    public MainWindow()
    {
        InitializeComponent();
        var metadata = WindowsWorkspaceComposition.CreateMetadata();
        _viewModel = new WorkspaceViewModel(WindowsWorkspaceComposition.CreateDefault(),
            WindowsWorkspaceComposition.CreatePreview(metadata), metadata,
            WindowsWorkspaceComposition.CreateRuleCompiler(), WindowsWorkspaceComposition.GetTemplateTokenKeys(),
            WindowsWorkspaceComposition.CreateTableImporter(), WindowsWorkspaceComposition.CreateTableMapper(),
            WindowsWorkspaceComposition.CreateTableExporter(),
            WindowsWorkspaceComposition.CreateManualTableMapper(),
            WindowsWorkspaceComposition.CreateTableTemplateService(),
            WindowsWorkspaceComposition.CreateTableSheetCatalog(),
            WindowsWorkspaceComposition.CreateReadOnlyReview());
        DataContext = _viewModel;
    }

    private async void Window_Loaded(object sender, RoutedEventArgs e) => await _viewModel.InitializeAsync();

    private async void AddFolder_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFolderDialog { Title = "Choose a folder to index (read-only)" };
        if (dialog.ShowDialog(this) == true)
            await _viewModel.ImportAsync(new[] { dialog.FolderName });
    }

    private async void AddFiles_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog { Title = "Choose files to index (read-only)", Multiselect = true, CheckFileExists = true };
        if (dialog.ShowDialog(this) == true)
            await _viewModel.ImportAsync(dialog.FileNames);
    }

    private async void WorkspaceCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_viewModel is null || _viewModel.IsBusy) return;
        if (WorkspaceCombo.SelectedItem is WorkspaceSummary summary)
            await _viewModel.OpenWorkspaceAsync(summary);
    }
    private async void Rescan_Click(object sender, RoutedEventArgs e) => await _viewModel.RescanAsync();
    private async void Filter_Click(object sender, RoutedEventArgs e) => await _viewModel.ApplyFilterAsync();
    private async void Previous_Click(object sender, RoutedEventArgs e) => await _viewModel.MovePageAsync(-1);
    private async void Next_Click(object sender, RoutedEventArgs e) => await _viewModel.MovePageAsync(1);
    private async void PreviewQuick_Click(object sender, RoutedEventArgs e) => await _viewModel.PreviewQuickReplaceAsync();
    private void AdvancedAdd_Click(object sender, RoutedEventArgs e) => _viewModel.AddRule();
    private void AdvancedDuplicate_Click(object sender, RoutedEventArgs e) => _viewModel.DuplicateRule();
    private void AdvancedRemove_Click(object sender, RoutedEventArgs e) => _viewModel.RemoveRule();
    private void AdvancedUp_Click(object sender, RoutedEventArgs e) => _viewModel.MoveRule(-1);
    private void AdvancedDown_Click(object sender, RoutedEventArgs e) => _viewModel.MoveRule(1);
    private async void PreviewAdvanced_Click(object sender, RoutedEventArgs e) => await _viewModel.PreviewAdvancedAsync();
    private async void InspectMetadata_Click(object sender, RoutedEventArgs e) => await _viewModel.InspectSelectedMetadataAsync();
    private void BuilderInsertToken_Click(object sender, RoutedEventArgs e) => _viewModel.InsertBuilderToken();
    private void BuilderValidate_Click(object sender, RoutedEventArgs e) => _viewModel.ValidateBuilder();
    private void BuilderAddRule_Click(object sender, RoutedEventArgs e)
    {
        if (_viewModel.AddBuilderToAdvanced()) MainTabs.SelectedItem = AdvancedRenameTab;
    }
    private async void BuilderPreview_Click(object sender, RoutedEventArgs e) => await _viewModel.PreviewBuilderAsync();
    private void BuilderPhoto_Click(object sender, RoutedEventArgs e) => _viewModel.UseBuilderPreset("photo");
    private void BuilderAudio_Click(object sender, RoutedEventArgs e) => _viewModel.UseBuilderPreset("audio");
    private void BuilderDocument_Click(object sender, RoutedEventArgs e) => _viewModel.UseBuilderPreset("document");
    private async void MappingImport_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog { Title = "Import CSV or XLSX for read-only mapping",
            Filter = "Tables (*.csv;*.xlsx;*.xlsm)|*.csv;*.xlsx;*.xlsm|All files (*.*)|*.*" };
        if (dialog.ShowDialog(this) == true) await _viewModel.SelectTableSourceAsync(dialog.FileName);
    }
    private async void MappingImportSelected_Click(object sender, RoutedEventArgs e) =>
        await _viewModel.ImportSelectedTableAsync();
    private async void MappingResolve_Click(object sender, RoutedEventArgs e) => await _viewModel.ResolveTableMappingAsync();
    private async void MappingExport_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new SaveFileDialog { Title = "Export safe mapping report", Filter = "CSV (*.csv)|*.csv|Excel Workbook (*.xlsx)|*.xlsx",
            FileName = "SmartRename_mapping_report.csv", OverwritePrompt = false };
        if (dialog.ShowDialog(this) == true) await _viewModel.ExportTableMappingAsync(dialog.FileName);
    }
    private async void MappingManual_Click(object sender, RoutedEventArgs e) =>
        await _viewModel.ApplyManualMappingAsync();
    private async void MappingTemplate_Click(object sender, RoutedEventArgs e) =>
        await _viewModel.PreviewTableTemplateAsync();
    private async void Review_Click(object sender, RoutedEventArgs e)
    {
        var draft = await _viewModel.PrepareReadOnlyReviewAsync();
        if (draft is null) return;
        var dialog = new OperationReviewWindow(draft) { Owner = this };
        if (dialog.ShowDialog() != true) return; // closing/declining never writes to the journal
        var result = await _viewModel.AcknowledgeReadOnlyReviewAsync(draft,
            dialog.TemporaryStagingAcknowledged);
        if (result?.Status == ReviewAcknowledgementStatus.Recorded)
            MessageBox.Show(this,
                "Review acknowledgement was recorded in the local operation journal. " +
                "No files were renamed and no execution permission was issued.",
                "Read-only acknowledgement", MessageBoxButton.OK, MessageBoxImage.Information);
        else
            MessageBox.Show(this, "No acknowledgement was recorded. " +
                "The review may have expired or become invalid; recreate the preview.",
                "Review not recorded", MessageBoxButton.OK, MessageBoxImage.Warning);
    }
    private void Cancel_Click(object sender, RoutedEventArgs e) => _viewModel.Cancel();

    private void Window_DragOver(object sender, DragEventArgs e)
    {
        e.Effects = !_viewModel.IsBusy && e.Data.GetDataPresent(DataFormats.FileDrop)
            ? DragDropEffects.Copy : DragDropEffects.None;
        e.Handled = true;
    }

    private async void Window_Drop(object sender, DragEventArgs e)
    {
        if (_viewModel.IsBusy || !e.Data.GetDataPresent(DataFormats.FileDrop)) return;
        if (e.Data.GetData(DataFormats.FileDrop) is string[] paths)
            await _viewModel.ImportAsync(paths);
    }
}
