using Windows.ApplicationModel.DataTransfer;

namespace KiPass;

/// Copies a value; a secret one stays out of the clipboard history and is removed after 30 seconds.
internal static class Pasteboard
{
    static Microsoft.UI.Dispatching.DispatcherQueueTimer? timer; // a timer held only by a local is collected
    static string? last;

    public static void Copy(string text, bool secret)
    {
        var p = new DataPackage();
        p.SetText(text);
        if (secret) Clipboard.SetContentWithOptions(p, new ClipboardContentOptions { IsAllowedInHistory = false, IsRoamable = false });
        else Clipboard.SetContent(p);
        AppModel.I.Say(L.T(secret ? "copied_password" : "copied"));
        if (!secret) return;
        last = text;
        timer ??= Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread().CreateTimer();
        timer.Stop();
        timer.Interval = TimeSpan.FromSeconds(30);
        timer.IsRepeating = false;
        timer.Tick -= Clear;
        timer.Tick += Clear;
        timer.Start();
    }

    static async void Clear(Microsoft.UI.Dispatching.DispatcherQueueTimer t, object a)
    {
        try
        {
            // Only what this app put there: something copied since stays.
            var view = Clipboard.GetContent();
            if (last != null && view.Contains(StandardDataFormats.Text) && await view.GetTextAsync() == last) Clipboard.Clear();
        }
        catch { }
        last = null;
    }
}
