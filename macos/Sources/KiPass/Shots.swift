import AppKit
import KiPassKit
import SwiftUI

/// `KiPass --shots <dir>` renders every page, light and dark, to PNG: SSH cannot capture the screen, so each page is
/// drawn in an offscreen window. The demo database and the settings live in a scratch folder; the data is made up.
@MainActor
enum Shots {
    static func render() {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--shots"), i + 1 < args.count else { return }
        let out = URL(fileURLWithPath: args[i + 1])
        try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        let scratch = FileManager.default.temporaryDirectory.appendingPathComponent("kipass-demo")
        try? FileManager.default.removeItem(at: scratch)
        Prefs.use(suite: "org.kipass.shots", dir: scratch)
        guard let demo = try? Demo.write(to: scratch) else { return }
        var log: [String] = []

        func snap(_ w: NSWindow, _ name: String, wait: Double = 0.9) {
            w.setFrameOrigin(NSPoint(x: -3000, y: 0))
            w.orderFrontRegardless()
            RunLoop.main.run(until: Date().addingTimeInterval(wait))
            // The theme frame (the content view's superview) also draws the title bar and toolbar.
            if let v = w.contentView?.superview, let rep = v.bitmapImageRepForCachingDisplay(in: v.bounds) {
                v.cacheDisplay(in: v.bounds, to: rep)
                try? rep.representation(using: .png, properties: [:])?.write(to: out.appendingPathComponent("\(name).png"))
            } else { log.append("no image for \(name)") }
            w.close()
        }

        /// A sheet shown alone in a window of its own, as it looks inside the app.
        func sheet<V: View>(_ model: AppModel, _ session: Session, _ view: V, _ name: String) {
            let host = NSHostingController(rootView: view.environmentObject(model).environmentObject(session))
            let w = NSWindow(contentViewController: host)
            w.styleMask = [.titled]
            w.title = ""
            w.setContentSize(host.view.fittingSize)
            snap(w, name, wait: 0.5)
        }

        for (theme, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
            NSApp.appearance = NSAppearance(named: appearance)
            Prefs.theme = theme
            let model = AppModel(secrets: MemoryStore())
            let session = Session(model)
            func shot(_ name: String, size: NSSize = NSSize(width: 1180, height: 760)) {
                let w = makeWindow(model: model, session: session, size: size)
                w.appearance = NSAppearance(named: appearance)
                snap(w, "\(name)-\(theme)")
            }
            func settle() { RunLoop.main.run(until: Date().addingTimeInterval(0.4)) }
            func wait<T>(_ work: @escaping () async -> T) -> T {
                var result: T?
                Task { @MainActor in result = await work() }
                while result == nil { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) }
                return result!
            }

            shot("1-welcome", size: NSSize(width: 900, height: 640))
            // A second and an agents' database, so the unlock list and the switcher have something to show.
            let second = scratch.appendingPathComponent("Travel.kdbx")
            if let made = try? createDatabase(name: "Travel", password: Demo.password) { try? made.write(to: second) }
            let agentsFile = scratch.appendingPathComponent("agents.kdbx")
            let agentsCode = wait({ await model.createAgents(agentsFile) })
            model.lock()
            if agentsCode == nil { log.append("agents database failed") }
            model.choose(second)
            model.choose(FileRef(url: demo), keyFile: nil)
            shot("2-unlock", size: NSSize(width: 900, height: 640))
            if let problem = wait({ await model.open(password: Demo.password) }) { log.append("open failed: \(problem)"); continue }
            model.choose(second)
            if let problem = wait({ await model.open(password: Demo.password) }) { log.append("open failed: \(problem)"); continue }
            model.switchTo(demo.path)
            let mail = model.root!.allEntries().first { $0.title == "Example Mail" }!
            shot("3-all")
            session.entryID = mail.id
            settle()
            shot("4-entry")
            session.place = .codes
            session.entryID = model.root!.allEntries().first { $0.totp }?.id
            shot("5-codes")
            session.place = .expired
            shot("6-expired")
            session.place = .bin
            session.entryID = model.root!.bin?.allEntries().first?.id
            shot("7-bin")
            session.place = .group(model.root!.groups.first { $0.name == "Shopping" }!.id)
            session.entryID = model.root!.groups.first { $0.name == "Shopping" }!.entries.first?.id
            shot("8-group")
            session.place = .all
            session.entryID = mail.id
            session.editing = .entry(mail.id)
            shot("9-edit")
            session.editing = nil
            session.entryID = nil
            SettingsView.height = 900
            sheet(model, session, SettingsView(), "10-settings-\(theme)")
            SettingsView.height = 640
            sheet(model, session, GeneratorSheet { _ in }, "11-generator-\(theme)")
            sheet(model, session, IconPickerSheet(current: IconSpec(id: 0)) { _ in }, "12-icons-\(theme)")
            sheet(model, session, ChooseGroupsSheet(root: model.root!, now: [model.root!.groups[2]]) { _ in }, "13-groups-\(theme)")
            sheet(model, session, PinSheet(settings: false), "14-pin-\(theme)")
            sheet(model, session, AgentsCreatedSheet(file: agentsFile.path, code: agentsCode ?? ""), "16-agents-\(theme)")
            // The PIN screen of the unlock page.
            model.quick.setPin("1234", keys: model.keys)
            model.lock()
            model.choose(demo)
            shot("15-unlock-pin", size: NSSize(width: 900, height: 640))
            model.quick.forget()
        }
        try? log.joined(separator: "\n").write(to: out.appendingPathComponent("result.txt"), atomically: true, encoding: .utf8)
    }
}
