using Microsoft.Windows.Storage.Pickers;

namespace KiPass;

/// The system file dialogs.
internal static class Pick
{
    static Microsoft.UI.WindowId Id => MainWindow.Current!.AppWindow.Id;

    public static async Task<string?> Open(params string[] extensions)
    {
        var p = new FileOpenPicker(Id);
        foreach (var e in extensions) p.FileTypeFilter.Add(e);
        return (await p.PickSingleFileAsync())?.Path;
    }

    public static async Task<string?> Save(string name, string extension, string kind)
    {
        var p = new FileSavePicker(Id) { SuggestedFileName = name, DefaultFileExtension = extension };
        p.FileTypeChoices.Add(kind, [extension]);
        return (await p.PickSaveFileAsync())?.Path;
    }

    public static async Task<string?> Folder() => (await new FolderPicker(Id).PickSingleFolderAsync())?.Path;
}
