import CoreGraphics
import Foundation
import ImageIO
import SwiftUI
import UniformTypeIdentifiers

/// The Material Symbols of the Android app, and the colours each name gets there.
public enum Symbols {
    struct Source: Decodable {
        let paths: [String: String]
        let standard: [String]
        let own: [[String]]
    }

    static let source: Source = (try? JSONDecoder().decode(Source.self, from: Data(IconSource.json.utf8))) ?? Source(paths: [:], standard: [], own: [])

    /// The KiPass set: icon name and the drawable that draws it.
    public static let own: [(name: String, drawable: String)] = source.own.map { (name: $0[0], drawable: $0[1]) }
    public static let standardCount = source.standard.count

    /// The drawable that draws an icon.
    public static func drawable(_ r: IconSpec) -> String {
        if let n = r.own, let o = own.first(where: { $0.name == n }) { return o.drawable }
        return source.standard[min(max(r.id, 0), source.standard.count - 1)]
    }

    enum Op { case move(CGPoint), line(CGPoint), quad(CGPoint, CGPoint), close }

    nonisolated(unsafe) static var parsed: [String: [Op]] = [:]
    static let lock = NSLock()

    /// The vectors are 960 units wide and use only M, L, Q and Z.
    static func ops(_ drawable: String) -> [Op] {
        lock.lock()
        defer { lock.unlock() }
        if let p = parsed[drawable] { return p }
        let data = source.paths[drawable] ?? source.paths["key"] ?? ""
        var ops: [Op] = []
        var nums: [CGFloat] = []
        var cmd: Character = " "
        let re = try! NSRegularExpression(pattern: #"[MLQZ]|-?\d*\.?\d+"#)
        for m in re.matches(in: data, range: NSRange(data.startIndex..., in: data)) {
            let t = String(data[Range(m.range, in: data)!])
            if let c = t.first, c.isLetter {
                cmd = c
                if c == "Z" { ops.append(.close) }
            } else {
                nums.append(CGFloat(Double(t) ?? 0))
                if cmd == "M" && nums.count == 2 { ops.append(.move(CGPoint(x: nums[0], y: nums[1]))); nums = [] }
                else if cmd == "L" && nums.count == 2 { ops.append(.line(CGPoint(x: nums[0], y: nums[1]))); nums = [] }
                else if cmd == "Q" && nums.count == 4 { ops.append(.quad(CGPoint(x: nums[0], y: nums[1]), CGPoint(x: nums[2], y: nums[3]))); nums = [] }
            }
        }
        parsed[drawable] = ops
        return ops
    }

    /// The symbol as a path in a square of `size`, with `margin` around it.
    public static func cgPath(_ drawable: String, size: CGFloat, margin: CGFloat = 0) -> CGPath {
        let k = (size - 2 * margin) / 960
        let path = CGMutablePath()
        func p(_ pt: CGPoint) -> CGPoint { CGPoint(x: margin + pt.x * k, y: margin + pt.y * k) }
        for op in ops(drawable) {
            switch op {
            case .move(let a): path.move(to: p(a))
            case .line(let a): path.addLine(to: p(a))
            case .quad(let c, let e): path.addQuadCurve(to: p(e), control: p(c))
            case .close: path.closeSubpath()
            }
        }
        return path
    }

    /// The picture KeePass shows for an icon of the KiPass set: the symbol in a 64 px PNG, as the Android app draws it.
    public static func png(_ drawable: String) -> Data {
        let ctx = CGContext(data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        // The path's y axis points down, the context's up.
        ctx.translateBy(x: 0, y: 64)
        ctx.scaleBy(x: 1, y: -1)
        ctx.addPath(cgPath(drawable, size: 64, margin: 4))
        ctx.setFillColor(CGColor(red: 0x3C / 255, green: 0x40 / 255, blue: 0x43 / 255, alpha: 1))
        ctx.fillPath()
        let out = NSMutableData()
        let dest = CGImageDestinationCreateWithData(out, UTType.png.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
        CGImageDestinationFinalize(dest)
        return out as Data
    }

    /// JSON for the core: the icon, with the picture KeePass shows when it is one of the KiPass set.
    public static func iconJSON(_ r: IconSpec) -> String {
        var o: [String: Any] = ["icon": r.id]
        if let n = r.own, let own = own.first(where: { $0.name == n }) {
            o["custom"] = ["name": own.name, "png": png(own.drawable).base64EncodedString()]
        } else { o["custom"] = NSNull() }
        return String(decoding: (try? JSONSerialization.data(withJSONObject: o)) ?? Data(), as: UTF8.self)
    }
}

/// Colours of a round badge and the icon in it.
public struct Tint {
    public let container, icon: Color

    static func c(_ argb: UInt32) -> Color {
        Color(.sRGB, red: Double((argb >> 16) & 255) / 255, green: Double((argb >> 8) & 255) / 255, blue: Double(argb & 255) / 255, opacity: 1)
    }

    // The Android app's colours: the same name always gets the same one.
    static let light: [Tint] = [
        Tint(c(0xFFFFCBC5), c(0xFF87201B)), Tint(c(0xFFFFCE9F), c(0xFF693C00)), Tint(c(0xFFEED768), c(0xFF524700)), Tint(c(0xFF9FE8A5), c(0xFF00531F)),
        Tint(c(0xFF75E8F3), c(0xFF004F55)), Tint(c(0xFFBED9FF), c(0xFF00497F)), Tint(c(0xFFDFD0FF), c(0xFF522CA2)), Tint(c(0xFFFFC7E6), c(0xFF7F1B65)),
    ]
    static let dark: [Tint] = [
        Tint(c(0xFF8D3129), c(0xFFFFE2DE)), Tint(c(0xFF764400), c(0xFFFFE3CB)), Tint(c(0xFF5C5000), c(0xFFF9E99D)), Tint(c(0xFF005D24), c(0xFFC6F4C6)),
        Tint(c(0xFF005960), c(0xFFB3F3FA)), Tint(c(0xFF00528E), c(0xFFDCE9FF)), Tint(c(0xFF5A3E9C), c(0xFFEEE4FF)), Tint(c(0xFF84306A), c(0xFFFFE0EF)),
    ]

    init(_ container: Color, _ icon: Color) { (self.container, self.icon) = (container, icon) }

    /// Java's String.hashCode, so a name gets the colour it has on Android.
    static func javaHash(_ s: String) -> Int32 {
        var h: Int32 = 0
        for c in s.utf16 { h = 31 &* h &+ Int32(c) }
        return h
    }

    public static func of(_ name: String, dark isDark: Bool) -> Tint {
        let t = isDark ? dark : light
        return t[Int(((Int(javaHash(name)) % t.count) + t.count) % t.count)]
    }

    /// A neutral badge for icons that are not the chosen one.
    public static func gray(dark isDark: Bool) -> Tint { isDark ? Tint(Color(white: 0.24), Color(white: 0.92)) : Tint(Color(white: 0.9), Color(white: 0.16)) }
}

/// A Material Symbol drawn as a shape.
public struct SymbolShape: Shape {
    let drawable: String
    public init(_ drawable: String) { self.drawable = drawable }
    public func path(in rect: CGRect) -> Path {
        let side = min(rect.width, rect.height)
        return Path(Symbols.cgPath(drawable, size: side)).offsetBy(dx: rect.minX + (rect.width - side) / 2, dy: rect.minY + (rect.height - side) / 2)
    }
}

/// A symbol of the Android set, as an icon view.
public struct SymbolIcon: View {
    let drawable: String
    let size: CGFloat
    let color: Color?
    public init(_ drawable: String, size: CGFloat, color: Color? = nil) { (self.drawable, self.size, self.color) = (drawable, size, color) }
    public var body: some View {
        if let color { SymbolShape(drawable).fill(color).frame(width: size, height: size) }
        else { SymbolShape(drawable).fill(.foreground).frame(width: size, height: size) }
    }
}

/// The icon in a round tonal badge; a picture added by the user is shown as it is.
public struct IconBadge: View {
    let icon: IconSpec
    let size: CGFloat
    let tint: Tint
    let picture: Data?

    /// `picture` is the PNG of a database icon when `icon.custom` is a picture of the user's own, not one of the KiPass set.
    public init(_ icon: IconSpec, size: CGFloat, tint: Tint, picture: Data? = nil) { (self.icon, self.size, self.tint, self.picture) = (icon, size, tint, picture) }

    public var body: some View {
        ZStack {
            Circle().fill(tint.container)
            if icon.custom != nil, icon.own == nil, let picture, let src = CGImageSourceCreateWithData(picture as CFData, nil), let img = CGImageSourceCreateImageAtIndex(src, 0, nil) {
                Image(decorative: img, scale: 1).resizable().scaledToFit().frame(width: size * 0.6, height: size * 0.6)
            } else {
                SymbolIcon(Symbols.drawable(icon), size: size * 0.55, color: tint.icon)
            }
        }
        .frame(width: size, height: size)
    }
}
