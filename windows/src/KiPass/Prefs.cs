using System.Text.Json;
using System.Text.Json.Nodes;

namespace KiPass;

/// Settings of the app, in `%LOCALAPPDATA%\KiPass\settings.json`. The database itself is never copied here.
internal static class Prefs
{
    public static string Dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "KiPass");
    static string FilePath => Path.Combine(Dir, "settings.json");
    static JsonObject Data = Load();

    static JsonObject Load()
    {
        try { return JsonNode.Parse(File.ReadAllText(FilePath)) as JsonObject ?? []; }
        catch { return []; }
    }

    /// True in tests: they keep a Credential Locker resource of their own, so the owner's quick unlock stays.
    public static bool Isolated { get; private set; }

    /// Tests keep their settings in a folder of their own.
    public static void UseDir(string dir)
    {
        Dir = dir;
        Isolated = true;
        Data = Load();
    }

    static T Get<T>(string key, T fallback) => Data[key] is { } v ? v.GetValue<T>() : fallback;

    // JsonNode values, not JsonValue.Create<T>: reflection-based JSON may be off.
    static void Set(string key, JsonNode value)
    {
        Data[key] = value;
        Directory.CreateDirectory(Dir);
        File.WriteAllText(FilePath, Data.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
    }

    /// The database that opens at start.
    public static string DbPath { get => Get("db", ""); set => Set("db", JsonValue.Create(value)); }
    public static string KeyFile { get => Get("key_file", ""); set => Set("key_file", JsonValue.Create(value)); }

    /// The key file of each database, by path.
    public static string KeyFileOf(string path) => Data["key_files"] is JsonObject o && o[path] is { } v ? v.GetValue<string>() : "";

    public static void SetKeyFile(string path, string file)
    {
        var o = Data["key_files"] as JsonObject ?? [];
        if (file == "") o.Remove(path); else o[path] = file;
        Set("key_files", o);
    }

    /// Databases made with "Create agents' database": they get a label.
    public static List<string> Agents
    {
        get => Data["agents"] is JsonArray a ? a.Select(x => x!.GetValue<string>()).ToList() : [];
        set => Set("agents", new JsonArray(value.Select(x => (JsonNode)JsonValue.Create(x)!).ToArray()));
    }

    public static bool IsAgents(string path) => Agents.Any(p => p.Equals(path, StringComparison.OrdinalIgnoreCase));

    public static void MarkAgents(string path)
    {
        if (!IsAgents(path)) Agents = Agents.Append(path).ToList();
    }

    /// File name with the "for agents" label.
    public static string Label(string path) => Path.GetFileName(path) + (IsAgents(path) ? " (" + L.T("for_agents") + ")" : "");

    /// Databases opened before, newest first.
    public static List<string> Recent
    {
        get => Data["recent"] is JsonArray a ? a.Select(x => x!.GetValue<string>()).ToList() : [];
        set => Set("recent", new JsonArray(value.Select(x => (JsonNode)JsonValue.Create(x)!).ToArray()));
    }

    public static void Remember(string path) => Recent = new[] { path }.Concat(Recent.Where(p => !p.Equals(path, StringComparison.OrdinalIgnoreCase))).Take(20).ToList();

    /// "system" (default), "light" or "dark".
    public static string Theme { get => Get("theme", "system"); set => Set("theme", JsonValue.Create(value)); }

    /// Seconds after minimising the window; 0 means at once.
    public static int LockDelay { get => Get("lock_delay", 60); set => Set("lock_delay", JsonValue.Create(value)); }

    /// Seconds without a key or mouse move while the window is open; 0 means never.
    public static int LockIdle { get => Get("lock_idle", 300); set => Set("lock_idle", JsonValue.Create(value)); }
    public static bool LockOnMinimize { get => Get("lock_on_minimize", true); set => Set("lock_on_minimize", JsonValue.Create(value)); }

    /// Windows Hello and the PIN after the first unlock with the master password.
    public static bool QuickUnlock { get => Get("quick_unlock", true); set => Set("quick_unlock", JsonValue.Create(value)); }
    public static bool PinDeclined { get => Get("pin_declined", false); set => Set("pin_declined", JsonValue.Create(value)); }
    /// The close button hides the window to the notification area.
    public static bool TrayOnClose { get => Get("tray_on_close", true); set => Set("tray_on_close", JsonValue.Create(value)); }

    /// KiPass starts hidden when the user signs in (the Run key is set to match).
    public static bool Autostart { get => Get("autostart", false); set => Set("autostart", JsonValue.Create(value)); }
    /// Position and size of the window when it is not maximised, as "x,y,width,height" in pixels; empty before the first save.
    public static string WindowBounds { get => Get("window_bounds", ""); set => Set("window_bounds", JsonValue.Create(value)); }
    public static bool WindowMaximized { get => Get("window_maximized", false); set => Set("window_maximized", JsonValue.Create(value)); }
    public static bool CheckUpdates { get => Get("check_updates", true); set => Set("check_updates", JsonValue.Create(value)); }
    public static long CheckedAt { get => Get("checked_at", 0L); set => Set("checked_at", JsonValue.Create(value)); }

    /// A folder that gets a copy of the database before each change; empty for none.
    public static string BackupFolder { get => Get("backup_folder", ""); set => Set("backup_folder", JsonValue.Create(value)); }

    /// Options of the password generator as JSON (see the core's `generate`).
    public static string Generator { get => Get("generator", ""); set => Set("generator", JsonValue.Create(value)); }
}
