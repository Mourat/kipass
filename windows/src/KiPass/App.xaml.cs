using Microsoft.UI.Xaml;
using uniffi.kipass_core;

namespace KiPass;

public partial class App : Application
{
    MainWindow? window;
    Mutex? single; // held for the whole run
    internal static bool TestRun { get; private set; }

    public App()
    {
        // `--selftest <file>`: create a test database, change it through the core, write the result and quit, with no window
        // (checks over SSH, where XAML cannot start).
        var args = Environment.GetCommandLineArgs();
        var i = Array.IndexOf(args, "--selftest");
        if (i >= 0 && i + 1 < args.Length)
        {
            string result;
            try { result = Task.Run(SelfTest.Run).GetAwaiter().GetResult(); } // off the UI thread: its context would deadlock the waits
            catch (Exception e) { result = "fail " + e; }
            File.WriteAllText(args[i + 1], result);
            Environment.Exit(0);
        }
        InitializeComponent();
        // A crash leaves its stack in crash.log, so it can be read over SSH. Only exception text: no passwords, PINs or database content.
        UnhandledException += (_, e) => CrashLog.Write("xaml", e.Exception, e.Message);
        AppDomain.CurrentDomain.UnhandledException += (_, e) => CrashLog.Write("domain", e.ExceptionObject as Exception, null);
        TaskScheduler.UnobservedTaskException += (_, e) => CrashLog.Write("task", e.Exception, null);
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var cli = Environment.GetCommandLineArgs();
        var shots = Array.IndexOf(cli, "--shots");
        var uitest = Array.IndexOf(cli, "--uitest");
        TestRun = shots >= 0 || uitest >= 0;
        string? demo = null;
        if (TestRun)
        {
            // Tests use made-up data and settings of their own.
            var dir = Path.Combine(Path.GetTempPath(), "kipass-demo");
            Prefs.UseDir(dir);
            demo = Demo.Write(dir);
        }
        else
        {
            // One copy per user session: a second start shows the first copy's window and quits.
            single = new Mutex(true, @"Local\KiPassWinUI", out var first);
            var show = new EventWaitHandle(false, EventResetMode.AutoReset, @"Local\KiPassWinUI.Show");
            if (!first)
            {
                // The start at sign-in must not pop the running copy's window up.
                if (!cli.Contains("--hidden")) show.Set();
                Environment.Exit(0);
            }
            var ui = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread();
            new Thread(() => { while (show.WaitOne()) ui.TryEnqueue(() => window?.ShowFromTray()); }) { IsBackground = true }.Start();
        }
        window = new MainWindow();
        // `--hidden`: the start at sign-in shows only the tray icon.
        if (!TestRun && cli.Contains("--hidden")) { window.HideToTray(); Tray.Add(); }
        else window.Activate();
        if (TestRun)
        {
            var queue = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread();
            var (mode, target) = shots >= 0 ? ("shots", cli[shots + 1]) : ("uitest", cli[uitest + 1]);
            queue.TryEnqueue(async () =>
            {
                string result;
                try { result = mode == "shots" ? await window.Shots(target, demo!) : await window.TestPages(demo!); }
                catch (Exception e) { result = "fail " + e; }
                File.WriteAllText(mode == "shots" ? Path.Combine(target, "result.txt") : target, result);
                Exit();
            });
        }
    }
}

/// Writes unhandled exceptions, with inner exceptions and stacks, to `%LOCALAPPDATA%\KiPass\crash.log`.
internal static class CrashLog
{
    public static void Write(string source, Exception? e, string? message)
    {
        try
        {
            Directory.CreateDirectory(Prefs.Dir);
            File.AppendAllText(Path.Combine(Prefs.Dir, "crash.log"), $"{DateTime.Now:s} {source} v{Updates.Current} {message}\n{e}\n\n");
        }
        catch { }
    }
}

/// What `--selftest` checks, through the same code the app uses.
internal static class SelfTest
{
    static void Check(bool ok, string what)
    {
        if (!ok) throw new Exception("check failed: " + what);
    }

    static T Wait<T>(Task<T> t) => t.GetAwaiter().GetResult();

