import KiPassKit
import SwiftUI

/// Settings as a grouped form.
struct SettingsView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    @State var lockOnHide = Prefs.lockOnHide
    @State var lockDelay = Prefs.lockDelay
    @State var lockIdle = Prefs.lockIdle
    @State var quickUnlock = Prefs.quickUnlock
    @State var faceID = false
    @State var pinSet = false
    @State var backup = Prefs.backupFolder
    @State var pickingBackup = false
    @State var nested: Sheet?
    @State var confirm: Confirm?

    func refresh() {
        faceID = model.quick.touchIDSet
        pinSet = model.quick.pinSet
        backup = Prefs.backupFolder
    }

    var body: some View {
        NavigationStack {
            Form {
                Section(L.t("appearance")) {
                    Picker(L.t("theme"), selection: Binding(get: { session.theme }, set: { session.theme = $0; Prefs.theme = $0 })) {
                        Text(L.t("theme_system")).tag("system")
                        Text(L.t("theme_light")).tag("light")
                        Text(L.t("theme_dark")).tag("dark")
                    }
                }
                Section(L.t("unlocking")) {
                    Toggle(L.t("lock_on_hide"), isOn: $lockOnHide).onChange(of: lockOnHide) { _, v in Prefs.lockOnHide = v }
                    Picker(L.t("lock_after_leaving"), selection: $lockDelay) {
                        Text(L.t("at_once")).tag(0)
                        Text(L.t("after_1_minute")).tag(60)
                        Text(L.t("after_5_minutes")).tag(300)
                        Text(L.t("after_15_minutes")).tag(900)
                    }
                    .onChange(of: lockDelay) { _, v in Prefs.lockDelay = v }
                    Picker(L.t("lock_idle"), selection: $lockIdle) {
                        Text(L.t("never")).tag(0)
                        Text(L.t("after_1_minute")).tag(60)
                        Text(L.t("after_5_minutes")).tag(300)
                        Text(L.t("after_15_minutes")).tag(900)
                    }
                    .onChange(of: lockIdle) { _, v in Prefs.lockIdle = v }
                }
                Section {
                    Toggle(isOn: $quickUnlock) {
                        VStack(alignment: .leading) { Text(L.t("quick_unlock")); Text(L.t("quick_unlock_text_ios")).font(.caption).foregroundStyle(.secondary) }
                    }
                    .onChange(of: quickUnlock) { _, v in
                        Prefs.quickUnlock = v
                        if !v { model.quick.forget() }
                        refresh()
                    }
                    if quickUnlock {
                        if model.quick.touchIDAvailable {
                            Toggle(isOn: Binding(get: { faceID }, set: { on in
                                if on { model.quick.saveTouchID(keys: model.keys) } else { model.quick.forgetTouchID() }
                                refresh()
                            })) {
                                VStack(alignment: .leading) { Text(L.t("face_id")); Text(L.t("face_id_text")).font(.caption).foregroundStyle(.secondary) }
                            }
                        }
                        HStack {
                            VStack(alignment: .leading) { Text(L.t("pin")); Text(L.t(pinSet ? "pin_on" : "pin_off")).font(.caption).foregroundStyle(.secondary) }
                            Spacer()
                            Button(L.t(pinSet ? "change" : "pin_create")) { nested = .pin(settings: true) }.buttonStyle(.borderless)
                            if pinSet {
                                Button(L.t("remove")) {
                                    confirm = Confirm(title: L.t("remove_pin_question"), message: L.t("remove_pin_text"), button: L.t("remove")) {
                                        model.quick.forgetPin()
                                        Prefs.pinDeclined = true
                                        refresh()
                                    }
                                }.buttonStyle(.borderless)
                            }
                        }
                    }
                }
                Section(L.t("databases")) {
                    ForEach(model.known, id: \.path) { k in
                        VStack(alignment: .leading, spacing: 4) {
                            Text(model.title(k.path))
                            Toggle(L.t("for_agents"), isOn: Binding(get: { k.agents }, set: { model.setAgents(k.path, $0) })).font(.callout)
                            if !model.order.contains(k.path) {
                                Button(L.t("remove"), role: .destructive) { model.forget(k.path) }.buttonStyle(.borderless).font(.callout)
                            }
                        }
                    }
                    Button(L.t("create_agents")) { nested = .newAgents }
                    Button(L.t("new_database")) { nested = .newDatabase }
                }
                Section(L.t("database")) {
                    Button { nested = .changePassword } label: {
                        VStack(alignment: .leading) { Text(L.t("change_master_password")).foregroundStyle(.primary); Text(L.t("change_master_password_text")).font(.caption).foregroundStyle(.secondary) }
                    }
                    HStack {
                        VStack(alignment: .leading) { Text(L.t("backups")); Text(backup.map { L.t("backups_on", $0.name) } ?? L.t("backups_off")).font(.caption).foregroundStyle(.secondary).lineLimit(2) }
                        Spacer()
                        Button(L.t("choose_folder")) { pickingBackup = true }.buttonStyle(.borderless)
                        if backup != nil { Button(L.t("turn_off")) { Prefs.backupFolder = nil; refresh() }.buttonStyle(.borderless) }
                    }
                }
                Section(L.t("about")) {
                    LabeledContent("KiPass " + (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")) { Text(L.t("about_ios")).font(.caption).foregroundStyle(.secondary) }
                }
            }
            .navigationTitle(L.t("settings"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(L.t("done")) { dismiss() } } }
        }
        .onAppear { refresh() }
        .onChange(of: nested == nil) { _, _ in refresh() }
        .fileImporter(isPresented: $pickingBackup, allowedContentTypes: [.folder]) { r in
            if case .success(let url) = r { Prefs.backupFolder = FileRef(url: url); refresh() }
        }
        .sheet(item: $nested) { sheet in
            switch sheet {
            case .pin(let settings): PinSheet(settings: settings)
            case .changePassword: ChangePasswordSheet()
            case .newAgents: NewAgentsSheet()
            default: NewDatabaseSheet()
            }
        }
        .alert(confirm?.title ?? "", isPresented: Binding(get: { confirm != nil }, set: { if !$0 { confirm = nil } }), presenting: confirm) { c in
            Button(c.button, role: c.destructive ? .destructive : nil) { c.action() }
            Button(L.t("cancel"), role: .cancel) {}
        } message: { c in
            if let m = c.message { Text(m) }
        }
    }
}
