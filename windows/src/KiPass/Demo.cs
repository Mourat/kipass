using System.Text.Json.Nodes;
using uniffi.kipass_core;

namespace KiPass;

/// A database with made-up data for the screenshots and the tests. Nothing here is real.
internal static class Demo
{
    public const string Password = "demo-password";

    static string Entry(string id, string group, IconRef? icon, long? expiry, string title, string user, string password, string url, string notes, params (string K, string V, bool S)[] more)
    {
        var fields = new JsonArray(
            new[] { ("Title", title, false), ("UserName", user, false), ("Password", password, true), ("URL", url, false), ("Notes", notes, false) }.Concat(more.Select(m => (m.K, m.V, m.S)))
                .Select(f => (JsonNode)new JsonObject { ["key"] = f.Item1, ["value"] = f.Item2, ["secret"] = f.Item3 }).ToArray());
        var o = new JsonObject { ["id"] = id == "" ? null : id, ["group"] = group, ["fields"] = fields, ["expiry"] = expiry };
        foreach (var (k, v) in JsonNode.Parse(Dialogs.IconJson(icon ?? new IconRef(0, null)))!.AsObject()) o[k] = v?.DeepClone();
        return o.ToJsonString();
    }

    static Group Tree(byte[] data, byte[] key)
    {
        using var db = OpenDatabase.OpenSaved(data, key);
        return Parse.Tree(db.Tree());
    }

    public static byte[] Create(out byte[] key)
    {
        var now = AppModel.Now();
        var data = KipassCoreMethods.CreateDatabase("Demo", Password);
        var k = key = KipassCoreMethods.MakeKey(Password, null);
        var root = Tree(data, k).Id;
        string Id(string name) => Tree(data, k).Lines().First(l => l.Group.Name == name).Group.Id;
        foreach (var name in new[] { "Personal", "Finance", "Shopping", "Work" })
        {
            data = KipassCoreMethods.SaveGroup(data, k, null, root, name, Dialogs.IconJson(new IconRef(48, null, name == "Finance" ? "account_balance" : name == "Shopping" ? "shopping_cart" : null)), now);
        }
        data = KipassCoreMethods.SaveGroup(data, k, null, Id("Work"), "Projects", "", now);
        var otp = KipassCoreMethods.OtpFields("JBSWY3DPEHPK3PXP")!;
        var otpFields = JsonNode.Parse(otp)!.AsObject().Select(f => (f.Key, f.Value!.GetValue<string>(), f.Key == "TimeOtp-Secret-Base32")).ToArray();
        var mail = Entry("", Id("Personal"), new IconRef(19, null), null, "Example Mail", "alex@example.com", "first-demo-pass", "https://mail.example.com", "Made-up demo entry.", otpFields);
        data = KipassCoreMethods.SaveEntry(data, k, mail, now);
        // Two later versions, so the entry has a history.
        var mailId = Tree(data, k).AllEntries().First(e => e.Title == "Example Mail").Id;
        data = KipassCoreMethods.SaveEntry(data, k, Entry(mailId, Id("Personal"), new IconRef(19, null), null, "Example Mail", "alex@example.com", "second-demo-pass", "https://mail.example.com", "Made-up demo entry.", otpFields), now + 60);
        data = KipassCoreMethods.SaveEntry(data, k, Entry(mailId, Id("Personal"), new IconRef(19, null), null, "Example Mail", "alex@example.com", "second-demo-pass", "https://mail.example.com", "Made-up demo entry, with a note.", otpFields), now + 120);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Finance"), new IconRef(37, null, "credit_card"), null, "Example Bank", "alex", "bank-demo-pass-1", "https://bank.example.com", "", ("Customer number", "123456", false), ("PIN", "0000", true)), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Shopping"), new IconRef(0, null, "shopping_cart"), null, "Demo Shop", "alex@example.com", "shop-demo-pass-2", "https://shop.example.com", "", ("Loyalty card", "000-111", false)), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Shopping"), new IconRef(0, null, "storefront"), null, "Demo Market", "alex@example.com", "market-demo-pass-3", "https://market.example.com", ""), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Work"), new IconRef(0, null, "work"), null, "Demo Wiki", "alex.w", "wiki-demo-pass-4", "https://wiki.example.org", ""), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Projects"), new IconRef(0, null, "code"), null, "Demo Repository", "alex-dev", "repo-demo-pass-5", "https://git.example.org", "", otpFields), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Personal"), new IconRef(45, null), now - 86400 * 30, "Old Forum Account", "alex_old", "old-demo-pass-6", "https://forum.example.net", "Expired a month ago."), now);
        data = KipassCoreMethods.SaveEntry(data, k, Entry("", Id("Personal"), new IconRef(0, null), null, "Trial Service", "alex", "trial-demo-pass-7", "https://trial.example.net", ""), now);
        var tree = Tree(data, k);
        data = KipassCoreMethods.DeleteItem(data, k, tree.AllEntries().First(e => e.Title == "Trial Service").Id, false, "Recycle Bin", now);
        // One entry in two categories.
        tree = Tree(data, k);
        data = KipassCoreMethods.SetGroups(data, k, tree.AllEntries().First(e => e.Title == "Demo Shop").Id, Id("Shopping"), [Id("Finance")], now);
        return data;
    }

    /// A second, smaller database for the switcher tests; same password.
    public static byte[] CreateSecond()
    {
        var now = AppModel.Now();
        var data = KipassCoreMethods.CreateDatabase("Travel", Password);
        var key = KipassCoreMethods.MakeKey(Password, null);
        var root = Tree(data, key).Id;
        data = KipassCoreMethods.SaveGroup(data, key, null, root, "Trips", Dialogs.IconJson(new IconRef(0, null, "flight")), now);
        var trips = Tree(data, key).Lines().First(l => l.Group.Name == "Trips").Group.Id;
        data = KipassCoreMethods.SaveEntry(data, key, Entry("", trips, new IconRef(0, null, "flight"), null, "Demo Airline", "traveller@example.com", "air-demo-pass-8", "https://air.example.com", "Made-up demo entry."), now);
        data = KipassCoreMethods.SaveEntry(data, key, Entry("", trips, new IconRef(0, null, "hotel"), null, "Demo Hotel", "traveller@example.com", "hotel-demo-pass-9", "https://hotel.example.com", ""), now);
        return data;
    }

    /// Writes the demo databases into `dir` and returns the path of the main one. `Travel.kdbx` is next to it, and so is
    /// `Agents.kdbx`, marked with the label.
    public static string Write(string dir)
    {
        Directory.CreateDirectory(dir);
        var path = Path.Combine(dir, "Demo.kdbx");
        File.WriteAllBytes(path, Create(out _));
        File.WriteAllBytes(Second(dir), CreateSecond());
        File.WriteAllBytes(Path.Combine(dir, "Agents.kdbx"), KipassCoreMethods.CreateAgentsDatabase().Data);
        Prefs.MarkAgents(Path.Combine(dir, "Agents.kdbx"));
        Prefs.Recent = [path, Second(dir), Path.Combine(dir, "Agents.kdbx")];
        return path;
    }

    public static string Second(string dir) => Path.Combine(dir, "Travel.kdbx");
}
