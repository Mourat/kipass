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
    readonly StackPanel body = new() { Spacing = 12, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center, Padding = new Thickness(24) };
    readonly PasswordBox password = new() { PlaceholderText = L.T("master_password"), PasswordRevealMode = PasswordRevealMode.Peek };
    readonly PasswordBox pin = new() { PlaceholderText = L.T("pin_enter"), PasswordRevealMode = PasswordRevealMode.Hidden };
    readonly TextBlock error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
    readonly ProgressRing busy = new() { IsActive = false, Width = 20, Height = 20, Visibility = Visibility.Collapsed };
    bool usePassword, working;

    public UnlockView()
    {
        // An explicit width: Stretch with MaxWidth inside the ScrollViewer does not centre the form.
        SizeChanged += (_, e) => body.Width = Math.Min(520, Math.Max(240, e.NewSize.Width));
        Children.Add(new ScrollViewer { Content = body, HorizontalScrollMode = ScrollMode.Disabled, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
        password.KeyDown += (_, e) => { if (e.Key == VirtualKey.Enter) OpenWithPassword(); };
        password.PasswordChanged += (_, _) => model.Touch();
        pin.PasswordChanged += (_, _) => { if (pin.Password.Length == QuickUnlock.PinLength) OpenWithPin(); };
        Build();
        Loaded += async (_, _) =>
        {
            FocusInput();
            // Hello asks at once, as the fingerprint does on the phone; test runs must not wait for a person.
            if (!App.TestRun && Quick && QuickUnlock.HelloSet && QuickUnlock.Has(model.DbPath) && !usePassword) await OpenWithHello();
        };
    }

    /// For the tests: types into the PIN box, as a person does.
    public void TypePin(string text) => pin.Password = text;
    public bool ShowsError => error.Text != "";

    static bool Quick => Prefs.QuickUnlock;

    void Build()
    {
        Layout();
        FocusInput();
    }

    /// The person just types: the PIN box, or the master password box in the password view. Queued, so that it lands
    /// after the new controls are laid out.
    public void FocusInput() => DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
    {
        if (!IsLoaded) return;
        (pin.Parent != null ? pin : password).Focus(FocusState.Programmatic);
    });

    /// For the tests: the box that should have the keyboard has it.
    public bool InputFocused => Microsoft.UI.Xaml.Input.FocusManager.GetFocusedElement(XamlRoot) == (pin.Parent != null ? pin : password);

    void Layout()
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
            body.Children.Add(Wide(Ui.Button(L.T("create_agents"), CreateAgents)));
            return;
        }
        body.Children.Add(FileRow());
        var stored = Quick && QuickUnlock.Has(model.DbPath);
        var pinMode = stored && QuickUnlock.PinSet && !usePassword;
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
        var openRow = new Grid();
        busy.Margin = new Thickness(12, 0, 0, 0);
        openRow.ColumnDefinitions.Add(new ColumnDefinition());
        openRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        openRow.Children.Add(Wide(open));
        Grid.SetColumn(busy, 1);
        openRow.Children.Add(busy);
        body.Children.Add(openRow);
        if (stored && QuickUnlock.HelloSet) body.Children.Add(Wide(Ui.Button(L.T("unlock_hello"), () => _ = OpenWithHello())));
        else if (stored && QuickUnlock.PinSet) body.Children.Add(Wide(Ui.Button(L.T("use_pin"), () => { usePassword = false; Build(); })));
        body.Children.Add(Wide(Ui.Button(L.T("new_database"), CreateNew)));
        body.Children.Add(Wide(Ui.Button(L.T("create_agents"), CreateAgents)));
    }

    static T Wide<T>(T e) where T : FrameworkElement
    {
        e.HorizontalAlignment = HorizontalAlignment.Stretch;
        return e;
    }

    /// The databases known on this PC, the chosen one marked; a click chooses another.
    UIElement FileRow()
    {
        var known = new[] { model.DbPath }.Concat(Prefs.Recent.Where(r => !AppModel.Same(r, model.DbPath) && File.Exists(r))).ToList();
        var list = new ListView { SelectionMode = ListViewSelectionMode.None, IsItemClickEnabled = true, MaxHeight = 232 };
        foreach (var r in known)
        {
            var text = new StackPanel { Spacing = 0, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Children = { new TextBlock { Text = Prefs.Label(r), Style = Ui.Style(AppModel.Same(r, model.DbPath) ? "BodyStrongTextBlockStyle" : "BodyTextBlockStyle"), TextTrimming = TextTrimming.CharacterEllipsis }, Ui.Hint(Path.GetDirectoryName(r) ?? "") } };
            ((TextBlock)text.Children[1]).TextTrimming = TextTrimming.CharacterEllipsis;
            var row = new Grid { ColumnSpacing = 12, Padding = new Thickness(4, 6, 4, 6), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.Children.Add(text);
            if (AppModel.Same(r, model.DbPath))
            {
                var mark = new FontIcon { Glyph = "\uE73E", FontSize = 14, VerticalAlignment = VerticalAlignment.Center };
                Grid.SetColumn(mark, 1);
                row.Children.Add(mark);
            }
            ToolTipService.SetToolTip(row, r);
            list.Items.Add(new ListViewItem { Content = row, Tag = r, HorizontalContentAlignment = HorizontalAlignment.Stretch });
        }
        list.ItemClick += (_, a) =>
        {
            var r = (string)((ListViewItem)a.ClickedItem).Tag;
            if (AppModel.Same(r, model.DbPath)) return;
            model.Choose(r, Prefs.KeyFileOf(r));
            usePassword = false;
            Build();
        };
        var browse = new HyperlinkButton { Content = L.T("choose_database"), Padding = new Thickness(4, 2, 4, 2) };
        browse.Click += async (_, _) => await Choose();
        return Ui.Card(new StackPanel { Padding = new Thickness(12, 8, 12, 8), Spacing = 4, Children = { list, browse } });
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
        model.Choose(path, Prefs.KeyFileOf(path));
        usePassword = false;
        Build();
    }

    async void CreateAgents()
    {
        Working(true);
        var problem = await Dialogs.NewAgentsDatabase();
        Working(false);
        if (problem != null) error.Text = L.T(problem);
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

    /// Opens every database whose key is stored under the secret; the one on this page opens last, so it stays on screen.
    /// Returns the error text key of this page's database, or null when it opened.
    async Task<string?> OpenStored(byte[] secret)
    {
        var target = model.DbPath; // the model's own path moves with every database that opens
        string? problem = "error_unreachable";
        foreach (var (path, key) in QuickUnlock.Stored(secret).OrderBy(x => AppModel.Same(x.Path, target)))
        {
            if (!File.Exists(path)) continue;
            var keyFile = Prefs.KeyFileOf(path);
            var p = await model.OpenSaved(path, File.Exists(keyFile) ? keyFile : "", key);
            // A changed master password makes only this stored key useless.
            if (p == "error_wrong_key") { QuickUnlock.Drop(path); p = "master_password_changed"; }
            if (AppModel.Same(path, target)) problem = p;
        }
        return problem;
    }

    async void OpenWithPin()
    {
        if (working) return;
        Working(true);
        var typed = pin.Password; // a control may only be read on the UI thread, not inside Task.Run
        var secret = await Task.Run(() => QuickUnlock.OpenWithPin(typed));
        var problem = secret != null ? await OpenStored(secret) : QuickUnlock.PinSet ? null : "pin_gone";
        Working(false);
        // Another stored database may be open although this one failed: show what is open.
        if (secret != null && model.Unlocked) { MainWindow.Current!.Opened(false, null); if (problem != null) model.Say(L.T(problem)); return; }
        if (!QuickUnlock.PinSet) { usePassword = true; Build(); }
        pin.Password = "";
        error.Text = problem != null ? L.T(problem) : L.T("pin_wrong", QuickUnlock.Left);
    }

    async Task OpenWithHello()
    {
        if (working) return;
        var secret = await QuickUnlock.OpenWithHello();
        if (secret == null) return;
        Working(true);
        var problem = await OpenStored(secret);
        Working(false);
        if (model.Unlocked) { MainWindow.Current!.Opened(false, null); if (problem != null) model.Say(L.T(problem)); return; }
        usePassword = true;
        Build();
        error.Text = L.T(problem ?? "pin_gone");
    }
}
