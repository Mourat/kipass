import Foundation

/// A standard KeePass icon `id`, or a picture `custom` of the database; `own` names it when it is one of the KiPass set.
public struct IconSpec: Equatable, Hashable {
    public var id: Int
    public var custom: String?
    public var own: String?
    public init(id: Int, custom: String? = nil, own: String? = nil) { (self.id, self.custom, self.own) = (id, custom, own) }
}

public struct Entry: Hashable, Identifiable {
    public let id: String
    public let title, user, url: String
    public let icon: IconSpec
    public let tags: [String]
    public let expiry: Int64?
    public let totp: Bool
    public func hash(into h: inout Hasher) { h.combine(id) }
    public static func == (a: Entry, b: Entry) -> Bool { a.id == b.id }
}

/// `tag` marks entries that are also in this group; `tagged` has all entries by tag (the Android app's convention).
public final class EntryGroup: Hashable, Identifiable {
    public let id, name: String
    public let icon: IconSpec
    public let groups: [EntryGroup]
    public let entries: [Entry]
    public let tag: String
    public var bin: EntryGroup?
    fileprivate let tagged: Tagged

    final class Tagged { var byTag: [String: [Entry]] = [:] }

    fileprivate init(id: String, name: String, icon: IconSpec, groups: [EntryGroup], entries: [Entry], tag: String, tagged: Tagged) {
        (self.id, self.name, self.icon, self.groups, self.entries, self.tag, self.tagged) = (id, name, icon, groups, entries, tag, tagged)
    }

    public func hash(into h: inout Hasher) { h.combine(id) }
    public static func == (a: EntryGroup, b: EntryGroup) -> Bool { a.id == b.id }

    public func has(_ e: Entry) -> Bool { entries.contains(e) || e.tags.contains(tag) }

    /// This group and the groups inside it with their depth, from top to bottom.
    public func lines(_ depth: Int = 0) -> [(group: EntryGroup, depth: Int)] { [(self, depth)] + groups.flatMap { $0.lines(depth + 1) } }

    public func allEntries() -> [Entry] { entries + groups.flatMap { $0.allEntries() } }

    /// The entries of this group, the groups inside it and the ones tagged with its name, by title.
    public func sorted() -> [Entry] {
        var seen = Set<String>()
        return (allEntries() + (tagged.byTag[tag] ?? [])).filter { seen.insert($0.id).inserted }
            .sorted { $0.title.lowercased().unicodeScalars.lexicographicallyPrecedes($1.title.lowercased().unicodeScalars) }
    }

    static func make(id: String, name: String, icon: IconSpec, groups: [EntryGroup], entries: [Entry], tag: String, tagged: Tagged) -> EntryGroup {
        EntryGroup(id: id, name: name, icon: icon, groups: groups, entries: entries, tag: tag, tagged: tagged)
    }
}

public struct Field: Hashable {
    public let key, value: String
    public let secret, empty: Bool
}

public struct Details {
    public let path: [String]
    public let fields: [Field]
    public let tags, attachments: [String]
    public let created, modified, expiry: Int64?
    public let hasTotp: Bool
}

public struct HistoryItem {
    public let modified: Int64?
    public let title, user, url: String
    public let samePassword: Bool
}

/// Reads the JSON the core returns.
public enum Parse {
    typealias Obj = [String: Any]

    static func obj(_ json: String) -> Any? { try? JSONSerialization.jsonObject(with: Data(json.utf8)) }
    static func text(_ o: Obj, _ k: String) -> String? { o[k] as? String }
    static func time(_ o: Obj, _ k: String) -> Int64? { (o[k] as? NSNumber).map { $0.int64Value } }
    static func strings(_ o: Obj, _ k: String) -> [String] { o[k] as? [String] ?? [] }

    /// The root group; the recycle bin hangs on its `bin` and is not among its groups.
    public static func tree(_ json: String) -> EntryGroup? {
        guard let o = obj(json) as? Obj, let rootJson = o["root"] as? Obj else { return nil }
        let bin = text(o, "bin")
        let own = o["icons"] as? [String: String] ?? [:]
        func icon(_ e: Obj) -> IconSpec {
            let custom = text(e, "custom")
            let name = custom.flatMap { own[$0] }
            return IconSpec(id: (e["icon"] as? Int) ?? 0, custom: custom, own: (name ?? "").isEmpty ? nil : name)
        }
        let tagged = EntryGroup.Tagged()
        var binGroup: EntryGroup?
        // Entries in the bin do not count for the categories of their tags.
        func make(_ g: Obj, deleted: Bool) -> EntryGroup {
            var groups: [EntryGroup] = []
            for c in g["groups"] as? [Obj] ?? [] {
                if text(c, "id") == bin { binGroup = make(c, deleted: true) } else { groups.append(make(c, deleted: deleted)) }
            }
            let entries = (g["entries"] as? [Obj] ?? []).map { e -> Entry in
                let entry = Entry(id: text(e, "id") ?? "", title: text(e, "title") ?? "", user: text(e, "user") ?? "", url: text(e, "url") ?? "",
                                  icon: icon(e), tags: strings(e, "tags"), expiry: time(e, "expiry"), totp: e["totp"] as? Bool ?? false)
                if !deleted { for t in entry.tags { tagged.byTag[t, default: []].append(entry) } }
                return entry
            }
            return EntryGroup.make(id: text(g, "id") ?? "", name: text(g, "name") ?? "", icon: icon(g), groups: groups, entries: entries, tag: text(g, "tag") ?? "", tagged: deleted ? EntryGroup.Tagged() : tagged)
        }
        let root = make(rootJson, deleted: false)
        root.bin = binGroup
        return root
    }

    public static func details(_ json: String) -> Details? {
        guard let o = obj(json) as? Obj else { return nil }
        let fields = (o["fields"] as? [Obj] ?? []).map { Field(key: text($0, "key") ?? "", value: text($0, "value") ?? "", secret: $0["secret"] as? Bool ?? false, empty: $0["empty"] as? Bool ?? false) }
        return Details(path: strings(o, "path"), fields: fields, tags: strings(o, "tags"), attachments: strings(o, "attachments"),
                       created: time(o, "created"), modified: time(o, "modified"), expiry: time(o, "expiry"), hasTotp: o["totp"] as? Bool ?? false)
    }

    public static func history(_ json: String) -> [HistoryItem] {
        (obj(json) as? [Obj] ?? []).map { HistoryItem(modified: time($0, "modified"), title: text($0, "title") ?? "", user: text($0, "user") ?? "", url: text($0, "url") ?? "", samePassword: $0["samePassword"] as? Bool ?? false) }
    }
}
