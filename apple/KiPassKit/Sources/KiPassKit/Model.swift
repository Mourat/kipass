import Foundation

/// The open database and every change to it. A change is made again to the newest bytes of the file, so edits made
/// elsewhere (KeePass, a sync client) stay, then written through a temp file with the old file kept as `.bak`.
@MainActor
public final class AppModel: ObservableObject {
    @Published public private(set) var db: OpenDatabase?
    @Published public private(set) var key: Data?
    @Published public private(set) var root: EntryGroup?
    @Published public private(set) var saving = false
    /// A short message for the user; the window shows it for a moment.
    @Published public var notice: String?
    @Published public private(set) var dbRef: FileRef?
    @Published public private(set) var keyRef: FileRef?
    /// Counts up on every lock, so views that hold secrets can drop them.
    @Published public private(set) var lockCount = 0

    public let quick: QuickUnlock
    var touched = Date()
    var urlCache: [String: URL] = [:]
    var pictures: [String: Data] = [:]
    var gate = Gate()

    public init(secrets: SecretStore = KeychainStore()) {
        dbRef = Prefs.db
        keyRef = Prefs.keyFile
        quick = QuickUnlock(secrets: secrets) { Prefs.db?.path ?? "" }
    }

    public var unlocked: Bool { db != nil }
    public var name: String { ((dbRef?.name ?? "") as NSString).deletingPathExtension }

    /// The user did something: the idle time starts again.
    public func touch() { touched = Date() }
    public var idleSeconds: Double { Date().timeIntervalSince(touched) }

    public func say(_ text: String) { notice = text }

    public func url(_ ref: FileRef) -> URL {
        if let u = urlCache[ref.path] { return u }
        let u = ref.resolve()
        urlCache[ref.path] = u
        return u
    }

    public func choose(_ file: FileRef, keyFile: FileRef?) {
        if file.path != dbRef?.path { quick.forget() }
        dbRef = file
        keyRef = keyFile
        Prefs.db = file
        Prefs.keyFile = keyFile
    }

    public func choose(_ file: URL, keyFile: URL? = nil) { choose(FileRef(url: file), keyFile: keyFile.map(FileRef.init(url:))) }

    public func setKeyFile(_ url: URL?) {
        guard let dbRef else { return }
        choose(dbRef, keyFile: url.map(FileRef.init(url:)))
    }

    /// Opens the chosen file with the master password and/or the key file; returns the text key of an error or nil.
    public func open(password: String) async -> String? {
        var keyData: Data?
        if let r = keyRef {
            guard let d = try? Data(contentsOf: url(r)) else { return "error_key_file" }
            keyData = d
        }
        let pw: String? = !password.isEmpty || keyRef == nil ? password : nil
        let keyBytes = keyData
        return await opening { data in try OpenDatabase.open(data: data, password: pw, keyFile: keyBytes) }
    }

    /// Opens with the key that an earlier unlock gave (Touch ID, PIN).
    public func open(savedKey: Data) async -> String? { await opening { data in try OpenDatabase.openSaved(data: data, key: savedKey) } }

    func opening(_ open: @escaping @Sendable (Data) throws -> OpenDatabase) async -> String? {
        guard let ref = dbRef else { return "error_unreachable" }
        let file = url(ref)
        do {
            let (d, tree) = try await Task.detached { () throws -> (OpenDatabase, String) in
                let d = try open(try Data(contentsOf: file))
                return (d, d.tree())
            }.value
            db = d
            key = d.key()
            root = Parse.tree(tree)
            pictures = [:]
            Prefs.remember(ref)
            touch()
            return nil
        } catch let e as KipassError {
            switch e {
            case .WrongKey: return "error_wrong_key"
            case .Unsupported: return "error_unsupported"
            default: return "error_damaged"
            }
        } catch { return "error_unreachable" }
    }

    public func lock() {
        guard unlocked else { return }
        db = nil
        key = nil
        root = nil
        pictures = [:]
        lockCount += 1
    }

    /// The PNG of a picture the database holds (cached while it is open).
    public func picture(_ key: String) -> Data? {
        if let p = pictures[key] { return p }
        guard let p = db?.icon(id: key) else { return nil }
        pictures[key] = p
        return p
    }

