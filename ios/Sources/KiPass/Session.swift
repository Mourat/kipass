import KiPassKit
import SwiftUI

/// Where the user is in the open database.
enum Place: Hashable {
    case all, codes, expired, bin
    case group(String)
}

/// What the entry pane is doing.
enum Editing: Equatable {
    case new(home: String)
    case entry(String)
}

enum Sheet: Identifiable {
    case settings, scan(group: String?), groupEditor(String?), chooseGroups(String), restoreTo(String), newDatabase, newAgents, agentsCreated(file: String, code: String), pin(settings: Bool), changePassword
    var id: String {
        switch self {
        case .settings: "settings"
        case .scan: "scan"
        case .groupEditor(let g): "group-\(g ?? "")"
        case .chooseGroups(let e): "groups-\(e)"
        case .restoreTo(let e): "restore-\(e)"
        case .newDatabase: "new"
        case .newAgents: "new-agents"
        case .agentsCreated: "agents-created"
        case .pin: "pin"
        case .changePassword: "password"
        }
    }
}

/// A question before something that cannot be undone.
struct Confirm: Identifiable {
    let id = UUID()
    let title: String
    let message: String?
    let button: String
    var destructive = true
    let action: () -> Void
}

/// The state of the window on top of the open database, and what the user's actions do to it.
@MainActor
final class Session: ObservableObject {
    let model: AppModel
    @Published var place: Place = .all { didSet { if place != oldValue { entryID = nil; editing = nil; query = "" } } }
    @Published var entryID: String?
    @Published var editing: Editing?
    @Published var query = ""
    @Published var sheet: Sheet?
    @Published var confirm: Confirm?
    /// The side menu with the places, the groups and the database switcher.
    @Published var drawer = false
    @Published var theme = Prefs.theme

    /// The database the selection below belongs to.
    var currentPath: String?

    /// What is kept for each open database while another one is on screen.
    struct ViewState { var place = Place.all, entryID: String?, query = "" }

    init(_ model: AppModel) { self.model = model }

    /// Another database came on screen: keeps the selection of the one that left and restores the new one's.
    func follow(_ path: String?) {
        if let cur = currentPath, let path, cur != path { model.stash[cur] = ViewState(place: place, entryID: entryID, query: query) }
        currentPath = path
        guard let path else { return }
        let st = model.stash[path] as? ViewState ?? ViewState()
        editing = nil
        place = st.place
        entryID = st.entryID
        query = st.query
    }

    /// Back to the start after a lock.
    func reset() {
        currentPath = nil
        place = .all
        entryID = nil
        editing = nil
        query = ""
        sheet = nil
        confirm = nil
        drawer = false
    }

    var root: EntryGroup? { model.root }

    var groups: [(group: EntryGroup, depth: Int)] { root?.groups.flatMap { $0.lines() } ?? [] }

    func group(_ id: String) -> EntryGroup? { groups.first { $0.group.id == id }?.group }

    var currentGroup: EntryGroup? {
        if case .group(let id) = place { return group(id) }
        return nil
    }

    func entry(_ id: String?) -> Entry? {
        guard let id, let root else { return nil }
        return (root.allEntries() + (root.bin?.allEntries() ?? [])).first { $0.id == id }
    }

    var inBin: Bool { place == .bin }

    func isInBin(_ e: Entry) -> Bool { root?.bin?.allEntries().contains(e) == true }

    /// The entries the list shows for the place and the search text.
    var shown: [Entry] {
        guard let root, let db = model.db else { return [] }
        let now = AppModel.now()
        let q = query.trimmingCharacters(in: .whitespaces)
        if !q.isEmpty {
            let ids = Set(db.search(text: q, now: now))
            return root.allEntries().filter { ids.contains($0.id) }
        }
        switch place {
        case .codes: return root.sorted().filter(\.totp)
        case .expired: return root.sorted().filter { $0.expiry.map { $0 < now } ?? false }
        case .bin: return byTitle(root.bin?.allEntries() ?? [])
        case .all: return root.sorted()
        case .group: return (currentGroup ?? root).sorted()
        }
    }

    func byTitle(_ list: [Entry]) -> [Entry] { list.sorted { $0.title.lowercased() < $1.title.lowercased() } }

    var title: String {
        if !query.trimmingCharacters(in: .whitespaces).isEmpty { return L.t("search") }
        switch place {
        case .all: return L.t("all_entries")
        case .codes: return L.t("one_time_codes")
        case .expired: return L.t("expired_entries")
        case .bin: return L.t("recycle_bin")
        case .group: return currentGroup?.name ?? L.t("all_entries")
        }
    }

    var emptyText: String {
        if !query.trimmingCharacters(in: .whitespaces).isEmpty { return L.t("nothing_found") }
        switch place {
        case .codes: return L.t("no_codes")
        case .expired: return L.t("no_expired")
        case .bin: return L.t("bin_empty")
        default: return L.t("empty_group")
        }
    }

