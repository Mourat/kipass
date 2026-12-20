import KiPassKit
import SwiftUI
import UIKit

/// One entry: its fields with copy buttons, the one-time code, attachments, categories, dates and history.
struct EntryView: View {
    static let known = ["Title", "UserName", "Password", "URL", "Notes"]
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @State var exporting: (name: String, data: Data)?
    let entry: Entry

    func isOtp(_ key: String) -> Bool { key == "otp" || key.hasPrefix("TimeOtp-") }

    var body: some View {
        let inBin = session.isInBin(entry)
        Group {
            if let json = model.db?.entry(id: entry.id), let d = Parse.details(json) {
                let history = inBin ? [] : Parse.history(model.db?.history(id: entry.id) ?? "[]")
                let groupTags = Set(session.groups.map(\.group.tag))
                List {
                    Section {
                        HStack(spacing: 14) {
                            Badge(icon: entry.icon, name: entry.title, size: 56)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(entry.title.isEmpty ? L.t("no_title") : entry.title).font(.title3.bold())
                                if !d.path.isEmpty { Text(d.path.joined(separator: " › ")).font(.callout).foregroundStyle(.secondary) }
                            }
                        }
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
                        Section(L.t("notes")) { Text(n.value).textSelection(.enabled) }
                    }
                    if !tags.isEmpty { Section(L.t("tags")) { Text(tags.joined(separator: ", ")) } }
                    if !d.attachments.isEmpty {
                        Section(L.t("attachments")) {
                            ForEach(d.attachments, id: \.self) { a in
                                Button { if let data = model.db?.attachment(id: entry.id, name: a) { exporting = (a, data) } else { model.say(L.t("save_failed")) } } label: {
                                    Label(a, systemImage: "paperclip")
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
                                        Button(L.t("restore")) { session.askRestore(version: i, of: entry, date: date) }.buttonStyle(.borderless)
                                    }
                                }
                            }
                        }
                    }
                }
                .toolbar {
                    ToolbarItemGroup(placement: .topBarTrailing) {
                        if inBin {
                            Button { session.sheet = .restoreTo(entry.id) } label: { Image(systemName: "arrow.uturn.backward") }
                            Button { session.askDelete(entry: entry) } label: { Image(systemName: "trash") }
                        } else {
                            Button { session.editing = .entry(entry.id) } label: { Image(systemName: "pencil") }
                            Menu {
                                Button { Task { await session.duplicate(entry) } } label: { Label(L.t("duplicate"), systemImage: "plus.square.on.square") }
                                Button(role: .destructive) { session.askDelete(entry: entry) } label: { Label(L.t("delete_entry"), systemImage: "trash") }
                            } label: { Image(systemName: "ellipsis.circle") }
                        }
                    }
                }
            } else {
                Text(L.t("select_entry")).foregroundStyle(.secondary)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .fileExporter(isPresented: Binding(get: { exporting != nil }, set: { if !$0 { exporting = nil } }), document: BytesDocument(data: exporting?.data ?? Data()), contentType: .data, defaultFilename: exporting?.name ?? "file") { r in
            if case .success = r { model.say(L.t("file_saved")) }
        }
    }
}

struct PlainRow: View {
    @EnvironmentObject var model: AppModel
    let label: String
    let value: String

    var body: some View {
        Button { Clip.copy(value, model: model) } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(label).font(.caption).foregroundStyle(.secondary)
                Text(value).foregroundStyle(.primary).multilineTextAlignment(.leading)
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
        HStack {
            Button { Clip.copy(model.db?.value(id: entry, key: key) ?? "", model: model) } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(label).font(.caption).foregroundStyle(.secondary)
                    if shown { Text(model.db?.value(id: entry, key: key) ?? "").font(.system(.body, design: .monospaced)).foregroundStyle(.primary) }
                    else { Text("••••••••••").foregroundStyle(.primary) }
                }
            }
            Spacer()
            Button { shown.toggle() } label: { Image(systemName: shown ? "eye.slash" : "eye") }.buttonStyle(.borderless)
        }
        // A locked and opened database must not come back with a secret on screen.
        .onChange(of: model.lockCount) { _, _ in shown = false }
    }
}

struct UrlRow: View {
    @EnvironmentObject var model: AppModel
    let value: String

    var body: some View {
        HStack {
            Button { Clip.copy(value, model: model) } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(L.t("website")).font(.caption).foregroundStyle(.secondary)
                    Text(value).foregroundStyle(.primary).multilineTextAlignment(.leading)
                }
            }
            Spacer()
            Button { open() } label: { Image(systemName: "safari") }.buttonStyle(.borderless)
        }
    }

    func open() {
        let address = value.contains("://") ? value : "https://" + value
        // Only web addresses start a program: a stored tel: or other address would run something on the phone.
        if let url = URL(string: address), ["http", "https"].contains(url.scheme?.lowercased()) { UIApplication.shared.open(url) } else { model.say(L.t("no_app")) }
    }
}

struct CodeRow: View {
    @EnvironmentObject var model: AppModel
    let entry: String

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            let t = model.db?.totp(id: entry, now: AppModel.now())
            Button { Clip.copy(t?.code ?? "", model: model) } label: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(L.t("one_time_code")).font(.caption).foregroundStyle(.secondary)
                    HStack(spacing: 12) {
                        Text(spaced(t?.code ?? "")).font(.system(size: 28, design: .monospaced)).foregroundStyle(Color.accentColor)
                        Spacer()
                        if let t {
                            ProgressView(value: Double(t.secondsLeft), total: Double(max(t.period, 1))).frame(width: 50)
                            Text("\(t.secondsLeft) s").font(.caption).foregroundStyle(.secondary).monospacedDigit()
                        }
                    }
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
        Button { session.sheet = .chooseGroups(entry.id) } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(L.t("groups")).font(.caption).foregroundStyle(.secondary)
                Text(names.isEmpty ? L.t("no_groups") : names.joined(separator: ", ")).foregroundStyle(.primary).multilineTextAlignment(.leading)
            }
        }
    }
}
