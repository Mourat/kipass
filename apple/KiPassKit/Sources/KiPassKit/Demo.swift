import Foundation

/// A database with made-up data for the screenshots and the tests. Nothing here is real.
public enum Demo {
    public static let password = "demo-password"

    static func entry(id: String = "", group: String, icon: IconSpec = IconSpec(id: 0), expiry: Int64? = nil, title: String, user: String, password: String, url: String,
                      notes: String, more: [(String, String, Bool)] = []) -> String {
        let fields = ([("Title", title, false), ("UserName", user, false), ("Password", password, true), ("URL", url, false), ("Notes", notes, false)] + more)
            .map { ["key": $0.0, "value": $0.1, "secret": $0.2] as [String: Any] }
        var o: [String: Any] = ["id": id.isEmpty ? NSNull() : id, "group": group, "fields": fields, "expiry": expiry.map { $0 as Any } ?? NSNull()]
        let icon = (try? JSONSerialization.jsonObject(with: Data(Symbols.iconJSON(icon).utf8))) as? [String: Any] ?? [:]
        o.merge(icon) { $1 }
        return String(decoding: (try? JSONSerialization.data(withJSONObject: o)) ?? Data(), as: UTF8.self)
    }

    static func tree(_ data: Data, _ key: Data) -> EntryGroup {
        Parse.tree(try! OpenDatabase.openSaved(data: data, key: key).tree())!
    }

    /// The demo database; `key` is its key.
    public static func create(key: inout Data) throws -> Data {
        let now = AppModel.now()
        var data = try createDatabase(name: "Demo", password: password)
        let k = try makeKey(password: password, keyFile: nil)
        key = k
        let root = tree(data, k).id
        func id(_ name: String) -> String { tree(data, k).lines().first { $0.group.name == name }!.group.id }
        func find(_ title: String) -> Entry { tree(data, k).allEntries().first { $0.title == title }! }
        for name in ["Personal", "Finance", "Shopping", "Work"] {
            let icon = IconSpec(id: 48, own: name == "Finance" ? "account_balance" : name == "Shopping" ? "shopping_cart" : nil)
            data = try saveGroup(data: data, key: k, id: nil, parent: root, name: name, icon: Symbols.iconJSON(icon), now: now)
        }
        data = try saveGroup(data: data, key: k, id: nil, parent: id("Work"), name: "Projects", icon: "", now: now)
        let otp = (try? JSONSerialization.jsonObject(with: Data(otpFields(text: "JBSWY3DPEHPK3PXP")!.utf8))) as? [String: String] ?? [:]
        let otpMore = otp.sorted { $0.key < $1.key }.map { ($0.key, $0.value, $0.key == "TimeOtp-Secret-Base32") }
        let mail = IconSpec(id: 19)
        data = try saveEntry(data: data, key: k, edit: entry(group: id("Personal"), icon: mail, title: "Example Mail", user: "alex@example.com", password: "first-demo-pass", url: "https://mail.example.com", notes: "Made-up demo entry.", more: otpMore), now: now)
        // Two later versions, so the entry has a history.
        let mailId = find("Example Mail").id
        data = try saveEntry(data: data, key: k, edit: entry(id: mailId, group: id("Personal"), icon: mail, title: "Example Mail", user: "alex@example.com", password: "second-demo-pass", url: "https://mail.example.com", notes: "Made-up demo entry.", more: otpMore), now: now + 60)
        data = try saveEntry(data: data, key: k, edit: entry(id: mailId, group: id("Personal"), icon: mail, title: "Example Mail", user: "alex@example.com", password: "second-demo-pass", url: "https://mail.example.com", notes: "Made-up demo entry, with a note.", more: otpMore), now: now + 120)
        func add(_ group: String, _ icon: IconSpec, _ title: String, _ user: String, _ pw: String, _ url: String, notes: String = "", expiry: Int64? = nil, more: [(String, String, Bool)] = []) throws {
            data = try saveEntry(data: data, key: k, edit: entry(group: id(group), icon: icon, expiry: expiry, title: title, user: user, password: pw, url: url, notes: notes, more: more), now: now)
        }
        try add("Finance", IconSpec(id: 37, own: "credit_card"), "Example Bank", "alex", "bank-demo-pass-1", "https://bank.example.com", more: [("Customer number", "123456", false), ("PIN", "0000", true)])
        try add("Shopping", IconSpec(id: 0, own: "shopping_cart"), "Demo Shop", "alex@example.com", "shop-demo-pass-2", "https://shop.example.com", more: [("Loyalty card", "000-111", false)])
        try add("Shopping", IconSpec(id: 0, own: "storefront"), "Demo Market", "alex@example.com", "market-demo-pass-3", "https://market.example.com")
        try add("Work", IconSpec(id: 0, own: "work"), "Demo Wiki", "alex.w", "wiki-demo-pass-4", "https://wiki.example.org")
        try add("Projects", IconSpec(id: 0, own: "code"), "Demo Repository", "alex-dev", "repo-demo-pass-5", "https://git.example.org", more: otpMore)
        try add("Personal", IconSpec(id: 45), "Old Forum Account", "alex_old", "old-demo-pass-6", "https://forum.example.net", notes: "Expired a month ago.", expiry: now - 86400 * 30)
        try add("Personal", IconSpec(id: 0), "Trial Service", "alex", "trial-demo-pass-7", "https://trial.example.net")
        data = try deleteItem(data: data, key: k, id: find("Trial Service").id, group: false, binName: "Recycle Bin", now: now)
        // One entry in two categories.
        data = try setGroups(data: data, key: k, entry: find("Demo Shop").id, home: id("Shopping"), others: [id("Finance")], now: now)
        return data
    }

    /// Writes the demo database into `dir` and returns its address.
    public static func write(to dir: URL) throws -> URL {
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let file = dir.appendingPathComponent("Demo.kdbx")
        var key = Data()
        try create(key: &key).write(to: file)
        return file
    }
}
