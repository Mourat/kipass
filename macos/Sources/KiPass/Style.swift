import KiPassKit
import SwiftUI

/// A round icon badge of an entry or group, coloured by its name as on Android.
struct Badge: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.colorScheme) var scheme
    let icon: IconSpec
    let name: String
    var size: CGFloat = 36

    var body: some View {
        IconBadge(icon, size: size, tint: Tint.of(name, dark: scheme == .dark), picture: icon.custom.flatMap { model.picture($0) })
    }
}

/// A Material symbol in the colour of the surrounding text.
struct Sym: View {
    let name: String
    var size: CGFloat = 16
    var body: some View { SymbolIcon(name, size: size) }
}

extension View {
    /// A text field's wrapped plain button used for the small actions in rows.
    func rowButton() -> some View { buttonStyle(.borderless).controlSize(.large) }
}

func dateText(_ seconds: Int64) -> String {
    let f = DateFormatter()
    f.dateStyle = .medium
    f.timeStyle = .short
    return f.string(from: Date(timeIntervalSince1970: TimeInterval(seconds)))
}

/// Strength of a password as a bar and in bits; KeePass counts 128 bits and more as very strong.
struct Quality: View {
    let password: String
    var body: some View {
        let bits = Int(passwordQuality(password: password))
        let (word, color): (String, Color) = bits < 40 ? ("weak", .red) : bits < 80 ? ("medium", .orange) : ("strong", .green)
        VStack(alignment: .leading, spacing: 4) {
            ProgressView(value: Double(min(bits, 128)), total: 128).tint(color)
            Text(L.t("quality", L.t(word), bits)).font(.caption).foregroundStyle(.secondary)
        }
    }
}
