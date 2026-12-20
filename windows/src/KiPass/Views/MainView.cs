using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using uniffi.kipass_core;

namespace KiPass.Views;

/// A list of its own instead of a group.
internal enum Special { None, Codes, Expired, Bin }

/// The open database: the side menu (lists and groups), the entry list with the search box and the entry beside it.
internal sealed class MainView : Grid
{
    readonly AppModel model = AppModel.I;
    readonly NavigationView nav = new() { PaneDisplayMode = NavigationViewPaneDisplayMode.Left, OpenPaneLength = 280, IsBackButtonVisible = NavigationViewBackButtonVisible.Collapsed, IsPaneToggleButtonVisible = false, IsSettingsVisible = true };
    readonly Grid content = new();
    readonly TextBlock title = new() { Style = Ui.Style("SubtitleTextBlockStyle"), TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    readonly AutoSuggestBox search = new() { PlaceholderText = L.T("search"), QueryIcon = new SymbolIcon(Symbol.Find) };
    readonly ListView list = new() { SelectionMode = ListViewSelectionMode.Single };
    readonly TextBlock empty = Ui.Hint("", 14); // lies over the list: it must not take the mouse
    readonly ContentControl detail = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch };
    readonly Button newEntry = new() { HorizontalAlignment = HorizontalAlignment.Right };
    readonly Button emptyBin = new() { Content = L.T("empty_bin"), HorizontalAlignment = HorizontalAlignment.Right };
    readonly ProgressRing saving = new() { IsActive = true, Width = 18, Height = 18, Visibility = Visibility.Collapsed };
    readonly Grid listPane = new() { Width = 380 };
    readonly Dictionary<string, TextBlock> codes = [];
    readonly Microsoft.UI.Dispatching.DispatcherQueueTimer ticker;
    readonly Dictionary<object, NavigationViewItem> items = new();

    readonly DropDownButton switcher = new() { HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, Margin = new Thickness(12, 8, 12, 4) };
    // Where each open database was left: switching brings it back.
    readonly Dictionary<Session, (string? Group, Special Special, string? Entry, string Query, bool Settings)> places = [];
    Session? shownSession;
    string switcherKey = "";

    Group? group;
    Special special;
    bool settings, suppress;
    string query = "";
    Entry? entry;
    Group? shownRoot;
    List<Entry> shown = [];

