using System.Globalization;

namespace KiPass;

/// Interface texts in English, Russian and French; the table is generated (tools/gen.py). The language follows Windows.
internal static partial class L
{
    static readonly int Lang = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName switch { "ru" => 1, "fr" => 2, _ => 0 };

    public static string T(string key) => Table.TryGetValue(key, out var s) ? s[Lang] : key;

    public static string T(string key, params object[] args) => string.Format(T(key), args);
}
