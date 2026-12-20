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

/// Keeps the key of the database on this Mac so that Touch ID or a PIN opens it.
/// The key of the Touch ID unlock sits in the keychain and is released after the fingerprint check. The PIN alone cannot
/// decrypt a copy of the files: it is mixed with a random secret from the keychain, and after 3 wrong PINs both are deleted.
public final class QuickUnlock {
    static let attempts = 3
    let secrets: SecretStore
    let dbPath: () -> String
    var file: URL { Prefs.dir.appendingPathComponent("unlock.json") }

    init(secrets: SecretStore, dbPath: @escaping () -> String) {
        self.secrets = secrets
        self.dbPath = dbPath
    }

    func data() -> [String: Any] { ((try? Data(contentsOf: file)).flatMap { try? JSONSerialization.jsonObject(with: $0) }) as? [String: Any] ?? [:] }

    func save(_ o: [String: Any]) {
        try? FileManager.default.createDirectory(at: Prefs.dir, withIntermediateDirectories: true)
        try? JSONSerialization.data(withJSONObject: o).write(to: file)
    }

    /// Both unlocks belong to one database file: another file starts without them.
    func mine(_ o: [String: Any]) -> Bool { (o["db"] as? String) == dbPath() && dbPath() != "" }

    public var pinSet: Bool { let o = data(); return mine(o) && o["pin"] != nil }
    public var touchIDSet: Bool { let o = data(); return mine(o) && o["hello"] != nil }
    public var left: Int { data()["left"] as? Int ?? 0 }
    public var pinLength: Int { data()["length"] as? Int ?? 4 }

    public func forget() {
        try? FileManager.default.removeItem(at: file)
        secrets.put("device", nil)
        secrets.put("hello", nil)
    }

    // PIN

    static func pinKey(_ pin: String, salt: Data, device: Data) -> SymmetricKey {
        var slow = [UInt8](repeating: 0, count: 32)
        let saltBytes = [UInt8](salt)
        CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), pin, pin.utf8.count, saltBytes, saltBytes.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), 20_000, &slow, 32)
        return SymmetricKey(data: HMAC<SHA256>.authenticationCode(for: slow, using: SymmetricKey(data: device)))
    }

    static func random(_ n: Int) -> Data { Data((0..<n).map { _ in UInt8.random(in: 0...255) }) }

    public func setPin(_ pin: String, secret: Data) {
        let device = Self.random(32)
        secrets.put("device", device)
        let salt = Self.random(16)
        guard let sealed = try? AES.GCM.seal(secret, using: Self.pinKey(pin, salt: salt, device: device)), let combined = sealed.combined else { return }
        var o = data()
        if !mine(o) { o = [:] }
        o["db"] = dbPath()
        o["pin"] = (salt + combined).base64EncodedString()
        o["left"] = Self.attempts
        o["length"] = pin.count
        save(o)
    }

    /// The database key; nil if the PIN is wrong. Then `pinSet` tells whether there are attempts left.
    public func open(pin: String) -> Data? {
        var o = data()
        guard mine(o), let blob = o["pin"] as? String else { return nil }
        let left = o["left"] as? Int ?? 0
        // Counted before the check, so that stopping the app in between gives no free attempt.
        o["left"] = left - 1
        save(o)
        var secret: Data?
        if left > 0, let all = Data(base64Encoded: blob), all.count > 16, let device = secrets.get("device"),
           let box = try? AES.GCM.SealedBox(combined: all.dropFirst(16)) {
            secret = try? AES.GCM.open(box, using: Self.pinKey(pin, salt: all.prefix(16), device: device))
        }
        if secret != nil { o["left"] = Self.attempts; save(o) }
        else if left <= 1 { o["pin"] = nil; secrets.put("device", nil); save(o) }
        return secret
    }

    public func resetAttempts() {
        var o = data()
        if mine(o) && o["pin"] != nil { o["left"] = Self.attempts; save(o) }
    }

    public func forgetPin() {
        var o = data()
        o["pin"] = nil
        save(o)
        secrets.put("device", nil)
    }

    // Touch ID

    public var touchIDAvailable: Bool { LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) }

    public func saveTouchID(secret: Data) {
        secrets.put("hello", secret)
        var o = data()
        if !mine(o) { o = [:] }
        o["db"] = dbPath()
        o["hello"] = true
        save(o)
    }

    public func forgetTouchID() {
        var o = data()
        o["hello"] = nil
        save(o)
        secrets.put("hello", nil)
    }

    /// Asks Touch ID and releases the key when the user is verified.
    public func openWithTouchID() async -> Data? {
        guard touchIDSet else { return nil }
        do {
            guard try await LAContext().evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: L.t("hello_prompt")) else { return nil }
            return secrets.get("hello")
        } catch { return nil }
    }
}