    /// Makes `work(file, key)` to the newest file and writes it. `next` is the new key after a master password change.
    /// Returns false when nothing was written; the database stays as it was then.
    public func change(next: Data? = nil, _ work: @escaping @Sendable (Data, Data) throws -> Data, done: ((EntryGroup) -> Void)? = nil) async -> Bool {
        guard let key, let ref = dbRef else { return false }
        await gate.enter()
        defer { gate.leave() }
        saving = true
        defer { saving = false }
        let file = url(ref)
        let backup = Prefs.backupFolder.map { url($0) }
        let name = self.name
        do {
            let (d, tree, backupFailed) = try await Task.detached { () throws -> (OpenDatabase, String, Bool) in
                let before = try Data(contentsOf: file)
                let failed = backup.map { !Backups.write(folder: $0, name: name, data: before) } ?? false
                let after = try work(before, key)
                try Self.write(file, after)
                let d = try OpenDatabase.openSaved(data: after, key: next ?? key)
                return (d, d.tree(), failed)
            }.value
            guard unlocked else { return true }
            db = d
            let tree2 = Parse.tree(tree)
            root = tree2
            if let next { self.key = next }
            touch()
            say(L.t(backupFailed ? "backup_failed" : "saved"))
            if let tree2 { done?(tree2) }
            return true
        } catch {
            say(L.t(error is KipassError ? "save_failed" : "save_unreachable"))
            return false
        }
    }

    /// A temp file next to the database, then a replace that keeps the old file as `<name>.bak`.
    nonisolated public static func write(_ file: URL, _ data: Data) throws {
        let fm = FileManager.default
        let temp = URL(fileURLWithPath: file.path + ".tmp")
        try data.write(to: temp)
        if fm.fileExists(atPath: file.path) {
            let bak = URL(fileURLWithPath: file.path + ".bak")
            try? fm.removeItem(at: bak)
            try fm.copyItem(at: file, to: bak)
            _ = try fm.replaceItemAt(file, withItemAt: temp)
        } else {
            try fm.moveItem(at: temp, to: file)
        }
    }

    /// Writes a new empty database to `file` and opens it; returns an error text key or nil.
    public func create(_ file: URL, password: String) async -> String? {
        do {
            let name = file.deletingPathExtension().lastPathComponent
            let data = try await Task.detached { try createDatabase(name: name, password: password) }.value
            try Self.write(file, data)
        } catch { return "error_unreachable" }
        choose(file)
        return await open(password: password)
    }

    public nonisolated static func now() -> Int64 { Int64(Date().timeIntervalSince1970) }
}

/// One change at a time: a second one waits for the first.
@MainActor
final class Gate {
    var busy = false
    var waiting: [CheckedContinuation<Void, Never>] = []

    func enter() async {
        if !busy { busy = true; return }
        await withCheckedContinuation { waiting.append($0) }
    }

    func leave() {
        if waiting.isEmpty { busy = false } else { waiting.removeFirst().resume() }
    }
}

/// Copies of the database, still encrypted, in a folder the user chose. The newest 10 of each database stay.
public enum Backups {
    static let keep = 10

    /// True when the copy was written.
    public static func write(folder: URL, name: String, data: Data) -> Bool {
        let fm = FileManager.default
        do {
            try fm.createDirectory(at: folder, withIntermediateDirectories: true)
            let f = DateFormatter()
            f.locale = Locale(identifier: "en_US_POSIX")
            f.dateFormat = "yyyy-MM-dd HH-mm-ss"
            // The time in the name sorts the copies; a number keeps two changes in one second apart.
            let stamp = "\(name) \(f.string(from: Date()))"
            var file = folder.appendingPathComponent(stamp + ".kdbx")
            var n = 2
            while fm.fileExists(atPath: file.path) { file = folder.appendingPathComponent("\(stamp) (\(n)).kdbx"); n += 1 }
            try data.write(to: file)
            let mine = try NSRegularExpression(pattern: "^" + NSRegularExpression.escapedPattern(for: name) + #" \d{4}-\d\d-\d\d \d\d-\d\d-\d\d( \(\d+\))?\.kdbx$"#)
            let copies = try fm.contentsOfDirectory(atPath: folder.path).filter { mine.firstMatch(in: $0, range: NSRange($0.startIndex..., in: $0)) != nil }
                .map { (name: $0, date: (try? fm.attributesOfItem(atPath: folder.appendingPathComponent($0).path)[.modificationDate] as? Date) ?? .distantPast) }
                .sorted { $0.date != $1.date ? $0.date > $1.date : $0.name > $1.name }
            for old in copies.dropFirst(keep) { try? fm.removeItem(at: folder.appendingPathComponent(old.name)) }
            return true
        } catch { return false }
    }
}
