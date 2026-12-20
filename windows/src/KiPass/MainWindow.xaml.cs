using KiPass.Views;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace KiPass;

public sealed partial class MainWindow : Window
{
    internal static MainWindow? Current { get; private set; }
    readonly AppModel model = AppModel.I;
    MainView? main;
    DateTime? minimizedAt;
    bool quitting;
    Microsoft.UI.Dispatching.DispatcherQueueTimer? clock, notice; // timers held only by a local are collected

    public MainWindow()
    {
        Current = this;
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.ico"));
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1200, 800));
        ApplyTheme();
        ShowUnlock();
        model.Notice += Say;
        // Any key or mouse movement counts as use, for the idle lock.
        Root.AddHandler(UIElement.PointerMovedEvent, new Microsoft.UI.Xaml.Input.PointerEventHandler((_, _) => model.Touch()), true);
        Root.AddHandler(UIElement.KeyDownEvent, new Microsoft.UI.Xaml.Input.KeyEventHandler((_, _) => model.Touch()), true);
        Root.AddHandler(UIElement.PointerPressedEvent, new Microsoft.UI.Xaml.Input.PointerEventHandler((_, _) => model.Touch()), true);
        AppWindow.Changed += (_, _) =>
        {
            // Minimising changes the presenter's state, not the presenter; a window hidden to the tray keeps its time.
            var min = AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized };
            if (min) minimizedAt ??= DateTime.UtcNow;
            else if (AppWindow.IsVisible) minimizedAt = null;
        };
        Tray.Attach(this);
        if (Prefs.TrayOnClose && !App.TestRun) Tray.Add();
        // Closing hides the window to the tray; Quit in the tray menu ends the program.
        AppWindow.Closing += (_, a) =>
        {
            if (quitting || !Prefs.TrayOnClose || App.TestRun) return;
            a.Cancel = true;
            HideToTray();
        };
        model.Locked += () => DispatcherQueue.TryEnqueue(ShowUnlock);
        clock = DispatcherQueue.CreateTimer();
        clock.Interval = TimeSpan.FromSeconds(1);
        clock.Tick += (_, _) => CheckLock();
        clock.Start();
        _ = Updates.CheckDaily();
    }

    /// A hidden window counts as a minimised one for the lock timers.
    public void HideToTray()
    {
        minimizedAt = DateTime.UtcNow;
        AppWindow.Hide();
    }

    public void ShowFromTray()
    {
        minimizedAt = null;
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } p) p.Restore();
        Activate();
    }

    public async void Quit()
    {
        // Open edits would be lost: ask first, as the Edit view does.
        if (main?.Editing == true)
        {
            ShowFromTray();
            if (!await Ui.Ask(L.T("discard_changes"), null, L.T("tray_quit"), accent: false)) return;
        }
        quitting = true;
        Tray.Remove();
        Application.Current.Exit();
    }

    public nint Hwnd => Microsoft.UI.Win32Interop.GetWindowFromWindowId(AppWindow.Id);

    void CheckLock()
    {
        if (!model.Unlocked || model.Saving) return;
        var away = minimizedAt != null && Prefs.LockOnMinimize && (DateTime.UtcNow - minimizedAt.Value).TotalSeconds >= Prefs.LockDelay;
        var idle = Prefs.LockIdle > 0 && model.IdleSeconds >= Prefs.LockIdle;
        if (away || idle) model.Lock();
    }

    void Say(string text)
    {
        if (text == "") return;
        Bar.Message = text;
        Bar.Severity = InfoBarSeverity.Informational;
        Bar.IsOpen = true;
        notice ??= DispatcherQueue.CreateTimer();
        notice.Stop();
        notice.Interval = TimeSpan.FromSeconds(3);
        notice.IsRepeating = false;
        notice.Tick -= HideNotice;
        notice.Tick += HideNotice;
        notice.Start();
    }

    void HideNotice(Microsoft.UI.Dispatching.DispatcherQueueTimer t, object a) => Bar.IsOpen = false;

    public void ShowUnlock()
    {
        main = null;
        Host.Content = new UnlockView();
    }

    /// The database is open: shows it, then offers the quick unlock after a first unlock with the master password.
    public async void Opened(bool withPassword, string? typed)
    {
        if (Host.Content is not MainView) Host.Content = main = new MainView();
        if (!withPassword || !Prefs.QuickUnlock || App.TestRun) return;
        await Dialogs.Enroll();
    }

    internal MainView? Main => main;

    /// The theme from the settings: as the system, light or dark.
    public void ApplyTheme()
    {
        var theme = Prefs.Theme switch { "light" => ElementTheme.Light, "dark" => ElementTheme.Dark, _ => ElementTheme.Default };
        Root.RequestedTheme = theme;
        AppWindow.TitleBar.PreferredTheme = Prefs.Theme switch { "light" => TitleBarTheme.Light, "dark" => TitleBarTheme.Dark, _ => TitleBarTheme.UseDefaultAppMode };
        Ui.Dark = theme == ElementTheme.Dark || (theme == ElementTheme.Default && new Windows.UI.ViewManagement.UISettings().GetColorValue(Windows.UI.ViewManagement.UIColorType.Background).R < 128);
        main?.Refresh();
    }

    // Test runs

    /// `--shots <dir>`: the window maximised, every page saved as PNG in the light and the dark theme.
    public async Task<string> Shots(string dir, string demo)
    {
        Directory.CreateDirectory(dir);
        (AppWindow.Presenter as OverlappedPresenter)?.Maximize();
        async Task Save(string name)
        {
            await Task.Delay(900);
            var bmp = new Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap();
            await bmp.RenderAsync(Root);
            var pixels = await bmp.GetPixelsAsync();
            using var stream = new Windows.Storage.Streams.InMemoryRandomAccessStream();
            var enc = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId, stream);
            enc.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Premultiplied,
                (uint)bmp.PixelWidth, (uint)bmp.PixelHeight, 96, 96, System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions.ToArray(pixels));
            await enc.FlushAsync();
            var bytes = new byte[stream.Size];
            using (var reader = new Windows.Storage.Streams.DataReader(stream.GetInputStreamAt(0)))
            {
                await reader.LoadAsync((uint)stream.Size);
                reader.ReadBytes(bytes);
            }
            File.WriteAllBytes(Path.Combine(dir, name + ".png"), bytes);
        }
        foreach (var theme in new[] { "light", "dark" })
        {
            Prefs.Theme = theme;
            ApplyTheme();
            // Mica is not in a RenderTargetBitmap: a solid window colour stands in for it on the shots.
            Root.Background = new SolidColorBrush(Ui.Dark ? Windows.UI.Color.FromArgb(255, 32, 32, 32) : Windows.UI.Color.FromArgb(255, 243, 243, 243));
            model.Lock();
            model.Choose("", "");
            ShowUnlock();
            await Save($"1-welcome-{theme}");
            model.Choose(demo, "");
            ShowUnlock();
            await Save($"2-unlock-{theme}");
            var problem = await model.Open(Demo.Password);
            if (problem != null) return "fail open " + problem;
            Opened(false, null);
            var view = main!;
            await Task.Delay(500);
            await Save($"3-all-{theme}");
            // A second database next to the first; the first stays open.
            model.Choose(Demo.Second(Path.GetDirectoryName(demo)!), "");
            problem = await model.Open(Demo.Password);
            if (problem != null) return "fail open second " + problem;
            await Save($"11-second-{theme}");
            model.Switch(model.Sessions[0]);
            await Task.Delay(300);
            view.ShowEntry(model.Root!.AllEntries().First(e => e.Title == "Example Mail"));
            await Save($"4-entry-{theme}");
            view.ShowEntry(model.Root!.AllEntries().First(e => e.Totp));
            view.GoSpecial(Special.Codes);
            await Save($"5-codes-{theme}");
            view.GoSpecial(Special.Expired);
            await Save($"6-expired-{theme}");
            view.GoSpecial(Special.Bin);
            await Save($"7-bin-{theme}");
            view.GoGroup(model.Root!.Groups.First(g => g.Name == "Shopping"));
            await Save($"8-group-{theme}");
            view.ShowEntry(model.Root!.AllEntries().First(e => e.Title == "Example Mail"));
            view.GoGroup(null);
            view.Edit(model.Root!.AllEntries().First(e => e.Title == "Example Mail"));
            await Save($"9-edit-{theme}");
            view.CloseEdit();
            view.GoSettings();
            await Save($"10-settings-{theme}");
            model.Lock();
        }
        Prefs.Theme = "system";
        return $"ok {Directory.GetFiles(dir, "*.png").Length} shots";
    }

    /// `--uitest <file>`: opens the demo database and visits every page, reporting what failed.
    public async Task<string> TestPages(string demo)
    {
        var failed = new List<string>();
        async Task Step(string name, Action act)
        {
            try { act(); await Task.Delay(400); }
            catch (Exception e) { failed.Add($"{name}: {e.Message}"); }
        }
        model.Choose(demo, "");
        var problem = await model.Open(Demo.Password);
        if (problem != null) return "fail open " + problem;
        Opened(false, null);
        var view = main!;
        var mail = model.Root!.AllEntries().First(e => e.Title == "Example Mail");
        await Task.Delay(600);
        if (view.RowGaps() is var gaps && gaps != 0) failed.Add($"list row has {gaps} points that do not hit the row");
        await Step("entry", () => view.ShowEntry(mail));
        foreach (var s in new[] { Special.Codes, Special.Expired, Special.Bin }) await Step(s.ToString(), () => view.GoSpecial(s));
        await Step("group", () => view.GoGroup(model.Root!.Groups.First()));
        await Step("edit", () => view.Edit(mail));
        await Step("settings", () => view.GoSettings());
        // Dialogs open and close without a person: each is shown, left open for a moment, then hidden.
        async Task Dialog(string name, Func<Task> open)
        {
            try
            {
                var shown = open();
                await Task.Delay(700);
                foreach (var popup in Microsoft.UI.Xaml.Media.VisualTreeHelper.GetOpenPopupsForXamlRoot(Root.XamlRoot))
                    if (popup.Child is ContentDialog d) d.Hide();
                await shown;
            }
            catch (Exception e) { failed.Add($"{name}: {e.Message}"); }
        }
        var root = model.Root!;
        await Dialog("generator", () => Dialogs.Generate());
        await Dialog("icons", () => Dialogs.PickIcon(new IconRef(0, null)));
        await Dialog("groups", () => Dialogs.ChooseGroups(root, []));
        await Dialog("group", () => Dialogs.ChooseGroup(root, "x"));
        await Dialog("pin", () => Dialogs.OfferPin(true));
        await Dialog("new database", () => Dialogs.NewDatabase());
        await Dialog("agents code", () => Dialogs.AgentsCreated("code-for-the-test", @"C:\Users\Test User\agents.kdbx"));
        await Dialog("pin ask", () => Dialogs.AskPin());

        // Two databases: the second opens next to the first, each keeps its own place, lock closes both.
        await Step("select", () => view.ShowEntry(mail));
        model.Choose(Demo.Second(Path.GetDirectoryName(demo)!), "");
        problem = await model.Open(Demo.Password);
        if (problem != null) failed.Add("open second: " + problem);
        await Task.Delay(400);
        if (model.Sessions.Count != 2 || model.Root!.AllEntries().All(e => e.Title != "Demo Hotel")) failed.Add("second database is not on screen");
        if (view.CurrentEntryId != null) failed.Add("the second database starts without a selected entry");
        await Step("switcher list", () => view.ShowSwitcher());
        await Step("close switcher", () => view.HideSwitcher());
        model.Switch(model.Sessions[0]);
        await Task.Delay(400);
        if (model.Root!.AllEntries().All(e => e.Title != "Example Mail")) failed.Add("first database did not come back");
        if (view.CurrentEntryId != mail.Id) failed.Add("the first database lost its selected entry");
        // The tray icon and the hidden window: both calls must work, the window comes back.
        await Step("tray", () => { Tray.Add(); HideToTray(); });
        if (AppWindow.IsVisible) failed.Add("the window did not hide");
        await Step("tray show", () => { ShowFromTray(); Tray.Remove(); });
        if (!AppWindow.IsVisible) failed.Add("the window did not come back");
        model.Lock();
        if (model.Sessions.Count != 0 || model.Unlocked) failed.Add("lock left a database open");

        // The PIN through the real unlock page: a wrong one, then the right one (test settings and test Locker resource only).
        model.Choose(demo, "");
        problem = await model.Open(Demo.Password);
        if (problem != null) failed.Add("open for pin: " + problem);
        QuickUnlock.SetPin("1234");
        model.Lock();
        model.Choose(demo, "");
        ShowUnlock();
        await Task.Delay(600);
        if (Host.Content is not UnlockView page) failed.Add("no unlock page");
        else
        {
            page.TypePin("0000");
            await Task.Delay(2500);
            if (!page.ShowsError || model.Unlocked) failed.Add("a wrong pin was not refused");
            page.TypePin("1234");
            await Task.Delay(4000);
            if (!model.Unlocked || Host.Content is not MainView) failed.Add("the right pin did not open the database");
        }
        model.Lock();
        QuickUnlock.Forget();

        // Lock on minimise and on hiding to the tray, with the delay at 0 (test settings).
        Prefs.LockOnMinimize = true;
        Prefs.LockDelay = 0;
        foreach (var how in new[] { "minimise", "tray" })
        {
            model.Choose(demo, "");
            problem = await model.Open(Demo.Password);
            if (problem != null) { failed.Add("open for lock: " + problem); break; }
            Opened(false, null);
            await Task.Delay(500);
            if (how == "minimise") ((OverlappedPresenter)AppWindow.Presenter).Minimize(); else HideToTray();
            await Task.Delay(2500);
            if (model.Unlocked || Host.Content is not UnlockView) failed.Add("no lock after " + how);
            ShowFromTray();
            await Task.Delay(500);
        }
        Prefs.LockDelay = 60;
        return failed.Count == 0 ? "ok 8 pages, 8 dialogs and 2 databases" : "fail " + string.Join("; ", failed);
    }
}