    public static string Run()
    {
        var dir = Path.Combine(Path.GetTempPath(), "kipass-selftest-" + Guid.NewGuid().ToString("N")[..8]);
        Prefs.UseDir(dir);
        Directory.CreateDirectory(dir);
        var path = Path.Combine(dir, "Test.kdbx");
        var m = AppModel.I;
        try
        {
            // Create a database through the model and open it.
            Check(Wait(m.Create(path, "test-password")) == null, "create and open");
            Check(Wait(m.Open("wrong")) == "error_wrong_key", "wrong password is refused");
            Check(Wait(m.Open("test-password")) == null, "open again");
            var now = AppModel.Now();
            var root = m.Root!.Id;
            var empty = m.Root!.Groups.Count;

            // Create: a group and an entry.
            Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveGroup(b, k, null, root, "Test group", "", now))), "new group");
            var group = m.Root!.Groups.Single(g => g.Name == "Test group");
            string Json(string id, string title, string password) =>
                $"{{\"id\":{(id == "" ? "null" : "\"" + id + "\"")},\"group\":\"{group.Id}\",\"fields\":[{{\"key\":\"Title\",\"value\":\"{title}\",\"secret\":false}},{{\"key\":\"Password\",\"value\":\"{password}\",\"secret\":true}}],\"icon\":3}}";
            Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveEntry(b, k, Json("", "First", "pw-1"), now))), "new entry");
            var entry = m.Root!.AllEntries().Single(e => e.Title == "First");
            Check(m.Db!.Value(entry.Id, "Password") == "pw-1", "password stored");

            // Edit twice: the history keeps the old versions.
            Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveEntry(b, k, Json(entry.Id, "First", "pw-2"), now + 1))), "edit");
            Check(Parse.History(m.Db!.History(entry.Id)).Count == 1, "history has one version");
            Check(Wait(m.Change((b, k) => KipassCoreMethods.RestoreVersion(b, k, entry.Id, 0, now + 2))), "restore version");
            Check(m.Db!.Value(entry.Id, "Password") == "pw-1", "restored password");

            // An edit made elsewhere in the meantime must stay: the change is applied to the newest bytes of the file.
            var key = m.Key!;
            var external = KipassCoreMethods.SaveEntry(File.ReadAllBytes(path), key, Json("", "From elsewhere", "pw-x"), now + 3);
            File.WriteAllBytes(path, external);
            Check(Wait(m.Change((b, k) => KipassCoreMethods.DuplicateEntry(b, k, entry.Id, " - copy", now + 4))), "duplicate");
            var titles = m.Root!.AllEntries().Select(e => e.Title).ToList();
            Check(titles.Contains("From elsewhere") && titles.Contains("First - copy"), "the other edit stayed: " + string.Join(",", titles));
            Check(File.Exists(path + ".bak") && !File.Exists(path + ".tmp"), "backup file kept, no temp file");

            // Delete to the bin, restore, empty.
            var copy = m.Root!.AllEntries().Single(e => e.Title == "First - copy");
            Check(Wait(m.Change((b, k) => KipassCoreMethods.DeleteItem(b, k, copy.Id, false, "Recycle Bin", now + 5))), "delete");
            Check(m.Root!.Bin!.AllEntries().Any(e => e.Id == copy.Id), "entry is in the bin");
            Check(Wait(m.Change((b, k) => KipassCoreMethods.MoveEntry(b, k, copy.Id, group.Id, now + 6))), "restore from the bin");
            Check(Wait(m.Change((b, k) => KipassCoreMethods.DeleteItem(b, k, copy.Id, false, "Recycle Bin", now + 7))), "delete again");
            Check(Wait(m.Change((b, k) => KipassCoreMethods.EmptyBin(b, k, now + 8))), "empty the bin");
            Check(m.Root!.Bin?.AllEntries().Any() != true, "bin is empty");

            // Backup folder: a copy before each change, 10 stay.
            Prefs.BackupFolder = Path.Combine(dir, "backups");
            for (var n = 0; n < 12; n++) Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveGroup(b, k, null, root, "G" + n, "", now + 10 + n))), "change " + n);
            Check(Directory.GetFiles(Prefs.BackupFolder).Length == 10, "ten backups stay: " + Directory.GetFiles(Prefs.BackupFolder).Length);
            Prefs.BackupFolder = "";

            // Change the master password.
            var next = KipassCoreMethods.MakeKey("new-password", null);
            Check(Wait(m.Change((b, k) => KipassCoreMethods.ChangeKey(b, k, next, now + 30), next)), "change master password");
            m.Lock();
            Check(Wait(m.Open("test-password")) == "error_wrong_key", "old password refused");
            Check(Wait(m.Open("new-password")) == null, "new password opens");
            Check(m.Root!.AllEntries().Any(e => e.Title == "First") && m.Root.Groups.Count == empty + 13, "reopened database has the changes");

            // Two databases: a second one is created and opened next to the first.
            var pathB = Path.Combine(dir, "Second.kdbx");
            var pathA = path;
            Check(Wait(m.Create(pathB, "second-password")) == null, "create the second database");
            Check(m.Sessions.Count == 2 && m.Cur!.Path == pathB, "both are open, the new one on screen");
            m.Switch(m.Sessions[0]);
            Check(m.Root!.AllEntries().Any(e => e.Title == "First") && m.Cur!.Path == pathA, "the first database is back on screen");

            // Quick unlock: one PIN gives the keys of both; three wrong PINs delete them.
            QuickUnlock.SetPin("1234");
            Check(QuickUnlock.PinSet && QuickUnlock.Has(pathA) && QuickUnlock.Has(pathB), "pin is set, both keys are stored");
            Check(QuickUnlock.OpenWithPin("0000") == null && QuickUnlock.Left == 2, "wrong pin counts");
            var secret = QuickUnlock.OpenWithPin("1234");
            Check(secret != null && QuickUnlock.Left == 3, "right pin gives the secret");
            var keys = QuickUnlock.Stored(secret!);
            Check(keys.Count == 2 && keys.Any(k => k.Path == pathA && k.Key.SequenceEqual(m.Sessions[0].Key!)) && keys.Any(k => k.Path == pathB && k.Key.SequenceEqual(m.Sessions[1].Key!)), "both stored keys are right");

            // Each database is changed on its own.
            Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveGroup(b, k, null, m.Root!.Id, "Only in A", "", now + 40))), "change the first");
            m.Switch(m.Sessions[1]);
            Check(Wait(m.Change((b, k) => KipassCoreMethods.SaveGroup(b, k, null, m.Root!.Id, "Only in B", "", now + 41))), "change the second");
            m.Lock();
            Check(m.Sessions.Count == 0 && !m.Unlocked && !QuickUnlock.VaultKnown, "lock closes all databases");

            // The PIN opens both again, with the changes.
            var again = QuickUnlock.OpenWithPin("1234");
            Check(again != null, "pin after the lock");
            foreach (var (p, k) in QuickUnlock.Stored(again!)) Check(Wait(m.OpenSaved(p, "", k)) == null, "open with the stored key " + p);
            Check(m.Sessions.Count == 2, "both open again");
            Check(m.Sessions.Single(s => s.Path == pathA).Root!.Groups.Any(g => g.Name == "Only in A") && !m.Sessions.Single(s => s.Path == pathA).Root!.Groups.Any(g => g.Name == "Only in B"), "first has its own change");
            Check(m.Sessions.Single(s => s.Path == pathB).Root!.Groups.Any(g => g.Name == "Only in B") && !m.Sessions.Single(s => s.Path == pathB).Root!.Groups.Any(g => g.Name == "Only in A"), "second has its own change");

            // An agents' database: made, labelled and opened again with its code.
            var made = KipassCoreMethods.CreateAgentsDatabase();
            var pathC = Path.Combine(dir, "agents.kdbx");
            Check(Wait(m.CreateAgents(pathC, made)) == null && Prefs.IsAgents(pathC) && !Prefs.IsAgents(pathA), "agents' database is created and labelled");
            Check(m.Sessions.Count == 3, "three databases open");
            m.Lock();
            m.Choose(pathC, "");
            Check(Wait(m.Open("wrong-code")) == "error_wrong_key", "agents' database refuses another code");
            Check(Wait(m.Open(made.Code)) == null && m.Root != null, "agents' database opens with its code");
            m.Lock();

            // Three wrong PINs forget every stored key.
            for (var n = 0; n < 3; n++) QuickUnlock.OpenWithPin("9999");
            Check(!QuickUnlock.PinSet && !QuickUnlock.Has(pathA) && !QuickUnlock.Has(pathB) && QuickUnlock.OpenWithPin("1234") == null, "three wrong pins forget both");
            // Start at sign-in: the Run value is written under the test name and removed again.
            Tray.SetAutostart(true);
            Check(Tray.AutostartValue() is { } run && run.EndsWith(" --hidden"), "run value is written");
            Tray.SetAutostart(false);
            Check(Tray.AutostartValue() == null, "run value is removed");
            var hello = Wait(QuickUnlock.HelloAvailable());

            // Icons, strings, generator, updates.
            Check(IconPng.Render("key").Take(4).SequenceEqual(new byte[] { 0x89, 0x50, 0x4E, 0x47 }), "icon png");
            Check(Ui.TintOf("a").Container != default, "tints");
            Check(L.T("save").Length > 0 && L.T("pin_wrong", 2).Contains('2'), "strings");
            Check(KipassCoreMethods.GeneratePassword("{\"length\":12}").Length == 12, "generator");
            var releases = "[{\"tag_name\":\"v9.9.9\",\"assets\":[]},{\"tag_name\":\"android-v9.9.9\",\"assets\":[]},{\"tag_name\":\"windows-v1.2.3\",\"draft\":false,\"assets\":[{\"name\":\"KiPass-1.2.3.msi\",\"browser_download_url\":\"https://github.com/Mourat/kipass/releases/download/windows-v1.2.3/KiPass-1.2.3.msi\",\"digest\":\"sha256:ab\"}]}]";
            Check(Updates.Newest(releases)?.Version == "1.2.3" && Updates.IsNewer("0.10.0", "0.9.9") && !Updates.IsNewer("1.0", "1.0.0"), "release list");
            var live = "skipped";
            try { live = Wait(Updates.Check()) is { } f ? f.Version : "none"; } catch (Exception e) { live = "error " + e.Message; }
            m.Lock();
            return $"ok app={Updates.Current} groups={m.Root?.Groups.Count} hello={hello} update={live}";
        }
        finally
        {
            try { Directory.Delete(dir, true); } catch { }
        }
    }
}
