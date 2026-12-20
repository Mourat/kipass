import AppKit
import KiPassKit
import SwiftUI

/// A plain AppKit start: one window, its own menu, and the test switches (`--selftest`, `--shots`) before any window exists.
@main
enum KiPassMain {
    @MainActor
    static func main() {
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--selftest"), i + 1 < args.count {
            SelfTest.start(output: args[i + 1])
            dispatchMain()
        }
        let app = NSApplication.shared
        let delegate = AppDelegate()
        app.delegate = delegate
        app.mainMenu = mainMenu()
        withExtendedLifetime(delegate) { app.run() }
    }

    /// The app, File, Edit and Window menus; text fields need the Edit items for ⌘C, ⌘V and the rest.
    @MainActor
    static func mainMenu() -> NSMenu {
        func menu(_ title: String, _ items: [NSMenuItem]) -> NSMenuItem {
            let m = NSMenu(title: title)
            items.forEach(m.addItem)
            let item = NSMenuItem(title: title, action: nil, keyEquivalent: "")
            item.submenu = m
            return item
        }
        func item(_ key: String, _ action: Selector, _ equivalent: String, _ mods: NSEvent.ModifierFlags = .command, target: AnyObject? = nil) -> NSMenuItem {
            let i = NSMenuItem(title: L.t(key), action: action, keyEquivalent: equivalent)
            i.keyEquivalentModifierMask = mods
            i.target = target
            return i
        }
        let bar = NSMenu()
        bar.addItem(menu("KiPass", [
            item("menu_about", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""),
            .separator(),
            item("menu_settings", #selector(AppDelegate.showSettings), ","),
            .separator(),
            item("menu_hide", #selector(NSApplication.hide(_:)), "h"),
            item("menu_quit", #selector(NSApplication.terminate(_:)), "q"),
        ]))
        bar.addItem(menu(L.t("menu_edit"), [
            item("menu_undo", Selector(("undo:")), "z"),
            item("menu_redo", Selector(("redo:")), "z", [.command, .shift]),
            .separator(),
            item("menu_cut", #selector(NSText.cut(_:)), "x"),
            item("copy", #selector(NSText.copy(_:)), "c"),
            item("menu_paste", #selector(NSText.paste(_:)), "v"),
            item("menu_select_all", #selector(NSText.selectAll(_:)), "a"),
        ]))
        let window = menu(L.t("menu_window"), [
            item("menu_close", #selector(NSWindow.performClose(_:)), "w"),
            item("menu_minimize", #selector(NSWindow.performMiniaturize(_:)), "m"),
        ])
        bar.addItem(window)
        NSApplication.shared.windowsMenu = window.submenu
        return bar
    }
}

func applyTheme() {
    switch Prefs.theme {
    case "light": NSApp.appearance = NSAppearance(named: .aqua)
    case "dark": NSApp.appearance = NSAppearance(named: .darkAqua)
    default: NSApp.appearance = nil
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()
    lazy var session = Session(model)
    var window: NSWindow?
    /// When the app stopped being in front or the window went away; nil while it is in use.
    var awaySince: Date?
    var timer: Timer?
    var statusItem: NSStatusItem?

    func applicationDidFinishLaunching(_ note: Notification) {
        if CommandLine.arguments.contains("--shots") {
            Shots.render()
            exit(0)
        }
        applyTheme()
        // Started by the login item: stay in the menu bar and wait for the user.
        let at = NSAppleEventManager.shared().currentAppleEvent
        let atLogin = at?.eventID == AEEventID(kAEOpenApplication) && at?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue == OSType(keyAELaunchedAsLogInItem)
        updateMenuBar()
        if atLogin && Prefs.menuBar { NSApp.setActivationPolicy(.accessory) } else { showWindow() }
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: nil, queue: .main) { [weak self] n in
            MainActor.assumeIsolated { if (n.object as? NSWindow) === self?.window { self?.windowClosed() } }
        }
        watchLock()
        Task { await Updater.shared.startChecking() }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { false }

    func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows { showWindow() }
        return true
    }

    @objc func showSettings() {
        showWindow()
        if model.unlocked { session.sheet = .settings }
    }

    /// The menu bar item exists while the setting is on; Dock icon only while a window is open.
    func updateMenuBar() {
        if Prefs.menuBar {
            if statusItem == nil {
                let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
                item.button?.image = NSImage(systemSymbolName: "lock.shield", accessibilityDescription: "KiPass")
                let menu = NSMenu()
                for (key, action) in [("menu_show", #selector(showFromMenu)), ("lock", #selector(lockFromMenu))] {
                    let i = NSMenuItem(title: L.t(key), action: action, keyEquivalent: "")
                    i.target = self
                    menu.addItem(i)
                }
                menu.addItem(.separator())
                let quit = NSMenuItem(title: L.t("menu_quit"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "")
                menu.addItem(quit)
                item.menu = menu
                statusItem = item
            }
        } else {
            if let statusItem { NSStatusBar.system.removeStatusItem(statusItem) }
            statusItem = nil
            NSApp.setActivationPolicy(.regular)
        }
    }

    @objc func showFromMenu() { showWindow() }
    @objc func lockFromMenu() { model.lock() }

    func windowClosed() {
        // The window is gone, so the app has left: the lock timers count from now.
        if Prefs.menuBar { NSApp.setActivationPolicy(.accessory) }
    }

    func showWindow() {
        NSApp.setActivationPolicy(.regular)
        if window == nil {
            let w = makeWindow(model: model, session: session)
            // AppKit saves the frame on every move and resize and restores it here; the window object stays alive
            // when closed, so reopening from the menu bar keeps it too.
            let restored = w.setFrameAutosaveName("main")
            // A saved frame can lie on a screen that is gone: then the window goes to the middle of the main screen.
            let visible = NSScreen.screens.contains { $0.visibleFrame.intersects(w.frame.insetBy(dx: 60, dy: 60)) }
            if !restored || !visible || w.frame.origin == .zero { w.center() }
            window = w
        }
        window?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    /// The idle lock, the lock after the app has been out of sight, and the lock with the screen or sleep.
    func watchLock() {
        // Any key or mouse use counts for the idle lock.
        NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown, .mouseMoved, .scrollWheel]) { [weak self] e in
            self?.model.touch()
            return e
        }
        timer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.checkLock() }
        }
        let lock: (Notification) -> Void = { [weak self] _ in MainActor.assumeIsolated { self?.model.lock() } }
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main, using: lock)
        DistributedNotificationCenter.default().addObserver(forName: Notification.Name("com.apple.screenIsLocked"), object: nil, queue: .main, using: lock)
    }

    func checkLock() {
        guard model.unlocked, !model.saving else { return }
        let away = !NSApp.isActive || NSApp.isHidden || window?.isMiniaturized == true || window?.isVisible == false
        if away { awaySince = awaySince ?? Date() } else { awaySince = nil }
        let left = Prefs.lockOnHide && awaySince.map { Date().timeIntervalSince($0) >= Double(Prefs.lockDelay) } == true
        let idle = Prefs.lockIdle > 0 && model.idleSeconds >= Double(Prefs.lockIdle)
        if left || idle { model.lock(); awaySince = nil }
    }
}

/// The main window. A toolbar lets NavigationSplitView put the title and the sidebar button in the title bar.
@MainActor
func makeWindow(model: AppModel, session: Session, size: NSSize = NSSize(width: 1180, height: 760)) -> NSWindow {
    let host = NSHostingController(rootView: RootView().environmentObject(model).environmentObject(session))
    let w = NSWindow(contentViewController: host)
    w.styleMask = [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView]
    w.title = "KiPass"
    // SwiftUI builds the toolbar itself, so its sidebar edge meets the split view's.
    if #available(macOS 14, *) { host.sceneBridgingOptions = [.toolbars, .title] } else { w.toolbar = NSToolbar() }
    w.toolbarStyle = .unified
    w.isReleasedWhenClosed = false
    w.setContentSize(size)
    w.minSize = NSSize(width: 900, height: 600)
    return w
}
