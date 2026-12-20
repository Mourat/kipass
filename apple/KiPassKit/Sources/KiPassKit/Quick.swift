import CommonCrypto
import CryptoKit
import Foundation
import LocalAuthentication
import Security

/// Where the small device secrets live.
public protocol SecretStore {
    func get(_ name: String) -> Data?
    func put(_ name: String, _ value: Data?)
}

/// The keychain. shortcut: a plain keychain item that the app releases only after the Touch ID check; an item bound to
/// the biometry (kSecAttrAccessControl) needs the data protection keychain, which needs a signing team. Upgrade then.
public struct KeychainStore: SecretStore {
    let service: String
    public init(service: String = "org.kipass.app") { self.service = service }

    func query(_ name: String) -> [String: Any] { [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: name] }

    public func get(_ name: String) -> Data? {
        var q = query(name)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        return SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess ? out as? Data : nil
    }

    public func put(_ name: String, _ value: Data?) {
        SecItemDelete(query(name) as CFDictionary)
        guard let value else { return }
        var q = query(name)
        q[kSecValueData as String] = value
        q[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        SecItemAdd(q as CFDictionary, nil)
    }
}

/// For tests, where the keychain may be locked.
public final class MemoryStore: SecretStore {
    var items: [String: Data] = [:]
    public init() {}
    public func get(_ name: String) -> Data? { items[name] }
    public func put(_ name: String, _ value: Data?) { items[name] = value }
}

/// Seals a database key for a public key, so a key can be added without the PIN or Touch ID: only unsealing needs the
/// private key, and that one is kept under the PIN (or Touch ID).
enum KeyBox {
    static func newPair() -> (pub: Data, priv: Data) {
        let k = Curve25519.KeyAgreement.PrivateKey()
        return (k.publicKey.rawRepresentation, k.rawRepresentation)
    }

    static func symmetric(_ shared: SharedSecret) -> SymmetricKey {
        shared.hkdfDerivedSymmetricKey(using: SHA256.self, salt: Data(), sharedInfo: Data("kipass-keybox".utf8), outputByteCount: 32)
    }

    static func seal(pub: Data, key: Data) -> Data? {
        guard let to = try? Curve25519.KeyAgreement.PublicKey(rawRepresentation: pub) else { return nil }
        let eph = Curve25519.KeyAgreement.PrivateKey()
        guard let shared = try? eph.sharedSecretFromKeyAgreement(with: to), let box = try? AES.GCM.seal(key, using: symmetric(shared)), let c = box.combined else { return nil }
        return eph.publicKey.rawRepresentation + c
    }

    static func unseal(priv: Data, sealed: Data) -> Data? {
        guard sealed.count > 32, let mine = try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: priv),
              let from = try? Curve25519.KeyAgreement.PublicKey(rawRepresentation: sealed.prefix(32)),
              let shared = try? mine.sharedSecretFromKeyAgreement(with: from),
              let box = try? AES.GCM.SealedBox(combined: sealed.dropFirst(32)) else { return nil }
        return try? AES.GCM.open(box, using: symmetric(shared))
    }
}

/// Keeps the keys of the databases on this device so that one PIN or one Touch ID / Face ID opens all of them.
/// Each way keeps a private key under its protection (the PIN mixed with a random keychain secret, or the keychain item
/// that is released after the biometric check); the database keys are sealed with the public key (`k.<path>`, `f.<path>`).
/// A database opened with its master password is added at any time. After 3 wrong PINs everything is deleted.
public final class QuickUnlock {
    static let attempts = 3
    let secrets: SecretStore
    var file: URL { Prefs.dir.appendingPathComponent("unlock.json") }

    public init(secrets: SecretStore) { self.secrets = secrets }

    func data() -> [String: Any] { ((try? Data(contentsOf: file)).flatMap { try? JSONSerialization.jsonObject(with: $0) }) as? [String: Any] ?? [:] }

    func save(_ o: [String: Any]) {
        try? FileManager.default.createDirectory(at: Prefs.dir, withIntermediateDirectories: true)
        try? JSONSerialization.data(withJSONObject: o).write(to: file)
    }

    func b64(_ o: [String: Any], _ k: String) -> Data? { (o[k] as? String).flatMap { Data(base64Encoded: $0) } }

    public var pinSet: Bool { let o = data(); return o["pin"] != nil && o["pub"] != nil }
    public var touchIDSet: Bool { let o = data(); return o["hello"] != nil && o["fpub"] != nil }
    public var left: Int { data()["left"] as? Int ?? 0 }
    public var pinLength: Int { data()["length"] as? Int ?? 4 }

    /// The databases (by path) whose key the PIN or Touch ID opens.
    public var stored: Set<String> {
        Set(data().keys.filter { $0.hasPrefix("k.") || $0.hasPrefix("f.") }.map { String($0.dropFirst(2)) })
    }

    public func has(_ path: String) -> Bool { stored.contains(path) }

    public func forget() {
        try? FileManager.default.removeItem(at: file)
        secrets.put("device", nil)
        secrets.put("hello", nil)
    }

