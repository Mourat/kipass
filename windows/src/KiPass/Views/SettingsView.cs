using CommunityToolkit.WinUI.Controls;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.kipass_core;

namespace KiPass.Views;

/// Settings as in Windows 11 Settings: a card for each setting.
internal sealed class SettingsView : UserControl
{
    readonly AppModel model = AppModel.I;
    readonly StackPanel body = new() { Padding = new Thickness(36, 8, 36, 36), MaxWidth = 860, HorizontalAlignment = HorizontalAlignment.Left };

    static SettingsCard Card(string header, string? description = null, UIElement? content = null)
    {
        var c = new SettingsCard { Header = new TextBlock { Text = header, FontSize = 16, TextWrapping = TextWrapping.Wrap }, Content = content, Margin = new Thickness(0, 0, 0, 4) };
        if (description != null) c.Description = description;
        return c;
    }

    static ComboBox Choice<T>(IEnumerable<(T Value, string Label)> options, T current, Action<T> set) where T : notnull
    {
        var box = new ComboBox { MinWidth = 180 };
        foreach (var (v, l) in options) box.Items.Add(new ComboBoxItem { Content = l, Tag = v });
        box.SelectedItem = box.Items.Cast<ComboBoxItem>().FirstOrDefault(i => Equals(i.Tag, current)) ?? box.Items[0];
        box.SelectionChanged += (_, _) => { if (box.SelectedItem is ComboBoxItem { Tag: T v }) set(v); };
        return box;
    }

