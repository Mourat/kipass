import AppKit
import KiPassKit
import ServiceManagement
import SwiftUI

/// Settings as a grouped form, like System Settings.
struct SettingsView: View {
    /// The sheet's height; the screenshots use a taller one to show every setting.
    nonisolated(unsafe) static var height: CGFloat = 640
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @Environment(\.dismiss) var dismiss
    @ObservedObject var updater = Updater.shared
    @State var theme = Prefs.theme
    @State var lockOnHide = Prefs.lockOnHide
    @State var lockDelay = Prefs.lockDelay
    @State var lockIdle = Prefs.lockIdle
    @State var quickUnlock = Prefs.quickUnlock
    @State var touchID = false
    @State var pinSet = false
    @State var backup = Prefs.backupFolder
    @State var checkUpdates = Prefs.checkUpdates
    @State var menuBar = Prefs.menuBar
    @State var atLogin = SMAppService.mainApp.status == .enabled
    @State var nested: Sheet?
    @State var confirm: Confirm?

    func refresh() {
        touchID = model.quick.touchIDSet
        pinSet = model.quick.pinSet
        backup = Prefs.backupFolder
    }

    var body: some View {
        VStack(spacing: 0) {
            Form {
                Section(L.t("appearance")) {
                    Picker(L.t("theme"), selection: $theme) {
                        Text(L.t("theme_system")).tag("system")
                        Text(L.t("theme_light")).tag("light")
                        Text(L.t("theme_dark")).tag("dark")
                    }
                    .onChange(of: theme) { Prefs.theme = $0; applyTheme() }
                }
                Section {
                    Toggle(L.t("keep_in_menu_bar"), isOn: $menuBar).onChange(of: menuBar) { v in
                        Prefs.menuBar = v
                        (NSApp.delegate as? AppDelegate)?.updateMenuBar()
                    }
                    Toggle(L.t("open_at_login"), isOn: $atLogin).onChange(of: atLogin) { on in
                        do { if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() } }
                        catch { model.say(L.t("open_at_login_failed")) }
                        let real = SMAppService.mainApp.status == .enabled
                        if real != on { atLogin = real }
                    }
                }
                Section(L.t("unlocking")) {
                    Toggle(L.t("lock_on_hide"), isOn: $lockOnHide).onChange(of: lockOnHide) { Prefs.lockOnHide = $0 }
                    Picker(L.t("lock_after_leaving"), selection: $lockDelay) {
                        Text(L.t("at_once")).tag(0)
                        Text(L.t("after_1_minute")).tag(60)
                        Text(L.t("after_5_minutes")).tag(300)
                        Text(L.t("after_15_minutes")).tag(900)
                    }
                    .onChange(of: lockDelay) { Prefs.lockDelay = $0 }
                    Picker(L.t("lock_idle"), selection: $lockIdle) {
                        Text(L.t("never")).tag(0)
                        Text(L.t("after_1_minute")).tag(60)
                        Text(L.t("after_5_minutes")).tag(300)
                        Text(L.t("after_15_minutes")).tag(900)
                    }
                    .onChange(of: lockIdle) { Prefs.lockIdle = $0 }
                }
                Section {
                    Toggle(isOn: $quickUnlock) {
                        VStack(alignment: .leading) { Text(L.t("quick_unlock")); Text(L.t("quick_unlock_text_mac")).font(.caption).foregroundStyle(.secondary) }
                    }
                    .onChange(of: quickUnlock) { v in
                        Prefs.quickUnlock = v
                        if !v { model.quick.forget() }
                        refresh()
                    }
                    if quickUnlock {
                        if model.quick.touchIDAvailable {
                            Toggle(isOn: Binding(get: { touchID }, set: { on in
                                if on { model.quick.saveTouchID(keys: model.keys) } else { model.quick.forgetTouchID() }
                                refresh()
                            })) {
                                VStack(alignment: .leading) { Text(L.t("touch_id")); Text(L.t("touch_id_text")).font(.caption).foregroundStyle(.secondary) }
                            }
                        }
                        LabeledContent {
                            HStack {
                                Button(L.t(pinSet ? "change" : "pin_create")) { nested = .pin(settings: true) }
                                if pinSet {
                                    Button(L.t("remove")) {
                                        confirm = Confirm(title: L.t("remove_pin_question"), message: L.t("remove_pin_text"), button: L.t("remove")) {
                                            model.quick.forgetPin()
                                            Prefs.pinDeclined = true
                                            refresh()
                                        }
                                    }
                                }
                            }
                        } label: {
                            VStack(alignment: .leading) { Text(L.t("pin")); Text(L.t(pinSet ? "pin_on" : "pin_off")).font(.caption).foregroundStyle(.secondary) }
                        }
                    }
                }
                Section(L.t("database")) {
                    LabeledContent {
                        Button(L.t("change")) { nested = .changePassword }
                    } label: {
                        VStack(alignment: .leading) { Text(L.t("change_master_password")); Text(L.t("change_master_password_text")).font(.caption).foregroundStyle(.secondary) }
                    }
                    LabeledContent {
                        HStack {
                            Button(L.t("choose_folder")) { if let f = Pick.folder() { Prefs.backupFolder = FileRef(url: f); refresh() } }
                            if backup != nil { Button(L.t("turn_off")) { Prefs.backupFolder = nil; refresh() } }
                        }
                    } label: {
                        VStack(alignment: .leading) { Text(L.t("backups")); Text(backup.map { L.t("backups_on", $0.path) } ?? L.t("backups_off")).font(.caption).foregroundStyle(.secondary).lineLimit(2) }
                    }
                    LabeledContent {
                        Button(L.t("create")) { nested = .newDatabase }
                    } label: {
                        VStack(alignment: .leading) { Text(L.t("new_database")); Text(L.t("new_database_text")).font(.caption).foregroundStyle(.secondary) }
                    }
                }
                Section(L.t("databases")) {
                    ForEach(model.known, id: \.path) { k in
                        LabeledContent {
                            HStack {
                                Toggle(L.t("for_agents"), isOn: Binding(get: { k.agents }, set: { model.setAgents(k.path, $0) })).toggleStyle(.checkbox)
                                Button(L.t("remove")) { model.forget(k.path) }.disabled(model.order.contains(k.path))
                            }
                        } label: {
                            VStack(alignment: .leading) { Text(k.ref.name); Text(k.ref.folder).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.head) }
                        }
                    }
                    LabeledContent {
                        Button(L.t("create")) { nested = .newAgents }
                    } label: {
                        VStack(alignment: .leading) { Text(L.t("create_agents")); Text(L.t("agents_note")).font(.caption).foregroundStyle(.secondary) }
                    }
                }
                Section(L.t("updates")) {
                    LabeledContent {
                        HStack {
                            if updater.busy { ProgressView().controlSize(.small) }
                            if let found = updater.found { Button(L.t("update")) { Task { await updater.install(found) } }.buttonStyle(.borderedProminent).disabled(updater.installing) }
                            Button(L.t("check_now")) { Task { await updater.check() } }.disabled(updater.busy || updater.installing)
                        }
                    } label: {
                        VStack(alignment: .leading) {
                            Text(L.t("check_now"))
                            if let s = updater.status { Text(s).font(.caption).foregroundStyle(.secondary) }
                        }
                    }
                    Toggle(L.t("check_updates"), isOn: $checkUpdates).onChange(of: checkUpdates) { Prefs.checkUpdates = $0 }
                }
                Section(L.t("about")) {
                    LabeledContent("KiPass " + Updater.current) { Text(L.t("about_mac")).foregroundStyle(.secondary) }
                }
            }
            .formStyle(.grouped)
            Divider()
            HStack { Spacer(); Button(L.t("done")) { dismiss() }.keyboardShortcut(.defaultAction) }.padding(12)
        }
        .frame(width: 600, height: Self.height)
        .onAppear { refresh() }
        .onChange(of: nested == nil) { _ in refresh() }
        .sheet(item: $nested) { sheet in
            switch sheet {
            case .pin(let settings): PinSheet(settings: settings)
            case .changePassword: ChangePasswordSheet { _ in Task { await Quick.offer(model: model, session: session, withPassword: true) } }
            case .newAgents:
                NewAgentsSheet { file, code in
                    Task { try? await Task.sleep(nanoseconds: 600_000_000); session.sheet = .agentsCreated(file: file, code: code) }
                }
            default: NewDatabaseSheet { _ in Task { try? await Task.sleep(nanoseconds: 600_000_000); await Quick.offer(model: model, session: session, withPassword: true) } }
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
