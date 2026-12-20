import KiPassKit
import SwiftUI

/// The first screen: the remembered databases, the key file, the master password, and the quick ways to open them again.
struct UnlockView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @State var password = ""
    @State var pin = ""
    @State var error = ""
    @State var usePassword = false
    @State var working = false
    @State var pickingDatabase = false
    @State var pickingKey = false
    @FocusState var focused: Bool

    var quick: Bool { Prefs.quickUnlock }
    var target: KnownDB? { model.target }
    var quickReady: Bool { quick && target.map { model.quick.has($0.path) } == true }

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                Image(systemName: "key.fill").font(.system(size: 40)).foregroundStyle(.white)
                    .frame(width: 84, height: 84).background(RoundedRectangle(cornerRadius: 20).fill(Color(red: 0.18, green: 0.38, blue: 0.52)))
                Text("KiPass").font(.largeTitle.bold())
                if target == nil { welcome } else { unlock }
                if model.adding { Button(L.t("cancel")) { model.adding = false } }
            }
            .frame(maxWidth: 420)
            .padding(24)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .fileImporter(isPresented: $pickingDatabase, allowedContentTypes: [.item]) { r in
            if case .success(let url) = r { model.choose(url); usePassword = false }
        }
        .fileImporter(isPresented: $pickingKey, allowedContentTypes: [.item]) { r in
            if case .success(let url) = r { model.setKeyFile(url) }
        }
        .task {
            // Face ID at once, unless the user came here to open another database by hand.
            if quickReady && model.quick.touchIDSet && !usePassword && !model.adding && !CommandLine.arguments.contains("--demo") { await openWithFaceID() }
        }
        .onChange(of: model.target?.path) { _, _ in usePassword = false; error = ""; pin = "" }
    }

    var welcome: some View {
        VStack(spacing: 12) {
            Text(L.t("welcome_ios")).multilineTextAlignment(.center).foregroundStyle(.secondary)
            Button { pickingDatabase = true } label: { Text(L.t("choose_database")).frame(maxWidth: .infinity) }.buttonStyle(.borderedProminent).controlSize(.large)
            Button { session.sheet = .newDatabase } label: { Text(L.t("new_database")).frame(maxWidth: .infinity) }.buttonStyle(.bordered).controlSize(.large)
            Button { session.sheet = .newAgents } label: { Text(L.t("create_agents") + "…").frame(maxWidth: .infinity) }.buttonStyle(.bordered).controlSize(.large)
        }
    }

    @ViewBuilder var unlock: some View {
        fileCard
        if quickReady && model.quick.pinSet && !usePassword {
            SecureField(L.t("pin_enter"), text: $pin)
                .keyboardType(.numberPad).textFieldStyle(.roundedBorder).multilineTextAlignment(.center).font(.title2)
                .focused($focused)
                .onChange(of: pin) { _, v in
                    pin = String(v.filter(\.isNumber).prefix(model.quick.pinLength))
                    if pin.count == model.quick.pinLength { Task { await openWithPin() } }
                }
            errorText
            if model.quick.touchIDSet { Button { Task { await openWithFaceID() } } label: { Label(L.t("unlock_face_id"), systemImage: "faceid").frame(maxWidth: .infinity) }.buttonStyle(.bordered).controlSize(.large) }
            Button(L.t("use_master_password")) { usePassword = true; error = "" }
        } else {
            keyFileRow
            SecureField(L.t("master_password"), text: $password)
                .textFieldStyle(.roundedBorder).controlSize(.large)
                .focused($focused)
                .submitLabel(.go)
                .onSubmit { Task { await openWithPassword() } }
            errorText
            HStack {
                Button { Task { await openWithPassword() } } label: { Text(L.t("open")).frame(maxWidth: .infinity) }.buttonStyle(.borderedProminent).controlSize(.large)
                if working { ProgressView() }
            }
            if quickReady && model.quick.touchIDSet { Button { Task { await openWithFaceID() } } label: { Label(L.t("unlock_face_id"), systemImage: "faceid") }.controlSize(.large) }
            else if quickReady && model.quick.pinSet { Button(L.t("use_pin")) { usePassword = false; error = "" } }
            Button(L.t("new_database")) { session.sheet = .newDatabase }
        }
    }

    var errorText: some View {
        Text(error).foregroundStyle(.red).font(.callout).multilineTextAlignment(.center).frame(minHeight: 18)
    }

    var fileCard: some View {
        let ref = target!.ref
        let others = model.known.filter { $0.path != ref.path && !model.order.contains($0.path) }
        return VStack(alignment: .leading, spacing: 6) {
            HStack {
                Image(systemName: "lock.doc").foregroundStyle(.secondary)
                Text(model.title(ref.path)).font(.headline).lineLimit(1).truncationMode(.middle)
                if target!.agents { Text(L.t("for_agents")).font(.caption2).padding(.horizontal, 6).padding(.vertical, 1).background(.quaternary, in: Capsule()) }
            }
            if !others.isEmpty {
                Divider()
                Text(L.t("databases")).font(.caption).foregroundStyle(.secondary)
                ForEach(others, id: \.path) { k in
                    Button { model.choose(k) } label: {
                        HStack(spacing: 6) {
                            Text(model.title(k.path)).lineLimit(1)
                            if k.agents { Text(L.t("for_agents")).font(.caption2).foregroundStyle(.secondary) }
                        }
                    }
                }
            }
            Divider()
            HStack(spacing: 14) {
                Button(L.t("choose_database")) { pickingDatabase = true }
                Button(L.t("create_agents") + "…") { session.sheet = .newAgents }
            }.font(.callout)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 12).fill(.quaternary.opacity(0.5)))
    }

    var keyFileRow: some View {
        HStack {
            if let k = target?.keyFile {
                Text(L.t("key_file") + ": " + k.name).lineLimit(1).truncationMode(.middle)
                Button(L.t("remove_key_file")) { model.setKeyFile(nil) }
            } else {
                Button(L.t("add_key_file")) { pickingKey = true }
            }
            Spacer()
        }.font(.callout)
    }

    func openWithPassword() async {
        if working { return }
        working = true
        error = ""
        let problem = await model.open(password: password)
        working = false
        if let problem { error = L.t(problem); return }
        model.quick.resetAttempts()
        password = ""
        await Quick.offer(model: model, session: session)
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

    func openWithFaceID() async {
        if working { return }
        guard let keys = await model.quick.openWithTouchID() else { return }
        working = true
        var problem = await model.open(keys: keys, first: target?.path)
        working = false
        if problem == "error_wrong_key" { problem = "master_password_changed" }
        if let problem { error = L.t(problem); usePassword = true }
    }
}

enum Quick {
    /// After an unlock with the master password: the key is added to the quick unlock that is set up; Face ID is set up on
    /// its own, then the PIN is offered once.
    @MainActor
    static func offer(model: AppModel, session: Session) async {
        guard Prefs.quickUnlock, let path = model.dbRef?.path, let key = model.key else { return }
        let q = model.quick
        q.add(path, key: key)
        if !q.touchIDSet && q.touchIDAvailable { q.saveTouchID(keys: model.keys) }
        if !q.pinSet && !Prefs.pinDeclined { session.sheet = .pin(settings: false) }
    }
}
