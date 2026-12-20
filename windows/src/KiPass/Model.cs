using uniffi.kipass_core;

namespace KiPass;

/// The open database and every change to it. A change is made again to the newest bytes of the file, so edits made
/// elsewhere (KeePass, a sync client) stay, then written through a temp file with the old file kept as `.bak`.
internal sealed class AppModel
{
    public static AppModel I { get; } = new();

    /// The tree, the saving state or the lock changed: views redraw.
    public event Action? Changed;
    public event Action<string>? Notice;

    public string DbPath { get; set; } = Prefs.DbPath;
    public string KeyFilePath { get; set; } = Prefs.KeyFile;
    public OpenDatabase? Db { get; private set; }
    public byte[]? Key { get; private set; }
    public Group? Root { get; private set; }
    public bool Saving { get; private set; }
    public bool Unlocked => Db != null;
    public string Name => Path.GetFileNameWithoutExtension(DbPath);

    DateTime touched = DateTime.UtcNow;
    readonly SemaphoreSlim gate = new(1, 1);

    /// The user did something: the idle time starts again.
    public void Touch() => touched = DateTime.UtcNow;
    public double IdleSeconds => (DateTime.UtcNow - touched).TotalSeconds;

    public void Say(string text) => Notice?.Invoke(text);

    public void Choose(string path, string keyFile)
    {
        if (!path.Equals(DbPath, StringComparison.OrdinalIgnoreCase)) QuickUnlock.Forget();
        DbPath = Prefs.DbPath = path;
        KeyFilePath = Prefs.KeyFile = keyFile;
        Changed?.Invoke();
    }

    /// Opens the chosen file with the master password and/or the key file; returns the text key of an error or null.
    public Task<string?> Open(string password) => Opening(db => OpenDatabase.Open(db, password.Length > 0 || KeyFilePath == "" ? password : null, KeyFile()));

    /// Opens with the key that an earlier unlock gave (Windows Hello, PIN).
    public Task<string?> OpenSaved(byte[] key) => Opening(db => OpenDatabase.OpenSaved(db, key));

    byte[]? KeyFile() => KeyFilePath == "" ? null : File.ReadAllBytes(KeyFilePath);

    async Task<string?> Opening(Func<byte[], OpenDatabase> open)
    {
        if (KeyFilePath != "" && !File.Exists(KeyFilePath)) return "error_key_file";
        try
        {
            var (db, tree) = await Task.Run(() =>
            {
                var d = open(File.ReadAllBytes(DbPath));
                return (d, Parse.Tree(d.Tree()));
            });
            Db = db;
            Key = db.Key();
            Root = tree;
            Prefs.Remember(DbPath);
            Touch();
            Changed?.Invoke();
            return null;
        }
        catch (KipassException.WrongKey) { return "error_wrong_key"; }
        catch (KipassException.Unsupported) { return "error_unsupported"; }
        catch (KipassException) { return "error_damaged"; }
        catch (IOException) { return "error_unreachable"; }
        catch (UnauthorizedAccessException) { return "error_unreachable"; }
    }

    public event Action? Locked;

    public void Lock()
    {
        var was = Unlocked;
        Db?.Dispose();
        Db = null;
        Key = null;
        Root = null;
        if (was) Locked?.Invoke();
        Changed?.Invoke();
    }

    /// Makes `work(file, key)` to the newest file and writes it. `next` is the new key after a master password change.
    /// Returns false when nothing was written; the database stays as it was then.
    public async Task<bool> Change(Func<byte[], byte[], byte[]> work, byte[]? next = null, Action<Group>? done = null)
    {
        var key = Key;
        if (key == null) return false;
        await gate.WaitAsync();
        Saving = true;
        Changed?.Invoke();
        try
        {
            var (db, tree, backupFailed) = await Task.Run(() =>
            {
                var before = File.ReadAllBytes(DbPath);
                var failed = !Backups.Write(Prefs.BackupFolder, Name, before);
                var after = work(before, key);
                Write(DbPath, after);
                var d = OpenDatabase.OpenSaved(after, next ?? key);
                return (d, Parse.Tree(d.Tree()), failed);
            });
            if (!Unlocked) { db.Dispose(); return true; }
            Db?.Dispose();
            Db = db;
            Root = tree;
            if (next != null) Key = next;
            Touch();
            Say(L.T(backupFailed ? "backup_failed" : "saved"));
            done?.Invoke(tree);
            return true;
        }
        catch (Exception e) when (e is KipassException or IOException or UnauthorizedAccessException)
        {
            Say(L.T(e is KipassException ? "save_failed" : "save_unreachable"));
            return false;
        }
        finally
        {
            Saving = false;
            gate.Release();
            Changed?.Invoke();
        }
    }

    /// A temp file next to the database, then a replace that keeps the old file as `<name>.bak`.
    public static void Write(string path, byte[] data)
    {
        var temp = path + ".tmp";
        File.WriteAllBytes(temp, data);
        if (File.Exists(path)) File.Replace(temp, path, path + ".bak");
        else File.Move(temp, path);
    }

    /// Writes a new empty database to `path` and opens it.
    public async Task<string?> Create(string path, string password)
    {
        var data = await Task.Run(() => KipassCoreMethods.CreateDatabase(Path.GetFileNameWithoutExtension(path), password));
        Write(path, data);
        Choose(path, "");
        return await Open(password);
    }

    public static long Now() => DateTimeOffset.UtcNow.ToUnixTimeSeconds();
}

/// Copies of the database, still encrypted, in a folder the user chose. The newest 10 of each database stay.
internal static class Backups
{
    const int Keep = 10;

    /// True when nothing was asked for or the copy was written.
    public static bool Write(string folder, string name, byte[] data)
    {
        if (folder == "") return true;
        try
        {
            Directory.CreateDirectory(folder);
            // The time in the name sorts the copies; a number keeps two changes in one second apart.
            var stamp = $"{name} {DateTime.Now:yyyy-MM-dd HH-mm-ss}";
            var file = System.IO.Path.Combine(folder, stamp + ".kdbx");
            for (var n = 2; File.Exists(file); n++) file = System.IO.Path.Combine(folder, $"{stamp} ({n}).kdbx");
            File.WriteAllBytes(file, data);
            var mine = new System.Text.RegularExpressions.Regex("^" + System.Text.RegularExpressions.Regex.Escape(name) + @" \d{4}-\d\d-\d\d \d\d-\d\d-\d\d( \(\d+\))?\.kdbx$");
            var copies = Directory.GetFiles(folder).Where(f => mine.IsMatch(System.IO.Path.GetFileName(f))).OrderByDescending(File.GetLastWriteTimeUtc).ThenByDescending(f => f);
            foreach (var old in copies.Skip(Keep)) File.Delete(old);
            return true;
        }
        catch { return false; }
    }
}
