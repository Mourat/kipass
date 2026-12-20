using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.kipass_core;

namespace KiPass.Views;

/// The entry editor; `entry` is null for a new entry in `home`.
internal sealed class EditView : UserControl
{
    static readonly string[] Standard = ["Title", "UserName", "Password", "URL", "Notes"];
    const int MaxFile = 20 << 20;

    sealed class Line(string key, string value, bool secret)
    {
        public string Key = key, Value = value;
        public bool Secret = secret;
    }

    readonly AppModel model = AppModel.I;
    readonly MainView owner;
    readonly Entry? entry;
    readonly Group home;
    readonly List<Line> lines = [];
    readonly List<(string Name, byte[]? Data)> files = [];
    readonly List<string> originalFiles = [];
    IconRef icon;
    bool manualIcon; // a new entry's icon follows its title until the person picks one
    Button? pickButton;
    readonly Dictionary<string, TextBox> boxes = [];
    long? expiry;
    string snapshot = "";
    readonly Button save;
    readonly StackPanel body = new() { Spacing = 10, Padding = new Thickness(24, 12, 24, 32), MaxWidth = 760, HorizontalAlignment = HorizontalAlignment.Stretch };
    readonly StackPanel dynamic = new() { Spacing = 10 };

    static bool IsOtp(string key) => key == "otp" || key.StartsWith("TimeOtp-");
    Line Get(string key) => lines.First(l => l.Key == key);

    public EditView(MainView owner, Entry? e, Group home)
    {
        this.owner = owner;
        entry = e;
        this.home = home;
        icon = e?.Icon ?? new IconRef(0, null);
        Details? d = e == null ? null : Parse.Details(model.Db!.Entry(e.Id)!);
        var start = d?.Fields.Select(f => new Line(f.Key, f.Secret && e != null ? model.Db!.Value(e.Id, f.Key) ?? "" : f.Value, f.Secret)).ToList() ?? [];
        foreach (var k in Standard) lines.Add(start.FirstOrDefault(l => l.Key == k) ?? new Line(k, "", k == "Password"));
        lines.AddRange(start.Where(l => !Standard.Contains(l.Key)));
        expiry = d?.Expiry;
        foreach (var a in d?.Attachments ?? []) { files.Add((a, null)); originalFiles.Add(a); }

        save = Ui.Button(L.T("save"), Save, true);
        var head = new Grid { ColumnSpacing = 8 };
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(new TextBlock { Text = L.T(e == null ? "new_entry" : "edit_entry"), Style = Ui.Style("TitleTextBlockStyle") });
        var cancel = Ui.Button(L.T("cancel"), Cancel);
        Grid.SetColumn(cancel, 1);
        Grid.SetColumn(save, 2);
        head.Children.Add(cancel);
        head.Children.Add(save);
        body.Children.Add(head);
        BuildForm();
        body.Children.Add(dynamic);
        BuildDynamic();
        Content = Ui.Scroll(body);
        snapshot = Snapshot();
    }

    string Snapshot() => string.Join("\u0001", lines.Select(l => $"{l.Key}\u0002{l.Value}\u0002{l.Secret}")) + $"|{icon}|{expiry}|{string.Join(",", files.Select(f => f.Name + (f.Data != null)))}";

    TextBox Input(string label, string key, bool multi = false)
    {
        var line = Get(key);
        var box = new TextBox { Header = label, Text = line.Value, AcceptsReturn = multi, TextWrapping = multi ? TextWrapping.Wrap : TextWrapping.NoWrap, MinHeight = multi ? 110 : 0 };
        box.TextChanged += (_, _) =>
        {
            line.Value = box.Text;
            model.Touch();
            if (key is "Title" or "URL" && entry == null && !manualIcon) SetIcon(Dialogs.FollowText(Get("Title").Value + " " + Get("URL").Value, 0));
        };
        boxes[key] = box;
        return box;
    }

