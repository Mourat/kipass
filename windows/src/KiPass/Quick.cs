using System.Security.Cryptography;
using System.Text.Json.Nodes;
using Windows.Security.Credentials;
using Windows.Security.Credentials.UI;

namespace KiPass;

/// Keeps the keys of the databases on this PC so that Windows Hello or a PIN opens them all at once.
/// One random vault secret seals the key of each database that was opened with its master password (`keys` in
/// unlock.json). The vault secret itself is kept twice: for Hello in the Credential Locker (encrypted for this Windows
/// account, released after the Hello check), and for the PIN in a blob that needs the PIN and a random device secret
/// from the Locker, so the PIN alone cannot decrypt a copy of the files. After 3 wrong PINs everything is deleted.
internal static class QuickUnlock
{
    static string Resource => Prefs.Isolated ? "KiPass-test" : "KiPass";
    const int Attempts = 3;
    static string FilePath => Path.Combine(Prefs.Dir, "unlock.json");

    /// The vault secret while a database is open; unknown after a start with the master password only.
    static byte[]? vault;
    public static bool VaultKnown => vault != null;

    /// Forgets the secret in memory (all databases are locked).
    public static void Release() => vault = null;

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

    public static bool PinSet => Data()["pin"] != null;
    public static bool HelloSet => Data()["hello"] != null;
    public static int Left => Data()["left"]?.GetValue<int>() ?? 0;
    public static int PinLength => Data()["length"]?.GetValue<int>() ?? 4;

    /// Whether the key of this database is stored.
    public static bool Has(string path)
    {
        var o = Data();
        if (o["pin"] == null && o["hello"] == null) return false;
        if (o["keys"] is JsonObject k) return k.ContainsKey(Id(path));
        return (string?)o["db"] is { } old && AppModel.Same(old, path);
    }

