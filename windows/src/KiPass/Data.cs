using System.Text.Json;

namespace KiPass;

/// A standard KeePass icon `Id`, or a picture `Custom` of the database; `Own` names it when it is one of the KiPass set.
internal sealed record IconRef(int Id, string? Custom, string? Own = null);

/// `Tag` marks entries that are also in this group; `tagged` has all entries by tag (the Android app's convention).
internal sealed class Group(string id, string name, IconRef icon, List<Group> groups, List<Entry> entries, string tag, Dictionary<string, List<Entry>> tagged)
{
    public string Id { get; } = id;
    public string Name { get; } = name;
    public IconRef Icon { get; } = icon;
    public List<Group> Groups { get; } = groups;
    public List<Entry> Entries { get; } = entries;
    public string Tag { get; } = tag;
    public Group? Bin { get; set; }

    public bool Has(Entry e) => Entries.Contains(e) || e.Tags.Contains(Tag);

    /// This group and the groups inside it with their depth, from top to bottom.
    public IEnumerable<(Group Group, int Depth)> Lines(int depth = 0) =>
        new[] { (this, depth) }.Concat(Groups.SelectMany(g => g.Lines(depth + 1)));

    public IEnumerable<Entry> AllEntries() => Entries.Concat(Groups.SelectMany(g => g.AllEntries()));

    /// The entries of this group, the groups inside it and the ones tagged with its name, by title.
    public List<Entry> Sorted() =>
        AllEntries().Concat(tagged.GetValueOrDefault(Tag) ?? []).Distinct().OrderBy(e => e.Title.ToLowerInvariant(), StringComparer.Ordinal).ToList();
}

internal sealed record Entry(string Id, string Title, string User, string Url, IconRef Icon, List<string> Tags, long? Expiry, bool Totp);

internal sealed record Field(string Key, string Value, bool Secret, bool Empty);

internal sealed record Details(List<string> Path, List<Field> Fields, List<string> Tags, List<string> Attachments, long? Created, long? Modified, long? Expiry, bool HasTotp);

internal sealed record HistoryItem(long? Modified, string Title, string User, string Url, bool SamePassword);

internal static class Parse
{
    static string? Text(JsonElement e, string name) => e.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
    static long? Time(JsonElement e, string name) => e.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.Number ? v.GetInt64() : null;
    static List<string> Strings(JsonElement e, string name) => e.GetProperty(name).EnumerateArray().Select(s => s.GetString()!).ToList();

    /// The root group; the recycle bin hangs on its `Bin` and is not among its groups.
    public static Group Tree(string json)
    {
        using var doc = JsonDocument.Parse(json);
        var o = doc.RootElement;
        var bin = Text(o, "bin");
        var own = o.TryGetProperty("icons", out var icons) ? icons : default;
        IconRef Icon(JsonElement e)
        {
            var custom = Text(e, "custom");
            var name = custom != null && own.ValueKind == JsonValueKind.Object && own.TryGetProperty(custom, out var n) ? n.GetString() : null;
            return new IconRef(e.GetProperty("icon").GetInt32(), custom, string.IsNullOrEmpty(name) ? null : name);
        }
        var tagged = new Dictionary<string, List<Entry>>();
        Group? binGroup = null;
        // Entries in the bin do not count for the categories of their tags.
        Group Make(JsonElement g, bool deleted)
        {
            var groups = new List<Group>();
            foreach (var c in g.GetProperty("groups").EnumerateArray())
            {
                if (c.GetProperty("id").GetString() == bin) binGroup = Make(c, true);
                else groups.Add(Make(c, deleted));
            }
            var entries = g.GetProperty("entries").EnumerateArray().Select(e =>
            {
                var entry = new Entry(e.GetProperty("id").GetString()!, e.GetProperty("title").GetString()!, e.GetProperty("user").GetString()!,
                    e.GetProperty("url").GetString()!, Icon(e), Strings(e, "tags"), Time(e, "expiry"), e.GetProperty("totp").GetBoolean());
                if (!deleted) foreach (var t in entry.Tags) { if (!tagged.TryGetValue(t, out var l)) tagged[t] = l = []; l.Add(entry); }
                return entry;
            }).ToList();
            return new Group(g.GetProperty("id").GetString()!, g.GetProperty("name").GetString()!, Icon(g), groups, entries, g.GetProperty("tag").GetString()!, deleted ? [] : tagged);
        }
        var root = Make(o.GetProperty("root"), false);
        root.Bin = binGroup;
        return root;
    }

    public static Details Details(string json)
    {
        using var doc = JsonDocument.Parse(json);
        var o = doc.RootElement;
        return new Details(Strings(o, "path"),
            o.GetProperty("fields").EnumerateArray().Select(f => new Field(f.GetProperty("key").GetString()!, f.GetProperty("value").GetString()!, f.GetProperty("secret").GetBoolean(), f.GetProperty("empty").GetBoolean())).ToList(),
            Strings(o, "tags"), Strings(o, "attachments"), Time(o, "created"), Time(o, "modified"), Time(o, "expiry"), o.GetProperty("totp").GetBoolean());
    }

    public static List<HistoryItem> History(string json)
    {
        using var doc = JsonDocument.Parse(json);
        return doc.RootElement.EnumerateArray().Select(v => new HistoryItem(Time(v, "modified"), v.GetProperty("title").GetString()!, v.GetProperty("user").GetString()!,
            v.GetProperty("url").GetString()!, v.GetProperty("samePassword").GetBoolean())).ToList();
    }
}
