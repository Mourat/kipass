using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.System;

namespace KiPass.Views;

/// The first screen: the database file, the key file, the master password, and the quick ways to open it again.
internal sealed class UnlockView : Grid
{
    readonly AppModel model = AppModel.I;
    readonly StackPanel body = new() { Spacing = 12, MaxWidth = 440, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center, Padding = new Thickness(24) };
    readonly PasswordBox password = new() { PlaceholderText = L.T("master_password"), PasswordRevealMode = PasswordRevealMode.Peek };
    readonly PasswordBox pin = new() { PlaceholderText = L.T("pin_enter"), PasswordRevealMode = PasswordRevealMode.Hidden };
    readonly TextBlock error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
    readonly ProgressRing busy = new() { IsActive = false, Width = 20, Height = 20, Visibility = Visibility.Collapsed };
    bool usePassword, working;

    public UnlockView()
    {
        Children.Add(new ScrollViewer { Content = body, HorizontalScrollMode = ScrollMode.Disabled, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
        password.KeyDown += (_, e) => { if (e.Key == VirtualKey.Enter) OpenWithPassword(); };
        password.PasswordChanged += (_, _) => model.Touch();
        pin.PasswordChanged += (_, _) => { if (pin.Password.Length == QuickUnlock.PinLength) OpenWithPin(); };
        Build();
        Loaded += async (_, _) =>
        {
            // Hello asks at once, as the fingerprint does on the phone; test runs must not wait for a person.
            if (!App.TestRun && Quick && QuickUnlock.HelloSet && !usePassword) await OpenWithHello();
        };
    }

    static bool Quick => Prefs.QuickUnlock;

    void Build()
    {
        body.Children.Clear();
        error.Text = "";
        body.Children.Add(new Image { Source = new BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.png"))), Width = 72, Height = 72, HorizontalAlignment = HorizontalAlignment.Center });
        body.Children.Add(new TextBlock { Text = "KiPass", Style = Ui.Style("TitleTextBlockStyle"), HorizontalAlignment = HorizontalAlignment.Center });
        if (model.DbPath == "")
        {
            body.Children.Add(new TextBlock { Text = L.T("welcome_windows"), TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, Margin = new Thickness(0, 0, 0, 12) });
            body.Children.Add(Wide(Ui.Button(L.T("choose_database"), () => Choose(), true)));
            body.Children.Add(Wide(Ui.Button(L.T("new_database"), CreateNew)));
            return;
        }
        body.Children.Add(FileRow());
        var pinMode = Quick && QuickUnlock.PinSet && !usePassword;
        if (pinMode)
        {
            pin.MaxLength = QuickUnlock.PinLength;
            pin.Password = "";
            body.Children.Add(pin);
            body.Children.Add(error);
            if (QuickUnlock.HelloSet) body.Children.Add(Wide(Ui.Button(L.T("unlock_hello"), () => _ = OpenWithHello())));
            body.Children.Add(Wide(Ui.Button(L.T("use_master_password"), () => { usePassword = true; Build(); })));
            return;
        }
        body.Children.Add(KeyFileRow());
        body.Children.Add(password);
        body.Children.Add(error);
        var open = Ui.Button(L.T("open"), OpenWithPassword, true);
        body.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { open, busy } });
        if (Quick && QuickUnlock.HelloSet) body.Children.Add(Wide(Ui.Button(L.T("unlock_hello"), () => _ = OpenWithHello())));
        else if (Quick && QuickUnlock.PinSet) body.Children.Add(Wide(Ui.Button(L.T("use_pin"), () => { usePassword = false; Build(); })));
        body.Children.Add(Wide(Ui.Button(L.T("new_database"), CreateNew)));
    }

    static T Wide<T>(T e) where T : FrameworkElement
    {
        e.HorizontalAlignment = HorizontalAlignment.Stretch;
        return e;
    }

    UIElement FileRow()
    {
        var name = new TextBlock { Text = Path.GetFileName(model.DbPath), Style = Ui.Style("BodyStrongTextBlockStyle"), TextTrimming = TextTrimming.CharacterEllipsis };
        var folder = Ui.Hint(Path.GetDirectoryName(model.DbPath) ?? "");
        folder.TextTrimming = TextTrimming.CharacterEllipsis;
        var other = new DropDownButton { Content = L.T("other_database"), HorizontalAlignment = HorizontalAlignment.Left };
        var menu = new MenuFlyout();
        foreach (var r in Prefs.Recent.Where(r => !r.Equals(model.DbPath, StringComparison.OrdinalIgnoreCase) && File.Exists(r)))
        {
            var item = new MenuFlyoutItem { Text = Path.GetFileName(r) };
            ToolTipService.SetToolTip(item, r);
            item.Click += (_, _) => { model.Choose(r, ""); usePassword = false; Build(); };
            menu.Items.Add(item);
        }
        if (menu.Items.Count > 0) menu.Items.Add(new MenuFlyoutSeparator());
        var browse = new MenuFlyoutItem { Text = L.T("choose_database") };
        browse.Click += async (_, _) => await Choose();
        menu.Items.Add(browse);
        other.Flyout = menu;
        return Ui.Card(new StackPanel { Padding = new Thickness(16, 12, 16, 12), Spacing = 4, Children = { name, folder, other } });
    }

    UIElement KeyFileRow()
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12 };
        if (model.KeyFilePath == "")
            row.Children.Add(new HyperlinkButton { Content = L.T("add_key_file"), Padding = new Thickness(0) });
        else
        {
            row.Children.Add(new TextBlock { Text = L.T("key_file") + ": " + Path.GetFileName(model.KeyFilePath), VerticalAlignment = VerticalAlignment.Center });
            row.Children.Add(new HyperlinkButton { Content = L.T("remove_key_file"), Padding = new Thickness(0) });
        }
        ((HyperlinkButton)row.Children[^1]).Click += async (_, _) =>
        {
            var file = model.KeyFilePath == "" ? await Pick.Open("*") : "";
            if (file == null) return;
            model.Choose(model.DbPath, file);
            Build();
        };
        return row;
    }

