using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace KiPass.Views;

/// One entry: its fields with copy buttons, the one-time code, attachments, categories, dates and history.
internal sealed class EntryView : UserControl
{
    static readonly string[] Known = ["Title", "UserName", "Password", "URL", "Notes"];
    readonly AppModel model = AppModel.I;
    readonly MainView owner;
    readonly Entry entry;
    readonly bool inBin;
    TextBlock? code;
    ProgressBar? left;
    TextBlock? leftText;

    public EntryView(MainView owner, Entry e, bool inBin)
    {
        this.owner = owner;
        entry = e;
        this.inBin = inBin;
        var json = model.Db!.Entry(e.Id);
        if (json == null) { Content = new TextBlock { Text = L.T("select_entry"), Margin = new Thickness(24) }; return; }
        var d = Parse.Details(json);
        var body = new StackPanel { Spacing = 4, Padding = new Thickness(24, 12, 24, 32), MaxWidth = 760, HorizontalAlignment = HorizontalAlignment.Stretch };
        body.Children.Add(Header(d));
        Field? Of(string key) => d.Fields.FirstOrDefault(f => f.Key == key && !f.Empty);
        var main = new List<UIElement>();
        if (Of("UserName") is { } user) main.Add(Plain(L.T("user_name"), user.Value));
        if (Of("Password") != null) main.Add(Secret(L.T("password"), "Password"));
        if (d.HasTotp) main.Add(OneTimeCode());
        if (Of("URL") is { } url) main.Add(Website(url.Value));
        Block(body, main);
        if (!inBin) Block(body, [Groups(d)]);
        var others = d.Fields.Where(f => !f.Empty && !Known.Contains(f.Key) && !(d.HasTotp && (f.Key == "otp" || f.Key.StartsWith("TimeOtp-")))).Select(f => f.Secret ? Secret(f.Key, f.Key) : Plain(f.Key, f.Value)).ToList();
        Block(body, others);
        var info = new List<UIElement>();
        if (Of("Notes") is { } notes) info.Add(Value(L.T("notes"), Selectable(notes.Value)));
        var groupTags = model.Root!.Groups.SelectMany(g => g.Lines()).Select(l => l.Group.Tag).ToHashSet();
        var tags = d.Tags.Where(t => !groupTags.Contains(t)).ToList();
        if (tags.Count > 0) info.Add(Value(L.T("tags"), Selectable(string.Join(", ", tags))));
        Block(body, info);
        Block(body, d.Attachments.Select(a => Value(L.T("attachment"), new TextBlock { Text = a }, Ui.IconButton(Ui.Save, L.T("save_file"), () => SaveAttachment(a)))).ToList());
        var dates = new StackPanel { Margin = new Thickness(4, 8, 0, 0) };
        if (d.Expiry is { } x) dates.Children.Add(Ui.Hint($"{L.T(x < AppModel.Now() ? "expired" : "expires")}: {Ui.Date(x)}"));
        if (d.Modified is { } m) dates.Children.Add(Ui.Hint($"{L.T("modified")}: {Ui.Date(m)}"));
        if (d.Created is { } c) dates.Children.Add(Ui.Hint($"{L.T("created")}: {Ui.Date(c)}"));
        body.Children.Add(dates);
        var history = Parse.History(model.Db.History(e.Id));
        if (history.Count > 0 && !inBin) body.Children.Add(History(history));
        Content = Ui.Scroll(body);
        Tick();
    }