    public MainView()
    {
        nav.Content = content;
        Children.Add(nav);
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition());
        BuildListPane();
        content.Children.Add(listPane);
        Grid.SetColumn(detail, 1);
        content.Children.Add(detail);
        nav.ItemInvoked += (_, a) =>
        {
            if (a.IsSettingsInvoked) { GoSettings(); return; }
            switch (a.InvokedItemContainer?.Tag)
            {
                case "all": GoGroup(null); break;
                case Special s: GoSpecial(s); break;
                case Group g: GoGroup(g); break;
            }
        };
        nav.PaneHeader = switcher;
        nav.PaneFooter = Footer();
        model.Changed += OnChanged;
        ticker = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread().CreateTimer();
        ticker.Interval = TimeSpan.FromSeconds(1);
        ticker.Tick += (_, _) => Tick();
        ticker.Start();
        Unloaded += (_, _) => { model.Changed -= OnChanged; ticker.Stop(); };
        Loaded += (_, _) => FocusSearch();
        shownSession = model.Cur;
        BuildSwitcher();
        Refresh();
    }

    UIElement Footer()
    {
        var lockButton = Ui.Button(L.T("lock"), () => model.Lock());
        lockButton.Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = Ui.Lock, FontSize = 14 }, new TextBlock { Text = L.T("lock") } } };
        lockButton.HorizontalAlignment = HorizontalAlignment.Stretch;
        var add = Ui.Button(L.T("new_group"), () => EditGroup(null));
        add.HorizontalAlignment = HorizontalAlignment.Stretch;
        var panel = new StackPanel { Spacing = 6, Margin = new Thickness(12, 4, 12, 4) };
        panel.Children.Add(saving);
        panel.Children.Add(add);
        panel.Children.Add(lockButton);
        return panel;
    }

    void BuildListPane()
    {
        listPane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        listPane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        listPane.RowDefinitions.Add(new RowDefinition());
        newEntry.Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { new FontIcon { Glyph = Ui.Add, FontSize = 14 }, new TextBlock { Text = L.T("new_entry") } } };
        newEntry.Style = Ui.Style("AccentButtonStyle");
        newEntry.Click += (_, _) => Edit(null);
        emptyBin.Click += async (_, _) =>
        {
            if (await Ui.Ask(L.T("empty_bin_question"), null, L.T("empty_bin"), accent: false)) { entry = null; await model.Change((b, k) => KipassCoreMethods.EmptyBin(b, k, AppModel.Now())); }
        };
        var head = new Grid { Margin = new Thickness(16, 12, 16, 4), ColumnSpacing = 8 };
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(title);
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { emptyBin, newEntry } };
        Grid.SetColumn(buttons, 1);
        head.Children.Add(buttons);
        listPane.Children.Add(head);
        search.Margin = new Thickness(16, 4, 16, 8);
        search.TextChanged += (s, a) =>
        {
            if (a.Reason != AutoSuggestionBoxTextChangeReason.UserInput) return;
            query = s.Text.Trim();
            model.Touch();
            RenderList();
        };
        Grid.SetRow(search, 1);
        listPane.Children.Add(search);
        list.SelectionChanged += (_, _) =>
        {
            if (suppress || list.SelectedItem is not ListViewItem { Tag: Entry e }) return;
            ShowEntry(e);
        };
        var body = new Grid { Children = { list, empty } };
        empty.Margin = new Thickness(24, 16, 24, 0);
        empty.IsHitTestVisible = false;
        empty.VerticalAlignment = VerticalAlignment.Top;
        Grid.SetRow(body, 2);
        listPane.Children.Add(body);
    }

    // Navigation

    public void GoGroup(Group? g) { group = g; special = Special.None; Leave(); }
    public void GoSpecial(Special s) { group = null; special = s; Leave(); }

    public void GoSettings()
    {
        settings = true;
        entry = null;
        Render();
    }

    void Leave()
    {
        settings = false;
        entry = null;
        query = "";
        search.Text = "";
        Render();
    }

    public void ShowEntry(Entry e)
    {
        settings = false;
        entry = e;
        RenderDetail();
        SelectInList();
    }

    public void Edit(Entry? e)
    {
        settings = false;
        var home = e == null ? group ?? model.Root! : model.Root!.Lines().Select(l => l.Group).FirstOrDefault(g => g.Entries.Contains(e)) ?? model.Root!;
        detail.Content = new EditView(this, e, home);
    }

    public void CloseEdit() => RenderDetail();

    // Drawing

    void OnChanged()
    {
        saving.Visibility = model.Saving ? Visibility.Visible : Visibility.Collapsed;
        if (!model.Unlocked) return;
        BuildSwitcher();
        if (!ReferenceEquals(shownSession, model.Cur)) Arrive();
        if (ReferenceEquals(shownRoot, model.Root)) return;
        Refresh();
    }

    /// Another database came to the screen: the place it was left at comes back.
    void Arrive()
    {
        if (shownSession != null) places[shownSession] = (group?.Id, special, entry?.Id, query, settings);
        shownSession = model.Cur;
        var (g, sp, e, q, st) = places.TryGetValue(shownSession!, out var p) ? p : (null, Special.None, null, "", false);
        var root = model.Root!;
        group = g == null ? null : root.Lines().Select(l => l.Group).FirstOrDefault(x => x.Id == g);
        special = sp;
        entry = e == null ? null : Find(e);
        query = q;
        settings = st;
        search.Text = q;
        detail.Content = null;
        shownRoot = null;
    }

    /// For the tests: opens the database list under the switcher.
    public void ShowSwitcher() => switcher.Flyout.ShowAt(switcher);

    public void HideSwitcher() => switcher.Flyout.Hide();

    /// For the tests: points across the first row of the list that do not land on the row (or something inside it).
    public int RowGaps()
    {
        if (list.Items.FirstOrDefault() is not ListViewItem item || item.ActualWidth == 0) return -1;
        var root = XamlRoot.Content;
        var origin = item.TransformToVisual(root).TransformPoint(new Windows.Foundation.Point(0, 0));
        var gaps = 0;
        foreach (var fx in new[] { 0.03, 0.2, 0.45, 0.7, 0.8, 0.97 })
            foreach (var fy in new[] { 0.2, 0.5, 0.8 })
            {
                var hit = Microsoft.UI.Xaml.Media.VisualTreeHelper.FindElementsInHostCoordinates(new Windows.Foundation.Point(origin.X + item.ActualWidth * fx, origin.Y + item.ActualHeight * fy), root).FirstOrDefault();
                DependencyObject? up = hit;
                while (up != null && !ReferenceEquals(up, item)) up = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(up);
                if (up == null) gaps++;
            }
        return gaps;
    }

    /// After an unlock the person can search at once.
    public void FocusSearch() => DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
    {
        if (IsLoaded) search.Focus(FocusState.Programmatic);
    });

    /// For the tests: the focus is in the search box (its inner text box).
    public bool SearchFocused
    {
        get
        {
            DependencyObject? up = Microsoft.UI.Xaml.Input.FocusManager.GetFocusedElement(XamlRoot) as DependencyObject;
            while (up != null && !ReferenceEquals(up, search)) up = VisualTreeHelper.GetParent(up);
            return up != null;
        }
    }

    internal EditView? Editor => detail.Content as EditView;

    public bool Editing => detail.Content is EditView;

    public string? CurrentEntryId => entry?.Id;

    void BuildSwitcher()
    {
        var key = string.Join("|", model.Sessions.Select(s => s.Path)) + "|" + model.Cur?.Path;
        if (key == switcherKey) return;
        switcherKey = key;
        switcher.Content = new TextBlock { Text = model.Cur is { } c ? Prefs.Label(c.Path) : "", TextTrimming = TextTrimming.CharacterEllipsis };
        var menu = new MenuFlyout();
        foreach (var s in model.Sessions)
        {
            var item = new ToggleMenuFlyoutItem { Text = Prefs.Label(s.Path), IsChecked = ReferenceEquals(s, model.Cur) };
            ToolTipService.SetToolTip(item, s.Path);
            item.Click += (_, _) =>
            {
                if (detail.Content is EditView)
                {
                    model.Say(L.T("finish_editing"));
                    switcherKey = ""; // the check mark moved with the click
                    BuildSwitcher();
                }
                else model.Switch(s);
            };
            menu.Items.Add(item);
        }
        menu.Items.Add(new MenuFlyoutSeparator());
        var other = new MenuFlyoutItem { Text = L.T("open_another_database") + "…" };
        other.Click += async (_, _) =>
        {
            if (detail.Content is EditView) { model.Say(L.T("finish_editing")); return; }
            if (await Dialogs.OpenAnother() is { } problem) model.Say(L.T(problem));
        };
        menu.Items.Add(other);
        switcher.Flyout = menu;
    }

    /// Rebuilds everything from the tree; also after a theme change, which colours the icons.
    public void Refresh()
    {
        if (model.Root == null) return;
        shownRoot = model.Root;
        // Find the place again in the new tree.
        group = group == null ? null : model.Root.Lines().Select(l => l.Group).FirstOrDefault(g => g.Id == group.Id);
        if (entry != null) entry = Find(entry.Id);
        if (special == Special.Bin && model.Root.Bin == null) special = Special.None;
        BuildNav();
        Render(keepEditor: detail.Content is EditView);
    }

    Entry? Find(string id) => model.Root!.AllEntries().Concat(model.Root.Bin?.AllEntries() ?? []).FirstOrDefault(e => e.Id == id);

    NavigationViewItem Item(string text, string drawable, object tag, Tint tint)
    {
        var item = new NavigationViewItem { Content = text, Tag = tag, Icon = Ui.Symbol(drawable, 20, tint.Icon) };
        items[tag] = item;
        return item;
    }

    void BuildNav()
    {
        var root = model.Root!;
        nav.MenuItems.Clear();
        items.Clear();
        var plain = Ui.TintOf("");
        nav.MenuItems.Add(Item(L.T("all_entries"), Ui.Drawable(new IconRef(57, null)), "all", Ui.TintOf("all")));
        nav.MenuItems.Add(Item(L.T("one_time_codes"), Ui.Drawable(new IconRef(39, null)), Special.Codes, Ui.TintOf("codes")));
        nav.MenuItems.Add(Item(L.T("expired_entries"), Ui.Drawable(new IconRef(45, null)), Special.Expired, Ui.TintOf("expired")));
        nav.MenuItems.Add(Item(L.T("recycle_bin"), Ui.Drawable(new IconRef(43, null)), Special.Bin, Ui.TintOf("bin")));
        nav.MenuItems.Add(new NavigationViewItemSeparator());
        nav.MenuItems.Add(new NavigationViewItemHeader { Content = L.T("groups") });
        foreach (var g in root.Groups) nav.MenuItems.Add(GroupItem(g));
    }

    NavigationViewItem GroupItem(Group g)
    {
        var item = Item(g.Name, Ui.Drawable(g.Icon), g, Ui.TintOf(g.Name));
        item.IsExpanded = true;
        foreach (var c in g.Groups) item.MenuItems.Add(GroupItem(c));
        var menu = new MenuFlyout();
        var rename = new MenuFlyoutItem { Text = L.T("edit_group") };
        rename.Click += (_, _) => EditGroup(g);
        var delete = new MenuFlyoutItem { Text = L.T("delete_group") };
        delete.Click += (_, _) => DeleteGroup(g);
        menu.Items.Add(rename);
        menu.Items.Add(delete);
        item.ContextFlyout = menu;
        return item;
    }

    void Render(bool keepEditor = false)
    {
        if (model.Root == null) return;
        var key = settings ? null : special != Special.None ? (object)special : (object?)group ?? "all";
        if (key != null && items.TryGetValue(key, out var item)) nav.SelectedItem = item;
        else if (settings) nav.SelectedItem = nav.SettingsItem;
        listPane.Visibility = settings ? Visibility.Collapsed : Visibility.Visible;
        if (settings)
        {
            detail.Content = new SettingsView();
            content.ColumnDefinitions[0].Width = new GridLength(0);
            return;
        }
        content.ColumnDefinitions[0].Width = GridLength.Auto;
        title.Text = query != "" ? L.T("search") : special switch { Special.Codes => L.T("one_time_codes"), Special.Expired => L.T("expired_entries"), Special.Bin => L.T("recycle_bin"), _ => group?.Name ?? L.T("all_entries") };
        newEntry.Visibility = special == Special.Bin ? Visibility.Collapsed : Visibility.Visible;
        emptyBin.Visibility = special == Special.Bin && model.Root.Bin?.AllEntries().Any() == true && query == "" ? Visibility.Visible : Visibility.Collapsed;
        RenderList();
        if (!keepEditor) RenderDetail();
    }

    void RenderList()
    {
        var root = model.Root!;
        var now = AppModel.Now();
        if (query != "")
        {
            var ids = model.Db!.Search(query, now).ToHashSet();
            shown = root.AllEntries().Where(e => ids.Contains(e.Id)).ToList();
        }
        else shown = special switch
        {
            Special.Codes => root.Sorted().Where(e => e.Totp).ToList(),
            Special.Expired => root.Sorted().Where(e => e.Expiry != null && e.Expiry < now).ToList(),
            Special.Bin => (root.Bin?.AllEntries() ?? []).OrderBy(e => e.Title.ToLowerInvariant(), StringComparer.Ordinal).ToList(),
            _ => (group ?? root).Sorted(),
        };
        codes.Clear();
        suppress = true;
        list.Items.Clear();
        // shortcut: the rows are all built at once, without virtualisation; fine for a few thousand entries.
        foreach (var e in shown) list.Items.Add(new ListViewItem { Content = Row(e), Tag = e, HorizontalContentAlignment = HorizontalAlignment.Stretch });
        suppress = false;
        empty.Text = shown.Count > 0 ? "" : L.T(query != "" ? "nothing_found" : special switch { Special.Codes => "no_codes", Special.Expired => "no_expired", Special.Bin => "bin_empty", _ => "empty_group" });
        SelectInList();
    }

    void SelectInList()
    {
        suppress = true;
        list.SelectedItem = entry == null ? null : list.Items.Cast<ListViewItem>().FirstOrDefault(i => ((Entry)i.Tag).Id == entry.Id);
        suppress = false;
    }

    void RenderDetail()
    {
        if (settings) return;
        detail.Content = entry == null ? Centered(Ui.Hint(L.T("select_entry"), 14))
            : new EntryView(this, entry, model.Root!.Bin?.AllEntries().Any(e => e.Id == entry.Id) == true);
    }

    static T Centered<T>(T e) where T : FrameworkElement
    {
        e.HorizontalAlignment = HorizontalAlignment.Center;
        e.VerticalAlignment = VerticalAlignment.Center;
        return e;
    }

    UIElement Row(Entry e)
    {
        var expired = e.Expiry != null && e.Expiry < AppModel.Now();
        // A null background is not hit-testable: the gaps of the row would not react to the mouse.
        var grid = new Grid { ColumnSpacing = 12, Padding = new Thickness(0, 4, 0, 4), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(Ui.Badge(e.Icon, 40, Ui.TintOf(e.Title)));
        var text = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        text.Children.Add(new TextBlock { Text = e.Title.Length > 0 ? e.Title : L.T("no_title"), TextTrimming = TextTrimming.CharacterEllipsis });
        var second = expired ? $"{L.T("expired")}: {Ui.Date(e.Expiry!.Value)}" : e.User;
        if (second.Length > 0) text.Children.Add(Ui.Hint(second));
        ((TextBlock)text.Children[^1]).TextTrimming = TextTrimming.CharacterEllipsis;
        Grid.SetColumn(text, 1);
        grid.Children.Add(text);
        FrameworkElement button;
        if (special == Special.Codes)
        {
            var code = Ui.Xaml<TextBlock>("TextBlock Foreground='{ThemeResource AccentTextFillColorPrimaryBrush}' VerticalAlignment='Center' FontSize='18'");
            codes[e.Id] = code;
            UpdateCode(e.Id, code);
            var b = new Button { Content = code, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };
            b.Click += (_, _) => Pasteboard.Copy(model.Db!.Totp(e.Id, AppModel.Now())?.Code ?? "", true);
            button = b;
        }
        else if (special == Special.Bin) button = new Border { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        else button = Ui.IconButton(Ui.Copy, L.T("copy_password"), () => Pasteboard.Copy(model.Db!.Value(e.Id, "Password") ?? "", true));
        Grid.SetColumn(button, 2);
        grid.Children.Add(button);
        return grid;
    }

    void UpdateCode(string id, TextBlock block)
    {
        var t = model.Db?.Totp(id, AppModel.Now());
        if (t == null) return;
        var half = (t.Code.Length + 1) / 2;
        block.Text = t.Code[..half] + " " + t.Code[half..];
    }

    void Tick()
    {
        if (!model.Unlocked) return;
        foreach (var (id, block) in codes) UpdateCode(id, block);
        (detail.Content as EntryView)?.Tick();
    }

    // Changes

    async void EditGroup(Group? g)
    {
        var name = new TextBox { Header = L.T("group_name"), Text = g?.Name ?? "", Width = 340 };
        var icon = g?.Icon ?? new IconRef(48, null);
        var pick = new Button { Content = Ui.Badge(icon, 40, Ui.TintOf(name.Text)) };
        var manual = false; // a new category's icon follows its name until the person picks one
        pick.Click += async (_, _) =>
        {
            if (await Dialogs.PickIcon(icon, name.Text) is { } chosen) { icon = chosen; manual = true; }
            pick.Content = Ui.Badge(icon, 40, Ui.TintOf(name.Text));
        };
        name.TextChanged += (_, _) =>
        {
            if (g != null || manual) return;
            icon = Dialogs.FollowText(name.Text, 48);
            pick.Content = Ui.Badge(icon, 40, Ui.TintOf(name.Text));
        };
        var panel = new StackPanel { Spacing = 12, Children = { name, new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { pick, new TextBlock { Text = L.T("change_icon"), VerticalAlignment = VerticalAlignment.Center } } } } };
        if (!await Ui.Ask(L.T(g == null ? "new_group" : "edit_group"), panel, L.T("save")) || name.Text.Trim().Length == 0) return;
        var json = Dialogs.IconJson(icon);
        var parent = model.Root!.Id;
        var text = name.Text.Trim();
        await model.Change((b, k) => KipassCoreMethods.SaveGroup(b, k, g?.Id ?? "", parent, text, json, AppModel.Now()), done: tree =>
        {
            if (g != null) return;
            group = tree.Groups.FirstOrDefault(x => x.Name == text && x.Entries.Count == 0 && x.Groups.Count == 0) ?? group;
            special = Special.None;
        });
    }

    async void DeleteGroup(Group g)
    {
        if (!await Ui.Ask(L.T("delete_group_question", g.Name), Ui.Text(L.T("delete_group_text")), L.T("delete"), accent: false)) return;
        if (group?.Id == g.Id) group = null;
        await model.Change((b, k) => KipassCoreMethods.DeleteItem(b, k, g.Id, true, L.T("recycle_bin"), AppModel.Now()));
    }

    public async void Delete(Entry e, bool inBin)
    {
        var question = inBin ? "delete_forever_question" : "delete_entry_question";
        if (!await Ui.Ask(L.T(question), Ui.Text(L.T(inBin ? "delete_forever_text" : "delete_entry_text")), L.T(inBin ? "delete_forever" : "delete"), accent: false)) return;
        entry = null;
        await model.Change((b, k) => KipassCoreMethods.DeleteItem(b, k, e.Id, false, L.T("recycle_bin"), AppModel.Now()));
    }

    public async void Duplicate(Entry e)
    {
        var old = model.Root!.AllEntries().Select(x => x.Id).ToHashSet();
        await model.Change((b, k) => KipassCoreMethods.DuplicateEntry(b, k, e.Id, L.T("copy_suffix"), AppModel.Now()), done: tree =>
        {
            if (tree.AllEntries().FirstOrDefault(x => !old.Contains(x.Id)) is { } copy) entry = copy;
        });
    }

    public async void RestoreVersion(Entry e, int index, string date)
    {
        if (!await Ui.Ask(L.T("restore_version_question", date), Ui.Text(L.T("restore_version_text")), L.T("restore"))) return;
        await model.Change((b, k) => KipassCoreMethods.RestoreVersion(b, k, e.Id, (uint)index, AppModel.Now()));
        RenderDetail();
    }

    public async void RestoreEntry(Entry e)
    {
        var to = await Dialogs.ChooseGroup(model.Root!, L.T("restore_to"));
        if (to == null) return;
        await model.Change((b, k) => KipassCoreMethods.MoveEntry(b, k, e.Id, to.Id, AppModel.Now()), done: tree => entry = tree.AllEntries().FirstOrDefault(x => x.Id == e.Id));
    }

    public async void SetGroups(Entry e)
    {
        var all = model.Root!.Groups.SelectMany(g => g.Lines()).Select(l => l.Group).ToList();
        var now = all.Where(g => g.Has(e)).ToList();
        var chosen = await Dialogs.ChooseGroups(model.Root!, now);
        if (chosen == null || chosen.Select(g => g.Id).OrderBy(x => x).SequenceEqual(now.Select(g => g.Id).OrderBy(x => x))) return;
        // The entry stays where it is if it can; otherwise the first chosen group becomes its place.
        var home = chosen.FirstOrDefault(g => g.Entries.Contains(e)) ?? all.FirstOrDefault(chosen.Contains) ?? model.Root!;
        var others = chosen.Where(g => g != home).Select(g => g.Id).ToList();
        await model.Change((b, k) => KipassCoreMethods.SetGroups(b, k, e.Id, home.Id, others.ToArray(), AppModel.Now()));
    }

    /// Saves what the editor made and shows the entry.
    public async void SaveEntry(EditView view, Entry? old, string json)
    {
        var before = model.Root!.AllEntries().Select(x => x.Id).ToHashSet();
        var ok = await model.Change((b, k) => KipassCoreMethods.SaveEntry(b, k, json, AppModel.Now()), done: tree =>
        {
            entry = old != null ? tree.AllEntries().FirstOrDefault(x => x.Id == old.Id) : tree.AllEntries().FirstOrDefault(x => !before.Contains(x.Id));
        });
        if (ok) RenderDetail();
        else view.Saved(false);
    }

    public void SelectNew(Entry e) => ShowEntry(e);
}
