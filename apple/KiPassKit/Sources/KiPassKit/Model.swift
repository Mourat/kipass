import Foundation

/// A database that is open but not on screen.
public struct Parked {
    public var ref: FileRef
    public var keyRef: FileRef?
    public var db: OpenDatabase
    public var key: Data
    public var root: EntryGroup
    var pictures: [String: Data]
}

/// The open databases and every change to them. One is current (`db`, `root`, ...), the others wait in `parked`;
/// switching keeps each one's state. A change is made again to the newest bytes of the file, so edits made
/// elsewhere (KeePass, a sync client) stay, then written through a temp file with the old file kept as `.bak`.
@MainActor
public final class AppModel: ObservableObject {
    @Published public private(set) var db: OpenDatabase?
    @Published public private(set) var key: Data?
    @Published public private(set) var root: EntryGroup?
    @Published public private(set) var saving = false
    /// A short message for the user; the window shows it for a moment.
    @Published public var notice: String?
    /// The open (current) database and its key file.
    @Published public private(set) var dbRef: FileRef?
    @Published public private(set) var keyRef: FileRef?
    /// The database the unlock screen is going to open.
    @Published public private(set) var target: KnownDB?
    @Published public private(set) var known: [KnownDB] = []
    @Published public private(set) var parked: [Parked] = []
    /// Paths of the open databases in the order they were opened.
    @Published public private(set) var order: [String] = []
    /// True while the unlock screen is shown to open one more database next to the open ones.
    @Published public var adding = false
    /// Counts up on every lock, so views that hold secrets can drop them.
    @Published public private(set) var lockCount = 0
    /// What a view keeps per database (selection, search) while another one is on screen, by path.
    public var stash: [String: Any] = [:]

    public let quick: QuickUnlock
    var touched = Date()
    var urlCache: [String: URL] = [:]
    var pictures: [String: Data] = [:]
    var gate = Gate()

    public init(secrets: SecretStore = KeychainStore()) {
        quick = QuickUnlock(secrets: secrets)
        known = Prefs.databases
        target = known.first { $0.path == Prefs.db?.path } ?? known.first
    }

    public var unlocked: Bool { db != nil }
    public var name: String { ((dbRef?.name ?? "") as NSString).deletingPathExtension }
    public func agents(_ path: String) -> Bool { known.first { $0.path == path }?.agents ?? false }
    public func title(_ path: String) -> String { ((path as NSString).lastPathComponent as NSString).deletingPathExtension }

    /// The keys of all open databases by path, for the quick unlock.
    public var keys: [String: Data] {
        var out = Dictionary(uniqueKeysWithValues: parked.map { ($0.ref.path, $0.key) })
        if let dbRef, let key { out[dbRef.path] = key }
        return out
    }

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

    /// Picks the database the unlock screen opens; a remembered one keeps its key file and label.
    public func choose(_ file: FileRef, keyFile: FileRef?) {
        let old = known.first { $0.path == file.path }
        target = KnownDB(ref: file, agents: old?.agents ?? false, keyFile: keyFile ?? (old == nil ? nil : old?.keyFile))
    }

    public func choose(_ file: URL, keyFile: URL? = nil) { choose(FileRef(url: file), keyFile: keyFile.map(FileRef.init(url:))) }

    public func choose(_ k: KnownDB) { target = k }

    public func setKeyFile(_ url: URL?) {
        guard var t = target else { return }
        t.keyFile = url.map(FileRef.init(url:))
        target = t
    }

    /// Sets or removes the "for agents" label.
    public func setAgents(_ path: String, _ on: Bool) {
        guard let k = known.first(where: { $0.path == path }) else { return }
        Prefs.remember(k.ref, keyFile: k.keyFile, agents: on)
        known = Prefs.databases
    }

    /// Forgets a database (the file stays). An open one stays open until the lock.
    public func forget(_ path: String) {
        Prefs.databases = Prefs.databases.filter { $0.path != path }
        known = Prefs.databases
        quick.remove(path)
        if target?.path == path { target = known.first }
    }

    /// Shows the unlock screen next to the open databases, with the first remembered one that is not open.
    public func beginAdding() {
        adding = true
        target = known.first { !order.contains($0.path) }
    }

    /// Opens the chosen file with the master password and/or the key file; returns the text key of an error or nil.
    public func open(password: String) async -> String? {
        var keyData: Data?
        if let r = target?.keyFile {
            guard let d = try? Self.read(url(r)) else { return "error_key_file" }
            keyData = d
        }
        let pw: String? = !password.isEmpty || target?.keyFile == nil ? password : nil
        let keyBytes = keyData
        return await opening { data in try OpenDatabase.open(data: data, password: pw, keyFile: keyBytes) }
    }

    /// Opens with the key that an earlier unlock gave (Touch ID, PIN).
    public func open(savedKey: Data) async -> String? { await opening { data in try OpenDatabase.openSaved(data: data, key: savedKey) } }

    /// Opens every database the quick unlock has a key for; `first` (or the first that opens) becomes current.
    /// A database whose key no longer fits loses its stored key. Returns an error key when none opened.
    public func open(keys: [String: Data], first: String?) async -> String? {
        let saved = target
        var failure: String? = "pin_gone"
        var current: String?
        for k in known where keys[k.path] != nil && !order.contains(k.path) {
            target = k
            let problem = await open(savedKey: keys[k.path]!)
            if problem == nil { current = current ?? k.path } else {
                if problem == "error_wrong_key" { quick.remove(k.path) }
                if k.path == first || failure == "pin_gone" { failure = problem }
            }
        }
        if let want = first, order.contains(want) { switchTo(want) } else if let cur = current { switchTo(cur) }
        if current == nil { target = saved } else { failure = nil; target = known.first { $0.path == dbRef?.path } }
        return failure
    }

