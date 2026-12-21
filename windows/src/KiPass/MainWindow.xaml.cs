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
        RestoreBounds();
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
            boundsDirty = true;
            if (min) minimizedAt ??= DateTime.UtcNow;
            else if (AppWindow.IsVisible) minimizedAt = null;
        };
        Tray.Attach(this);
        if (Prefs.TrayOnClose && !App.TestRun) Tray.Add();
        // Closing hides the window to the tray; Quit in the tray menu ends the program.
        // Back from the tray or another window: the unlock page gets the keyboard again.
        Activated += (_, a) =>
        {
            if (a.WindowActivationState != WindowActivationState.Deactivated && Host.Content is UnlockView u) u.FocusInput();
        };
        AppWindow.Closing += (_, a) =>
        {
            if (!App.TestRun) SaveBounds();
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
        if (!App.TestRun) SaveBounds();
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

    bool boundsDirty;

    /// The window's normal (not maximised, not minimised) position and size, and whether it is maximised.
    public void SaveBounds()
    {
        boundsDirty = false;
        if (AppWindow.Presenter is not OverlappedPresenter p || p.State == OverlappedPresenterState.Minimized) return;
        Prefs.WindowMaximized = p.State == OverlappedPresenterState.Maximized;
        // A maximised window keeps the bounds saved before: they are what "restore" gives back.
        if (p.State == OverlappedPresenterState.Restored)
            Prefs.WindowBounds = $"{AppWindow.Position.X},{AppWindow.Position.Y},{AppWindow.Size.Width},{AppWindow.Size.Height}";
    }

    /// Puts the window where it was, moved into the nearest display's work area so it never opens off-screen.
    public void RestoreBounds()
    {
        var n = Prefs.WindowBounds.Split(',');
        if (n.Length == 4 && n.Select(x => int.TryParse(x, out _)).All(ok => ok))
        {
            var v = n.Select(int.Parse).ToArray();
            var work = DisplayArea.GetFromRect(new Windows.Graphics.RectInt32(v[0], v[1], v[2], v[3]), DisplayAreaFallback.Nearest).WorkArea;
            var w = Math.Clamp(v[2], 400, work.Width);
            var h = Math.Clamp(v[3], 300, work.Height);
            AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(Math.Clamp(v[0], work.X, work.X + work.Width - w), Math.Clamp(v[1], work.Y, work.Y + work.Height - h), w, h));
        }
        if (Prefs.WindowMaximized) (AppWindow.Presenter as OverlappedPresenter)?.Maximize();
    }

    void CheckLock()
    {
        if (boundsDirty && !App.TestRun) SaveBounds();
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
        // A dialog or menu left open must not stay over the lock screen.
        if (Root.XamlRoot is { } xr)
            foreach (var popup in VisualTreeHelper.GetOpenPopupsForXamlRoot(xr))
                if (popup.Child is ContentDialog d) d.Hide(); else popup.IsOpen = false;
        main = null;
        Host.Content = new UnlockView();
    }

    /// The database is open: shows it, then offers the quick unlock after a first unlock with the master password.
    public async void Opened(bool withPassword, string? typed)
    {
        if (Host.Content is not MainView) Host.Content = main = new MainView();
        else main?.FocusSearch();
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
        async Task Save(string name, UIElement? target = null)
        {
            await Task.Delay(900);
            var bmp = new Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap();
            await bmp.RenderAsync(target ?? Root);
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
            // The icon picker with suggestions for a title; a dialog is a popup, so it is drawn by itself.
            var picker = Dialogs.PickIcon(new IconRef(0, null), "Gmail");
            await Task.Delay(900);
            foreach (var popup in Microsoft.UI.Xaml.Media.VisualTreeHelper.GetOpenPopupsForXamlRoot(Root.XamlRoot))
                if (popup.Child is ContentDialog dialog)
                {
                    await Save($"12-icons-{theme}", dialog);
                    dialog.Hide();
                }
            await picker;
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
        await Dialog("icons", () => Dialogs.PickIcon(new IconRef(0, null), "Gmail"));
        await Dialog("groups", () => Dialogs.ChooseGroups(root, []));
        await Dialog("group", () => Dialogs.ChooseGroup(root, "x"));
        await Dialog("pin", () => Dialogs.OfferPin(true));
        await Dialog("new database", () => Dialogs.NewDatabase());
        await Dialog("agents code", () => Dialogs.AgentsCreated("code-for-the-test", @"C:\Users\Test User\agents.kdbx"));
        await Dialog("pin ask", () => Dialogs.AskPin());

        // A new entry's icon follows its title until one is picked by hand; the core suggests by meaning.
        view.GoGroup(null);
        view.Edit(null);
        await Task.Delay(400);
        if (view.Editor is not { } editor) failed.Add("no editor");
        else
        {
            editor.Type("Title", "Gmail");
            await Task.Delay(400); // TextChanged is raised after the text is laid out
            if (editor.Icon.Own != "mail") failed.Add("title Gmail did not give the mail icon: " + editor.Icon.Own);
            editor.PickByHand(new IconRef(0, null, "key"));
            editor.Type("Title", "Gmail work");
            await Task.Delay(400);
            if (editor.Icon.Own != "key") failed.Add("a picked icon did not survive a title change");
            view.CloseEdit();
        }
        view.Edit(mail);
        await Task.Delay(300);
        if (view.Editor is { } existing) { var before = existing.Icon; existing.Type("Title", "Gmail"); await Task.Delay(400); if (existing.Icon != before) failed.Add("editing an entry changed its icon"); }
        view.CloseEdit();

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
        // Window place: saved normal bounds come back, a maximised window saves the normal ones, a stray rectangle is pulled on screen.
        var p = (OverlappedPresenter)AppWindow.Presenter;
        p.Restore();
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(120, 90, 1000, 700));
        await Task.Delay(500);
        SaveBounds();
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(300, 300, 800, 600));
        RestoreBounds();
        await Task.Delay(500);
        if (Math.Abs(AppWindow.Position.X - 120) > 2 || Math.Abs(AppWindow.Position.Y - 90) > 2 || Math.Abs(AppWindow.Size.Width - 1000) > 2 || Math.Abs(AppWindow.Size.Height - 700) > 2)
            failed.Add($"bounds not restored: {AppWindow.Position.X},{AppWindow.Position.Y} {AppWindow.Size.Width}x{AppWindow.Size.Height}");
        p.Maximize();
        await Task.Delay(700);
        SaveBounds();
        if (!Prefs.WindowMaximized || Prefs.WindowBounds != "120,90,1000,700") failed.Add("maximised state saved wrong: " + Prefs.WindowBounds);
        p.Restore();
        await Task.Delay(500);
        Prefs.WindowBounds = "-9000,-9000,1000,700";
        Prefs.WindowMaximized = false;
        RestoreBounds();
        await Task.Delay(300);
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Nearest).WorkArea;
        if (AppWindow.Position.X < area.X || AppWindow.Position.Y < area.Y || AppWindow.Position.X + AppWindow.Size.Width > area.X + area.Width + 2) failed.Add("a window off-screen was not pulled back");
        Prefs.WindowBounds = "";

        // The tray icon and the hidden window: both calls must work, the window comes back.
        await Step("tray", () => { Tray.Add(); HideToTray(); });
        if (AppWindow.IsVisible) failed.Add("the window did not hide");
        await Step("tray show", () => { ShowFromTray(); Tray.Remove(); });
        if (!AppWindow.IsVisible) failed.Add("the window did not come back");
        var left = Dialogs.ChooseGroups(model.Root!, []); // a dialog still open when the lock comes
        await Task.Delay(700);
        model.Lock();
        if (model.Sessions.Count != 0 || model.Unlocked) failed.Add("lock left a database open");
        await Task.Delay(500);
        if (VisualTreeHelper.GetOpenPopupsForXamlRoot(Root.XamlRoot).Count > 0) failed.Add("a dialog stayed open over the lock screen");
        await left;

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
            if (!page.InputFocused) failed.Add("the PIN box has no focus on the unlock page");
            page.TypePin("0000");
            await Task.Delay(2500);
            if (!page.ShowsError || model.Unlocked) failed.Add("a wrong pin was not refused");
            page.TypePin("1234");
            await Task.Delay(4000);
            if (!model.Unlocked || Host.Content is not MainView) failed.Add("the right pin did not open the database");
            await Task.Delay(800);
            if (Host.Content is MainView opened && !opened.SearchFocused) failed.Add("the search box has no focus after the unlock");
        }
        model.Lock();
        QuickUnlock.Forget();
        // A database without a PIN: the password view, with the keyboard in the password box.
        model.Choose(Demo.Second(Path.GetDirectoryName(demo)!), "");
        ShowUnlock();
        await Task.Delay(800);
        if (Host.Content is not UnlockView pw || !pw.InputFocused) failed.Add("the password box has no focus on the unlock page");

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
