import KiPassKit
import SwiftUI
import UniformTypeIdentifiers
import VisionKit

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
        SheetFrame(title: L.t("generator"), primary: L.t("use_password"), enabled: password != nil, onPrimary: {
            Prefs.generator = options
            if let password { use(password) }
            dismiss()
        }) {
            Section {
                HStack {
                    Text(password ?? L.t("no_characters")).font(.system(.title3, design: .monospaced)).lineLimit(3).textSelection(.enabled)
                    Spacer()
                    Button { make() } label: { Image(systemName: "arrow.clockwise") }.buttonStyle(.borderless)
                }
                if let password { Quality(password: password) }
            }
            Section(L.t("length", Int(length))) { Slider(value: $length, in: 4...64, step: 1) }
            Section(L.t("characters")) {
                ForEach(Self.sets, id: \.key) { s in
                    Toggle(s.label, isOn: Binding(get: { on[s.key] ?? s.on }, set: { on[s.key] = $0 }))
                }
                Toggle(L.t("no_lookalike"), isOn: $lookalike)
                Toggle(L.t("no_repeats"), isOn: $unique)
            }
        }
        .onAppear { make() }
        .onChange(of: options) { _, _ in make() }
    }
}

// Icons

struct IconPickerSheet: View {
    @Environment(\.dismiss) var dismiss
    @Environment(\.colorScheme) var scheme
    let current: IconSpec
    var title = ""
    let pick: (IconSpec) -> Void
    let columns = [GridItem(.adaptive(minimum: 52), spacing: 10)]

    func cell(_ r: IconSpec, chosen: Bool) -> some View {
        Button { pick(r); dismiss() } label: {
            IconBadge(r, size: 44, tint: chosen ? Tint.of("", dark: scheme == .dark) : Tint.gray(dark: scheme == .dark))
                .overlay(Circle().stroke(Color.accentColor, lineWidth: chosen ? 2 : 0).padding(-3))
        }
        .buttonStyle(.plain)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    let fit = IconHint.names(for: title)
                    if !fit.isEmpty {
                        Text(L.t("icons_suggested")).font(.headline)
                        LazyVGrid(columns: columns, spacing: 10) {
                            ForEach(fit, id: \.self) { n in cell(IconSpec(id: current.id, own: n), chosen: current.own == n) }
                        }
                    }
                    Text(L.t("icons_by_meaning")).font(.headline).padding(.top, fit.isEmpty ? 0 : 8)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Symbols.own, id: \.name) { o in cell(IconSpec(id: current.id, own: o.name), chosen: current.own == o.name) }
                    }
                    Text(L.t("icons_keepass")).font(.headline).padding(.top, 8)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(0..<Symbols.standardCount, id: \.self) { i in cell(IconSpec(id: i), chosen: current.custom == nil && current.own == nil && current.id == i) }
                    }
                }
                .padding()
            }
            .navigationTitle(L.t("change_icon"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(L.t("cancel")) { dismiss() } } }
        }
    }
}

// Groups

struct GroupRow: View {
    let group: EntryGroup
    var depth = 0
    var body: some View {
        HStack(spacing: 12) {
            Badge(icon: group.icon, name: group.name, size: 30)
            Text(group.name)
        }
        .padding(.leading, CGFloat(min(depth, 5)) * 16)
    }
}

/// One group of the tree, e.g. where to restore an entry from the recycle bin.
struct ChooseGroupSheet: View {
    @Environment(\.dismiss) var dismiss
    let root: EntryGroup
    let title: String
    let pick: (EntryGroup) -> Void

