import KiPassKit
import SwiftUI

/// The root: the unlock screen or the open database, the sheets and a short message at the bottom.
struct RootView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        ZStack(alignment: .bottom) {
            if model.unlocked && !model.adding { MainView() } else { UnlockView() }
            Toast()
        }
        .sheet(item: $session.sheet) { sheet in
            switch sheet {
            case .settings: SettingsView()
            case .scan(let group): ScanSheet(group: group)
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
            case .newDatabase: NewDatabaseSheet()
            case .newAgents: NewAgentsSheet()
            case .agentsCreated(let file, let code): AgentsCreatedSheet(file: file, code: code)
            case .pin(let settings): PinSheet(settings: settings)
            case .changePassword: ChangePasswordSheet()
            }
        }
        .confirmation(session)
        .onChange(of: model.lockCount) { _, _ in session.reset() }
        .onChange(of: model.dbRef?.path) { _, new in session.follow(new) }
    }
}

/// The open database: the entries of the place, with a side menu for the places, groups and databases.
struct MainView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        ZStack(alignment: .leading) {
            NavigationStack {
                EntryList()
                    .navigationDestination(item: $session.entryID) { id in
                        if let e = session.entry(id) { EntryView(entry: e) }
                    }
            }
            if session.drawer {
                Color.black.opacity(0.35).ignoresSafeArea().onTapGesture { withAnimation { session.drawer = false } }.transition(.opacity)
                Sidebar().frame(width: 310).transition(.move(edge: .leading))
            }
        }
        .gesture(DragGesture(minimumDistance: 24).onEnded { v in
            if v.translation.width > 60 && v.startLocation.x < 40 { withAnimation { session.drawer = true } }
            if v.translation.width < -60 && session.drawer { withAnimation { session.drawer = false } }
        })
        .fullScreenCover(item: $session.editing) { editing in
            NavigationStack {
                switch editing {
                case .new(let home): EditView(entry: nil, home: home, model: model)
                case .entry(let id): if let e = session.entry(id) { EditView(entry: e, home: session.home(of: e), model: model) }
                }
            }
        }
    }
}

extension Editing: Identifiable {
    var id: String {
        switch self {
        case .new(let h): "new-\(h)"
        case .entry(let e): "entry-\(e)"
        }
    }
}

struct Sidebar: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    func label(_ path: String) -> String { model.title(path) + (model.agents(path) ? " (\(L.t("for_agents")))" : "") }

    func go(_ place: Place) {
        session.place = place
        withAnimation { session.drawer = false }
    }

    func item(_ place: Place, _ icon: Int, _ key: String) -> some View {
        Button { go(place) } label: {
            HStack(spacing: 12) {
                Badge(icon: IconSpec(id: icon), name: place == .all ? "all" : key, size: 30)
                Text(L.t(key == "all" ? "all_entries" : key)).foregroundStyle(.primary)
                Spacer()
            }
        }
        .listRowBackground(session.place == place ? Color.accentColor.opacity(0.15) : nil)
    }

    var body: some View {
        VStack(spacing: 0) {
            Menu {
                ForEach(model.order, id: \.self) { path in
                    Button { model.switchTo(path); withAnimation { session.drawer = false } } label: {
                        if path == model.dbRef?.path { Label(label(path), systemImage: "checkmark") } else { Text(label(path)) }
                    }
                }
                Divider()
                Button(L.t("open_another_database") + "…") { withAnimation { session.drawer = false }; model.beginAdding() }
            } label: {
                HStack {
                    Image(systemName: "lock.open").foregroundStyle(.secondary)
                    Text(model.dbRef.map { label($0.path) } ?? "").lineLimit(1).fontWeight(.semibold)
                    Spacer(minLength: 4)
                    Image(systemName: "chevron.up.chevron.down").font(.caption2)
                }
                .padding(.horizontal, 12).padding(.vertical, 9)
                .background(RoundedRectangle(cornerRadius: 10).fill(.quaternary.opacity(0.6)))
            }
            .padding(.horizontal, 12).padding(.top, 8).padding(.bottom, 6)
            List {
                Section {
                    item(.all, 57, "all")
                    item(.codes, 39, "one_time_codes")
                    item(.expired, 45, "expired_entries")
                    item(.bin, 43, "recycle_bin")
                }
                Section(L.t("groups")) {
                    ForEach(session.groups, id: \.group.id) { l in
                        Button { go(.group(l.group.id)) } label: { GroupRow(group: l.group, depth: l.depth).foregroundStyle(.primary) }
                            .listRowBackground(session.place == .group(l.group.id) ? Color.accentColor.opacity(0.15) : nil)
                            .swipeActions {
                                Button(role: .destructive) { session.askDelete(group: l.group) } label: { Label(L.t("delete_group"), systemImage: "trash") }
                                Button { session.sheet = .groupEditor(l.group.id) } label: { Label(L.t("edit_group"), systemImage: "pencil") }.tint(.blue)
                            }
                    }
                    Button { session.sheet = .groupEditor(nil) } label: { Label(L.t("new_group"), systemImage: "folder.badge.plus") }
                }
            }
            .listStyle(.sidebar)
            HStack {
                Button { session.sheet = .settings } label: { Label(L.t("settings"), systemImage: "gearshape") }
                Spacer()
                Button { model.lock() } label: { Label(L.t("lock"), systemImage: "lock") }
            }
            .padding(14)
        }
        .frame(maxHeight: .infinity)
        .background(.regularMaterial)
        .background(Color(.systemBackground))
    }
}