    void BuildForm()
    {
        var pick = pickButton = new Button { Content = Ui.Badge(icon, 48, Ui.TintOf(Get("Title").Value)), Padding = new Thickness(4), Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };
        void ChooseIcon() => ChangeIcon(pick);
        pick.Click += (_, _) => ChooseIcon();
        body.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { pick, Ui.Button(L.T("change_icon"), ChooseIcon) } });
        body.Children.Add(Input(L.T("title"), "Title"));
        body.Children.Add(Input(L.T("user_name"), "UserName"));
        var password = Get("Password");
        var box = new PasswordBox { Header = L.T("password"), Password = password.Value };
        var quality = new ContentControl { HorizontalContentAlignment = HorizontalAlignment.Stretch };
        void Strength() => quality.Content = password.Value.Length > 0 ? Ui.Quality(password.Value) : null;
        box.PasswordChanged += (_, _) => { password.Value = box.Password; model.Touch(); Strength(); };
        Strength();
        var generate = new Button { Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = Ui.Refresh, FontSize = 14 }, new TextBlock { Text = L.T("generate_password") } } } };
        generate.Click += async (_, _) =>
        {
            if (await Dialogs.Generate() is { } made) box.Password = made;
        };
        body.Children.Add(WithEye(box));
        body.Children.Add(quality);
        body.Children.Add(generate);
        body.Children.Add(Input(L.T("website"), "URL"));
        body.Children.Add(Input(L.T("notes"), "Notes", true));
        body.Children.Add(ExpiryRow());
    }

    /// The box with an eye button that keeps the value shown until pressed again. The built-in Peek button
    /// shows it only while held, and WinUI hides that button for a value that was not typed in this session.
    static Grid WithEye(PasswordBox box)
    {
        box.PasswordRevealMode = PasswordRevealMode.Hidden;
        var glyph = new FontIcon { Glyph = Ui.Show, FontSize = 14 };
        var eye = new Microsoft.UI.Xaml.Controls.Primitives.ToggleButton { Content = glyph, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(6, 0, 0, 0) };
        ToolTipService.SetToolTip(eye, L.T("show_password"));
        eye.Click += (_, _) =>
        {
            var shown = eye.IsChecked == true;
            box.PasswordRevealMode = shown ? PasswordRevealMode.Visible : PasswordRevealMode.Hidden;
            glyph.Glyph = shown ? Ui.Hide : Ui.Show;
            ToolTipService.SetToolTip(eye, L.T(shown ? "hide_password" : "show_password"));
        };
        var row = new Grid { ColumnDefinitions = { new ColumnDefinition(), new ColumnDefinition { Width = GridLength.Auto } } };
        row.Children.Add(box);
        Grid.SetColumn(eye, 1);
        row.Children.Add(eye);
        return row;
    }

    void SetIcon(IconRef r)
    {
        icon = r;
        if (pickButton != null) pickButton.Content = Ui.Badge(icon, 48, Ui.TintOf(Get("Title").Value));
    }

    /// For the tests.
    public IconRef Icon => icon;
    public void Type(string key, string text) => boxes[key].Text = text;
    public void PickByHand(IconRef r) { manualIcon = true; SetIcon(r); }

    async void ChangeIcon(Button button)
    {
        if (await Dialogs.PickIcon(icon, Get("Title").Value + " " + Get("URL").Value) is { } chosen) { manualIcon = true; SetIcon(chosen); }
    }

    UIElement ExpiryRow()
    {
        var toggle = new ToggleSwitch { Header = L.T("expiry"), IsOn = expiry != null };
        var date = new CalendarDatePicker { Visibility = expiry != null ? Visibility.Visible : Visibility.Collapsed };
        if (expiry != null) date.Date = DateTimeOffset.FromUnixTimeSeconds(expiry.Value);
        toggle.Toggled += (_, _) =>
        {
            date.Visibility = toggle.IsOn ? Visibility.Visible : Visibility.Collapsed;
            if (toggle.IsOn) { expiry ??= AppModel.Now() + 365L * 24 * 3600; date.Date = DateTimeOffset.FromUnixTimeSeconds(expiry.Value); }
            else expiry = null;
        };
        date.DateChanged += (_, args) => { if (args.NewDate is { } n && toggle.IsOn) expiry = new DateTimeOffset(n.Year, n.Month, n.Day, 0, 0, 0, TimeSpan.Zero).ToUnixTimeSeconds(); };
        return new StackPanel { Spacing = 6, Children = { toggle, date } };
    }

    /// The parts that change shape: one-time codes, files and more fields.
    void BuildDynamic()
    {
        dynamic.Children.Clear();
        // One-time codes
        dynamic.Children.Add(Ui.Heading(L.T("one_time_codes")));
        var codes = new StackPanel { Padding = new Thickness(16, 12, 16, 12), Spacing = 8 };
        if (lines.Any(l => IsOtp(l.Key)))
        {
            codes.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 16, Children = { new TextBlock { Text = L.T("codes_set"), VerticalAlignment = VerticalAlignment.Center }, Ui.Button(L.T("remove"), () => { lines.RemoveAll(l => IsOtp(l.Key)); BuildDynamic(); }) } });
        }
        else
        {
            codes.Children.Add(Ui.Hint(L.T("codes_text")));
            codes.Children.Add(Ui.Button(L.T("enter_key"), SetKey));
        }
        dynamic.Children.Add(Ui.Card(codes));
        // Attachments
        dynamic.Children.Add(Ui.Heading(L.T("attachments")));
        var rows = new List<UIElement>();
        foreach (var f in files.ToList())
        {
            var grid = new Grid { Padding = new Thickness(16, 4, 8, 4) };
            grid.ColumnDefinitions.Add(new ColumnDefinition());
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            grid.Children.Add(new TextBlock { Text = f.Name, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
            var remove = Ui.IconButton(Ui.Delete, L.T("remove"), () => { files.Remove(f); BuildDynamic(); });
            Grid.SetColumn(remove, 1);
            grid.Children.Add(remove);
            rows.Add(grid);
        }
        if (rows.Count > 0) dynamic.Children.Add(Ui.Card(rows.ToArray()));
        dynamic.Children.Add(Ui.Button(L.T("add_file"), AddFile));
        // More fields
        dynamic.Children.Add(Ui.Heading(L.T("more_fields")));
        foreach (var l in lines.Skip(Standard.Length).Where(l => !IsOtp(l.Key)).ToList())
            dynamic.Children.Add(Ui.Card(CustomField(l)));
        dynamic.Children.Add(Ui.Button(L.T("add_field"), () => { lines.Add(new Line("", "", false)); BuildDynamic(); }));
    }

    UIElement CustomField(Line l)
    {
        var panel = new StackPanel { Padding = new Thickness(12), Spacing = 8 };
        var name = new TextBox { Header = L.T("field_name"), Text = l.Key };
        name.TextChanged += (_, _) => { l.Key = name.Text; model.Touch(); };
        var remove = Ui.IconButton(Ui.Delete, L.T("delete_field"), () => { lines.Remove(l); BuildDynamic(); });
        var top = new Grid { ColumnSpacing = 8 };
        top.ColumnDefinitions.Add(new ColumnDefinition());
        top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        top.Children.Add(name);
        Grid.SetColumn(remove, 1);
        remove.VerticalAlignment = VerticalAlignment.Bottom;
        top.Children.Add(remove);
        panel.Children.Add(top);
        if (l.Secret)
        {
            var value = new PasswordBox { Header = L.T("field_value"), Password = l.Value };
            value.PasswordChanged += (_, _) => { l.Value = value.Password; model.Touch(); };
            panel.Children.Add(WithEye(value));
        }
        else
        {
            var value = new TextBox { Header = L.T("field_value"), Text = l.Value, AcceptsReturn = true, TextWrapping = TextWrapping.Wrap };
            value.TextChanged += (_, _) => { l.Value = value.Text; model.Touch(); };
            panel.Children.Add(value);
        }
        var hide = new CheckBox { Content = L.T("hide_value"), IsChecked = l.Secret };
        hide.Click += (_, _) => { l.Secret = hide.IsChecked == true; BuildDynamic(); };
        panel.Children.Add(hide);
        return panel;
    }

    async void SetKey()
    {
        var box = new TextBox { Width = 380, PlaceholderText = "otpauth://… / JBSWY3DP…" };
        var panel = new StackPanel { Spacing = 12, Children = { Ui.Hint(L.T("enter_key_text"), 13), box } };
        if (!await Ui.Ask(L.T("enter_key"), panel, L.T("done"))) return;
        if (KipassCoreMethods.OtpFields(box.Text.Trim()) is not { } json) { model.Say(L.T("not_a_key")); return; }
        lines.RemoveAll(l => IsOtp(l.Key));
        foreach (var (k, v) in JsonNode.Parse(json)!.AsObject()) lines.Add(new Line(k, v!.GetValue<string>(), k == "TimeOtp-Secret-Base32"));
        BuildDynamic();
    }

    async void AddFile()
    {
        var path = await Pick_Open();
        if (path == null) return;
        try
        {
            var info = new FileInfo(path);
            if (info.Length > MaxFile) { model.Say(L.T("file_too_big")); return; }
            var name = info.Name;
            var stem = Path.GetFileNameWithoutExtension(name);
            var ext = Path.GetExtension(name);
            for (var n = 2; files.Any(f => f.Name == name); n++) name = $"{stem} ({n}){ext}";
            files.Add((name, File.ReadAllBytes(path)));
            BuildDynamic();
        }
        catch { model.Say(L.T("file_unreadable")); }
    }

    static Task<string?> Pick_Open() => KiPass.Pick.Open("*");

    async void Cancel()
    {
        if (Snapshot() != snapshot && !await Ui.Ask(L.T("discard_changes"), null, L.T("discard"), L.T("keep_editing"), accent: false)) return;
        owner.CloseEdit();
    }

    public void Saved(bool ok) => save.IsEnabled = !ok;

    void Save()
    {
        // The form closes once the change is shown; a second click before that must not add the entry twice.
        save.IsEnabled = false;
        var changed = originalFiles.SequenceEqual(files.Select(f => f.Name)) is false || files.Any(f => f.Data != null);
        var o = new JsonObject
        {
            ["id"] = entry?.Id,
            ["group"] = home.Id,
            ["fields"] = new JsonArray(lines.Where(l => l.Key.Trim().Length > 0).Select(l => (JsonNode)new JsonObject { ["key"] = l.Key.Trim(), ["value"] = l.Value, ["secret"] = l.Secret }).ToArray()),
            ["expiry"] = expiry,
            ["attachments"] = changed ? new JsonArray(files.Select(f => (JsonNode)new JsonObject { ["name"] = f.Name, ["data"] = f.Data == null ? null : Convert.ToBase64String(f.Data) }).ToArray()) : null,
        };
        // An icon left as it was keeps a picture of the database that is not of the KiPass set.
        foreach (var (k, v) in icon == (entry?.Icon ?? new IconRef(0, null)) && entry != null ? new JsonObject { ["icon"] = icon.Id } : JsonNode.Parse(Dialogs.IconJson(icon))!.AsObject())
            o[k] = v?.DeepClone();
        owner.SaveEntry(this, entry, o.ToJsonString());
    }
}