    async Task Choose()
    {
        var path = await Pick.Open(".kdbx", "*");
        if (path == null) return;
        model.Choose(path, "");
        usePassword = false;
        Build();
    }

    async void CreateNew()
    {
        Working(true);
        var problem = await Dialogs.NewDatabase();
        Working(false);
        if (problem != null) error.Text = L.T(problem);
    }

    void Working(bool on)
    {
        working = on;
        busy.IsActive = on;
        busy.Visibility = on ? Visibility.Visible : Visibility.Collapsed;
    }

    async void OpenWithPassword()
    {
        if (working) return;
        Working(true);
        error.Text = "";
        var typed = password.Password;
        var problem = await model.Open(typed);
        Working(false);
        if (problem != null) { error.Text = L.T(problem); return; }
        QuickUnlock.ResetAttempts();
        MainWindow.Current!.Opened(true, typed);
    }

    async void OpenWithPin()
    {
        if (working) return;
        Working(true);
        var key = await Task.Run(() => QuickUnlock.OpenWithPin(pin.Password));
        string? problem;
        if (key != null)
        {
            problem = await model.OpenSaved(key);
            if (problem == "error_wrong_key") { QuickUnlock.Forget(); problem = "master_password_changed"; }
        }
        else problem = QuickUnlock.PinSet ? null : "pin_gone";
        Working(false);
        if (key != null && problem == null) { MainWindow.Current!.Opened(false, null); return; }
        if (!QuickUnlock.PinSet) { usePassword = true; Build(); }
        pin.Password = "";
        error.Text = problem != null ? L.T(problem) : L.T("pin_wrong", QuickUnlock.Left);
    }

    async Task OpenWithHello()
    {
        if (working) return;
        var key = await QuickUnlock.OpenWithHello();
        if (key == null) return;
        Working(true);
        var problem = await model.OpenSaved(key);
        Working(false);
        if (problem == "error_wrong_key") { QuickUnlock.Forget(); usePassword = true; Build(); problem = "master_password_changed"; }
        if (problem != null) { error.Text = L.T(problem); return; }
        MainWindow.Current!.Opened(false, null);
    }
}
