using uniffi.kipass_core;

namespace KiPass;

/// One open database. Several stay open at once; `AppModel.Cur` is the one on screen.
internal sealed class Session(string path, string keyFile)
{
    public string Path = path;
    public string KeyFile = keyFile;
    public OpenDatabase? Db;
    public byte[]? Key;
    public Group? Root;
    public string Name => System.IO.Path.GetFileNameWithoutExtension(Path);
}

/// The open databases and every change to them. A change is made again to the newest bytes of the file, so edits made
/// elsewhere (KeePass, a sync client) stay, then written through a temp file with the old file kept as `.bak`.
internal sealed class AppModel
{
    public static AppModel I { get; } = new();

    /// The tree, the saving state, the current database or the lock changed: views redraw.
    public event Action? Changed;
    public event Action<string>? Notice;

    /// The database chosen on the unlock page; once one is open it is the current one.
    public string DbPath { get; set; } = Prefs.DbPath;
    public string KeyFilePath { get; set; } = Prefs.KeyFile;
    public List<Session> Sessions { get; } = [];
    public Session? Cur { get; private set; }
    public OpenDatabase? Db => Cur?.Db;
    public byte[]? Key => Cur?.Key;
    public Group? Root => Cur?.Root;
    public bool Saving { get; private set; }
    public bool Unlocked => Cur?.Db != null;
    public string Name => Path.GetFileNameWithoutExtension(DbPath);

    DateTime touched = DateTime.UtcNow;
    readonly SemaphoreSlim gate = new(1, 1);

    /// The user did something: the idle time starts again.
    public void Touch() => touched = DateTime.UtcNow;
    public double IdleSeconds => (DateTime.UtcNow - touched).TotalSeconds;

    public void Say(string text) => Notice?.Invoke(text);

    public static bool Same(string a, string b) => a.Equals(b, StringComparison.OrdinalIgnoreCase);

    public void Choose(string path, string keyFile)
    {
        DbPath = Prefs.DbPath = path;
        KeyFilePath = Prefs.KeyFile = keyFile;
        Prefs.SetKeyFile(path, keyFile);
        Changed?.Invoke();
    }

    /// Shows another open database; each keeps its own place in the views.
    public void Switch(Session s)
    {
        if (ReferenceEquals(Cur, s)) return;
        Cur = s;
        DbPath = Prefs.DbPath = s.Path;
        KeyFilePath = s.KeyFile;
        Changed?.Invoke();
    }

    /// Opens the chosen file with the master password and/or the key file; returns the text key of an error or null.
    public Task<string?> Open(string password) => Opening(DbPath, KeyFilePath, db => OpenDatabase.Open(db, password.Length > 0 || KeyFilePath == "" ? password : null, KeyFile()));

    /// Opens with the key that an earlier unlock gave (Windows Hello, PIN).
    public Task<string?> OpenSaved(byte[] key) => OpenSaved(DbPath, KeyFilePath, key);

    public Task<string?> OpenSaved(string path, string keyFile, byte[] key) => Opening(path, keyFile, db => OpenDatabase.OpenSaved(db, key));

    byte[]? KeyFile() => KeyFilePath == "" ? null : File.ReadAllBytes(KeyFilePath);

    async Task<string?> Opening(string path, string keyFile, Func<byte[], OpenDatabase> open)
    {
        if (keyFile != "" && !File.Exists(keyFile)) return "error_key_file";
        try
        {
            var (db, tree) = await Task.Run(() =>
            {
                var d = open(File.ReadAllBytes(path));
                return (d, Parse.Tree(d.Tree()));
            });
            var s = Sessions.Find(x => Same(x.Path, path));
            if (s == null) Sessions.Add(s = new Session(path, keyFile));
            else s.Db?.Dispose();
            (s.KeyFile, s.Db, s.Key, s.Root) = (keyFile, db, db.Key(), tree);
            Cur = s;
            DbPath = path;
            KeyFilePath = keyFile;
            Prefs.Remember(path);
            Touch();
            Changed?.Invoke();
            return null;
        }
        catch (KipassException.WrongKey) { return Failed("error_wrong_key"); }
        catch (KipassException.Unsupported) { return Failed("error_unsupported"); }
        catch (KipassException) { return Failed("error_damaged"); }
        catch (IOException) { return Failed("error_unreachable"); }
        catch (UnauthorizedAccessException) { return Failed("error_unreachable"); }
    }

    /// A failed open leaves the database on screen as it was.
    string Failed(string problem)
    {
        if (Cur != null) (DbPath, KeyFilePath) = (Cur.Path, Cur.KeyFile);
        return problem;
    }

    public event Action? Locked;

    /// Locks every open database.
    public void Lock()
    {
        var was = Unlocked;
        foreach (var s in Sessions)
        {
            s.Db?.Dispose();
            (s.Db, s.Key, s.Root) = (null, null, null);
        }
        Sessions.Clear();
        Cur = null;
        QuickUnlock.Release();
        if (was) Locked?.Invoke();
        Changed?.Invoke();
    }

    /// Makes `work(file, key)` to the newest file of the current database and writes it. `next` is the new key after a
    /// master password change. Returns false when nothing was written; the database stays as it was then.
    public async Task<bool> Change(Func<byte[], byte[], byte[]> work, byte[]? next = null, Action<Group>? done = null)
    {
        // The session is taken now: the user may switch to another database while this one is saved.
        var s = Cur;
        if (s?.Key is not { } key) return false;
        await gate.WaitAsync();
        Saving = true;
        Changed?.Invoke();
        try
        {
            var (db, tree, backupFailed) = await Task.Run(() =>
            {
                var before = File.ReadAllBytes(s.Path);
                var failed = !Backups.Write(Prefs.BackupFolder, s.Name, before);
                var after = work(before, key);
                Write(s.Path, after);
                var d = OpenDatabase.OpenSaved(after, next ?? key);
                return (d, Parse.Tree(d.Tree()), failed);
            });
            if (s.Db == null) { db.Dispose(); return true; }
            s.Db.Dispose();
            (s.Db, s.Root) = (db, tree);
            if (next != null) s.Key = next;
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

    /// Writes an agents' database to `path`, marks it with the label and opens it with its code.
    public async Task<string?> CreateAgents(string path, AgentsDatabase made)
    {
        Write(path, made.Data);
        Prefs.MarkAgents(path);
        Choose(path, "");
        return await Open(made.Code);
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
