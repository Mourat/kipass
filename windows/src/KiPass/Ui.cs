using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Storage.Streams;
using Windows.UI;

namespace KiPass;

/// Colours of a round badge and the icon in it.
internal readonly record struct Tint(Color Container, Color Icon);

/// Building blocks shared by the views: markup helpers, icons with the Android app's colours, small controls.
internal static class Ui
{
    /// The theme in force (the user's choice, or the system's), for the colours the app picks itself.
    public static bool Dark;

    static Color C(uint argb) => Color.FromArgb((byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

    // The Android app's colours: the same name always gets the same one.
    static readonly Tint[] Light =
    [
        new(C(0xFFFFCBC5), C(0xFF87201B)), new(C(0xFFFFCE9F), C(0xFF693C00)), new(C(0xFFEED768), C(0xFF524700)), new(C(0xFF9FE8A5), C(0xFF00531F)),
        new(C(0xFF75E8F3), C(0xFF004F55)), new(C(0xFFBED9FF), C(0xFF00497F)), new(C(0xFFDFD0FF), C(0xFF522CA2)), new(C(0xFFFFC7E6), C(0xFF7F1B65)),
    ];
    static readonly Tint[] DarkTints =
    [
        new(C(0xFF8D3129), C(0xFFFFE2DE)), new(C(0xFF764400), C(0xFFFFE3CB)), new(C(0xFF5C5000), C(0xFFF9E99D)), new(C(0xFF005D24), C(0xFFC6F4C6)),
        new(C(0xFF005960), C(0xFFB3F3FA)), new(C(0xFF00528E), C(0xFFDCE9FF)), new(C(0xFF5A3E9C), C(0xFFEEE4FF)), new(C(0xFF84306A), C(0xFFFFE0EF)),
    ];

    /// Java's String.hashCode, so a name gets the colour it has on Android.
    static int JavaHash(string s)
    {
        var h = 0;
        foreach (var c in s) h = unchecked(31 * h + c);
        return h;
    }

    public static Tint TintOf(string name)
    {
        var t = Dark ? DarkTints : Light;
        return t[((JavaHash(name) % t.Length) + t.Length) % t.Length];
    }

    /// An element from XAML markup, e.g. `Border Background='{ThemeResource CardBackgroundFillColorDefaultBrush}'`: brushes
    /// set in code from the app's resources keep the app's theme, a ThemeResource follows the element's theme.
    public static T Xaml<T>(string markup)
    {
        var i = markup.IndexOf(' ');
        var tag = i < 0 ? markup : markup[..i];
        return (T)XamlReader.Load($"<{tag} xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'{(i < 0 ? "" : markup[i..])}/>");
    }

    public static Style Style(string key) => (Style)Application.Current.Resources[key];

    public static TextBlock Hint(string text, double size = 12)
    {
        var t = Xaml<TextBlock>("TextBlock Foreground='{ThemeResource TextFillColorSecondaryBrush}' TextWrapping='Wrap'");
        t.Text = text;
        t.FontSize = size;
        return t;
    }

    public static TextBlock Heading(string text) => new() { Text = text, Style = Style("BodyStrongTextBlockStyle"), Margin = new Thickness(2, 20, 0, 6) };

    /// A rounded card; the rows inside are separated by thin lines.
    public static Border Card(params UIElement[] rows)
    {
        var card = Xaml<Border>("Border Background='{ThemeResource CardBackgroundFillColorDefaultBrush}' BorderBrush='{ThemeResource CardStrokeColorDefaultBrush}' BorderThickness='1' CornerRadius='8'");
        var stack = new StackPanel();
        for (var i = 0; i < rows.Length; i++)
        {
            if (i > 0) stack.Children.Add(Xaml<Border>("Border Height='1' Background='{ThemeResource DividerStrokeColorDefaultBrush}'"));
            stack.Children.Add(rows[i]);
        }
        card.Child = stack;
        return card;
    }

    public static Button Button(string text, Action click, bool accent = false)
    {
        var b = new Button { Content = text };
        if (accent) b.Style = Style("AccentButtonStyle");
        b.Click += (_, _) => click();
        return b;
    }

    /// A Segoe Fluent glyph button with a tool tip.
    public static Button IconButton(string glyph, string tip, Action click)
    {
        var b = new Button { Content = new FontIcon { Glyph = glyph, FontSize = 16 }, Padding = new Thickness(9, 7, 9, 7), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };
        ToolTipService.SetToolTip(b, tip);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(b, tip);
        b.Click += (_, _) => click();
        return b;
    }

    public const string Copy = "", Show = "", Hide = "", Open = "", Save = "", Delete = "", Edit = "", More = "", Add = "", Lock = "", Close = "", Refresh = "", Back = "", History = "";

    /// A symbol of the Android app (Material Symbols) as an icon element; the drawable name is a file name there.
    public static PathIcon Symbol(string drawable, double size, Color? color = null)
    {
        // PathIcon draws the geometry at its own size, so the 960-unit vectors are scaled down to the icon's size.
        var geometry = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), IconData.Paths.GetValueOrDefault(drawable) ?? IconData.Paths["key"]);
        geometry.Transform = new ScaleTransform { ScaleX = size / 960, ScaleY = size / 960 };
        var icon = new PathIcon { Data = geometry, Width = size, Height = size };
        if (color != null) icon.Foreground = new SolidColorBrush(color.Value);
        return icon;
    }

