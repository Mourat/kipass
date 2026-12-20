import KiPassKit
import SwiftUI
import UIKit

/// Holds the model and the session, and reads the test switches (`--selftest <file>`, `--demo <screen>`).
@MainActor
final class Env: ObservableObject {
    let model: AppModel
    let session: Session
    var awaySince: Date?

    init() {
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--selftest"), i + 1 < args.count { SelfTest.start(output: args[i + 1]) }
        if args.contains("--demo") {
            let scratch = FileManager.default.temporaryDirectory.appendingPathComponent("kipass-demo")
            try? FileManager.default.removeItem(at: scratch)
            Prefs.use(suite: "org.kipass.demo", dir: scratch)
        }
        model = AppModel(secrets: args.contains("--demo") ? MemoryStore() : KeychainStore())
        session = Session(model)
        if let i = args.firstIndex(of: "--demo"), i + 1 < args.count { Task { await Demos.run(args[i + 1], model: model, session: session) } }
    }

    /// Locks after the app has been out of sight for the chosen time.
    func phase(_ p: ScenePhase) {
        guard model.unlocked || !model.parked.isEmpty else { return }
        if p == .active {
            if Prefs.lockOnHide, let since = awaySince, Date().timeIntervalSince(since) >= Double(Prefs.lockDelay) { model.lock() }
            awaySince = nil
        } else if awaySince == nil { awaySince = Date() }
    }

    func tick() {
        guard model.unlocked, !model.saving else { return }
        if Prefs.lockIdle > 0 && model.idleSeconds >= Double(Prefs.lockIdle) { model.lock() }
    }
}

@main
struct KiPassApp: App {
    @StateObject var env = Env()
    @Environment(\.scenePhase) var phase
    let timer = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(env.model)
                .environmentObject(env.session)
                .preferredColorScheme(env.session.theme == "light" ? .light : env.session.theme == "dark" ? .dark : nil)
                .onChange(of: phase) { _, p in env.phase(p) }
                .onReceive(timer) { _ in env.tick() }
                // Anything on screen counts for the idle lock.
                .simultaneousGesture(DragGesture(minimumDistance: 0).onChanged { _ in env.model.touch() })
                // The app switcher must not show the entries.
                .overlay { if phase != .active && env.model.unlocked { Rectangle().fill(.background).ignoresSafeArea() } }
        }
    }
}

/// Opens made-up data in a state worth a screenshot: `--demo unlock|list|entry|edit|codes|settings|switcher|generator|agents|bin|groups`.
@MainActor
enum Demos {
    static func run(_ screen: String, model: AppModel, session: Session) async {
        guard let demo = try? Demo.write(to: Prefs.dir) else { return }
        let second = Prefs.dir.appendingPathComponent("Travel.kdbx")
        if let made = try? createDatabase(name: "Travel", password: Demo.password) { try? made.write(to: second) }
        let agentsFile = Prefs.dir.appendingPathComponent("agents.kdbx")
        let code = await model.createAgents(agentsFile)
        model.lock()
        model.choose(demo)
        if screen == "unlock" { return }
        guard await model.open(password: Demo.password) == nil else { return }
        if screen == "switcher" || screen == "agents" || screen == "settings" {
            model.beginAdding()
            model.choose(second)
            _ = await model.open(password: Demo.password)
            model.switchTo(demo.path)
        }
        model.quick.setPin("1234", keys: model.keys)
        let mail = model.root!.allEntries().first { $0.title == "Example Mail" }!
        try? await Task.sleep(nanoseconds: 300_000_000)
        switch screen {
        case "entry": session.entryID = mail.id
        case "edit": session.entryID = mail.id; session.editing = .entry(mail.id)
        case "codes": session.place = .codes
        case "settings": session.sheet = .settings
        case "switcher": session.drawer = true
        case "generator": session.entryID = mail.id; session.editing = .entry(mail.id)
        case "agents": session.sheet = .agentsCreated(file: "agents.kdbx", code: code ?? "")
        case "bin": session.place = .bin; session.entryID = model.root?.bin?.allEntries().first?.id
        case "groups": session.drawer = true
        default: break
        }
    }
}