    // Changes

    func newEntry() {
        entryID = nil
        editing = .new(home: currentGroup?.id ?? root?.id ?? "")
    }

    func home(of e: Entry) -> String { groups.first { $0.group.entries.contains(e) }?.group.id ?? root?.id ?? "" }

    func saveGroup(_ g: EntryGroup?, name: String, icon: IconSpec) async {
        guard let root else { return }
        let json = Symbols.iconJSON(icon), parent = root.id, id = g?.id
        let text = name.trimmingCharacters(in: .whitespaces)
        _ = await model.change({ b, k in try KiPassKit.saveGroup(data: b, key: k, id: id, parent: parent, name: text, icon: json, now: AppModel.now()) }, done: { [self] tree in
            guard g == nil else { return }
            if let made = tree.groups.first(where: { $0.name == text && $0.entries.isEmpty && $0.groups.isEmpty }) { place = .group(made.id) }
        })
    }

    func askDelete(group g: EntryGroup) {
        confirm = Confirm(title: L.t("delete_group_question", g.name), message: L.t("delete_group_text"), button: L.t("delete")) { [self] in
            if place == .group(g.id) { place = .all }
            Task { _ = await model.change { b, k in try KiPassKit.deleteItem(data: b, key: k, id: g.id, group: true, binName: L.t("recycle_bin"), now: AppModel.now()) } }
        }
    }

    func askDelete(entry e: Entry) {
        let bin = isInBin(e)
        confirm = Confirm(title: L.t(bin ? "delete_forever_question" : "delete_entry_question"), message: L.t(bin ? "delete_forever_text" : "delete_entry_text"), button: L.t(bin ? "delete_forever" : "delete")) { [self] in
            entryID = nil
            Task { _ = await model.change { b, k in try KiPassKit.deleteItem(data: b, key: k, id: e.id, group: false, binName: L.t("recycle_bin"), now: AppModel.now()) } }
        }
    }

    func askEmptyBin() {
        confirm = Confirm(title: L.t("empty_bin_question"), message: nil, button: L.t("empty_bin")) { [self] in
            entryID = nil
            Task { _ = await model.change { b, k in try KiPassKit.emptyBin(data: b, key: k, now: AppModel.now()) } }
        }
    }

    func duplicate(_ e: Entry) async {
        let old = Set(root?.allEntries().map(\.id) ?? [])
        _ = await model.change({ b, k in try KiPassKit.duplicateEntry(data: b, key: k, id: e.id, suffix: L.t("copy_suffix"), now: AppModel.now()) }, done: { [self] tree in
            if let copy = tree.allEntries().first(where: { !old.contains($0.id) }) { entryID = copy.id }
        })
    }

    func askRestore(version index: Int, of e: Entry, date: String) {
        confirm = Confirm(title: L.t("restore_version_question", date), message: L.t("restore_version_text"), button: L.t("restore"), destructive: false) { [self] in
            Task { _ = await model.change { b, k in try KiPassKit.restoreVersion(data: b, key: k, id: e.id, index: UInt32(index), now: AppModel.now()) } }
        }
    }

    func restore(_ e: Entry, to group: EntryGroup) async {
        _ = await model.change({ b, k in try KiPassKit.moveEntry(data: b, key: k, id: e.id, target: group.id, now: AppModel.now()) }, done: { [self] _ in
            place = .group(group.id)
            entryID = e.id
        })
    }

    func setGroups(_ e: Entry, chosen: [EntryGroup]) async {
        let all = groups.map(\.group)
        let now = all.filter { $0.has(e) }
        guard Set(chosen.map(\.id)) != Set(now.map(\.id)) else { return }
        // The entry stays where it is if it can; otherwise the first chosen group becomes its place.
        let home = chosen.first { $0.entries.contains(e) } ?? all.first { chosen.contains($0) } ?? root!
        let others = chosen.filter { $0 != home }.map(\.id)
        _ = await model.change { b, k in try KiPassKit.setGroups(data: b, key: k, entry: e.id, home: home.id, others: others, now: AppModel.now()) }
    }

    /// Saves what the editor made and shows the entry; false when the save failed.
    func save(_ edit: String, old: Entry?) async -> Bool {
        let before = Set(root?.allEntries().map(\.id) ?? [])
        var shownID: String? = old?.id
        let ok = await model.change({ b, k in try KiPassKit.saveEntry(data: b, key: k, edit: edit, now: AppModel.now()) }, done: { tree in
            if old == nil { shownID = tree.allEntries().first { !before.contains($0.id) }?.id }
        })
        if ok { entryID = shownID; editing = nil }
        return ok
    }
}
