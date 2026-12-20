using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.kipass_core;

namespace KiPass;

/// Dialogs that ask for something: the password generator, the icon picker, groups and the PIN.
internal static class Dialogs
{
    static ContentDialog Dialog(string title, object content, string? primary, string close)
    {
        var d = new ContentDialog { XamlRoot = MainWindow.Current!.Content.XamlRoot, Title = title, Content = content, CloseButtonText = close };
        if (primary != null) { d.PrimaryButtonText = primary; d.DefaultButton = ContentDialogButton.Primary; }
        return d;
    }

    // Password generator

    /// Character sets of the generator: option name, label, on by default.
    static readonly (string Key, string Label, bool On)[] Sets =
    [
        ("upper", "A–Z", true), ("lower", "a–z", true), ("digits", "0–9", true), ("minus", "-", false), ("underline", "_", false),
        ("space", "␣", false), ("special", "!#$%&*+…", false), ("brackets", "[ ] { } ( ) < >", false),
    ];

    /// Makes a password with the chosen length and characters; the options are kept for the next time.
    public static async Task<string?> Generate()
    {
        JsonObject options;
        try { options = JsonNode.Parse(Prefs.Generator) as JsonObject ?? []; } catch { options = []; }
        var length = options["length"]?.GetValue<int>() ?? 20;
        var on = Sets.ToDictionary(s => s.Key, s => options[s.Key]?.GetValue<bool>() ?? s.On);
        var lookalike = options["exclude_lookalike"]?.GetValue<bool>() ?? true;
        var unique = options["unique"]?.GetValue<bool>() ?? false;
        string? password = null;

        var output = new TextBox { IsReadOnly = true, FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas"), FontSize = 16 };
        var quality = new ContentControl { HorizontalContentAlignment = HorizontalAlignment.Stretch };
        var size = new TextBlock();
        var slider = new Slider { Minimum = 4, Maximum = 64, Value = length };
        string Json()
        {
            var o = new JsonObject { ["length"] = length, ["exclude_lookalike"] = lookalike, ["unique"] = unique };
            foreach (var (k, v) in on) o[k] = v;
            return o.ToJsonString();
        }
        void Make()
        {
            size.Text = L.T("length", length);
            try { password = KipassCoreMethods.GeneratePassword(Json()); }
            catch (KipassException) { password = null; }
            output.Text = password ?? L.T("no_characters");
            quality.Content = password == null ? null : Ui.Quality(password);
        }
        slider.ValueChanged += (_, a) => { length = (int)a.NewValue; Make(); };
        var again = Ui.IconButton(Ui.Refresh, L.T("new_password"), Make);
        var top = new Grid { ColumnSpacing = 8 };
        top.ColumnDefinitions.Add(new ColumnDefinition());
        top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        top.Children.Add(output);
        Grid.SetColumn(again, 1);
        top.Children.Add(again);
        var chips = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var chips2 = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        foreach (var (i, s) in Sets.Select((s, i) => (i, s)))
        {
            var t = new Microsoft.UI.Xaml.Controls.Primitives.ToggleButton { Content = s.Label, IsChecked = on[s.Key] };
            t.Click += (_, _) => { on[s.Key] = t.IsChecked == true; Make(); };
            (i < 4 ? chips : chips2).Children.Add(t);
        }
        var c1 = new CheckBox { Content = L.T("no_lookalike"), IsChecked = lookalike };
        c1.Click += (_, _) => { lookalike = c1.IsChecked == true; Make(); };
        var c2 = new CheckBox { Content = L.T("no_repeats"), IsChecked = unique };
        c2.Click += (_, _) => { unique = c2.IsChecked == true; Make(); };
        var panel = new StackPanel { Spacing = 10, Width = 440, Children = { top, quality, size, slider, new TextBlock { Text = L.T("characters"), Style = Ui.Style("BodyStrongTextBlockStyle") }, chips, chips2, c1, c2 } };
        Make();
        var d = Dialog(L.T("generator"), panel, L.T("use_password"), L.T("cancel"));
        d.IsPrimaryButtonEnabled = password != null;
        void Enable() => d.IsPrimaryButtonEnabled = password != null;
        output.TextChanged += (_, _) => Enable();
        var result = await d.ShowAsync();
        Prefs.Generator = Json();
        return result == ContentDialogResult.Primary ? password : null;
    }

    // Icons

    /// JSON for the core: the icon, with the picture KeePass shows when it is one of the KiPass set.
    public static string IconJson(IconRef r)
    {
        var o = new JsonObject { ["icon"] = r.Id };
        var own = r.Own is { } n ? IconData.Own.FirstOrDefault(x => x.Name == n) : default;
        o["custom"] = own.Name == null ? null : new JsonObject { ["name"] = own.Name, ["png"] = Convert.ToBase64String(IconPng.Render(own.Drawable)) };
        return o.ToJsonString();
    }

    /// The KiPass icons that fit a title or address, best first; saved like any pick from the "by meaning" set.
    public static List<string> SuggestIcons(string text) =>
        text.Trim().Length == 0 ? [] : KipassCoreMethods.SuggestIcons(text, 8).Where(n => IconData.Own.Any(o => o.Name == n)).ToList();

    /// The icon a new item shows while its title is typed: the first suggestion, or the default one of its kind.
    public static IconRef FollowText(string text, int defaultId) => SuggestIcons(text) is [var first, ..] ? new IconRef(defaultId, null, first) : new IconRef(defaultId, null);

    /// Picks an icon: the ones that fit `text` (the title), the KiPass set, then the standard icons of KeePass.
    public static async Task<IconRef?> PickIcon(IconRef current, string text = "")
    {
        IconRef? chosen = null;
        var d = Dialog(L.T("change_icon"), null, null, L.T("cancel"));
        GridView Grid(IEnumerable<(IconRef Ref, bool On, string? Tip)> items)
        {
            var g = new GridView { SelectionMode = ListViewSelectionMode.None, IsItemClickEnabled = true };
            foreach (var (r, on, tip) in items)
            {
                var item = new GridViewItem { Content = Ui.Badge(r, 44, on ? Ui.TintOf("") : new Tint(Ui.Dark ? Windows.UI.Color.FromArgb(255, 60, 60, 60) : Windows.UI.Color.FromArgb(255, 230, 230, 230), Ui.Dark ? Windows.UI.Color.FromArgb(255, 235, 235, 235) : Windows.UI.Color.FromArgb(255, 40, 40, 40))), Tag = r };
                if (tip != null) ToolTipService.SetToolTip(item, tip);
                g.Items.Add(item);
            }
            g.ItemClick += (_, a) => { chosen = (IconRef)((GridViewItem)a.ClickedItem).Tag; d.Hide(); };
            return g;
        }
        var own = IconData.Own.Select(o => (new IconRef(current.Id, null, o.Name), current.Own == o.Name, (string?)o.Name.Replace('_', ' ')));
        var standard = Enumerable.Range(0, IconData.Standard.Length).Select(i => (new IconRef(i, null), current.Custom == null && current.Own == null && current.Id == i, (string?)null));
        TextBlock Heading(string key, int top) => new() { Text = L.T(key), Style = Ui.Style("BodyStrongTextBlockStyle"), Margin = new Thickness(4, top, 0, 8) };
        var panel = new StackPanel();
        if (SuggestIcons(text) is { Count: > 0 } suggested)
        {
            panel.Children.Add(Heading("icons_suggested", 8));
            panel.Children.Add(Grid(suggested.Select(n => (new IconRef(current.Id, null, n), current.Own == n, (string?)n.Replace('_', ' ')))));
        }
        panel.Children.Add(Heading("icons_by_meaning", panel.Children.Count == 0 ? 8 : 16));
        panel.Children.Add(Grid(own));
        panel.Children.Add(Heading("icons_keepass", 16));
        panel.Children.Add(Grid(standard));
        d.Content = new ScrollViewer { Height = 460, Width = 520, Content = panel };
        await d.ShowAsync();
        return chosen;
    }

    // Groups

    /// One group of the tree, or the whole list (the root), e.g. where to restore an entry from the recycle bin.
    public static async Task<Group?> ChooseGroup(Group root, string title)
    {
        Group? chosen = null;
        var d = Dialog(title, null, null, L.T("cancel"));
        var list = new ListView { SelectionMode = ListViewSelectionMode.None, IsItemClickEnabled = true, Height = 380, Width = 380 };
        foreach (var (g, depth) in root.Lines())
        {
            var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Margin = new Thickness(16 * Math.Min(depth, 5), 0, 0, 0), Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), Children = { Ui.Badge(g.Icon, 32, Ui.TintOf(g.Name)), new TextBlock { Text = g == root ? L.T("all_entries") : g.Name, VerticalAlignment = VerticalAlignment.Center } } };
            list.Items.Add(new ListViewItem { Content = row, Tag = g, HorizontalContentAlignment = HorizontalAlignment.Stretch });
        }
        list.ItemClick += (_, a) => { chosen = (Group)((ListViewItem)a.ClickedItem).Tag; d.Hide(); };
        d.Content = list;
        await d.ShowAsync();
        return chosen;
    }

    /// The groups of an entry, several at once; null when cancelled.
    public static async Task<List<Group>?> ChooseGroups(Group root, List<Group> now)
    {
        var boxes = new List<(CheckBox Box, Group Group)>();
        var panel = new StackPanel { Spacing = 2 };
        foreach (var (g, depth) in root.Groups.SelectMany(g => g.Lines()))
        {
            var box = new CheckBox { IsChecked = now.Contains(g), MinWidth = 0, Margin = new Thickness(16 * Math.Min(depth, 5), 0, 0, 0) };
            box.Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { Ui.Badge(g.Icon, 28, Ui.TintOf(g.Name)), new TextBlock { Text = g.Name, VerticalAlignment = VerticalAlignment.Center } } };
            boxes.Add((box, g));
            panel.Children.Add(box);
        }
        if (boxes.Count == 0) panel.Children.Add(new TextBlock { Text = L.T("no_groups") });
        var d = Dialog(L.T("choose_groups"), new ScrollViewer { Content = panel, Height = 380, Width = 380 }, L.T("done"), L.T("cancel"));
        return await d.ShowAsync() == ContentDialogResult.Primary ? boxes.Where(b => b.Box.IsChecked == true).Select(b => b.Group).ToList() : null;
    }

    // Quick unlock

    /// Asks for a new 4-digit PIN; "Not now" is remembered so the question does not come after every unlock.
    public static async Task OfferPin(bool settings = false)
    {
        var one = new PasswordBox { Header = L.T("pin_create"), MaxLength = 4, PasswordRevealMode = PasswordRevealMode.Peek };
        var two = new PasswordBox { Header = L.T("pin_repeat"), MaxLength = 4, PasswordRevealMode = PasswordRevealMode.Peek };
        var error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
        var d = Dialog(L.T("pin_create"), new StackPanel { Spacing = 12, Width = 340, Children = { Ui.Hint(L.T("pin_create_text"), 13), one, two, error } }, L.T("save"), L.T(settings ? "cancel" : "not_now"));
        d.PrimaryButtonClick += (_, a) =>
        {
            if (one.Password.Length != 4 || !one.Password.All(char.IsAsciiDigit)) { error.Text = L.T("pin_create_text"); a.Cancel = true; }
            else if (one.Password != two.Password) { error.Text = L.T("pin_differs"); a.Cancel = true; }
        };
        if (await d.ShowAsync() == ContentDialogResult.Primary) QuickUnlock.SetPin(one.Password);
        else if (!settings) Prefs.PinDeclined = true;
    }

    /// After an unlock with the master password: puts the database into the quick unlock, which may ask for the PIN
    /// (the other databases' keys are sealed under a secret only the PIN or Hello gives back).
    public static async Task Enroll()
    {
        if ((QuickUnlock.PinSet || QuickUnlock.HelloSet) && !QuickUnlock.VaultKnown && !QuickUnlock.LoadHello() && !await AskPin()) return;
        if (!QuickUnlock.HelloSet && await QuickUnlock.HelloAvailable()) QuickUnlock.SaveHello();
        QuickUnlock.Add();
        if (!QuickUnlock.PinSet && !Prefs.PinDeclined) await OfferPin();
    }

    /// Asks for the PIN to learn the secret of the quick unlock; true when it was right.
    public static async Task<bool> AskPin()
    {
        var pin = new PasswordBox { MaxLength = QuickUnlock.PinLength, PlaceholderText = L.T("pin_enter"), PasswordRevealMode = PasswordRevealMode.Peek };
        var error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
        var d = Dialog(L.T("pin"), new StackPanel { Spacing = 12, Width = 340, Children = { Ui.Hint(L.T("pin_add_text"), 13), pin, error } }, L.T("ok"), L.T("not_now"));
        d.PrimaryButtonClick += (_, a) =>
        {
            if (QuickUnlock.OpenWithPin(pin.Password) != null || !QuickUnlock.PinSet) return;
            error.Text = L.T("pin_wrong", QuickUnlock.Left);
            pin.Password = "";
            a.Cancel = true;
        };
        await d.ShowAsync();
        return QuickUnlock.VaultKnown;
    }

    // Databases

    /// Picks another file and asks for its master password (and key file); it opens next to the databases that are open.
    public static async Task<string?> OpenAnother()
    {
        var path = await Pick.Open(".kdbx", "*");
        if (path == null) return null;
        var keyFile = Prefs.KeyFileOf(path);
        var password = new PasswordBox { Header = L.T("master_password"), PasswordRevealMode = PasswordRevealMode.Peek };
        var error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
        var file = new HyperlinkButton { Padding = new Thickness(0) };
        void Show() => file.Content = keyFile == "" ? L.T("add_key_file") : L.T("key_file") + ": " + Path.GetFileName(keyFile) + " (" + L.T("remove_key_file") + ")";
        file.Click += async (_, _) => { keyFile = keyFile == "" ? await Pick.Open("*") ?? "" : ""; Show(); };
        Show();
        var d = Dialog(L.T("open_another_database"), new StackPanel { Spacing = 12, Width = 380, Children = { Ui.Hint(path), file, password, error } }, L.T("open"), L.T("cancel"));
        d.PrimaryButtonClick += async (_, a) =>
        {
            var wait = a.GetDeferral();
            AppModel.I.Choose(path, keyFile);
            var problem = await AppModel.I.Open(password.Password);
            if (problem != null) { error.Text = L.T(problem); a.Cancel = true; }
            wait.Complete();
        };
        if (await d.ShowAsync() != ContentDialogResult.Primary) return null;
        MainWindow.Current!.Opened(true, password.Password);
        return null;
    }

    /// Asks where to save, makes an agents' database there, opens it and shows its code; returns an error text key or null.
    public static async Task<string?> NewAgentsDatabase()
    {
        var path = await Pick.Save(Path.GetFileNameWithoutExtension(L.T("agents_file")), ".kdbx", "KeePass");
        if (path == null) return null;
        AgentsDatabase made;
        try { made = await Task.Run(KipassCoreMethods.CreateAgentsDatabase); }
        catch (KipassException) { return "save_failed"; }
        string? problem;
        try { problem = await AppModel.I.CreateAgents(path, made); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return "save_unreachable"; }
        if (problem != null) return problem;
        MainWindow.Current!.Opened(false, null);
        await AgentsCreated(made.Code, path);
        return null;
    }

    /// The code of a new agents' database and the command that gives it to the agents' program.
    public static async Task AgentsCreated(string codeText, string path)
    {
        var code = new TextBox { Text = codeText, IsReadOnly = true, TextWrapping = TextWrapping.Wrap, FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas"), FontSize = 16 };
        var command = new TextBox { Text = $"kipass-agent setup {(path.Contains(' ') ? "\"" + path + "\"" : path)}", IsReadOnly = true, TextWrapping = TextWrapping.Wrap, FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas") };
        var panel = new StackPanel { Spacing = 8, Width = 440, Children = { new TextBlock { Text = L.T("agents_code"), Style = Ui.Style("BodyStrongTextBlockStyle") }, code, Ui.Hint(L.T("agents_give"), 13), command, Ui.Hint(L.T("agents_note"), 13) } };
        var d = Dialog(L.T("agents_created"), panel, L.T("copy_code"), L.T("close"));
        d.PrimaryButtonClick += (_, _) => Pasteboard.Copy(codeText, true);
        await d.ShowAsync();
    }

    /// Asks for a master password and a file, writes a new empty database and opens it; returns an error text key or null.
    public static async Task<string?> NewDatabase()
    {
        var one = new PasswordBox { Header = L.T("master_password"), PasswordRevealMode = PasswordRevealMode.Peek };
        var two = new PasswordBox { Header = L.T("repeat_password"), PasswordRevealMode = PasswordRevealMode.Peek };
        var error = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
        var d = Dialog(L.T("new_database"), new StackPanel { Spacing = 12, Width = 380, Children = { Ui.Hint(L.T("new_database_text")), one, two, error } }, L.T("ok"), L.T("cancel"));
        d.PrimaryButtonClick += (_, a) =>
        {
            if (one.Password.Length == 0 || one.Password != two.Password) { error.Text = L.T("passwords_differ"); a.Cancel = true; }
        };
        if (await d.ShowAsync() != ContentDialogResult.Primary) return null;
        var path = await Pick.Save("KiPass", ".kdbx", "KeePass");
        if (path == null) return null;
        var problem = await AppModel.I.Create(path, one.Password);
        if (problem == null) MainWindow.Current!.Opened(true, one.Password);
        return problem;
    }
}
