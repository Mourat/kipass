import Foundation

public struct Line: Identifiable, Equatable {
    public let id = UUID()
    public var key: String
    public var value: String
    public var secret: Bool
    public init(key: String, value: String, secret: Bool) { (self.key, self.value, self.secret) = (key, value, secret) }
}

public struct AttachedFile: Identifiable, Equatable {
    public let id = UUID()
    public var name: String
    /// nil keeps the file the entry already has.
    public var data: Data?
    public init(name: String, data: Data?) { (self.name, self.data) = (name, data) }
}

/// What the editor holds while it is open.
@MainActor
public final class EditForm: ObservableObject {
    public static let maxFile = 20 << 20
    public let entry: Entry?
    let home: String
    let originalIcon: IconSpec
    var originalFiles: [String] = []
    @Published public var title = "" { didSet { followIcon() } }
    @Published public var user = ""
    @Published public var password = ""
    @Published public var url = "" { didSet { followIcon() } }
    @Published public var notes = ""
    @Published public var icon: IconSpec
    @Published public var expiry: Date?
    @Published public var custom: [Line] = []
    @Published public var otp: [Line] = []
    @Published public var files: [AttachedFile] = []
    var start = ""
    /// Set when the user chose the icon: it stops following the title.
    public private(set) var iconPicked = false

    public func pick(_ i: IconSpec) { icon = i; iconPicked = true }

    /// A new entry's icon follows the first suggestion for its title and address; an existing entry keeps its icon.
    func followIcon() {
        guard entry == nil, !iconPicked else { return }
        icon = IconHint.spec(for: title + " " + url) ?? IconSpec(id: 0)
    }

    public static func isOtp(_ key: String) -> Bool { key == "otp" || key.hasPrefix("TimeOtp-") }

    public init(model: AppModel, entry: Entry?, home: String) {
        self.entry = entry
        self.home = home
        originalIcon = entry?.icon ?? IconSpec(id: 0)
        icon = originalIcon
        if let entry, let d = model.db?.entry(id: entry.id).flatMap({ Parse.details($0) }) {
            var rest: [Line] = []
            for f in d.fields {
                let value = f.secret ? model.db?.value(id: entry.id, key: f.key) ?? "" : f.value
                switch f.key {
                case "Title": title = value
                case "UserName": user = value
                case "Password": password = value
                case "URL": url = value
                case "Notes": notes = value
                default: rest.append(Line(key: f.key, value: value, secret: f.secret))
                }
            }
            otp = rest.filter { Self.isOtp($0.key) }
            custom = rest.filter { !Self.isOtp($0.key) }
            expiry = d.expiry.map { Date(timeIntervalSince1970: TimeInterval($0)) }
            files = d.attachments.map { AttachedFile(name: $0, data: nil) }
        }
        originalFiles = files.map(\.name)
        start = snapshot
    }

    public var snapshot: String {
        [title, user, password, url, notes, "\(icon)", "\(expiry?.timeIntervalSince1970 ?? 0)",
         custom.map { "\($0.key)=\($0.value)=\($0.secret)" }.joined(separator: "|"), otp.map { "\($0.key)=\($0.value)" }.joined(separator: "|"),
         files.map { $0.name + ($0.data != nil ? "+" : "") }.joined(separator: "|")].joined(separator: "\u{1}")
    }

    public var changed: Bool { snapshot != start }

    public func json() -> String {
        let standard = [("Title", title, false), ("UserName", user, false), ("Password", password, true), ("URL", url, false), ("Notes", notes, false)]
        let all = standard + (custom + otp).filter { !$0.key.trimmingCharacters(in: .whitespaces).isEmpty }.map { ($0.key.trimmingCharacters(in: .whitespaces), $0.value, $0.secret) }
        let attachmentsChanged = originalFiles != files.map(\.name) || files.contains { $0.data != nil }
        var o: [String: Any] = [
            "id": entry?.id ?? NSNull(), "group": home,
            "fields": all.map { ["key": $0.0, "value": $0.1, "secret": $0.2] as [String: Any] },
            "expiry": expiry.map { Int64($0.timeIntervalSince1970) as Any } ?? NSNull(),
            "attachments": attachmentsChanged ? files.map { ["name": $0.name, "data": $0.data?.base64EncodedString() ?? NSNull()] as [String: Any] } as Any : NSNull(),
        ]
        // An icon left as it was keeps a picture of the database that is not of the KiPass set.
        if entry != nil && icon == originalIcon { o["icon"] = icon.id }
        else if let extra = try? JSONSerialization.jsonObject(with: Data(Symbols.iconJSON(icon).utf8)) as? [String: Any] { o.merge(extra) { $1 } }
        return String(decoding: (try? JSONSerialization.data(withJSONObject: o)) ?? Data(), as: UTF8.self)
    }
}

/// Icons of the KiPass set that fit a title or an address (the core's word list).
public enum IconHint {
    public static func names(for text: String, max: Int = 8) -> [String] {
        text.trimmingCharacters(in: .whitespaces).isEmpty ? [] : suggestIcons(text: text, max: UInt32(max))
    }

    /// The best suggestion, saved like an icon chosen from the "by meaning" set.
    public static func spec(for text: String) -> IconSpec? { names(for: text, max: 1).first.map { IconSpec(id: 0, own: $0) } }
}
