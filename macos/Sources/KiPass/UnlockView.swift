import AppKit
import KiPassKit
import SwiftUI

/// The first screen: the database file, the key file, the master password, and the quick ways to open it again.
struct UnlockView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @State var password = ""
    @State var pin = ""
    @State var error = ""
    @State var usePassword = false
    @State var working = false
    enum Field { case pin, password }
    @FocusState var focus: Field?
    /// Tests must not wait for a person at the Touch ID prompt.
    var automatic = true

    var quick: Bool { Prefs.quickUnlock }
    var target: KnownDB? { model.target }
    /// The PIN and Touch ID work for this database only if its key was stored by an earlier unlock with the password.
    var quickReady: Bool { quick && target.map { model.quick.has($0.path) } == true }

    var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 84, height: 84)
                Text("KiPass").font(.largeTitle.bold())
                if target == nil { welcome } else { unlock }
                if model.adding { Button(L.t("cancel")) { model.adding = false }.buttonStyle(.link) }
            }
            .frame(maxWidth: 400)
            .padding(28)
            .frame(maxWidth: .infinity, minHeight: 520)
        }
        .onAppear {
            focusField()
            if automatic && quickReady && model.quick.touchIDSet && !usePassword { Task { await openWithTouchID() } }
        }
        .onChange(of: model.target?.path) { _ in usePassword = false; error = ""; pin = ""; focusField() }
        .onChange(of: usePassword) { _ in focusField() }
        // Reopened from the menu bar or the Dock: the field is ready again.
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in focusField() }
    }

    /// Typing starts at once: the PIN field, or the master password field when that view is shown.
    func focusField() {
        guard target != nil else { return }
        let want: Field = quickReady && model.quick.pinSet && !usePassword ? .pin : .password
        // The field exists only after the view is laid out.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { focus = want }
    }

    var welcome: some View {
        VStack(spacing: 12) {
            Text(L.t("welcome_macos")).multilineTextAlignment(.center).foregroundStyle(.secondary)
            Button(L.t("choose_database")) { choose() }.buttonStyle(.borderedProminent).controlSize(.large).frame(maxWidth: .infinity)
            Button(L.t("new_database")) { session.sheet = .newDatabase }.controlSize(.large).frame(maxWidth: .infinity)
            Button(L.t("create_agents") + "…") { session.sheet = .newAgents }.controlSize(.large).frame(maxWidth: .infinity)
        }
    }

    @ViewBuilder var unlock: some View {
        fileCard
        if quickReady && model.quick.pinSet && !usePassword {
            SecureField(L.t("pin_enter"), text: $pin)
                .textFieldStyle(.roundedBorder).controlSize(.large).multilineTextAlignment(.center)
                .focused($focus, equals: .pin)
                .onChange(of: pin) { v in
                    pin = String(v.filter(\.isNumber).prefix(model.quick.pinLength))
                    if pin.count == model.quick.pinLength { Task { await openWithPin() } }
                }
            errorText
            if model.quick.touchIDSet { Button(L.t("unlock_touch_id")) { Task { await openWithTouchID() } }.controlSize(.large).frame(maxWidth: .infinity) }
            Button(L.t("use_master_password")) { usePassword = true; error = "" }.buttonStyle(.link)
        } else {
            keyFileRow
            SecureField(L.t("master_password"), text: $password)
                .textFieldStyle(.roundedBorder).controlSize(.large)
                .focused($focus, equals: .password)
                .onSubmit { Task { await openWithPassword() } }
                .onChange(of: password) { _ in model.touch() }
            errorText
            HStack {
                Button(L.t("open")) { Task { await openWithPassword() } }.buttonStyle(.borderedProminent).controlSize(.large).keyboardShortcut(.defaultAction)
                if working { ProgressView().controlSize(.small) }
            }
            if quickReady && model.quick.touchIDSet { Button(L.t("unlock_touch_id")) { Task { await openWithTouchID() } }.controlSize(.large) }
            else if quickReady && model.quick.pinSet { Button(L.t("use_pin")) { usePassword = false; error = "" }.buttonStyle(.link) }
            Button(L.t("new_database")) { session.sheet = .newDatabase }.buttonStyle(.link)
        }
    }

    var errorText: some View {
        Text(error).foregroundStyle(.red).font(.callout).multilineTextAlignment(.center).frame(minHeight: 18)
    }

    var fileCard: some View {
        let ref = target!.ref
        return VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(ref.name).font(.headline).lineLimit(1).truncationMode(.middle)
                if target!.agents { Text(L.t("for_agents")).font(.caption2).padding(.horizontal, 6).padding(.vertical, 1).background(.quaternary, in: Capsule()) }
            }
            Text(ref.folder).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.head)
            let others = model.known.filter { $0.path != ref.path && !model.order.contains($0.path) && FileManager.default.fileExists(atPath: $0.path) }
            if !others.isEmpty {
                Divider().padding(.vertical, 2)
                Text(L.t("databases")).font(.caption).foregroundStyle(.secondary)
                ForEach(others, id: \.path) { k in
                    Button { model.choose(k) } label: {
                        HStack(spacing: 6) {
                            Text(k.ref.name).lineLimit(1).truncationMode(.middle)
                            if k.agents { Text(L.t("for_agents")).font(.caption2).foregroundStyle(.secondary) }
                        }
                    }.buttonStyle(.link)
                }
            }
            HStack(spacing: 12) {
                Button(L.t("choose_database")) { choose() }.buttonStyle(.link)
                Button(L.t("create_agents") + "…") { session.sheet = .newAgents }.buttonStyle(.link)
            }.padding(.top, 2)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 10).fill(.quaternary.opacity(0.5)))
    }

    var keyFileRow: some View {
        HStack {
            if let k = target?.keyFile {
                Text(L.t("key_file") + ": " + k.name).lineLimit(1).truncationMode(.middle)
                Button(L.t("remove_key_file")) { model.setKeyFile(nil) }.buttonStyle(.link)
            } else {
                Button(L.t("add_key_file")) { if let u = Pick.open() { model.setKeyFile(u) } }.buttonStyle(.link)
            }
            Spacer()
        }
    }

    func choose() {
        guard let url = Pick.open(extensions: nil) else { return }
        model.choose(url)
    }

    func openWithPassword() async {
        if working { return }
        working = true
        error = ""
        let typed = password
        let problem = await model.open(password: typed)
        working = false
        if let problem { error = L.t(problem); return }
        model.quick.resetAttempts()
        password = ""
        await Quick.offer(model: model, session: session, withPassword: true)
    }

    func openWithPin() async {
        if working { return }
        working = true
        let entered = pin
        let quick = model.quick
        let keys = await Task.detached { quick.open(pin: entered) }.value
        var problem: String?
        if let keys {
            problem = await model.open(keys: keys, first: target?.path)
            if problem == "error_wrong_key" { problem = "master_password_changed" }
        } else if !model.quick.pinSet { problem = "pin_gone" }
        working = false
        if keys != nil && problem == nil { return }
        if !model.quick.has(target?.path ?? "") || !model.quick.pinSet { usePassword = true }
        pin = ""
        error = problem.map { L.t($0) } ?? L.t("pin_wrong", model.quick.left)
    }

    func openWithTouchID() async {
        if working { return }
        guard let keys = await model.quick.openWithTouchID() else { return }
        working = true
        var problem = await model.open(keys: keys, first: target?.path)
        working = false
        if problem == "error_wrong_key" { usePassword = true; problem = "master_password_changed" }
        if let problem { error = L.t(problem); usePassword = true }
    }
}

enum Quick {
    /// After an unlock with the master password: the key is added to the quick unlock that is set up; Touch ID is set up
    /// on its own, then the PIN is offered once.
    @MainActor
    static func offer(model: AppModel, session: Session, withPassword: Bool) async {
        guard withPassword, Prefs.quickUnlock, let path = model.dbRef?.path, let key = model.key else { return }
        let q = model.quick
        q.add(path, key: key)
        if !q.touchIDSet && q.touchIDAvailable { q.saveTouchID(keys: model.keys) }
        if !q.pinSet && !Prefs.pinDeclined { session.sheet = .pin(settings: false) }
    }
}
