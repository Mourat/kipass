import AppKit
import KiPassKit
import SwiftUI

/// One entry: its fields with copy buttons, the one-time code, attachments, categories, dates and history.
struct EntryView: View {
    static let known = ["Title", "UserName", "Password", "URL", "Notes"]
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    let entry: Entry

    func isOtp(_ key: String) -> Bool { key == "otp" || key.hasPrefix("TimeOtp-") }

    var body: some View {
        let inBin = session.isInBin(entry)
        if let json = model.db?.entry(id: entry.id), let d = Parse.details(json) {
            let history = inBin ? [] : Parse.history(model.db?.history(id: entry.id) ?? "[]")
            let groupTags = Set(session.groups.map(\.group.tag))
            Form {
                Section {
                    HStack(spacing: 14) {
                        Badge(icon: entry.icon, name: entry.title, size: 56)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(entry.title.isEmpty ? L.t("no_title") : entry.title).font(.title2.bold()).textSelection(.enabled)
                            if !d.path.isEmpty { Text(d.path.joined(separator: " › ")).font(.callout).foregroundStyle(.secondary) }
                        }
                    }
                    .padding(.vertical, 4)
                }
                let main = d.fields.filter { !$0.empty }
                Section {
                    if let u = main.first(where: { $0.key == "UserName" }) { PlainRow(label: L.t("user_name"), value: u.value) }
                    if main.contains(where: { $0.key == "Password" }) { SecretRow(label: L.t("password"), entry: entry.id, key: "Password") }
                    if d.hasTotp { CodeRow(entry: entry.id) }
                    if let u = main.first(where: { $0.key == "URL" }) { UrlRow(value: u.value) }
                    if !inBin { GroupsRow(entry: entry) }
                }
                let others = main.filter { !Self.known.contains($0.key) && !(d.hasTotp && isOtp($0.key)) }
                if !others.isEmpty {
                    Section {
                        ForEach(others, id: \.key) { f in
                            if f.secret { SecretRow(label: f.key, entry: entry.id, key: f.key) } else { PlainRow(label: f.key, value: f.value) }
                        }
                    }
                }
                let tags = d.tags.filter { !groupTags.contains($0) }
                if let n = main.first(where: { $0.key == "Notes" }) {
                    Section { LabeledContent(L.t("notes")) { Text(n.value).textSelection(.enabled).multilineTextAlignment(.leading) } }
                }
                if !tags.isEmpty { Section { LabeledContent(L.t("tags")) { Text(tags.joined(separator: ", ")).textSelection(.enabled) } } }
                if !d.attachments.isEmpty {
                    Section {
                        ForEach(d.attachments, id: \.self) { a in
                            LabeledContent(L.t("attachment")) {
                                HStack { Text(a); Button { saveAttachment(a) } label: { Image(systemName: "square.and.arrow.down") }.rowButton().help(L.t("save_file")) }
                            }
                        }
                    }
                }
                Section {
                    if let x = d.expiry { Text("\(L.t(x < AppModel.now() ? "expired" : "expires")): \(dateText(x))") }
                    if let m = d.modified { Text("\(L.t("modified")): \(dateText(m))") }
                    if let c = d.created { Text("\(L.t("created")): \(dateText(c))") }
                }
                .font(.callout).foregroundStyle(.secondary)
                if !history.isEmpty {
                    Section {
                        DisclosureGroup(L.t("history_count", history.count)) {
                            ForEach(Array(history.enumerated()), id: \.offset) { i, v in
                                let date = v.modified.map(dateText) ?? ""
                                HStack {
                                    VStack(alignment: .leading) {
                                        Text(date)
                                        Text([v.title, v.user, v.url, L.t(v.samePassword ? "same_password" : "other_password")].filter { !$0.isEmpty }.joined(separator: " · "))
                                            .font(.caption).foregroundStyle(.secondary).lineLimit(2)
                                    }
                                    Spacer()
                                    Button(L.t("restore")) { session.askRestore(version: i, of: entry, date: date) }
                                }
                            }
                        }
                    }
                }
            }
            .formStyle(.grouped)
            .toolbar {
                ToolbarItemGroup {
                    if inBin {
                        Button { session.sheet = .restoreTo(entry.id) } label: { Label(L.t("restore"), systemImage: "arrow.uturn.backward") }.help(L.t("restore"))
                        Button { session.askDelete(entry: entry) } label: { Label(L.t("delete_forever"), systemImage: "trash") }.help(L.t("delete_forever"))
                    } else {
                        Button { session.editing = .entry(entry.id) } label: { Label(L.t("edit_entry"), systemImage: "pencil") }.help(L.t("edit_entry"))
                        Button { session.askDelete(entry: entry) } label: { Label(L.t("delete_entry"), systemImage: "trash") }.help(L.t("delete_entry"))
                        Menu {
                            Button(L.t("duplicate")) { Task { await session.duplicate(entry) } }
                        } label: { Label(L.t("more"), systemImage: "ellipsis.circle") }.help(L.t("more"))
                    }
                }
            }
        } else {
            Text(L.t("select_entry")).foregroundStyle(.secondary).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    func saveAttachment(_ name: String) {
        let ext = (name as NSString).pathExtension
        guard let url = Pick.save(name: name, ext: ext.isEmpty ? nil : ext) else { return }
        do {
            try (model.db?.attachment(id: entry.id, name: name) ?? { throw CocoaError(.fileReadUnknown) }()).write(to: url)
            model.say(L.t("file_saved"))
        } catch { model.say(L.t("save_failed")) }
    }
}

struct PlainRow: View {
    @EnvironmentObject var model: AppModel
    let label: String
    let value: String

