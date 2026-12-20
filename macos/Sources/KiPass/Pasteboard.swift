import AppKit
import KiPassKit

/// The clipboard: a copied value is marked as concealed (clipboard managers skip it) and removed after 30 seconds,
/// unless something else was copied meanwhile.
@MainActor
enum Pasteboard {
    static let seconds = 30.0

    static func copy(_ text: String, model: AppModel) {
        let pb = NSPasteboard.general
        pb.clearContents()
        pb.setString(text, forType: .string)
        pb.setString("", forType: NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType"))
        let count = pb.changeCount
        model.say(L.t("copied"))
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) {
            if NSPasteboard.general.changeCount == count { NSPasteboard.general.clearContents() }
        }
    }
}

/// File dialogs.
@MainActor
enum Pick {
    static func open(_ title: String? = nil, extensions: [String]? = nil) -> URL? {
        let p = NSOpenPanel()
        p.canChooseFiles = true
        p.canChooseDirectories = false
        p.allowsMultipleSelection = false
        if let title { p.message = title }
        if let extensions { p.allowedFileTypes = extensions }
        return p.runModal() == .OK ? p.url : nil
    }

    static func folder() -> URL? {
        let p = NSOpenPanel()
        p.canChooseFiles = false
        p.canChooseDirectories = true
        p.canCreateDirectories = true
        return p.runModal() == .OK ? p.url : nil
    }

    static func save(name: String, ext: String? = nil) -> URL? {
        let p = NSSavePanel()
        p.nameFieldStringValue = name
        if let ext { p.allowedFileTypes = [ext] }
        p.canCreateDirectories = true
        return p.runModal() == .OK ? p.url : nil
    }
}
