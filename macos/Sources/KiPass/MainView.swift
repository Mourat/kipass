import AppKit
import KiPassKit
import SwiftUI

/// The window: the unlock screen or the open database, the sheets and a short message at the bottom.
struct RootView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        ZStack(alignment: .bottom) {
            if model.unlocked && !model.adding { MainView() } else { UnlockView() }
            Toast()
        }
        .frame(minWidth: 900, minHeight: 600)
        .sheet(item: $session.sheet) { sheet in
            switch sheet {
            case .settings: SettingsView()
            case .groupEditor(let id):
                let g = id.flatMap { session.group($0) }
                GroupEditorSheet(group: g) { name, icon in Task { await session.saveGroup(g, name: name, icon: icon) } }
            case .chooseGroups(let id):
                if let e = session.entry(id), let root = session.root {
                    ChooseGroupsSheet(root: root, now: session.groups.map(\.group).filter { $0.has(e) }) { chosen in Task { await session.setGroups(e, chosen: chosen) } }
                }
            case .restoreTo(let id):
                if let e = session.entry(id), let root = session.root {
                    ChooseGroupSheet(root: root, title: L.t("restore_to")) { g in Task { await session.restore(e, to: g) } }
                }
            case .newDatabase:
                NewDatabaseSheet { _ in
                    // The sheet is still closing: the next one waits for it.
                    Task { try? await Task.sleep(nanoseconds: 600_000_000); await Quick.offer(model: model, session: session, withPassword: true) }
                }
            case .newAgents:
                NewAgentsSheet { file, code in
                    Task { try? await Task.sleep(nanoseconds: 600_000_000); session.sheet = .agentsCreated(file: file, code: code) }
                }
            case .agentsCreated(let file, let code): AgentsCreatedSheet(file: file, code: code)
            case .pin(let settings): PinSheet(settings: settings)
            case .changePassword: ChangePasswordSheet { _ in
                    // The PIN and Touch ID held the old key: set them up again with the new one.
                    Task { await Quick.offer(model: model, session: session, withPassword: true) }
                }
            }
        }
        .alert(session.confirm?.title ?? "", isPresented: Binding(get: { session.confirm != nil }, set: { if !$0 { session.confirm = nil } }), presenting: session.confirm) { c in
            Button(c.button, role: c.destructive ? .destructive : nil) { c.action() }
            Button(L.t("cancel"), role: .cancel) {}
        } message: { c in
            if let m = c.message { Text(m) }
        }
        .onChange(of: model.lockCount) { _ in session.reset() }
        .onChange(of: model.dbRef?.path) { session.follow($0) }
    }
}

/// A short message that fades after a few seconds.
struct Toast: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if let text = model.notice, !text.isEmpty {
            Text(text)
                .padding(.horizontal, 16).padding(.vertical, 9)
                .background(.regularMaterial, in: Capsule())
                .shadow(radius: 4, y: 1)
                .padding(.bottom, 18)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .task(id: text) {
                    try? await Task.sleep(nanoseconds: 3_000_000_000)
                    if model.notice == text { withAnimation { model.notice = nil } }
                }
        }
    }
}

/// The open database: groups on the left, the entries of the place, and the entry.
struct MainView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        NavigationSplitView {
            Sidebar().navigationSplitViewColumnWidth(min: 200, ideal: 240, max: 320)
        } content: {
            EntryList().navigationSplitViewColumnWidth(min: 280, ideal: 340, max: 460)
        } detail: {
            Detail()
        }
        .onAppear {
            // After an unlock the search field takes the keys, so the user can type a title at once.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { focusSearchField() }
        }
        .toolbar {
            ToolbarItemGroup {
                if session.inBin {
                    if session.root?.bin?.allEntries().isEmpty == false {
                        Button { session.askEmptyBin() } label: { Label(L.t("empty_bin"), systemImage: "trash.slash") }.help(L.t("empty_bin"))
                    }
                } else {
                    Button { session.newEntry() } label: { Label(L.t("new_entry"), systemImage: "plus") }.help(L.t("new_entry")).keyboardShortcut("n")
                }
                Button { model.lock() } label: { Label(L.t("lock"), systemImage: "lock") }.help(L.t("lock")).keyboardShortcut("l")
                Button { session.sheet = .settings } label: { Label(L.t("settings"), systemImage: "gearshape") }.help(L.t("settings"))
            }
        }
    }
}