struct EntryList: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session

    var body: some View {
        let shown = session.shown
        List(shown) { e in
            Button { session.entryID = e.id } label: { EntryRow(entry: e, special: session.query.isEmpty ? session.place : .all) }
                .buttonStyle(.plain)
        }
        .listStyle(.plain)
        .overlay {
            if shown.isEmpty {
                VStack(spacing: 12) {
                    Text(session.emptyText).foregroundStyle(.secondary)
                    if session.place == .codes && session.query.isEmpty {
                        Text(L.t("import_codes_text")).font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                        Button(L.t("import_codes")) { session.sheet = .scan(group: nil) }.buttonStyle(.bordered)
                    }
                }.padding()
            }
        }
        .navigationTitle(session.title)
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $session.query, prompt: L.t("search"))
        .onChange(of: session.query) { _, _ in model.touch() }
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button { withAnimation { session.drawer = true } } label: { Image(systemName: "line.3.horizontal") }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                if session.inBin {
                    if session.root?.bin?.allEntries().isEmpty == false {
                        Button { session.askEmptyBin() } label: { Image(systemName: "trash.slash") }
                    }
                } else {
                    Button { session.newEntry() } label: { Image(systemName: "plus") }
                }
            }
        }
    }
}

struct EntryRow: View {
    @EnvironmentObject var model: AppModel
    let entry: Entry
    let special: Place

    var body: some View {
        let expired = entry.expiry.map { $0 < AppModel.now() } ?? false
        let second = expired ? "\(L.t("expired")): \(dateText(entry.expiry!))" : entry.user
        HStack(spacing: 12) {
            Badge(icon: entry.icon, name: entry.title, size: 40)
            VStack(alignment: .leading, spacing: 1) {
                Text(entry.title.isEmpty ? L.t("no_title") : entry.title).lineLimit(1)
                if !second.isEmpty { Text(second).font(.caption).foregroundStyle(expired ? Color.red : Color.secondary).lineLimit(1) }
            }
            Spacer(minLength: 4)
            if special == .codes {
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    Text(spaced(model.db?.totp(id: entry.id, now: AppModel.now())?.code ?? "")).font(.system(.title3, design: .monospaced)).foregroundStyle(Color.accentColor)
                }
            }
        }
        .contentShape(Rectangle())
        .contextMenu {
            if special != .bin {
                Button { Clip.copy(model.db?.value(id: entry.id, key: "UserName") ?? "", model: model) } label: { Label(L.t("user_name"), systemImage: "person") }
                Button { Clip.copy(model.db?.value(id: entry.id, key: "Password") ?? "", model: model) } label: { Label(L.t("copy_password"), systemImage: "doc.on.doc") }
            }
        }
    }
}
