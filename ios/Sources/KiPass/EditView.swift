import KiPassKit
import SwiftUI

/// The entry editor; `entry` is nil for a new entry in `home`.
struct EditView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var session: Session
    @StateObject var form: EditForm
    @State var reveal = false
    @State var saving = false
    @State var discard = false
    @State var generating = false
    @State var picking = false
    @State var enteringKey = false
    @State var scanning = false
    @State var attaching = false

    init(entry: Entry?, home: String, model: AppModel) {
        _form = StateObject(wrappedValue: EditForm(model: model, entry: entry, home: home))
    }

    func setOtp(_ json: String) {
        guard let o = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: String] else { return }
        form.otp = o.sorted { $0.key < $1.key }.map { Line(key: $0.key, value: $0.value, secret: $0.key == "TimeOtp-Secret-Base32") }
    }

    var body: some View {
        Form {
            Section {
                Button { picking = true } label: {
                    HStack(spacing: 12) { Badge(icon: form.icon, name: form.title, size: 44); Text(L.t("change_icon")) }
                }
                TextField(L.t("title"), text: $form.title)
                TextField(L.t("user_name"), text: $form.user).textInputAutocapitalization(.never).autocorrectionDisabled()
                HStack {
                    if reveal { TextField(L.t("password"), text: $form.password).font(.system(.body, design: .monospaced)).textInputAutocapitalization(.never).autocorrectionDisabled() }
                    else { SecureField(L.t("password"), text: $form.password) }
                    Button { reveal.toggle() } label: { Image(systemName: reveal ? "eye.slash" : "eye") }.buttonStyle(.borderless)
                }
                if !form.password.isEmpty { Quality(password: form.password) }
                Button { generating = true } label: { Label(L.t("generate_password"), systemImage: "arrow.clockwise") }
                TextField(L.t("website"), text: $form.url).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                VStack(alignment: .leading, spacing: 4) {
                    Text(L.t("notes")).font(.caption).foregroundStyle(.secondary)
                    TextEditor(text: $form.notes).frame(minHeight: 90)
                }
                Toggle(L.t("expiry"), isOn: Binding(get: { form.expiry != nil }, set: { form.expiry = $0 ? (form.expiry ?? Date().addingTimeInterval(365 * 86400)) : nil }))
                if let e = form.expiry { DatePicker("", selection: Binding(get: { e }, set: { form.expiry = $0 }), displayedComponents: .date).labelsHidden() }
            }
            Section(L.t("one_time_codes")) {
                if form.otp.isEmpty {
                    Text(L.t("codes_text")).font(.callout).foregroundStyle(.secondary)
                    Button { scanning = true } label: { Label(L.t("scan_qr"), systemImage: "qrcode.viewfinder") }
                    Button(L.t("enter_key")) { enteringKey = true }
                } else {
                    HStack { Text(L.t("codes_set")); Spacer(); Button(L.t("remove")) { form.otp = [] }.buttonStyle(.borderless) }
                }
            }
            Section(L.t("attachments")) {
                ForEach(form.files) { f in
                    HStack {
                        Text(f.name).lineLimit(1).truncationMode(.middle)
                        Spacer()
                        Button { form.files.removeAll { $0.id == f.id } } label: { Image(systemName: "trash") }.buttonStyle(.borderless)
                    }
                }
                Button(L.t("add_file")) { attaching = true }
            }
            Section(L.t("more_fields")) {
                ForEach($form.custom) { $l in
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            TextField(L.t("field_name"), text: $l.key)
                            Button { form.custom.removeAll { $0.id == l.id } } label: { Image(systemName: "trash") }.buttonStyle(.borderless)
                        }
                        if l.secret { SecureField(L.t("field_value"), text: $l.value) } else { TextField(L.t("field_value"), text: $l.value, axis: .vertical) }
                        Toggle(L.t("hide_value"), isOn: $l.secret)
                    }
                }
                Button(L.t("add_field")) { form.custom.append(Line(key: "", value: "", secret: false)) }
            }
        }
        .navigationTitle(L.t(form.entry == nil ? "new_entry" : "edit_entry"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button(L.t("cancel")) { if form.changed { discard = true } else { session.editing = nil } } }
            ToolbarItem(placement: .confirmationAction) { Button(L.t("save")) { save() }.disabled(saving) }
        }
        .interactiveDismissDisabled()
        .alert(L.t("discard_changes"), isPresented: $discard) {
            Button(L.t("discard"), role: .destructive) { session.editing = nil }
            Button(L.t("keep_editing"), role: .cancel) {}
        }
        .sheet(isPresented: $generating) { GeneratorSheet { form.password = $0 } }
        .sheet(isPresented: $picking) { IconPickerSheet(current: form.icon, title: form.title + " " + form.url) { form.pick($0) } }
        .sheet(isPresented: $enteringKey) { OtpKeySheet { setOtp($0) } }
        .sheet(isPresented: $scanning) { ScanSheet(group: nil, onKey: { setOtp($0) }) }
        .fileImporter(isPresented: $attaching, allowedContentTypes: [.item]) { r in
            guard case .success(let url) = r else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            guard let data = try? Data(contentsOf: url) else { model.say(L.t("file_unreadable")); return }
            if data.count > EditForm.maxFile { model.say(L.t("file_too_big")); return }
            let stem = url.deletingPathExtension().lastPathComponent, ext = url.pathExtension.isEmpty ? "" : "." + url.pathExtension
            var name = url.lastPathComponent
            var n = 2
            while form.files.contains(where: { $0.name == name }) { name = "\(stem) (\(n))\(ext)"; n += 1 }
            form.files.append(AttachedFile(name: name, data: data))
        }
        .onChange(of: form.snapshot) { _, _ in model.touch() }
    }

    func save() {
        // The form closes once the change is shown; a second tap before that must not add the entry twice.
        saving = true
        Task {
            let ok = await session.save(form.json(), old: form.entry)
            if !ok { saving = false }
        }
    }
}