    var body: some View {
        SheetFrame(title: title) {
            ForEach(root.groups.flatMap { $0.lines() }, id: \.group.id) { l in
                Button { pick(l.group); dismiss() } label: { GroupRow(group: l.group, depth: l.depth).foregroundStyle(.primary) }
            }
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
        SheetFrame(title: L.t("choose_groups"), primary: L.t("done"), onPrimary: {
            done(lines.map(\.group).filter { chosen.contains($0.id) })
            dismiss()
        }) {
            if lines.isEmpty { Text(L.t("no_groups")).foregroundStyle(.secondary) }
            ForEach(lines, id: \.group.id) { l in
                Toggle(isOn: Binding(get: { chosen.contains(l.group.id) }, set: { if $0 { chosen.insert(l.group.id) } else { chosen.remove(l.group.id) } })) {
                    GroupRow(group: l.group, depth: l.depth)
                }
            }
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
        SheetFrame(title: L.t(group == nil ? "new_group" : "edit_group"), primary: L.t("save"), enabled: !name.trimmingCharacters(in: .whitespaces).isEmpty, onPrimary: {
            save(name, icon)
            dismiss()
        }) {
            TextField(L.t("group_name"), text: $name)
                .onChange(of: name) { _, v in if group == nil && !picked { icon = IconHint.spec(for: v) ?? IconSpec(id: 48) } }
            Button { picking = true } label: { HStack(spacing: 12) { Badge(icon: icon, name: name, size: 40); Text(L.t("change_icon")) } }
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
    @State var done = false

    var body: some View {
        SheetFrame(title: L.t("pin_create"), primary: L.t("save"), cancel: L.t(settings ? "cancel" : "not_now"), onPrimary: submit) {
            Section { Text(L.t("pin_create_text")).font(.callout).foregroundStyle(.secondary) }
            SecureField(L.t("pin_create"), text: $one).keyboardType(.numberPad).onChange(of: one) { _, v in one = String(v.filter(\.isNumber).prefix(4)) }
            SecureField(L.t("pin_repeat"), text: $two).keyboardType(.numberPad).onChange(of: two) { _, v in two = String(v.filter(\.isNumber).prefix(4)) }
            if !error.isEmpty { Text(error).foregroundStyle(.red).font(.callout) }
        }
        .onDisappear { if !settings && !done { Prefs.pinDeclined = true } }
    }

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

/// Asks for a master password, writes a new empty database through the save dialog (so it can go to any cloud folder) and opens it.
struct NewDatabaseSheet: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    @State var name = "KiPass"
    @State var one = ""
    @State var two = ""
    @State var error = ""
    @State var made: Data?

    var body: some View {
        SheetFrame(title: L.t("new_database"), primary: L.t("ok"), onPrimary: submit) {
            Section { Text(L.t("new_database_text")).font(.callout).foregroundStyle(.secondary) }
            TextField(L.t("database_name"), text: $name)
            PasswordPair(one: $one, two: $two, error: error)
        }
        .fileExporter(isPresented: Binding(get: { made != nil }, set: { if !$0 { made = nil } }), document: BytesDocument(data: made ?? Data()), contentType: .kdbx, defaultFilename: name + ".kdbx") { r in
            guard case .success(let url) = r else { return }
            let password = one
            model.adopt(url, agents: false)
            dismiss()
            Task {
                if let problem = await model.open(password: password) { model.say(L.t(problem)); return }
                // The sheet is still closing: the next one waits for it.
                try? await Task.sleep(nanoseconds: 700_000_000)
                await Quick.offer(model: model, session: session)
            }
        }
    }

    func submit() {
        let title = name.trimmingCharacters(in: .whitespaces)
        if one.isEmpty || one != two { error = L.t("passwords_differ"); return }
        if title.isEmpty { return }
        let password = one
        Task { made = try? await Task.detached { try createDatabase(name: title, password: password) }.value }
    }
}

struct ChangePasswordSheet: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    @State var one = ""
    @State var two = ""
    @State var error = ""

    var body: some View {
        SheetFrame(title: L.t("change_master_password"), primary: L.t("ok"), onPrimary: submit) {
            Section { Text(L.t("change_master_password_warning")).font(.callout).foregroundStyle(.secondary) }
            PasswordPair(one: $one, two: $two, error: error)
        }
    }

    func submit() {
        if one.isEmpty || one != two { error = L.t("passwords_differ"); return }
        let password = one
        var keyFile: Data?
        if let ref = model.keyRef {
            guard let d = try? AppModel.read(model.url(ref)) else { model.say(L.t("error_key_file")); return }
            keyFile = d
        }
        dismiss()
        Task {
            guard let next = try? await Task.detached(operation: { [keyFile] in try makeKey(password: password, keyFile: keyFile) }).value else { return }
            if await model.change(next: next, { b, k in try KiPassKit.changeKey(data: b, key: k, newKey: next, now: AppModel.now()) }) {
                // The PIN and Face ID held the old key of this database only.
                if let path = model.dbRef?.path { model.quick.remove(path) }
                model.say(L.t("key_changed"))
                try? await Task.sleep(nanoseconds: 700_000_000)
                await Quick.offer(model: model, session: session)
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
        SheetFrame(title: L.t("enter_key"), primary: L.t("done"), enabled: !text.isEmpty, onPrimary: {
            if let json = otpFields(text: text.trimmingCharacters(in: .whitespacesAndNewlines)) { done(json); dismiss() } else { error = L.t("not_a_key") }
        }) {
            Section { Text(L.t("enter_key_text")).font(.callout).foregroundStyle(.secondary) }
            TextField("otpauth://… / JBSWY3DP…", text: $text).textInputAutocapitalization(.never).autocorrectionDisabled()
            if !error.isEmpty { Text(error).foregroundStyle(.red).font(.callout) }
        }
    }
}

// Agents' database

/// Makes an agents' database, asks where to keep it, opens it with its code and shows the code.
struct NewAgentsSheet: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    @State var made: AgentsDatabase?

    var body: some View {
        SheetFrame(title: L.t("create_agents"), primary: L.t("ok"), onPrimary: { made = try? createAgentsDatabase() }) {
            Text(L.t("agents_note")).font(.callout).foregroundStyle(.secondary)
        }
        .fileExporter(isPresented: Binding(get: { made != nil }, set: { if !$0 { made = nil } }), document: BytesDocument(data: made?.data ?? Data()), contentType: .kdbx, defaultFilename: L.t("agents_file")) { r in
            guard case .success(let url) = r, let code = made?.code else { return }
            model.adopt(url, agents: true)
            dismiss()
            Task {
                if let problem = await model.open(password: code) { model.say(L.t(problem)); return }
                try? await Task.sleep(nanoseconds: 700_000_000)
                session.sheet = .agentsCreated(file: url.lastPathComponent, code: code)
            }
        }
    }
}

/// The code of a new agents' database, shown once, with the command that gives it to the agents' program on the computer.
struct AgentsCreatedSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) var dismiss
    let file: String
    let code: String

    var body: some View {
        SheetFrame(title: L.t("agents_created"), primary: L.t("close"), cancel: nil, onPrimary: { dismiss() }) {
            Section(L.t("agents_code")) {
                Text(code).font(.system(.body, design: .monospaced)).textSelection(.enabled)
                Button(L.t("copy_code")) { Clip.copy(code, model: model) }
            }
            Section(L.t("agents_give")) { Text("kipass-agent setup \(file)").font(.system(.callout, design: .monospaced)).textSelection(.enabled) }
            Section { Text(L.t("agents_note")).font(.callout).foregroundStyle(.secondary) }
        }
    }
}

// QR codes

/// Scans a QR code: the key of one account (`onKey`), or, without `onKey`, a Google Authenticator export that becomes entries.
struct ScanSheet: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    let group: String?
    var onKey: ((String) -> Void)?
    @State var found: (uri: String, count: UInt32, skipped: UInt32)?
    @State var message = ""

    var available: Bool { DataScannerViewController.isSupported && DataScannerViewController.isAvailable }

    var body: some View {
        NavigationStack {
            VStack(spacing: 12) {
                if let f = found {
                    Text(L.t("import_found", f.count)).font(.headline)
                    Text(L.t("import_found_text")).foregroundStyle(.secondary)
                    if f.skipped > 0 { Text(L.t("import_skipped", f.skipped)).font(.callout).foregroundStyle(.secondary) }
                    Button(L.t("add")) { add(f.uri) }.buttonStyle(.borderedProminent).disabled(f.count == 0)
                } else if available {
                    Scanner { handle($0) }.ignoresSafeArea(edges: .bottom)
                } else {
                    Text(L.t("no_scanner_ios")).foregroundStyle(.secondary).multilineTextAlignment(.center).padding()
                }
                if !message.isEmpty { Text(message).foregroundStyle(.red).padding(.horizontal) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .navigationTitle(L.t("scan_qr"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(L.t("cancel")) { dismiss() } } }
        }
    }

    func handle(_ text: String) {
        if found != nil { return }
        if text.hasPrefix("otpauth-migration://") {
            guard onKey == nil else { message = L.t("not_a_key"); return }
            if let s = codesIn(uri: text) { found = (text, s.found, s.skipped) } else { message = L.t("import_not_export") }
        } else if let onKey {
            if let json = otpFields(text: text) { onKey(json); dismiss() } else { message = L.t("not_a_key") }
        } else if otpFields(text: text) != nil { message = L.t("import_single") } else { message = L.t("import_not_export") }
    }

    func add(_ uri: String) {
        guard let parent = group ?? session.root?.id else { return }
        dismiss()
        Task { _ = await model.change { b, k in try importCodes(data: b, key: k, group: parent, uri: uri, now: AppModel.now()) } }
    }
}

/// The camera, looking for QR codes.
struct Scanner: UIViewControllerRepresentable {
    let found: (String) -> Void

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let vc = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])], qualityLevel: .balanced, recognizesMultipleItems: false, isHighFrameRateTrackingEnabled: false, isHighlightingEnabled: true)
        vc.delegate = context.coordinator
        return vc
    }

    func updateUIViewController(_ vc: DataScannerViewController, context: Context) {
        if !vc.isScanning { try? vc.startScanning() }
    }

    func makeCoordinator() -> Coordinator { Coordinator(found) }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let found: (String) -> Void
        init(_ found: @escaping (String) -> Void) { self.found = found }

        func dataScanner(_ scanner: DataScannerViewController, didAdd addedItems: [RecognizedItem], allItems: [RecognizedItem]) {
            for case .barcode(let code) in addedItems { if let text = code.payloadStringValue { found(text) } }
        }
    }
}