    static ToggleSwitch Switch(bool on, Action<bool> set)
    {
        var s = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "" };
        s.Toggled += (_, _) => set(s.IsOn);
        return s;
    }

    public SettingsView()
    {
        Content = Ui.Scroll(body);
        Build();
    }

    void Add(UIElement e) => body.Children.Add(e);

    TextBlock Section(string text) => new() { Text = text, Style = Ui.Style("BodyStrongTextBlockStyle"), Margin = new Thickness(1, 24, 0, 6) };

    void Build()
    {
        body.Children.Clear();
        Add(new TextBlock { Text = L.T("settings"), Style = Ui.Style("TitleTextBlockStyle"), Margin = new Thickness(0, 16, 0, 0) });

        Add(Section(L.T("appearance")));
        Add(Card(L.T("theme"), null, Choice([("system", L.T("theme_system")), ("light", L.T("theme_light")), ("dark", L.T("theme_dark"))], Prefs.Theme, v => { Prefs.Theme = v; MainWindow.Current!.ApplyTheme(); })));

        Add(Section(L.T("window_section")));
        Add(Card(L.T("minimize_to_tray"), L.T("minimize_to_tray_text"), Switch(Prefs.TrayOnClose, v => { Prefs.TrayOnClose = v; if (v) Tray.Add(); else Tray.Remove(); })));
        Add(Card(L.T("start_with_windows"), L.T("start_with_windows_text"), Switch(Prefs.Autostart, v => { Prefs.Autostart = v; Tray.SetAutostart(v); })));

        Add(Section(L.T("unlocking")));
        var delays = new (int, string)[] { (0, L.T("at_once")), (60, L.T("after_1_minute")), (300, L.T("after_5_minutes")), (900, L.T("after_15_minutes")) };
        Add(Card(L.T("lock_on_minimize"), null, Switch(Prefs.LockOnMinimize, v => Prefs.LockOnMinimize = v)));
        Add(Card(L.T("lock_after_leaving"), null, Choice(delays, Prefs.LockDelay, v => Prefs.LockDelay = v)));
        Add(Card(L.T("lock_idle"), null, Choice(new (int, string)[] { (0, L.T("never")), (60, L.T("after_1_minute")), (300, L.T("after_5_minutes")), (900, L.T("after_15_minutes")) }, Prefs.LockIdle, v => Prefs.LockIdle = v)));
        Add(Card(L.T("quick_unlock"), L.T("quick_unlock_text"), Switch(Prefs.QuickUnlock, v =>
        {
            Prefs.QuickUnlock = v;
            if (!v) QuickUnlock.Forget();
            Build();
        })));
        if (Prefs.QuickUnlock)
        {
            var hello = Card(L.T("windows_hello"), L.T("windows_hello_text"));
            hello.Content = Switch(QuickUnlock.HelloSet, async on =>
            {
                if (!on) QuickUnlock.ForgetHello();
                else if (!QuickUnlock.SaveHello() && await Dialogs.AskPin()) QuickUnlock.SaveHello();
                Build();
            });
            Add(hello);
            _ = HideIfNoHello(hello);
            var pin = Card(L.T("pin"), L.T(QuickUnlock.PinSet ? "pin_on" : "pin_off"));
            var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            buttons.Children.Add(Ui.Button(L.T(QuickUnlock.PinSet ? "change" : "pin_create"), async () => { await Dialogs.OfferPin(true); Build(); }));
            if (QuickUnlock.PinSet)
                buttons.Children.Add(Ui.Button(L.T("remove"), async () =>
                {
                    if (await Ui.Ask(L.T("remove_pin_question"), Ui.Text(L.T("remove_pin_text")), L.T("remove"), accent: false)) { QuickUnlock.ForgetPin(); Prefs.PinDeclined = true; Build(); }
                }));
            pin.Content = buttons;
            Add(pin);
        }

        Add(Section(L.T("database")));
        Add(Card(L.T("change_master_password"), L.T("change_master_password_text"), Ui.Button(L.T("change"), ChangePassword)));
        var folder = Card(L.T("backups"), Prefs.BackupFolder == "" ? L.T("backups_off") : L.T("backups_on", Prefs.BackupFolder));
        var folderButtons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        folderButtons.Children.Add(Ui.Button(L.T("choose_folder"), async () => { if (await Pick.Folder() is { } f) { Prefs.BackupFolder = f; Build(); } }));
        if (Prefs.BackupFolder != "") folderButtons.Children.Add(Ui.Button(L.T("turn_off"), () => { Prefs.BackupFolder = ""; Build(); }));
        folder.Content = folderButtons;
        Add(folder);
        Add(Card(L.T("new_database"), L.T("new_database_text"), Ui.Button(L.T("create"), async () => { if (await Dialogs.NewDatabase() is { } problem) model.Say(L.T(problem)); })));

        Add(Section(L.T("updates")));
        Add(UpdateCard());
        Add(Card(L.T("check_updates"), null, Switch(Prefs.CheckUpdates, v => Prefs.CheckUpdates = v)));

        Add(Section(L.T("about")));
        Add(Card("KiPass " + Updates.Current, L.T("about_text")));
    }

    static async Task HideIfNoHello(SettingsCard card)
    {
        if (!await QuickUnlock.HelloAvailable()) card.Visibility = Visibility.Collapsed;
    }

    UIElement UpdateCard()
    {
        var status = Card(L.T("check_now"), Updates.Found != null ? L.T("new_version", Updates.Found.Version) : null);
        var panel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        var ring = new ProgressRing { IsActive = false, Width = 20, Height = 20, Visibility = Visibility.Collapsed };
        var check = Ui.Button(L.T("check_now"), () => { });
        check.Click += async (_, _) =>
        {
            check.IsEnabled = false;
            ring.Visibility = Visibility.Visible;
            ring.IsActive = true;
            try { status.Description = await Updates.Check() is { } f ? L.T("new_version", f.Version) : L.T("latest"); }
            catch { status.Description = L.T("no_answer"); }
            ring.IsActive = false;
            ring.Visibility = Visibility.Collapsed;
            Build();
        };
        panel.Children.Add(ring);
        if (Updates.Found is { } found)
        {
            var install = Ui.Button(L.T("update"), () => { }, true);
            install.Click += async (_, _) =>
            {
                install.IsEnabled = false;
                try
                {
                    await Updates.Install(found, p => DispatcherQueue.TryEnqueue(() => status.Description = L.T("downloading", found.Version) + $" {(int)(p * 100)} %"));
                    status.Description = L.T("installing", found.Version);
                    Microsoft.UI.Xaml.Application.Current.Exit();
                }
                catch { status.Description = L.T("update_failed", found.Version); install.IsEnabled = true; }
            };
            panel.Children.Add(install);
        }
        panel.Children.Add(check);
        status.Content = panel;
        return status;
    }

    async void ChangePassword()
    {
        var one = new PasswordBox { Header = L.T("master_password"), PasswordRevealMode = PasswordRevealMode.Peek };
        var two = new PasswordBox { Header = L.T("repeat_password"), PasswordRevealMode = PasswordRevealMode.Peek };
        var error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
        var d = new ContentDialog
        {
            XamlRoot = MainWindow.Current!.Content.XamlRoot, Title = L.T("change_master_password"), PrimaryButtonText = L.T("ok"), CloseButtonText = L.T("cancel"), DefaultButton = ContentDialogButton.Primary,
            Content = new StackPanel { Spacing = 12, Width = 380, Children = { Ui.Hint(L.T("change_master_password_warning")), one, two, error } },
        };
        d.PrimaryButtonClick += (_, a) =>
        {
            if (one.Password.Length == 0 || one.Password != two.Password) { error.Text = L.T("passwords_differ"); a.Cancel = true; }
        };
        if (await d.ShowAsync() != ContentDialogResult.Primary) return;
        byte[] next;
        try
        {
            var keyFile = model.KeyFilePath == "" ? null : File.ReadAllBytes(model.KeyFilePath);
            var typed = one.Password; // read on the UI thread
            next = await Task.Run(() => KipassCoreMethods.MakeKey(typed, keyFile));
        }
        catch { model.Say(L.T("error_key_file")); return; }
        var ok = await model.Change((b, k) => KipassCoreMethods.ChangeKey(b, k, next, AppModel.Now()), next);
        if (!ok) return;
        // The stored key of this database is the old one.
        QuickUnlock.Drop(model.Cur!.Path);
        model.Say(L.T("key_changed"));
        if (Prefs.QuickUnlock) await Dialogs.Enroll();
        Build();
    }
}