    static string Id(string path) => path.ToLowerInvariant();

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
        var locker = new PasswordVault();
        try { locker.Remove(locker.Retrieve(Resource, user)); } catch { }
        if (value != null) locker.Add(new PasswordCredential(Resource, user, value));
    }

    public static void Forget()
    {
        try { File.Delete(FilePath); } catch { }
        Put("device", null);
        Put("hello", null);
    }

    // The sealed keys

    static string Seal(byte[] secret, byte[] key)
    {
        var nonce = RandomNumberGenerator.GetBytes(12);
        var cipher = new byte[key.Length];
        var tag = new byte[16];
        using (var aes = new AesGcm(SHA256.HashData(secret), 16)) aes.Encrypt(nonce, key, cipher, tag);
        return Convert.ToBase64String([.. nonce, .. tag, .. cipher]);
    }

    static byte[]? Unseal(byte[] secret, string sealedKey)
    {
        try
        {
            var d = Convert.FromBase64String(sealedKey);
            var key = new byte[d.Length - 28];
            using var aes = new AesGcm(SHA256.HashData(secret), 16);
            aes.Decrypt(d[..12], d[28..], d[12..28], key);
            return key;
        }
        catch { return null; }
    }

    /// The `keys` object. A file of the first version held one database whose key was the secret itself.
    static JsonObject KeyMap(JsonObject o, byte[] secret)
    {
        if (o["keys"] is JsonObject k) return k;
        k = [];
        if ((string?)o["db"] is { } old) k[Id(old)] = new JsonObject { ["path"] = old, ["key"] = Seal(secret, secret) };
        o.Remove("db");
        o["keys"] = k;
        return k;
    }

    /// Seals the keys of all open databases, so that the next quick unlock opens them.
    static void Persist(JsonObject o)
    {
        var keys = KeyMap(o, vault!);
        foreach (var s in AppModel.I.Sessions)
            if (s.Key != null) keys[Id(s.Path)] = new JsonObject { ["path"] = s.Path, ["key"] = Seal(vault!, s.Key) };
    }

    /// Stores the keys of the open databases when a PIN or Hello is set and the secret is known.
    public static void Add()
    {
        if (vault == null) return;
        var o = Data();
        if (o["pin"] == null && o["hello"] == null) return;
        Persist(o);
        Save(o);
    }

    /// Path and key of every stored database that is still sealed under `secret`.
    public static List<(string Path, byte[] Key)> Stored(byte[] secret)
    {
        var o = Data();
        var list = new List<(string, byte[])>();
        foreach (var (_, v) in KeyMap(o, secret))
            if (v is JsonObject e && (string?)e["path"] is { } p && Unseal(secret, (string)e["key"]!) is { } key) list.Add((p, key));
        return list;
    }

    /// The database was unlocked with a key that no longer fits (master password changed): drop only that one.
    public static void Drop(string path)
    {
        var o = Data();
        if (o["keys"] is JsonObject k && k.Remove(Id(path))) Save(o);
    }

    // PIN

    static byte[] PinKey(string pin, byte[] salt, byte[] device)
    {
        var slow = Rfc2898DeriveBytes.Pbkdf2(pin, salt, 20_000, HashAlgorithmName.SHA256, 32);
        return HMACSHA256.HashData(device, slow);
    }

    /// A new vault secret makes the stored keys useless; the open databases are sealed again below.
    static JsonObject Vault(JsonObject o)
    {
        if (vault == null) LoadHello();
        if (vault != null) return o;
        vault = RandomNumberGenerator.GetBytes(32);
        o.Remove("db");
        o.Remove("keys");
        return o;
    }

    public static void SetPin(string pin)
    {
        var o = Vault(Data());
        var device = RandomNumberGenerator.GetBytes(32);
        Put("device", Convert.ToBase64String(device));
        var salt = RandomNumberGenerator.GetBytes(16);
        var nonce = RandomNumberGenerator.GetBytes(12);
        var cipher = new byte[vault!.Length];
        var tag = new byte[16];
        using (var aes = new AesGcm(PinKey(pin, salt, device), 16)) aes.Encrypt(nonce, vault, cipher, tag);
        o["pin"] = Convert.ToBase64String([.. salt, .. nonce, .. tag, .. cipher]);
        o["left"] = Attempts;
        o["length"] = pin.Length;
        Persist(o);
        Save(o);
    }

    /// The vault secret; null if the PIN is wrong. Then `PinSet` tells whether there are attempts left.
    public static byte[]? OpenWithPin(string pin)
    {
        var o = Data();
        if (o["pin"] == null) return null;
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
        if (secret != null) { o["left"] = Attempts; Save(o); vault = secret; }
        else if (left <= 1) Forget(); // too many wrong PINs: the keys of every database go
        return secret;
    }

    public static void ResetAttempts()
    {
        var o = Data();
        if (o["pin"] != null) { o["left"] = Attempts; Save(o); }
    }

    public static void ForgetPin()
    {
        var o = Data();
        o.Remove("pin");
        if (o["hello"] == null) o.Remove("keys");
        Save(o);
        Put("device", null);
    }

    // Windows Hello

    public static async Task<bool> HelloAvailable()
    {
        try { return await UserConsentVerifier.CheckAvailabilityAsync() == UserConsentVerifierAvailability.Available; }
        catch { return false; }
    }

    /// False when a PIN is set and its secret is not known: the PIN has to be asked first (see `Dialogs.AskPin`).
    public static bool SaveHello()
    {
        if (vault == null && !HelloSet && PinSet) return false;
        var o = Vault(Data());
        Put("hello", Convert.ToBase64String(vault!));
        o["hello"] = true;
        Persist(o);
        Save(o);
        return true;
    }

    public static void ForgetHello()
    {
        var o = Data();
        o.Remove("hello");
        if (o["pin"] == null) o.Remove("keys");
        Save(o);
        Put("hello", null);
    }

    /// The secret from the Locker without asking Hello: it only lets an open database be added to the quick unlock.
    public static bool LoadHello()
    {
        if (!HelloSet || Read("hello") is not { } s) return false;
        vault = Convert.FromBase64String(s);
        return true;
    }

    /// Asks Windows Hello (face, fingerprint or the Hello PIN) and releases the secret when the user is verified.
    public static async Task<byte[]?> OpenWithHello()
    {
        if (!HelloSet) return null;
        try
        {
            if (await UserConsentVerifier.RequestVerificationAsync(L.T("hello_prompt")) != UserConsentVerificationResult.Verified) return null;
            return LoadHello() ? vault : null;
        }
        catch { return null; }
    }
}
