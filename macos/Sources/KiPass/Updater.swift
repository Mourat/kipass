import AppKit
import KiPassKit

/// Looks for a new version in the GitHub releases (every 6 hours while the setting is on); on Install downloads the
/// .dmg, checks its SHA-256, quits, and a small script swaps the app and starts it again.
@MainActor
final class Updater: ObservableObject {
    static let shared = Updater()
    static let current = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"

    @Published var busy = false
    @Published var installing = false
    @Published var found: Updates.Release?
    @Published var status: String?

    func startChecking() {
        Task {
            try? await Task.sleep(nanoseconds: 30_000_000_000)
            while true {
                if Prefs.checkUpdates { await check(quiet: true) }
                try? await Task.sleep(nanoseconds: 6 * 3600 * 1_000_000_000)
            }
        }
    }

    func check(quiet: Bool = false) async {
        busy = true
        defer { busy = false }
        do {
            found = try await Updates.check(current: Self.current)
            if !quiet { status = found.map { L.t("new_version", $0.version) } ?? L.t("latest") }
            else if let f = found { status = L.t("new_version", f.version) }
        } catch { if !quiet { status = L.t("no_answer") } }
    }

    func install(_ r: Updates.Release) async {
        installing = true
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kipass-update")
        do {
            let dmg = try await Updates.download(r, into: dir) { p in Task { @MainActor in Updater.shared.status = L.t("downloading", r.version) + " \(Int(p * 100)) %" } }
            status = L.t("installing", r.version)
            try swap(dmg)
        } catch {
            installing = false
            status = L.t("update_failed", r.version)
        }
    }

    /// Waits for this app to quit, mounts the image, replaces the bundle (the old one comes back on failure) and starts the new version.
    private func swap(_ dmg: URL) throws {
        let app = Bundle.main.bundlePath
        let script = """
        #!/bin/sh
        while kill -0 \(ProcessInfo.processInfo.processIdentifier) 2>/dev/null; do sleep 0.2; done
        MNT=$(mktemp -d)
        hdiutil attach -nobrowse -readonly -mountpoint "$MNT" '\(dmg.path)' || exit 1
        rm -rf '\(app).old'
        if mv '\(app)' '\(app).old' && ditto "$MNT/KiPass.app" '\(app)'; then rm -rf '\(app).old'; else rm -rf '\(app)'; mv '\(app).old' '\(app)'; fi
        hdiutil detach "$MNT"
        open '\(app)'
        """
        let path = dmg.deletingLastPathComponent().appendingPathComponent("install.sh")
        try script.write(to: path, atomically: true, encoding: .utf8)
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = [path.path]
        try p.run()
        NSApp.terminate(nil)
    }
}
