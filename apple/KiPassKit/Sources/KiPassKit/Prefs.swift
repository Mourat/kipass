import Foundation

/// A file the user chose. The bookmark keeps access to it after a restart (needed in a sandbox, harmless without one);
/// the path is the fallback and the label.
public struct FileRef: Codable, Hashable {
    public var path: String
    public var bookmark: Data?

    public init(url: URL) {
        path = url.path
        #if os(macOS)
        bookmark = try? url.bookmarkData(options: .withSecurityScope)
        #else
        bookmark = try? url.bookmarkData()
        #endif
    }

    public var name: String { (path as NSString).lastPathComponent }
    public var folder: String { (path as NSString).deletingLastPathComponent }

    /// The file's address with access started; the bookmark is tried first.
    public func resolve() -> URL {
        guard let bookmark else { return URL(fileURLWithPath: path) }
        var stale = false
        #if os(macOS)
        let url = try? URL(resolvingBookmarkData: bookmark, options: .withSecurityScope, relativeTo: nil, bookmarkDataIsStale: &stale)
        #else
        let url = try? URL(resolvingBookmarkData: bookmark, relativeTo: nil, bookmarkDataIsStale: &stale)
        #endif
        guard let url else { return URL(fileURLWithPath: path) }
        _ = url.startAccessingSecurityScopedResource()
        return url
    }
}

/// Settings of the app, in the user defaults. The database itself is never copied here.
public enum Prefs {
    public static var defaults = UserDefaults.standard
    public static var dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("KiPass")

    /// Tests keep their settings in a suite and a folder of their own.
    public static func use(suite: String, dir: URL) {
        let d = UserDefaults(suiteName: suite)!
        d.removePersistentDomain(forName: suite)
        defaults = d
        self.dir = dir
    }

    static func ref(_ key: String) -> FileRef? { defaults.data(forKey: key).flatMap { try? JSONDecoder().decode(FileRef.self, from: $0) } }
    static func set(_ key: String, _ v: FileRef?) { defaults.set(v.flatMap { try? JSONEncoder().encode($0) }, forKey: key) }

    /// The database that opens at start, and its key file.
    public static var db: FileRef? { get { ref("db") } set { set("db", newValue) } }
    public static var keyFile: FileRef? { get { ref("key_file") } set { set("key_file", newValue) } }

    /// Databases opened before, newest first.
    public static var recent: [FileRef] {
        get { defaults.data(forKey: "recent").flatMap { try? JSONDecoder().decode([FileRef].self, from: $0) } ?? [] }
        set { defaults.set(try? JSONEncoder().encode(newValue), forKey: "recent") }
    }

    public static func remember(_ f: FileRef) { recent = Array(([f] + recent.filter { $0.path != f.path }).prefix(8)) }

    /// "system" (default), "light" or "dark".
    public static var theme: String { get { defaults.string(forKey: "theme") ?? "system" } set { defaults.set(newValue, forKey: "theme") } }

    static func int(_ key: String, _ fallback: Int) -> Int { defaults.object(forKey: key) as? Int ?? fallback }
    static func bool(_ key: String, _ fallback: Bool) -> Bool { defaults.object(forKey: key) as? Bool ?? fallback }

    /// Seconds in the background (hidden or not the active app) before the lock; 0 means at once.
    public static var lockDelay: Int { get { int("lock_delay", 60) } set { defaults.set(newValue, forKey: "lock_delay") } }
    /// Seconds without a key or mouse move; 0 means never.
    public static var lockIdle: Int { get { int("lock_idle", 300) } set { defaults.set(newValue, forKey: "lock_idle") } }
    public static var lockOnHide: Bool { get { bool("lock_on_hide", true) } set { defaults.set(newValue, forKey: "lock_on_hide") } }

    /// Touch ID and the PIN after the first unlock with the master password.
    public static var quickUnlock: Bool { get { bool("quick_unlock", true) } set { defaults.set(newValue, forKey: "quick_unlock") } }
    public static var pinDeclined: Bool { get { bool("pin_declined", false) } set { defaults.set(newValue, forKey: "pin_declined") } }
    public static var checkUpdates: Bool { get { bool("check_updates", true) } set { defaults.set(newValue, forKey: "check_updates") } }
    public static var checkedAt: Int { get { int("checked_at", 0) } set { defaults.set(newValue, forKey: "checked_at") } }

    /// A folder that gets a copy of the database before each change; nil for none.
    public static var backupFolder: FileRef? { get { ref("backup_folder") } set { set("backup_folder", newValue) } }

    /// Options of the password generator as JSON (see the core's `generatePassword`).
    public static var generator: String { get { defaults.string(forKey: "generator") ?? "" } set { defaults.set(newValue, forKey: "generator") } }
}
