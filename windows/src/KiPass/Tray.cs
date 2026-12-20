using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace KiPass;

/// The notification-area icon (Shell_NotifyIcon on the main window, which has no WinUI API) and the sign-in start.
internal static class Tray
{
    const uint Callback = 0x8001; // WM_APP + 1
    const int Show = 1, Lock = 2, Quit = 3;
    delegate nint SubclassProc(nint hwnd, uint msg, nuint wp, nint lp, nuint id, nuint data);
    static SubclassProc? proc; // held so that the native side keeps a live delegate
    static nint hwnd;
    static uint created; // "TaskbarCreated": Explorer restarted, the icon has to be added again
    static bool added;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct NotifyIconData
    {
        public uint Size; public nint Wnd; public uint Id, Flags, CallbackMessage; public nint Icon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public uint State, StateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info;
        public uint Version;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string InfoTitle;
        public uint InfoFlags; public Guid Item; public nint BalloonIcon;
    }

    [StructLayout(LayoutKind.Sequential)] struct Point { public int X, Y; }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(uint message, ref NotifyIconData data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern nint LoadImageW(nint inst, string name, uint type, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint RegisterWindowMessageW(string name);
    [DllImport("user32.dll")] static extern nint CreatePopupMenu();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool AppendMenuW(nint menu, uint flags, nuint id, string? text);
    [DllImport("user32.dll")] static extern bool DestroyMenu(nint menu);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(nint wnd);
    [DllImport("user32.dll")] static extern int TrackPopupMenuEx(nint menu, uint flags, int x, int y, nint wnd, nint p);
    [DllImport("comctl32.dll")] static extern bool SetWindowSubclass(nint wnd, SubclassProc proc, nuint id, nuint data);
    [DllImport("comctl32.dll")] static extern nint DefSubclassProc(nint wnd, uint msg, nuint wp, nint lp);

    /// Listens to the icon's messages on the main window.
    public static void Attach(MainWindow window)
    {
        hwnd = window.Hwnd;
        created = RegisterWindowMessageW("TaskbarCreated");
        proc = (h, msg, wp, lp, id, data) =>
        {
            if (msg == Callback)
            {
                var ev = (uint)(lp & 0xFFFF);
                if (ev == 0x202) window.ShowFromTray(); // WM_LBUTTONUP
                else if (ev == 0x205) Menu(window); // WM_RBUTTONUP
            }
            else if (msg == created && added) { added = false; Add(); }
            return DefSubclassProc(h, msg, wp, lp);
        };
        SetWindowSubclass(hwnd, proc, 1, 0);
    }

    static void Menu(MainWindow window)
    {
        var menu = CreatePopupMenu();
        AppendMenuW(menu, 0, Show, L.T("tray_show"));
        AppendMenuW(menu, 0, Lock, L.T("lock"));
        AppendMenuW(menu, 0x800, 0, null);
        AppendMenuW(menu, 0, Quit, L.T("tray_quit"));
        GetCursorPos(out var p);
        SetForegroundWindow(hwnd); // or the menu does not close when it loses focus
        var chosen = TrackPopupMenuEx(menu, 0x100 | 0x2, p.X, p.Y, hwnd, 0);
        DestroyMenu(menu);
        if (chosen == Show) window.ShowFromTray();
        else if (chosen == Lock) AppModel.I.Lock();
        else if (chosen == Quit) window.Quit();
    }

    static NotifyIconData Data() => new()
    {
        Size = (uint)Marshal.SizeOf<NotifyIconData>(), Wnd = hwnd, Id = 1, Flags = 1 | 2 | 4, CallbackMessage = Callback,
        Icon = LoadImageW(0, Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.ico"), 1, GetSystemMetrics(49), GetSystemMetrics(50), 0x10),
        Tip = "KiPass", Info = "", InfoTitle = "",
    };

    public static void Add()
    {
        if (added || hwnd == 0) return;
        var d = Data();
        added = Shell_NotifyIconW(0, ref d);
    }

    public static void Remove()
    {
        if (!added) return;
        var d = Data();
        Shell_NotifyIconW(2, ref d);
        added = false;
    }

    // Start at sign-in

    /// The test runs write a value of their own, so the real one stays.
    static string ValueName => Prefs.Isolated ? "KiPass-test" : "KiPass";
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

    public static void SetAutostart(bool on)
    {
        using var key = Registry.CurrentUser.CreateSubKey(RunKey);
        if (on) key.SetValue(ValueName, $"\"{Environment.ProcessPath}\" --hidden");
        else key.DeleteValue(ValueName, false);
    }

    public static string? AutostartValue()
    {
        using var key = Registry.CurrentUser.OpenSubKey(RunKey);
        return key?.GetValue(ValueName) as string;
    }
}
