import KiPassKit
import SwiftUI
import UniformTypeIdentifiers
import UIKit

/// The clipboard: a copied value is local to this device (no Universal Clipboard) and the system removes it after 30 seconds.
@MainActor
enum Clip {
    static func copy(_ text: String, model: AppModel) {
        UIPasteboard.general.setItems([[UTType.plainText.identifier: text]], options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(30)])
        model.say(L.t("copied"))
    }
}

/// Bytes for the save dialog (a new database, an attachment).
struct BytesDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.data] }
    var data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}

/// A short message that fades after a few seconds.
struct Toast: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if let text = model.notice, !text.isEmpty {
            Text(text)
                .padding(.horizontal, 16).padding(.vertical, 9)
                .background(.regularMaterial, in: Capsule())
                .shadow(radius: 4, y: 1)
                .padding(.bottom, 24)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .task(id: text) {
                    try? await Task.sleep(nanoseconds: 3_000_000_000)
                    if model.notice == text { withAnimation { model.notice = nil } }
                }
        }
    }
}

/// A question before something that cannot be undone.
extension View {
    func confirmation(_ session: Session) -> some View {
        alert(session.confirm?.title ?? "", isPresented: Binding(get: { session.confirm != nil }, set: { if !$0 { session.confirm = nil } }), presenting: session.confirm) { c in
            Button(c.button, role: c.destructive ? .destructive : nil) { c.action() }
            Button(L.t("cancel"), role: .cancel) {}
        } message: { c in
            if let m = c.message { Text(m) }
        }
    }
}

extension UTType {
    static let kdbx = UTType(filenameExtension: "kdbx") ?? .data
}

/// Wraps a sheet's content in a navigation bar with a Cancel button on the left and an optional action on the right.
struct SheetFrame<Content: View>: View {
    @Environment(\.dismiss) var dismiss
    let title: String
    var primary: String?
    var enabled = true
    var cancel: String? = L.t("cancel")
    var onPrimary: () -> Void = {}
    @ViewBuilder let content: Content

    var body: some View {
        NavigationStack {
            Form { content }
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    if let cancel { ToolbarItem(placement: .cancellationAction) { Button(cancel) { dismiss() } } }
                    if let primary { ToolbarItem(placement: .confirmationAction) { Button(primary) { onPrimary() }.disabled(!enabled) } }
                }
        }
    }
}