    public static string Drawable(IconRef r) => r.Own is { } o && IconData.Own.FirstOrDefault(x => x.Name == o).Drawable is { } d ? d : IconData.Standard[Math.Clamp(r.Id, 0, IconData.Standard.Length - 1)];

    static readonly Dictionary<string, BitmapImage> Pictures = [];

    /// The icon in a round tonal badge; a picture added by the user is shown as it is.
    public static UIElement Badge(IconRef icon, double size, Tint tint)
    {
        var round = new Border { Width = size, Height = size, CornerRadius = new CornerRadius(size / 2), Background = new SolidColorBrush(tint.Container) };
        var own = icon.Own != null && IconData.Own.Any(x => x.Name == icon.Own);
        if (icon.Custom != null && !own && AppModel.I.Db?.Icon(icon.Custom) is { } png)
        {
            var image = new Image { Width = size * 0.6, Height = size * 0.6, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            round.Child = image;
            Load(icon.Custom, png, image);
        }
        else
        {
            var s = Symbol(Drawable(icon), size * 0.55, tint.Icon);
            s.HorizontalAlignment = HorizontalAlignment.Center;
            s.VerticalAlignment = VerticalAlignment.Center;
            round.Child = s;
        }
        return round;
    }

    static async void Load(string key, byte[] png, Image target)
    {
        try
        {
            if (!Pictures.TryGetValue(key, out var bmp))
            {
                bmp = new BitmapImage();
                using var ms = new InMemoryRandomAccessStream();
                await ms.WriteAsync(System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions.AsBuffer(png));
                ms.Seek(0);
                await bmp.SetSourceAsync(ms);
                Pictures[key] = bmp;
            }
            target.Source = bmp;
        }
        catch { }
    }

    public static string Date(long seconds) => DateTimeOffset.FromUnixTimeSeconds(seconds).ToLocalTime().ToString("g");

    /// Shows a question or a form in a dialog; true when the primary button was pressed.
    public static async Task<bool> Ask(string title, object? content, string primary, string? close = null, bool accent = true)
    {
        var d = new ContentDialog
        {
            XamlRoot = MainWindow.Current!.Content.XamlRoot,
            Title = title,
            Content = content,
            PrimaryButtonText = primary,
            CloseButtonText = close ?? L.T("cancel"),
            DefaultButton = accent ? ContentDialogButton.Primary : ContentDialogButton.Close,
        };
        return await d.ShowAsync() == ContentDialogResult.Primary;
    }

    /// A page that scrolls down only: the cards take the width of the window.
    public static ScrollViewer Scroll(UIElement content) => new() { Content = content, HorizontalScrollMode = ScrollMode.Disabled, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };

    public static TextBlock Text(string text, bool wrap = true) => new() { Text = text, TextWrapping = wrap ? TextWrapping.Wrap : TextWrapping.NoWrap };

    /// Strength of a password as a bar and in bits; KeePass counts 128 bits and more as very strong.
    public static StackPanel Quality(string password)
    {
        var bits = (int)uniffi.kipass_core.KipassCoreMethods.PasswordQuality(password);
        var (word, brush) = bits < 40 ? ("weak", "SystemFillColorCriticalBrush") : bits < 80 ? ("medium", "SystemFillColorCautionBrush") : ("strong", "SystemFillColorSuccessBrush");
        var bar = Xaml<ProgressBar>($"ProgressBar Minimum='0' Maximum='128' Foreground='{{ThemeResource {brush}}}'");
        bar.Value = Math.Min(bits, 128);
        return new StackPanel { Spacing = 4, Children = { bar, Hint(L.T("quality", L.T(word), bits)) } };
    }
}