    func opening(_ open: @escaping @Sendable (Data) throws -> OpenDatabase) async -> String? {
        guard let t = target else { return "error_unreachable" }
        let ref = t.ref
        let file = url(ref)
        do {
            let (d, tree) = try await Task.detached { () throws -> (OpenDatabase, String) in
                let d = try open(try Self.read(file))
                return (d, d.tree())
            }.value
            guard let root = Parse.tree(tree) else { return "error_damaged" }
            // The same file opened twice replaces the first copy.
            if dbRef?.path == ref.path { clearCurrent() } else { parked.removeAll { $0.ref.path == ref.path } }
            park()
            db = d
            key = d.key()
            self.root = root
            dbRef = ref
            keyRef = t.keyFile
            pictures = [:]
            order.removeAll { $0 == ref.path }
            order.append(ref.path)
            adding = false
            Prefs.remember(ref, keyFile: t.keyFile)
            Prefs.db = ref
            known = Prefs.databases
            target = known.first { $0.path == ref.path }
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

    func clearCurrent() { db = nil; key = nil; root = nil; dbRef = nil; keyRef = nil; pictures = [:] }

    /// Moves the current database to `parked`.
    func park() {
        guard let db, let key, let root, let dbRef else { return }
        parked.append(Parked(ref: dbRef, keyRef: keyRef, db: db, key: key, root: root, pictures: pictures))
        clearCurrent()
    }

    /// Puts an open database on screen; the one that was there waits.
    public func switchTo(_ path: String) {
        guard dbRef?.path != path, let i = parked.firstIndex(where: { $0.ref.path == path }) else { return }
        let p = parked.remove(at: i)
        park()
        (db, key, root, dbRef, keyRef, pictures) = (p.db, p.key, p.root, p.ref, p.keyRef, p.pictures)
        touch()
    }

    /// Locks all the open databases.
    public func lock() {
        guard unlocked || !parked.isEmpty else { return }
        clearCurrent()
        parked = []
        order = []
        adding = false
        stash = [:]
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
        let path = ref.path
        let file = url(ref)
        let backup = Prefs.backupFolder.map { url($0) }
        let name = self.name
        do {
            let (d, tree, backupFailed) = try await Task.detached { () throws -> (OpenDatabase, String, Bool) in
                let before = try Self.read(file)
                let failed = backup.map { !Backups.write(folder: $0, name: name, data: before) } ?? false
                let after = try work(before, key)
                try Self.write(file, after)
                let d = try OpenDatabase.openSaved(data: after, key: next ?? key)
                return (d, d.tree(), failed)
            }.value
            let tree2 = Parse.tree(tree)
            if dbRef?.path == path {
                db = d
                root = tree2
                if let next { self.key = next }
                touch()
                if let tree2 { done?(tree2) }
            } else if let i = parked.firstIndex(where: { $0.ref.path == path }) {
                // The user switched to another database while this one was saving.
                parked[i].db = d
                if let tree2 { parked[i].root = tree2 }
                if let next { parked[i].key = next }
            } else { return true }
            say(L.t(backupFailed ? "backup_failed" : "saved"))
            return true
        } catch {
            say(L.t(error is KipassError ? "save_failed" : "save_unreachable"))
            return false
        }
    }

    /// Reads a file through a file coordinator: a file in a cloud folder is downloaded first.
    nonisolated public static func read(_ file: URL) throws -> Data {
        var error: NSError?
        var result: Result<Data, Error> = .failure(CocoaError(.fileReadUnknown))
        NSFileCoordinator().coordinate(readingItemAt: file, options: [], error: &error) { url in result = Result { try Data(contentsOf: url) } }
        if let error { throw error }
        return try result.get()
    }

    #if os(macOS)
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
    #else
    /// shortcut: written in place through a file coordinator. A file picked in Files gives access to that file only, not
    /// to its folder, so no temp or `.bak` file can sit next to it; the backup folder of the settings is the safety net.
    nonisolated public static func write(_ file: URL, _ data: Data) throws {
        var error: NSError?
        var failure: Error?
        NSFileCoordinator().coordinate(writingItemAt: file, options: .forReplacing, error: &error) { url in
            do { try data.write(to: url, options: .atomic) } catch { failure = error }
        }
        if let problem = error ?? failure { throw problem }
    }
    #endif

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

    /// Remembers a file the system wrote for us (a save dialog) as the one to open next; `agents` sets the label.
    public func adopt(_ file: URL, agents: Bool) {
        Prefs.remember(FileRef(url: file), keyFile: nil, agents: agents)
        known = Prefs.databases
        target = known.first { $0.path == file.path }
    }

    /// Writes a new agents' database to `file` and opens it with its code, which is returned (the file cannot be
    /// opened without it). Nil as the code means the file could not be written or opened.
    public func createAgents(_ file: URL) async -> String? {
        do {
            let made = try await Task.detached { try createAgentsDatabase() }.value
            try Self.write(file, made.data)
            Prefs.remember(FileRef(url: file), keyFile: nil, agents: true)
            known = Prefs.databases
            choose(known.first { $0.path == file.path }!)
            return await open(password: made.code) == nil ? made.code : nil
        } catch { return nil }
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
