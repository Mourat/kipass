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
    /// Tests must not wait for a person at the Touch ID prompt.
    var automatic = true

    var quick: Bool { Prefs.quickUnlock }

    var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 84, height: 84)
                Text("KiPass").font(.largeTitle.bold())
                if model.dbRef == nil { welcome } else { unlock }
            }
            .frame(maxWidth: 400)
            .padding(28)
            .frame(maxWidth: .infinity, minHeight: 520)
        }
        .onAppear {
            if automatic && quick && model.quick.touchIDSet && !usePassword && model.dbRef != nil { Task { await openWithTouchID() } }
        }
        .onChange(of: model.dbRef?.path) { _ in usePassword = false; error = ""; pin = "" }
    }

    var welcome: some View {
        VStack(spacing: 12) {
            Text(L.t("welcome_macos")).multilineTextAlignment(.center).foregroundStyle(.secondary)
            Button(L.t("choose_database")) { choose() }.buttonStyle(.borderedProminent).controlSize(.large).frame(maxWidth: .infinity)
            Button(L.t("new_database")) { session.sheet = .newDatabase }.controlSize(.large).frame(maxWidth: .infinity)
        }
    }

    @ViewBuilder var unlock: some View {
        fileCard
        if quick && model.quick.pinSet && !usePassword {
            SecureField(L.t("pin_enter"), text: $pin)
                .textFieldStyle(.roundedBorder).controlSize(.large).multilineTextAlignment(.center)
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
                .onSubmit { Task { await openWithPassword() } }
                .onChange(of: password) { _ in model.touch() }
            errorText
            HStack {
                Button(L.t("open")) { Task { await openWithPassword() } }.buttonStyle(.borderedProminent).controlSize(.large).keyboardShortcut(.defaultAction)
                if working { ProgressView().controlSize(.small) }
            }
            if quick && model.quick.touchIDSet { Button(L.t("unlock_touch_id")) { Task { await openWithTouchID() } }.controlSize(.large) }
            else if quick && model.quick.pinSet { Button(L.t("use_pin")) { usePassword = false; error = "" }.buttonStyle(.link) }
            Button(L.t("new_database")) { session.sheet = .newDatabase }.buttonStyle(.link)
        }
    }

    var errorText: some View {
        Text(error).foregroundStyle(.red).font(.callout).multilineTextAlignment(.center).frame(minHeight: 18)
    }

    var fileCard: some View {
        let ref = model.dbRef!
        return VStack(alignment: .leading, spacing: 4) {
            Text(ref.name).font(.headline).lineLimit(1).truncationMode(.middle)
            Text(ref.folder).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.head)
            Menu(L.t("other_database")) {
                ForEach(Prefs.recent.filter { $0.path != ref.path && FileManager.default.fileExists(atPath: $0.path) }, id: \.path) { r in
                    Button(r.name) { model.choose(r, keyFile: nil) }
                }
                Divider()
                Button(L.t("choose_database")) { choose() }
            }
            .menuStyle(.borderlessButton).fixedSize()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 10).fill(.quaternary.opacity(0.5)))
    }

    var keyFileRow: some View {
        HStack {
            if let k = model.keyRef {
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
        let key = await Task.detached { quick.open(pin: entered) }.value
        var problem: String?
        if let key {
            problem = await model.open(savedKey: key)
            if problem == "error_wrong_key" { model.quick.forget(); problem = "master_password_changed" }
        } else if !model.quick.pinSet { problem = "pin_gone" }
        working = false
        if key != nil && problem == nil { return }
        if !model.quick.pinSet { usePassword = true }
        pin = ""
        error = problem.map { L.t($0) } ?? L.t("pin_wrong", model.quick.left)
    }

    func openWithTouchID() async {
        if working { return }
        guard let key = await model.quick.openWithTouchID() else { return }
        working = true
        var problem = await model.open(savedKey: key)
        working = false
        if problem == "error_wrong_key" { model.quick.forget(); usePassword = true; problem = "master_password_changed" }
        if let problem { error = L.t(problem) }
    }
}

enum Quick {
    /// After a first unlock with the master password: Touch ID is set up on its own, then the PIN is offered once.
    @MainActor
    static func offer(model: AppModel, session: Session, withPassword: Bool) async {
        guard withPassword, Prefs.quickUnlock, let key = model.key else { return }
        if !model.quick.touchIDSet && model.quick.touchIDAvailable { model.quick.saveTouchID(secret: key) }
        if !model.quick.pinSet && !Prefs.pinDeclined { session.sheet = .pin(settings: false) }
    }
}
