import Foundation

/// Interface texts in English, Russian and French; the table is generated (apple/tools/gen.py).
public enum L {
    static let table: [String: [String]] = {
        (try? JSONDecoder().decode([String: [String]].self, from: Data(StringData.json.utf8))) ?? [:]
    }()

    /// 0 English, 1 Russian, 2 French; follows the first language the system lists.
    public static var language: Int = {
        let first = Locale.preferredLanguages.first ?? "en"
        return first.hasPrefix("ru") ? 1 : first.hasPrefix("fr") ? 2 : 0
    }()

    public static func t(_ key: String) -> String { table[key]?[language] ?? key }

    /// `{0}`, `{1}` in the text are replaced by the arguments.
    public static func t(_ key: String, _ args: Any...) -> String {
        var s = t(key)
        for (i, a) in args.enumerated() { s = s.replacingOccurrences(of: "{\(i)}", with: "\(a)") }
        return s
    }
}
