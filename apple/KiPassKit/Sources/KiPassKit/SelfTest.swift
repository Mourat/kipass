import Foundation

/// `--selftest <file>` of the apps: creates a test database, changes it through the same code the app uses, and writes
/// "ok ..." or "fail ..." to the file. No window; made-up data in a temp folder.
@MainActor
public enum SelfTest {
    struct Failure: Error { let what: String }

    public static func check(_ ok: Bool, _ what: String) throws {
        if !ok { throw Failure(what: what) }
    }

    public static func start(output: String) {
        Task { @MainActor in
            var result: String
            do { result = try await run() } catch let f as Failure { result = "fail check failed: " + f.what } catch { result = "fail \(error)" }
            try? result.write(toFile: output, atomically: true, encoding: .utf8)
            print(result)
            exit(result.hasPrefix("ok") ? 0 : 1)
        }
    }

    nonisolated static func json(_ id: String?, group: String, title: String, password: String) -> String {
        let o: [String: Any] = ["id": id ?? NSNull(), "group": group, "icon": 3,
                                "fields": [["key": "Title", "value": title, "secret": false], ["key": "Password", "value": password, "secret": true]]]
        return String(decoding: try! JSONSerialization.data(withJSONObject: o), as: UTF8.self)
    }

    public static func run() async throws -> String {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kipass-selftest-" + UUID().uuidString.prefix(8))
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        Prefs.use(suite: "org.kipass.selftest." + UUID().uuidString.prefix(8), dir: dir)
        let file = dir.appendingPathComponent("Test.kdbx")
        let m = AppModel(secrets: MemoryStore())
        let now = AppModel.now()

        // Create a database through the model and open it.
        try check(await m.create(file, password: "test-password") == nil, "create and open")
        try check(await m.open(password: "wrong") == "error_wrong_key", "wrong password is refused")
        try check(await m.open(password: "test-password") == nil, "open again")
        let root = m.root!.id
        let empty = m.root!.groups.count

        // Create: a group and an entry.
        try check(await m.change { b, k in try saveGroup(data: b, key: k, id: nil, parent: root, name: "Test group", icon: "", now: now) }, "new group")
        let group = m.root!.groups.first { $0.name == "Test group" }!
        try check(await m.change { b, k in try saveEntry(data: b, key: k, edit: json(nil, group: group.id, title: "First", password: "pw-1"), now: now) }, "new entry")
        let entry = m.root!.allEntries().first { $0.title == "First" }!
        try check(m.db!.value(id: entry.id, key: "Password") == "pw-1", "password stored")

        // Edit twice: the history keeps the old versions.
        try check(await m.change { b, k in try saveEntry(data: b, key: k, edit: json(entry.id, group: group.id, title: "First", password: "pw-2"), now: now + 1) }, "edit")
        try check(Parse.history(m.db!.history(id: entry.id)).count == 1, "history has one version")
        try check(await m.change { b, k in try restoreVersion(data: b, key: k, id: entry.id, index: 0, now: now + 2) }, "restore version")
        try check(m.db!.value(id: entry.id, key: "Password") == "pw-1", "restored password")

        // An edit made elsewhere in the meantime must stay: the change is applied to the newest bytes of the file.
        let external = try saveEntry(data: Data(contentsOf: file), key: m.key!, edit: json(nil, group: group.id, title: "From elsewhere", password: "pw-x"), now: now + 3)
        try external.write(to: file)
        try check(await m.change { b, k in try duplicateEntry(data: b, key: k, id: entry.id, suffix: " - copy", now: now + 4) }, "duplicate")
        let titles = m.root!.allEntries().map(\.title)
        try check(titles.contains("From elsewhere") && titles.contains("First - copy"), "the other edit stayed: \(titles)")
        #if os(macOS)
        try check(FileManager.default.fileExists(atPath: file.path + ".bak") && !FileManager.default.fileExists(atPath: file.path + ".tmp"), "backup file kept, no temp file")
        #endif

        // Delete to the bin, restore, empty.
        let copy = m.root!.allEntries().first { $0.title == "First - copy" }!
        try check(await m.change { b, k in try deleteItem(data: b, key: k, id: copy.id, group: false, binName: "Recycle Bin", now: now + 5) }, "delete")
        try check(m.root!.bin?.allEntries().contains(copy) == true, "entry is in the bin")
        try check(await m.change { b, k in try moveEntry(data: b, key: k, id: copy.id, target: group.id, now: now + 6) }, "restore from the bin")
        try check(await m.change { b, k in try deleteItem(data: b, key: k, id: copy.id, group: false, binName: "Recycle Bin", now: now + 7) }, "delete again")
        try check(await m.change { b, k in try emptyBin(data: b, key: k, now: now + 8) }, "empty the bin")
        try check(m.root!.bin?.allEntries().isEmpty != false, "bin is empty")

        // Attachment and a one-time code survive a save.
        let attach: [String: Any] = ["id": entry.id, "group": group.id, "fields": [["key": "Title", "value": "First", "secret": false]], "attachments": [["name": "a.txt", "data": Data("hello".utf8).base64EncodedString()]]]
        let attachJSON = String(decoding: try JSONSerialization.data(withJSONObject: attach), as: UTF8.self)
        try check(await m.change { b, k in try saveEntry(data: b, key: k, edit: attachJSON, now: now + 9) }, "attachment")
        try check(m.db!.attachment(id: entry.id, name: "a.txt") == Data("hello".utf8), "attachment content")

        // Backup folder: a copy before each change, 10 stay.
        let backups = dir.appendingPathComponent("backups")
        Prefs.backupFolder = FileRef(url: backups)
        for n in 0..<12 { try check(await m.change { b, k in try saveGroup(data: b, key: k, id: nil, parent: root, name: "G\(n)", icon: "", now: now + 10 + Int64(n)) }, "change \(n)") }
        let count = try FileManager.default.contentsOfDirectory(atPath: backups.path).count
        try check(count == 10, "ten backups stay: \(count)")
        Prefs.backupFolder = nil

        // Change the master password.
        let next = try makeKey(password: "new-password", keyFile: nil)
        try check(await m.change(next: next, { b, k in try changeKey(data: b, key: k, newKey: next, now: now + 30) }), "change master password")
        m.lock()
        try check(await m.open(password: "test-password") == "error_wrong_key", "old password refused")
        try check(await m.open(password: "new-password") == nil, "new password opens")
        try check(m.root!.allEntries().contains { $0.title == "First" } && m.root!.groups.count == empty + 13, "reopened database has the changes")

        // Quick unlock: the PIN opens the keys, three wrong PINs delete them.
        let q = m.quick
        q.setPin("1234", keys: m.keys)
        try check(q.pinSet, "pin is set")
        try check(q.open(pin: "0000") == nil && q.left == 2, "wrong pin counts")
        try check(q.open(pin: "1234") == m.keys, "right pin gives the keys")
        for _ in 0..<3 { _ = q.open(pin: "9999") }
        try check(!q.pinSet && q.open(pin: "1234") == nil, "three wrong pins delete it")
        q.saveTouchID(keys: m.keys)
        try check(q.touchIDSet, "touch id secret kept")
        q.forget()
        try check(!q.touchIDSet, "forget removes it")
        m.lock()

        // Two databases open together, one PIN for both, edits saved in each.
        let m2 = AppModel(secrets: MemoryStore())
        let fa = dir.appendingPathComponent("A.kdbx"), fb = dir.appendingPathComponent("B.kdbx")
        try check(await m2.create(fa, password: "pw-a") == nil, "create A")
        m2.beginAdding()
        try check(m2.target == nil || m2.target?.path != fa.path, "the open one is not offered again")
        try check(await m2.create(fb, password: "pw-b") == nil, "create B")
        try check(m2.order == [fa.path, fb.path] && m2.dbRef?.path == fb.path && m2.parked.count == 1, "both open, B on screen")
        let rootB = m2.root!.id
        try check(await m2.change { b, k in try saveGroup(data: b, key: k, id: nil, parent: rootB, name: "In B", icon: "", now: now) }, "edit B")
        m2.switchTo(fa.path)
        try check(m2.dbRef?.path == fa.path && !m2.root!.groups.contains { $0.name == "In B" }, "switched to A")
        let rootA = m2.root!.id
        try check(await m2.change { b, k in try saveGroup(data: b, key: k, id: nil, parent: rootA, name: "In A", icon: "", now: now) }, "edit A")
        m2.switchTo(fb.path)
        try check(m2.root!.groups.contains { $0.name == "In B" } && m2.parked[0].root.groups.contains { $0.name == "In A" }, "each keeps its edit")
        let q2 = m2.quick
        q2.setPin("4321", keys: m2.keys)
        m2.lock()
        try check(m2.order.isEmpty && !m2.unlocked, "lock closes all")
        let keys = q2.open(pin: "4321")
        try check(keys?.count == 2, "one pin gives both keys")
        try check(await m2.open(keys: keys!, first: fa.path) == nil && m2.order.count == 2 && m2.dbRef?.path == fa.path, "quick unlock opens both")
        try check(m2.root!.groups.contains { $0.name == "In A" } && m2.parked[0].root.groups.contains { $0.name == "In B" }, "saved edits are there")
        // A key added without the PIN (Touch ID is not involved) is opened by the same PIN.
        m2.lock()
        let fc = dir.appendingPathComponent("C.kdbx")
        try check(await m2.create(fc, password: "pw-c") == nil, "create C")
        q2.add(fc.path, key: m2.key!)
        m2.lock()
        try check(q2.open(pin: "4321")?.count == 3, "a later key opens with the same pin")
        m2.lock()

        // The agents' database: made with a code, the code opens it again.
        let fd = dir.appendingPathComponent("agents.kdbx")
        let code = await m2.createAgents(fd)
        try check(code != nil && m2.unlocked && m2.agents(fd.path), "agents' database created and open")
        m2.lock()
        m2.choose(m2.known.first { $0.path == fd.path }!)
        try check(await m2.open(password: "wrong") == "error_wrong_key", "agents' database refuses a wrong code")
        try check(await m2.open(password: code!) == nil && m2.agents(m2.dbRef!.path), "agents' database reopened with its code")
        m2.lock()

        // The icon of a new entry follows its title until the user picks one.
        let form = EditForm(model: m2, entry: nil, home: "")
        form.title = "Gmail"
        try check(form.icon.own == "mail", "icon follows the title: \(String(describing: form.icon.own))")
        form.pick(IconSpec(id: 0, own: "key"))
        form.title = "Gmail work"
        try check(form.icon.own == "key", "a picked icon stays")
        let plain = EditForm(model: m2, entry: nil, home: "")
        plain.title = "qzxqzx"
        try check(plain.icon == IconSpec(id: 0), "no suggestion gives the default icon")

        // Icons, strings, generator, updates.
        try check(Array(Symbols.png("key").prefix(4)) == [0x89, 0x50, 0x4E, 0x47], "icon png")
        try check(L.t("save") != "save" && L.t("pin_wrong", 2).contains("2"), "strings")
        try check(try generatePassword(options: "{\"length\":12}").count == 12, "generator")
        let releases = """
        [{"tag_name":"v9.9.9","assets":[]},{"tag_name":"android-v9.9.9","assets":[]},
         {"tag_name":"macos-v1.2.3","draft":false,"assets":[{"name":"KiPass-1.2.3.dmg","browser_download_url":"https://github.com/Mourat/kipass/releases/download/macos-v1.2.3/KiPass-1.2.3.dmg","digest":"sha256:ab"}]}]
        """
        try check(Updates.newest(Data(releases.utf8))?.version == "1.2.3" && Updates.isNewer("0.10.0", than: "0.9.9") && !Updates.isNewer("1.0", than: "1.0.0"), "release list")

        // The real keychain and Touch ID are reported, not required: over SSH the keychain may be locked.
        let kc = KeychainStore(service: "org.kipass.selftest")
        kc.put("probe", Data("x".utf8))
        let keychain = kc.get("probe") == Data("x".utf8) ? "ok" : "unavailable"
        kc.put("probe", nil)
        var live = "skipped"
        do { live = try await Updates.check(current: "0.0.0")?.version ?? "none" } catch { live = "error \(error.localizedDescription)" }
        return "ok groups=\(empty + 13) touchid=\(q.touchIDAvailable) databases=\(m2.known.count) keychain=\(keychain) update=\(live)"
    }
}
