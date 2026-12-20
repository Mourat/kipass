using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace KiPass;

/// Updates from the GitHub releases of this repository. The repository holds the releases of every KiPass program;
/// Windows ones are tagged `windows-vX.Y.Z` and carry `KiPass-X.Y.Z.msi`. The Linux `latest` release is never used.
internal static class Updates
{
    const string Api = "https://api.github.com/repos/Mourat/kipass/releases?per_page=50";
    public sealed record Release(string Version, string Url, string? Sha256, string? ShaUrl);

    public static readonly string Current = typeof(Updates).Assembly.GetName().Version?.ToString(3) ?? "0.0.0";
    public static Release? Found { get; private set; }

    /// Compares versions like 0.10.1 number by number.
    public static bool IsNewer(string a, string b)
    {
        int[] Parts(string v) => v.Split('.').Select(p => int.TryParse(p, out var n) ? n : 0).ToArray();
        var (x, y) = (Parts(a), Parts(b));
        for (var i = 0; i < Math.Max(x.Length, y.Length); i++)
        {
            var d = (i < x.Length ? x[i] : 0) - (i < y.Length ? y[i] : 0);
            if (d != 0) return d > 0;
        }
        return false;
    }

    /// The newest published Windows release in GitHub's list (newest first), or null.
    public static Release? Newest(string json)
    {
        using var doc = JsonDocument.Parse(json);
        foreach (var r in doc.RootElement.EnumerateArray())
        {
            if (r.TryGetProperty("draft", out var d) && d.GetBoolean() || r.TryGetProperty("prerelease", out var p) && p.GetBoolean()) continue;
            var tag = r.GetProperty("tag_name").GetString() ?? "";
            if (!Regex.IsMatch(tag, @"^windows-v\d+(\.\d+)*$")) continue;
            var version = tag["windows-v".Length..];
            string? url = null, sha = null, shaUrl = null;
            foreach (var a in r.GetProperty("assets").EnumerateArray())
            {
                var name = a.GetProperty("name").GetString();
                var link = a.GetProperty("browser_download_url").GetString();
                if (name == $"KiPass-{version}.msi") { url = link; sha = a.TryGetProperty("digest", out var g) && g.GetString() is { } s && s.StartsWith("sha256:") ? s[7..] : null; }
                else if (name == $"KiPass-{version}.msi.sha256") shaUrl = link;
            }
            if (url != null) return new Release(version, url, sha, shaUrl);
        }
        return null;
    }

    static HttpClient Client()
    {
        var c = new HttpClient { Timeout = TimeSpan.FromSeconds(60) };
        c.DefaultRequestHeaders.UserAgent.ParseAdd("KiPass-Windows");
        c.DefaultRequestHeaders.Accept.ParseAdd("application/vnd.github+json");
        return c;
    }

    /// Looks for a newer version; throws when GitHub cannot be reached.
    public static async Task<Release?> Check()
    {
        using var c = Client();
        var found = Newest(await c.GetStringAsync(Api));
        Prefs.CheckedAt = AppModel.Now();
        return Found = found != null && IsNewer(found.Version, Current) ? found : null;
    }

    public static async Task CheckDaily()
    {
        if (!Prefs.CheckUpdates || AppModel.Now() - Prefs.CheckedAt < 24 * 3600) return;
        try { await Check(); } catch { }
    }

    /// Downloads the installer, checks its SHA-256, then starts a script that waits for this app to quit, installs and starts the new one.
    public static async Task Install(Release r, Action<double> progress)
    {
        if (!r.Url.StartsWith("https://github.com/Mourat/kipass/releases/download/")) throw new InvalidOperationException("unexpected address");
        using var c = Client();
        c.Timeout = TimeSpan.FromMinutes(10);
        var expected = r.Sha256 ?? (r.ShaUrl != null ? Regex.Match(await c.GetStringAsync(r.ShaUrl), "[0-9a-fA-F]{64}").Value : null);
        if (string.IsNullOrEmpty(expected)) throw new InvalidOperationException("no checksum");
        var dir = Path.Combine(Prefs.Dir, "updates");
        Directory.CreateDirectory(dir);
        var msi = Path.Combine(dir, $"KiPass-{r.Version}.msi");
        using (var resp = await c.GetAsync(r.Url, HttpCompletionOption.ResponseHeadersRead))
        {
            resp.EnsureSuccessStatusCode();
            var total = resp.Content.Headers.ContentLength ?? 0;
            await using var input = await resp.Content.ReadAsStreamAsync();
            await using var output = File.Create(msi);
            var buffer = new byte[64 * 1024];
            long done = 0;
            int n;
            while ((n = await input.ReadAsync(buffer)) > 0)
            {
                await output.WriteAsync(buffer.AsMemory(0, n));
                done += n;
                if (total > 0) progress((double)done / total);
            }
        }
        await using (var f = File.OpenRead(msi))
            if (!Convert.ToHexString(await SHA256.HashDataAsync(f)).Equals(expected, StringComparison.OrdinalIgnoreCase)) { File.Delete(msi); throw new InvalidOperationException("checksum differs"); }
        var installed = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "KiPass", "KiPass.exe");
        var exe = File.Exists(installed) ? installed : Environment.ProcessPath!;
        var cmd = Path.Combine(dir, "install.cmd");
        File.WriteAllText(cmd, $"@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmsiexec /i \"{msi}\" /passive /norestart\r\nstart \"\" \"{exe}\"\r\n");
        Process.Start(new ProcessStartInfo("cmd.exe", $"/c \"{cmd}\"") { CreateNoWindow = true, UseShellExecute = false });
    }
}
