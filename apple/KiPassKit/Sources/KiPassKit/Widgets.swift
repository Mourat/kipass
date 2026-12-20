import SwiftUI

import SwiftUI

/// A round icon badge of an entry or group, coloured by its name as on Android.
public struct Badge: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.colorScheme) var scheme
    let icon: IconSpec
    let name: String
    var size: CGFloat
    public init(icon: IconSpec, name: String, size: CGFloat = 36) { (self.icon, self.name, self.size) = (icon, name, size) }

    public var body: some View {
        IconBadge(icon, size: size, tint: Tint.of(name, dark: scheme == .dark), picture: icon.custom.flatMap { model.picture($0) })
    }
}

/// A Material symbol in the colour of the surrounding text.
public struct Sym: View {
    let name: String
    var size: CGFloat
    public init(name: String, size: CGFloat = 16) { (self.name, self.size) = (name, size) }
    public var body: some View { SymbolIcon(name, size: size) }
}

extension View {
    /// A plain button used for the small actions in rows.
    public func rowButton() -> some View { buttonStyle(.borderless).controlSize(.large) }
}

/// A one-time code in two halves: "123 456".
public func spaced(_ code: String) -> String {
    let half = (code.count + 1) / 2
    return code.prefix(half) + " " + code.dropFirst(half)
}

public func dateText(_ seconds: Int64) -> String {
    let f = DateFormatter()
    f.dateStyle = .medium
    f.timeStyle = .short
    return f.string(from: Date(timeIntervalSince1970: TimeInterval(seconds)))
}

/// Strength of a password as a bar and in bits; KeePass counts 128 bits and more as very strong.
public struct Quality: View {
    let password: String
    public init(password: String) { self.password = password }
    public var body: some View {
        let bits = Int(passwordQuality(password: password))
        let (word, color): (String, Color) = bits < 40 ? ("weak", .red) : bits < 80 ? ("medium", .orange) : ("strong", .green)
        VStack(alignment: .leading, spacing: 4) {
            ProgressView(value: Double(min(bits, 128)), total: 128).tint(color)
            Text(L.t("quality", L.t(word), bits)).font(.caption).foregroundStyle(.secondary)
        }
    }
}