    /// Adds the key of a database to every way that is set up; no PIN needed.
    public func add(_ path: String, key: Data) {
        var o = data()
        if let pub = b64(o, "pub"), let s = KeyBox.seal(pub: pub, key: key) { o["k." + path] = s.base64EncodedString() }
        if let pub = b64(o, "fpub"), let s = KeyBox.seal(pub: pub, key: key) { o["f." + path] = s.base64EncodedString() }
        save(o)
    }

    /// The stored key of one database is no good any more (its password changed, or it is not wanted here).
    public func remove(_ path: String) {
        var o = data()
        o["k." + path] = nil
        o["f." + path] = nil
        save(o)
    }

    func unsealAll(_ o: [String: Any], prefix: String, priv: Data) -> [String: Data] {
        var out: [String: Data] = [:]
        for (k, v) in o where k.hasPrefix(prefix) {
            if let s = (v as? String).flatMap({ Data(base64Encoded: $0) }), let key = KeyBox.unseal(priv: priv, sealed: s) { out[String(k.dropFirst(prefix.count))] = key }
        }
        return out
    }

    // PIN

    static func pinKey(_ pin: String, salt: Data, device: Data) -> SymmetricKey {
        var slow = [UInt8](repeating: 0, count: 32)
        let saltBytes = [UInt8](salt)
        CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), pin, pin.utf8.count, saltBytes, saltBytes.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), 20_000, &slow, 32)
        return SymmetricKey(data: HMAC<SHA256>.authenticationCode(for: slow, using: SymmetricKey(data: device)))
    }

    static func random(_ n: Int) -> Data { var d = Data(count: n); _ = d.withUnsafeMutableBytes { SecRandomCopyBytes(kSecRandomDefault, n, $0.baseAddress!) }; return d }

    /// Sets the PIN; `keys` are the keys of the open databases, by path.
    public func setPin(_ pin: String, keys: [String: Data]) {
        let device = Self.random(32)
        secrets.put("device", device)
        let salt = Self.random(16)
        let (pub, priv) = KeyBox.newPair()
        guard let sealed = try? AES.GCM.seal(priv, using: Self.pinKey(pin, salt: salt, device: device)), let combined = sealed.combined else { return }
        var o = data()
        for k in o.keys where k.hasPrefix("k.") { o[k] = nil }
        o["pub"] = pub.base64EncodedString()
        o["pin"] = (salt + combined).base64EncodedString()
        o["left"] = Self.attempts
        o["length"] = pin.count
        for (path, key) in keys { if let s = KeyBox.seal(pub: pub, key: key) { o["k." + path] = s.base64EncodedString() } }
        save(o)
    }

    /// The keys by database path; nil if the PIN is wrong. Then `pinSet` tells whether there are attempts left.
    public func open(pin: String) -> [String: Data]? {
        var o = data()
        guard let blob = o["pin"] as? String else { return nil }
        let left = o["left"] as? Int ?? 0
        // Counted before the check, so that stopping the app in between gives no free attempt.
        o["left"] = left - 1
        save(o)
        var priv: Data?
        if left > 0, let all = Data(base64Encoded: blob), all.count > 16, let device = secrets.get("device"),
           let box = try? AES.GCM.SealedBox(combined: all.dropFirst(16)) {
            priv = try? AES.GCM.open(box, using: Self.pinKey(pin, salt: all.prefix(16), device: device))
        }
        guard let priv else {
            // Three wrong PINs forget everything, Touch ID too.
            if left <= 1 { forget() }
            return nil
        }
        o["left"] = Self.attempts
        save(o)
        return unsealAll(o, prefix: "k.", priv: priv)
    }

    public func resetAttempts() {
        var o = data()
        if o["pin"] != nil { o["left"] = Self.attempts; save(o) }
    }

    public func forgetPin() {
        var o = data()
        for k in o.keys where k.hasPrefix("k.") || k == "pin" || k == "pub" || k == "left" || k == "length" { o[k] = nil }
        save(o)
        secrets.put("device", nil)
    }

    // Touch ID

    public var touchIDAvailable: Bool { LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) }

    public func saveTouchID(keys: [String: Data]) {
        let (pub, priv) = KeyBox.newPair()
        secrets.put("hello", priv)
        var o = data()
        for k in o.keys where k.hasPrefix("f.") { o[k] = nil }
        o["fpub"] = pub.base64EncodedString()
        o["hello"] = true
        for (path, key) in keys { if let s = KeyBox.seal(pub: pub, key: key) { o["f." + path] = s.base64EncodedString() } }
        save(o)
    }

    public func forgetTouchID() {
        var o = data()
        for k in o.keys where k.hasPrefix("f.") || k == "fpub" || k == "hello" { o[k] = nil }
        save(o)
        secrets.put("hello", nil)
    }

    /// Asks Touch ID / Face ID and releases the keys when the user is verified.
    public func openWithTouchID() async -> [String: Data]? {
        guard touchIDSet else { return nil }
        do {
            guard try await LAContext().evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: L.t("hello_prompt")) else { return nil }
            guard let priv = secrets.get("hello") else { return nil }
            return unsealAll(data(), prefix: "f.", priv: priv)
        } catch { return nil }
    }
}