struct Sidebar: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    func item(_ place: Place, _ icon: Int, _ key: String) -> some View {
        HStack(spacing: 10) {
            Badge(icon: IconSpec(id: icon), name: place == .all ? "all" : key, size: 26)
            Text(L.t(key == "all" ? "all_entries" : key))
        }
        .tag(place)
    }

    var body: some View {
        List(selection: Binding<Place?>(get: { session.place }, set: { if let p = $0 { session.place = p } })) {
            Section {
                item(.all, 57, "all")
                item(.codes, 39, "one_time_codes")
                item(.expired, 45, "expired_entries")
                item(.bin, 43, "recycle_bin")
            }
            Section(L.t("groups")) {
                ForEach(session.groups, id: \.group.id) { l in
                    GroupRow(group: l.group, depth: l.depth).tag(Place.group(l.group.id))
                        .contextMenu {
                            Button(L.t("edit_group")) { session.sheet = .groupEditor(l.group.id) }
                            Button(L.t("delete_group")) { session.askDelete(group: l.group) }
                        }
                }
            }
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .top) { Switcher() }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    if model.saving { ProgressView().controlSize(.small) }
                }
                Button { session.sheet = .groupEditor(nil) } label: { Label(L.t("new_group"), systemImage: "folder.badge.plus").frame(maxWidth: .infinity) }
            }
            .padding(12)
            .background(.bar)
        }
    }
}

/// The open databases: the current one's name, a menu to switch, and "Open another database…".
struct Switcher: View {
    @EnvironmentObject var model: AppModel

    func label(_ path: String) -> String { model.title(path) + (model.agents(path) ? " (\(L.t("for_agents")))" : "") }

    var body: some View {
        Menu {
            ForEach(model.order, id: \.self) { path in
                Button { model.switchTo(path) } label: {
                    if path == model.dbRef?.path { Label(label(path), systemImage: "checkmark") } else { Text(label(path)) }
                }
            }
            Divider()
            Button(L.t("open_another_database") + "…") { model.beginAdding() }
        } label: {
            HStack {
                Text(model.dbRef.map { label($0.path) } ?? "").lineLimit(1).fontWeight(.semibold)
                Spacer(minLength: 4)
                Image(systemName: "chevron.up.chevron.down").font(.caption2)
            }
            .padding(.horizontal, 10).padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 8).fill(.quaternary.opacity(0.6)))
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .padding(.horizontal, 12).padding(.top, 8).padding(.bottom, 4)
    }
}

struct EntryList: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        let shown = session.shown
        List(shown, selection: $session.entryID) { e in
            EntryRow(entry: e, special: session.query.isEmpty ? session.place : .all)
        }
        .overlay {
            if shown.isEmpty { Text(session.emptyText).foregroundStyle(.secondary).padding() }
        }
        .navigationTitle(session.title)
        .searchable(text: $session.query, placement: .toolbar, prompt: L.t("search"))
        .onChange(of: session.query) { _ in model.touch() }
    }
}

struct EntryRow: View {
    @EnvironmentObject var model: AppModel
    let entry: Entry
    let special: Place

    var body: some View {
        let expired = entry.expiry.map { $0 < AppModel.now() } ?? false
        let second = expired ? "\(L.t("expired")): \(dateText(entry.expiry!))" : entry.user
        HStack(spacing: 10) {
            Badge(icon: entry.icon, name: entry.title, size: 36)
            VStack(alignment: .leading, spacing: 1) {
                Text(entry.title.isEmpty ? L.t("no_title") : entry.title).lineLimit(1)
                if !second.isEmpty { Text(second).font(.caption).foregroundStyle(expired ? Color.red : Color.secondary).lineLimit(1) }
            }
            Spacer(minLength: 4)
            if special == .codes {
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    Button { Pasteboard.copy(model.db?.totp(id: entry.id, now: AppModel.now())?.code ?? "", model: model) } label: {
                        Text(spaced(model.db?.totp(id: entry.id, now: AppModel.now())?.code ?? "")).font(.system(.title3, design: .monospaced)).foregroundStyle(Color.accentColor)
                    }.buttonStyle(.plain)
                }
            } else if special != .bin {
                Button { Pasteboard.copy(model.db?.value(id: entry.id, key: "Password") ?? "", model: model) } label: { Image(systemName: "doc.on.doc") }
                    .buttonStyle(.borderless).help(L.t("copy_password"))
            }
        }
        .padding(.vertical, 2)
    }
}

struct Detail: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        if let editing = session.editing {
            switch editing {
            case .new(let home): EditView(entry: nil, home: home, model: model).id("new")
            case .entry(let id): if let e = session.entry(id) { EditView(entry: e, home: session.home(of: e), model: model).id(id) }
            }
        } else if let e = session.entry(session.entryID) {
            EntryView(entry: e).id(e.id)
        } else {
            Text(L.t("select_entry")).foregroundStyle(.secondary).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// Puts the cursor in the search field of the key window (a toolbar search field, found in the window's view tree).
@MainActor
func focusSearchField() {
    guard let window = NSApp.keyWindow ?? NSApp.windows.first(where: \.isVisible), let root = window.contentView?.superview else { return }
    func find(_ v: NSView) -> NSSearchField? {
        if let f = v as? NSSearchField { return f }
        for s in v.subviews { if let f = find(s) { return f } }
        return nil
    }
    if let field = find(root) { window.makeFirstResponder(field) }
}