    UIElement Header(Details d)
    {
        var grid = new Grid { ColumnSpacing = 16, Margin = new Thickness(0, 0, 0, 12) };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.Children.Add(Ui.Badge(entry.Icon, 64, Ui.TintOf(entry.Title)));
        var text = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        text.Children.Add(new TextBlock { Text = entry.Title.Length > 0 ? entry.Title : L.T("no_title"), Style = Ui.Style("TitleTextBlockStyle"), TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true });
        if (d.Path.Count > 0) text.Children.Add(Ui.Hint(string.Join(" › ", d.Path)));
        Grid.SetColumn(text, 1);
        grid.Children.Add(text);
        var bar = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4, Margin = new Thickness(0, 12, 0, 0) };
        if (inBin)
        {
            bar.Children.Add(Ui.Button(L.T("restore"), () => owner.RestoreEntry(entry), true));
            bar.Children.Add(Ui.Button(L.T("delete_forever"), () => owner.Delete(entry, true)));
        }
        else
        {
            bar.Children.Add(Ui.Button(L.T("edit_entry"), () => owner.Edit(entry), true));
            bar.Children.Add(Ui.IconButton(Ui.Delete, L.T("delete_entry"), () => owner.Delete(entry, false)));
            var more = Ui.IconButton(Ui.More, L.T("more"), () => { });
            var menu = new MenuFlyout();
            var copy = new MenuFlyoutItem { Text = L.T("duplicate"), Icon = new FontIcon { Glyph = Ui.Copy } };
            copy.Click += (_, _) => owner.Duplicate(entry);
            menu.Items.Add(copy);
            more.Flyout = menu;
            bar.Children.Add(more);
        }
        var all = new StackPanel();
        all.Children.Add(grid);
        all.Children.Add(bar);
        return all;
    }

    static void Block(StackPanel body, IList<UIElement> rows)
    {
        if (rows.Count == 0) return;
        var card = Ui.Card(rows.ToArray());
        card.Margin = new Thickness(0, 0, 0, 12);
        body.Children.Add(card);
    }

    static TextBlock Selectable(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true };

    /// A label with a value and buttons on the right.
    static UIElement Value(string label, UIElement value, params UIElement[] buttons)
    {
        var grid = new Grid { Padding = new Thickness(16, 8, 8, 8), MinHeight = 60, ColumnSpacing = 4 };
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        var text = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        text.Children.Add(Ui.Hint(label));
        text.Children.Add(value);
        grid.Children.Add(text);
        foreach (var b in buttons)
        {
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            Grid.SetColumn((FrameworkElement)b, grid.ColumnDefinitions.Count - 1);
            ((FrameworkElement)b).VerticalAlignment = VerticalAlignment.Center;
            grid.Children.Add(b);
        }
        return grid;
    }

    UIElement Plain(string label, string value) => Value(label, Selectable(value), Ui.IconButton(Ui.Copy, L.T("copy"), () => Pasteboard.Copy(value, false)));

    UIElement Secret(string label, string key)
    {
        var text = new TextBlock { Text = "••••••••••", IsTextSelectionEnabled = false };
        var visible = false;
        var toggle = Ui.IconButton(Ui.Show, L.T("show_password"), () => { });
        toggle.Click += (_, _) =>
        {
            visible = !visible;
            text.Text = visible ? model.Db!.Value(entry.Id, key) ?? "" : "••••••••••";
            text.FontFamily = visible ? new FontFamily("Consolas") : text.FontFamily;
            text.IsTextSelectionEnabled = visible;
            ((FontIcon)toggle.Content).Glyph = visible ? Ui.Hide : Ui.Show;
        };
        return Value(label, text, toggle, Ui.IconButton(Ui.Copy, L.T("copy"), () => Pasteboard.Copy(model.Db!.Value(entry.Id, key) ?? "", true)));
    }

    UIElement Website(string url)
    {
        var open = Ui.IconButton(Ui.Open, L.T("open_website"), async () =>
        {
            var address = url.Contains("://") ? url : "https://" + url;
            // Only web addresses start a program: a stored file: or other address would run something on the PC.
            if (Uri.TryCreate(address, UriKind.Absolute, out var uri) && (uri.Scheme == "http" || uri.Scheme == "https")) await Windows.System.Launcher.LaunchUriAsync(uri);
            else model.Say(L.T("no_app"));
        });
        return Value(L.T("website"), Selectable(url), open, Ui.IconButton(Ui.Copy, L.T("copy"), () => Pasteboard.Copy(url, false)));
    }

    UIElement OneTimeCode()
    {
        code = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource AccentTextFillColorPrimaryBrush}' FontSize='26' FontFamily='Consolas'");
        left = new ProgressBar { Minimum = 0, Maximum = 1, Width = 80, VerticalAlignment = VerticalAlignment.Center };
        leftText = Ui.Hint("");
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { code, left, leftText } };
        return Value(L.T("one_time_code"), row, Ui.IconButton(Ui.Copy, L.T("copy"), () => Pasteboard.Copy(model.Db!.Totp(entry.Id, AppModel.Now())?.Code ?? "", true)));
    }

    /// Called every second: the code and the time left.
    public void Tick()
    {
        if (code == null || !model.Unlocked) return;
        var t = model.Db!.Totp(entry.Id, AppModel.Now());
        if (t == null) return;
        var half = (t.Code.Length + 1) / 2;
        code.Text = t.Code[..half] + " " + t.Code[half..];
        left!.Value = (double)t.SecondsLeft / t.Period;
        leftText!.Text = t.SecondsLeft + " s";
    }

    UIElement Groups(Details d)
    {
        var names = model.Root!.Groups.SelectMany(g => g.Lines()).Select(l => l.Group).Where(g => g.Has(entry)).Select(g => g.Name).ToList();
        var edit = Ui.IconButton(Ui.Edit, L.T("choose_groups"), () => owner.SetGroups(entry));
        return Value(L.T("groups"), Selectable(names.Count > 0 ? string.Join(", ", names) : L.T("no_groups")), edit);
    }

    async void SaveAttachment(string name)
    {
        var path = await Pick.Save(Path.GetFileNameWithoutExtension(name), Path.GetExtension(name) is { Length: > 1 } ext ? ext : ".bin", L.T("attachment"));
        if (path == null) return;
        try
        {
            File.WriteAllBytes(path, model.Db!.Attachment(entry.Id, name) ?? throw new IOException());
            model.Say(L.T("file_saved"));
        }
        catch { model.Say(L.T("save_failed")); }
    }

    UIElement History(List<HistoryItem> versions)
    {
        var rows = versions.Select((v, i) =>
        {
            var date = v.Modified is { } m ? Ui.Date(m) : "";
            var summary = string.Join(" · ", new[] { v.Title, v.User, v.Url, L.T(v.SamePassword ? "same_password" : "other_password") }.Where(s => s.Length > 0));
            var grid = new Grid { Padding = new Thickness(16, 8, 8, 8), ColumnSpacing = 8 };
            grid.ColumnDefinitions.Add(new ColumnDefinition());
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            grid.Children.Add(new StackPanel { Children = { new TextBlock { Text = date }, Ui.Hint(summary) } });
            var restore = Ui.Button(L.T("restore"), () => owner.RestoreVersion(entry, i, date));
            Grid.SetColumn(restore, 1);
            grid.Children.Add(restore);
            return (UIElement)grid;
        }).ToArray();
        return new Expander { Header = L.T("history_count", versions.Count), Content = new StackPanel { Children = { Ui.Card(rows) } }, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 8, 0, 0) };
    }
}