    var body: some View {
        LabeledContent(label) {
            HStack {
                Text(value).textSelection(.enabled).multilineTextAlignment(.trailing)
                Button { Pasteboard.copy(value, model: model) } label: { Image(systemName: "doc.on.doc") }.rowButton().help(L.t("copy"))
            }
        }
    }
}

struct SecretRow: View {
    @EnvironmentObject var model: AppModel
    let label: String
    let entry: String
    let key: String
    @State var shown = false

    var body: some View {
        LabeledContent(label) {
            HStack {
                if shown { Text(model.db?.value(id: entry, key: key) ?? "").font(.system(.body, design: .monospaced)).textSelection(.enabled) }
                else { Text("••••••••••") }
                Button { shown.toggle() } label: { Image(systemName: shown ? "eye.slash" : "eye") }.rowButton().help(L.t("show_password"))
                Button { Pasteboard.copy(model.db?.value(id: entry, key: key) ?? "", model: model) } label: { Image(systemName: "doc.on.doc") }.rowButton().help(L.t("copy"))
            }
        }
        // A locked and opened database must not come back with a secret on screen.
        .onChange(of: model.lockCount) { _ in shown = false }
    }
}

struct UrlRow: View {
    @EnvironmentObject var model: AppModel
    let value: String

    var body: some View {
        LabeledContent(L.t("website")) {
            HStack {
                Text(value).textSelection(.enabled).multilineTextAlignment(.trailing)
                Button { open() } label: { Image(systemName: "safari") }.rowButton().help(L.t("open_website"))
                Button { Pasteboard.copy(value, model: model) } label: { Image(systemName: "doc.on.doc") }.rowButton().help(L.t("copy"))
            }
        }
    }

    func open() {
        let address = value.contains("://") ? value : "https://" + value
        // Only web addresses start a program: a stored file: or other address would run something on the Mac.
        if let url = URL(string: address), ["http", "https"].contains(url.scheme?.lowercased()) { NSWorkspace.shared.open(url) } else { model.say(L.t("no_app")) }
    }
}

struct CodeRow: View {
    @EnvironmentObject var model: AppModel
    let entry: String

    var body: some View {
        LabeledContent(L.t("one_time_code")) {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let t = model.db?.totp(id: entry, now: AppModel.now())
                HStack(spacing: 12) {
                    Text(spaced(t?.code ?? "")).font(.system(size: 24, design: .monospaced)).foregroundStyle(Color.accentColor).textSelection(.enabled)
                    if let t {
                        ProgressView(value: Double(t.secondsLeft), total: Double(max(t.period, 1))).frame(width: 60)
                        Text("\(t.secondsLeft) s").font(.caption).foregroundStyle(.secondary).monospacedDigit()
                    }
                    Button { Pasteboard.copy(t?.code ?? "", model: model) } label: { Image(systemName: "doc.on.doc") }.rowButton().help(L.t("copy"))
                }
            }
        }
    }
}

struct GroupsRow: View {
    @EnvironmentObject var session: Session
    let entry: Entry

    var body: some View {
        let names = session.groups.map(\.group).filter { $0.has(entry) }.map(\.name)
        LabeledContent(L.t("groups")) {
            HStack {
                Text(names.isEmpty ? L.t("no_groups") : names.joined(separator: ", ")).multilineTextAlignment(.trailing)
                Button { session.sheet = .chooseGroups(entry.id) } label: { Image(systemName: "pencil") }.rowButton().help(L.t("choose_groups"))
            }
        }
    }
}
