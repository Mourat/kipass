import KiPassKit
import SwiftUI

/// Title, content and the two buttons every sheet has.
struct SheetFrame<Content: View>: View {
    @Environment(\.dismiss) var dismiss
    let title: String
    var primary: String?
    var enabled = true
    var cancel: String? = L.t("cancel")
    var width: CGFloat = 420
    var onPrimary: () -> Void = {}
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(.title2.bold())
            content
            HStack {
                Spacer()
                if let cancel { Button(cancel) { dismiss() }.keyboardShortcut(.cancelAction) }
                if let primary { Button(primary) { onPrimary() }.keyboardShortcut(.defaultAction).disabled(!enabled) }
            }
        }
        .padding(22)
        .frame(width: width)
    }
}

// Password generator

struct GeneratorSheet: View {
    @Environment(\.dismiss) var dismiss
    let use: (String) -> Void
    static let sets: [(key: String, label: String, on: Bool)] = [
        ("upper", "A–Z", true), ("lower", "a–z", true), ("digits", "0–9", true), ("minus", "-", false), ("underline", "_", false),
        ("space", "␣", false), ("special", "!#$%&*+…", false), ("brackets", "[ ] { } ( ) < >", false),
    ]
    @State var length = 20.0
    @State var on: [String: Bool] = [:]
    @State var lookalike = true
    @State var unique = false
    @State var password: String?

    init(use: @escaping (String) -> Void) {
        self.use = use
        let o = (try? JSONSerialization.jsonObject(with: Data(Prefs.generator.utf8))) as? [String: Any] ?? [:]
        _length = State(initialValue: Double(o["length"] as? Int ?? 20))
        _on = State(initialValue: Dictionary(uniqueKeysWithValues: Self.sets.map { ($0.key, o[$0.key] as? Bool ?? $0.on) }))
        _lookalike = State(initialValue: o["exclude_lookalike"] as? Bool ?? true)
        _unique = State(initialValue: o["unique"] as? Bool ?? false)
    }

    var options: String {
        var o: [String: Any] = ["length": Int(length), "exclude_lookalike": lookalike, "unique": unique]
        for (k, v) in on { o[k] = v }
        return String(decoding: (try? JSONSerialization.data(withJSONObject: o)) ?? Data(), as: UTF8.self)
    }

    func make() { password = try? generatePassword(options: options) }

    var body: some View {
        SheetFrame(title: L.t("generator"), primary: L.t("use_password"), enabled: password != nil, width: 460, onPrimary: {
            Prefs.generator = options
            if let password { use(password) }
            dismiss()
        }) {
            HStack {
                Text(password ?? L.t("no_characters")).font(.system(.title3, design: .monospaced)).textSelection(.enabled).lineLimit(2)
                Spacer()
                Button { make() } label: { Image(systemName: "arrow.clockwise") }.help(L.t("new_password"))
            }
            .padding(10).background(RoundedRectangle(cornerRadius: 8).fill(.quaternary.opacity(0.5)))
            if let password { Quality(password: password) }
            Text(L.t("length", Int(length))).font(.headline)
            Slider(value: $length, in: 4...64, step: 1)
            Text(L.t("characters")).font(.headline)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), alignment: .leading, spacing: 6) {
                ForEach(Self.sets, id: \.key) { s in
                    Toggle(s.label, isOn: Binding(get: { on[s.key] ?? s.on }, set: { on[s.key] = $0 })).toggleStyle(.button)
                }
            }
            Toggle(L.t("no_lookalike"), isOn: $lookalike)
            Toggle(L.t("no_repeats"), isOn: $unique)
        }
        .onAppear { make() }
        .onChange(of: options) { _ in make() }
    }
}

// Icons

struct IconPickerSheet: View {
    @Environment(\.dismiss) var dismiss
    @Environment(\.colorScheme) var scheme
    let current: IconSpec
    var title = ""
    let pick: (IconSpec) -> Void
    let columns = [GridItem(.adaptive(minimum: 46), spacing: 8)]

    func cell(_ r: IconSpec, chosen: Bool, tip: String?) -> some View {
        Button { pick(r); dismiss() } label: {
            IconBadge(r, size: 40, tint: chosen ? Tint.of("", dark: scheme == .dark) : Tint.gray(dark: scheme == .dark))
                .overlay(Circle().stroke(Color.accentColor, lineWidth: chosen ? 2 : 0).padding(-3))
        }
        .buttonStyle(.plain).help(tip ?? "")
    }

