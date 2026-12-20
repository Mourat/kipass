using System.Security.Cryptography;
using System.Text.Json.Nodes;
using Windows.Security.Credentials;
using Windows.Security.Credentials.UI;

namespace KiPass;

/// Keeps the key of the database on this PC so that Windows Hello or a PIN opens it.
/// The key of the Hello unlock sits in the Credential Locker (encrypted for this Windows account) and is released after
/// the Hello check. The PIN alone cannot decrypt a copy of the files: it is mixed with a random secret from the Locker,
/// and after 3 wrong PINs both are deleted.
internal static class QuickUnlock
{
    const string Resource = "KiPass";
    const int Attempts = 3;
    static string FilePath => Path.Combine(Prefs.Dir, "unlock.json");

    static JsonObject Data()
    {
        try { return JsonNode.Parse(File.ReadAllText(FilePath)) as JsonObject ?? []; }
        catch { return []; }
    }

    static void Save(JsonObject o)
    {
        Directory.CreateDirectory(Prefs.Dir);
        File.WriteAllText(FilePath, o.ToJsonString());
    }

    /// Both unlocks belong to one database file: another file starts without them.
    static bool Mine(JsonObject o) => (string?)o["db"] is { } p && p.Equals(AppModel.I.DbPath, StringComparison.OrdinalIgnoreCase);

    public static bool PinSet => Data() is var o && Mine(o) && o["pin"] != null;
    public static bool HelloSet => Data() is var o && Mine(o) && o["hello"] != null;
    public static int Left => Data()["left"]?.GetValue<int>() ?? 0;
    public static int PinLength => Data()["length"]?.GetValue<int>() ?? 4;

    static string? Read(string user)
    {
        try
        {
            var c = new PasswordVault().Retrieve(Resource, user);
            c.RetrievePassword();
            return c.Password;
        }
        catch { return null; }
    }

    static void Put(string user, string? value)
    {
        var vault = new PasswordVault();
        try { vault.Remove(vault.Retrieve(Resource, user)); } catch { }
        if (value != null) vault.Add(new PasswordCredential(Resource, user, value));
    }

    public static void Forget()
    {
        try { File.Delete(FilePath); } catch { }
        Put("device", null);
        Put("hello", null);
    }

    // PIN

    static byte[] PinKey(string pin, byte[] salt, byte[] device)
    {
        var slow = Rfc2898DeriveBytes.Pbkdf2(pin, salt, 20_000, HashAlgorithmName.SHA256, 32);
        return HMACSHA256.HashData(device, slow);
    }

    public static void SetPin(string pin, byte[] secret)
    {
        var device = RandomNumberGenerator.GetBytes(32);
        Put("device", Convert.ToBase64String(device));
        var salt = RandomNumberGenerator.GetBytes(16);
        var nonce = RandomNumberGenerator.GetBytes(12);
        var cipher = new byte[secret.Length];
        var tag = new byte[16];
        using (var aes = new AesGcm(PinKey(pin, salt, device), 16)) aes.Encrypt(nonce, secret, cipher, tag);
        var o = Data();
        if (!Mine(o)) o = [];
        o["db"] = AppModel.I.DbPath;
        o["pin"] = Convert.ToBase64String([.. salt, .. nonce, .. tag, .. cipher]);
        o["left"] = Attempts;
        o["length"] = pin.Length;
        Save(o);
    }

    /// The database key; null if the PIN is wrong. Then `PinSet` tells whether there are attempts left.
    public static byte[]? OpenWithPin(string pin)
    {
        var o = Data();
        if (!Mine(o) || o["pin"] == null) return null;
        var left = o["left"]?.GetValue<int>() ?? 0;
        // Counted before the check, so that stopping the app in between gives no free attempt.
        o["left"] = left - 1;
        Save(o);
        byte[]? secret = null;
        try
        {
            var data = Convert.FromBase64String((string)o["pin"]!);
            var device = Convert.FromBase64String(Read("device") ?? "");
            if (left > 0)
            {
                secret = new byte[data.Length - 44];
                using var aes = new AesGcm(PinKey(pin, data[..16], device), 16);
                aes.Decrypt(data[16..28], data[44..], data[28..44], secret);
            }
        }
        catch { secret = null; }
        if (secret != null) { o["left"] = Attempts; Save(o); }
        else if (left <= 1) { o.Remove("pin"); Put("device", null); Save(o); }
        return secret;
    }

    public static void ResetAttempts()
    {
        var o = Data();
        if (Mine(o) && o["pin"] != null) { o["left"] = Attempts; Save(o); }
    }

    public static void ForgetPin()
    {
        var o = Data();
        o.Remove("pin");
        Save(o);
        Put("device", null);
    }

    // Windows Hello

    public static async Task<bool> HelloAvailable()
    {
        try { return await UserConsentVerifier.CheckAvailabilityAsync() == UserConsentVerifierAvailability.Available; }
        catch { return false; }
    }

    public static void SaveHello(byte[] secret)
    {
        Put("hello", Convert.ToBase64String(secret));
        var o = Data();
        if (!Mine(o)) o = [];
        o["db"] = AppModel.I.DbPath;
        o["hello"] = true;
        Save(o);
    }

    public static void ForgetHello()
    {
        var o = Data();
        o.Remove("hello");
        Save(o);
        Put("hello", null);
    }

    /// Asks Windows Hello (face, fingerprint or the Hello PIN) and releases the key when the user is verified.
    public static async Task<byte[]?> OpenWithHello()
    {
        if (!HelloSet) return null;
        try
        {
            if (await UserConsentVerifier.RequestVerificationAsync(L.T("hello_prompt")) != UserConsentVerificationResult.Verified) return null;
            return Read("hello") is { } s ? Convert.FromBase64String(s) : null;
        }
        catch { return null; }
    }
}