    var body: some View {
        SheetFrame(title: L.t("change_icon"), width: 520) {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    let fit = IconHint.names(for: title)
                    if !fit.isEmpty {
                        Text(L.t("icons_suggested")).font(.headline)
                        LazyVGrid(columns: columns, spacing: 8) {
                            ForEach(fit, id: \.self) { n in cell(IconSpec(id: current.id, own: n), chosen: current.own == n, tip: n.replacingOccurrences(of: "_", with: " ")) }
                        }
                    }
                    Text(L.t("icons_by_meaning")).font(.headline).padding(.top, fit.isEmpty ? 0 : 8)
                    LazyVGrid(columns: columns, spacing: 8) {
                        ForEach(Symbols.own, id: \.name) { o in cell(IconSpec(id: current.id, own: o.name), chosen: current.own == o.name, tip: o.name.replacingOccurrences(of: "_", with: " ")) }
                    }
                    Text(L.t("icons_keepass")).font(.headline).padding(.top, 8)
                    LazyVGrid(columns: columns, spacing: 8) {
                        ForEach(0..<Symbols.standardCount, id: \.self) { i in cell(IconSpec(id: i), chosen: current.custom == nil && current.own == nil && current.id == i, tip: nil) }
                    }
                }
                .padding(4)
            }
            .frame(height: 420)
        }
    }
}

// Groups

struct GroupRow: View {
    let group: EntryGroup
    var depth = 0
    var body: some View {
        HStack(spacing: 10) {
            Badge(icon: group.icon, name: group.name, size: 26)
            Text(group.name)
        }
        .padding(.leading, CGFloat(min(depth, 5)) * 16)
    }
}

/// One group of the tree, or the whole list (the root), e.g. where to restore an entry from the recycle bin.
struct ChooseGroupSheet: View {
    @Environment(\.dismiss) var dismiss
    let root: EntryGroup
    let title: String
    let pick: (EntryGroup) -> Void

    var body: some View {
        SheetFrame(title: title, width: 400) {
            List(root.groups.flatMap { $0.lines() }, id: \.group.id) { l in
                Button { pick(l.group); dismiss() } label: { GroupRow(group: l.group, depth: l.depth).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle()) }.buttonStyle(.plain)
            }
            .frame(height: 320)
        }
    }
}

/// The groups of an entry, several at once.
struct ChooseGroupsSheet: View {
    @Environment(\.dismiss) var dismiss
    let root: EntryGroup
    let done: ([EntryGroup]) -> Void
    @State var chosen: Set<String>

    init(root: EntryGroup, now: [EntryGroup], done: @escaping ([EntryGroup]) -> Void) {
        self.root = root
        self.done = done
        _chosen = State(initialValue: Set(now.map(\.id)))
    }

    var body: some View {
        let lines = root.groups.flatMap { $0.lines() }
        SheetFrame(title: L.t("choose_groups"), primary: L.t("done"), width: 400, onPrimary: {
            done(lines.map(\.group).filter { chosen.contains($0.id) })
            dismiss()
        }) {
            if lines.isEmpty { Text(L.t("no_groups")).foregroundStyle(.secondary) }
            List(lines, id: \.group.id) { l in
                Toggle(isOn: Binding(get: { chosen.contains(l.group.id) }, set: { if $0 { chosen.insert(l.group.id) } else { chosen.remove(l.group.id) } })) {
                    GroupRow(group: l.group, depth: l.depth)
                }
            }
            .frame(height: 320)
        }
    }
}

/// A new group or the name and icon of one.
struct GroupEditorSheet: View {
    @Environment(\.dismiss) var dismiss
    let group: EntryGroup?
    let save: (String, IconSpec) -> Void
    @State var name: String
    @State var icon: IconSpec
    @State var picking = false
    @State var picked = false

    init(group: EntryGroup?, save: @escaping (String, IconSpec) -> Void) {
        self.group = group
        self.save = save
        _name = State(initialValue: group?.name ?? "")
        _icon = State(initialValue: group?.icon ?? IconSpec(id: 48))
    }

    var body: some View {
        SheetFrame(title: L.t(group == nil ? "new_group" : "edit_group"), primary: L.t("save"), enabled: !name.trimmingCharacters(in: .whitespaces).isEmpty, width: 380, onPrimary: {
            save(name, icon)
            dismiss()
        }) {
            TextField(L.t("group_name"), text: $name)
                .onChange(of: name) { v in if group == nil && !picked { icon = IconHint.spec(for: v) ?? IconSpec(id: 48) } }
            HStack(spacing: 12) {
                Button { picking = true } label: { Badge(icon: icon, name: name, size: 40) }.buttonStyle(.plain)
                Button(L.t("change_icon")) { picking = true }
            }
        }
        .sheet(isPresented: $picking) { IconPickerSheet(current: icon, title: name) { icon = $0; picked = true } }
    }
}

// Quick unlock and passwords

/// Asks for a new 4-digit PIN; "Not now" is remembered so the question does not come after every unlock.
struct PinSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let settings: Bool
    @State var one = ""
    @State var two = ""
    @State var error = ""

    var body: some View {
        SheetFrame(title: L.t("pin_create"), primary: L.t("save"), cancel: L.t(settings ? "cancel" : "not_now"), width: 360, onPrimary: submit) {
            Text(L.t("pin_create_text")).font(.callout).foregroundStyle(.secondary)
            SecureField(L.t("pin_create"), text: $one).onChange(of: one) { one = String($0.filter(\.isNumber).prefix(4)) }
            SecureField(L.t("pin_repeat"), text: $two).onChange(of: two) { two = String($0.filter(\.isNumber).prefix(4)) }
            if !error.isEmpty { Text(error).foregroundStyle(.red).font(.callout) }
        }
        .onDisappear { if !settings && !done { Prefs.pinDeclined = true } }
    }

    @State var done = false

    func submit() {
        if one.count != 4 { error = L.t("pin_create_text"); return }
        if one != two { error = L.t("pin_differs"); return }
        model.quick.setPin(one, keys: model.keys)
        done = true
        dismiss()
    }
}

/// A new master password typed twice.
struct PasswordPair: View {
    @Binding var one: String
    @Binding var two: String
    let error: String
    var body: some View {
        SecureField(L.t("master_password"), text: $one)
        SecureField(L.t("repeat_password"), text: $two)
        if !error.isEmpty { Text(error).foregroundStyle(.red).font(.callout) }
    }
}

/// Asks for a master password and a file, writes a new empty database and opens it.
struct NewDatabaseSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let created: (String) -> Void
    @State var one = ""
    @State var two = ""
    @State var error = ""

    var body: some View {
        SheetFrame(title: L.t("new_database"), primary: L.t("ok"), width: 400, onPrimary: submit) {
            Text(L.t("new_database_text")).font(.callout).foregroundStyle(.secondary)
            PasswordPair(one: $one, two: $two, error: error)
        }
    }

    func submit() {
        if one.isEmpty || one != two { error = L.t("passwords_differ"); return }
        guard let url = Pick.save(name: "KiPass.kdbx", ext: "kdbx") else { return }
        let password = one
        dismiss()
        Task {
            if let problem = await model.create(url, password: password) { model.say(L.t(problem)) } else { created(password) }
        }
    }
}

struct ChangePasswordSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let changed: (Data) -> Void
    @State var one = ""
    @State var two = ""
    @State var error = ""

    var body: some View {
        SheetFrame(title: L.t("change_master_password"), primary: L.t("ok"), width: 400, onPrimary: submit) {
            Text(L.t("change_master_password_warning")).font(.callout).foregroundStyle(.secondary)
            PasswordPair(one: $one, two: $two, error: error)
        }
    }

    func submit() {
        if one.isEmpty || one != two { error = L.t("passwords_differ"); return }
        let password = one
        var keyFile: Data?
        if let ref = model.keyRef {
            guard let d = try? Data(contentsOf: model.url(ref)) else { model.say(L.t("error_key_file")); return }
            keyFile = d
        }
        dismiss()
        Task {
            guard let next = try? await Task.detached(operation: { [keyFile] in try makeKey(password: password, keyFile: keyFile) }).value else { return }
            if await model.change(next: next, { b, k in try KiPassKit.changeKey(data: b, key: k, newKey: next, now: AppModel.now()) }) {
                // The PIN and Touch ID held the old key of this database only.
                if let path = model.dbRef?.path { model.quick.remove(path) }
                model.say(L.t("key_changed"))
                changed(next)
            }
        }
    }
}

/// The key of a one-time code, or an otpauth address.
struct OtpKeySheet: View {
    @Environment(\.dismiss) var dismiss
    let done: (String) -> Void
    @State var text = ""
    @State var error = ""

    var body: some View {
        SheetFrame(title: L.t("enter_key"), primary: L.t("done"), enabled: !text.isEmpty, width: 420, onPrimary: {
            if let json = otpFields(text: text.trimmingCharacters(in: .whitespacesAndNewlines)) { done(json); dismiss() } else { error = L.t("not_a_key") }
        }) {
            Text(L.t("enter_key_text")).font(.callout).foregroundStyle(.secondary)
            TextField("otpauth://… / JBSWY3DP…", text: $text)
            if !error.isEmpty { Text(error).foregroundStyle(.red).font(.callout) }
        }
    }
}

/// Asks for a file and makes an agents' database there, then opens it with its code.
struct NewAgentsSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let created: (String, String) -> Void

    var body: some View {
        SheetFrame(title: L.t("create_agents"), primary: L.t("ok"), width: 400, onPrimary: submit) {
            Text(L.t("agents_note")).font(.callout).foregroundStyle(.secondary)
        }
    }

    func submit() {
        guard let url = Pick.save(name: L.t("agents_file"), ext: "kdbx") else { return }
        dismiss()
        Task {
            if let code = await model.createAgents(url) { created(url.path, code) } else { model.say(L.t("error_unreachable")) }
        }
    }
}

/// The code of a new agents' database, shown once, with the command that gives it to the agents' program.
struct AgentsCreatedSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let file: String
    let code: String

    var command: String { "kipass-agent setup \"\(file)\"" }

    var body: some View {
        SheetFrame(title: L.t("agents_created"), primary: L.t("close"), cancel: nil, width: 460, onPrimary: { dismiss() }) {
            Text(L.t("agents_code")).font(.caption).foregroundStyle(.secondary)
            Text(code).font(.system(.body, design: .monospaced)).textSelection(.enabled)
            Button(L.t("copy_code")) { Pasteboard.copy(code, model: model) }
            Text(L.t("agents_give")).font(.callout).foregroundStyle(.secondary)
            Text(command).font(.system(.callout, design: .monospaced)).textSelection(.enabled)
            Text(L.t("agents_note")).font(.callout).foregroundStyle(.secondary)
        }
    }
}
