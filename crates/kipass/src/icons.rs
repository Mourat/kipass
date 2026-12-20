//! Entry and group icons: Material Symbols (Apache-2.0, `data/symbols.tsv`, made from the Android
//! app's drawables by `tools/gen-symbols.py`) in a round coloured badge. The icon number stored in
//! the database is the same as ever; only the picture differs from KeePass's own icons.

use gtk4::{cairo, gdk, gio, glib, prelude::*};
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

struct Symbols {
    /// Drawable names of the 69 standard KeePass icons, in order.
    standard: Vec<&'static str>,
    /// The KiPass set (custom icons named `kipass:<name>`): name to drawable.
    own: HashMap<&'static str, &'static str>,
    /// Names of the KiPass set in file order.
    order: Vec<&'static str>,
    paths: HashMap<&'static str, &'static str>,
}

fn symbols() -> &'static Symbols {
    static S: OnceLock<Symbols> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = Symbols { standard: vec![], own: HashMap::new(), order: vec![], paths: HashMap::new() };
        for line in include_str!("../data/symbols.tsv").lines() {
            let c: Vec<&str> = line.split('\t').collect();
            match c.as_slice() {
                ["S", names] => s.standard = names.split(',').collect(),
                ["O", name, drawable] => {
                    s.own.insert(name, drawable);
                    s.order.push(name);
                }
                ["P", drawable, path] => {
                    s.paths.insert(drawable, path);
                }
                _ => {}
            }
        }
        s
    })
}

/// The colour of a badge.
#[derive(Clone, Copy)]
pub enum Tint<'a> {
    /// One of eight colours picked by the name, the same one as in the Android app.
    Name(&'a str),
    /// Neutral, for the choices in the icon picker.
    Gray,
    /// The blue of the Android app, for the icon button of an edit window.
    Accent,
}

// (badge, symbol) as 0xRRGGBB, from the Android app's theme.
const LIGHT: [(u32, u32); 8] = [(0xFFCBC5, 0x87201B), (0xFFCE9F, 0x693C00), (0xEED768, 0x524700), (0x9FE8A5, 0x00531F), (0x75E8F3, 0x004F55), (0xBED9FF, 0x00497F), (0xDFD0FF, 0x522CA2), (0xFFC7E6, 0x7F1B65)];
const DARK: [(u32, u32); 8] = [(0x8D3129, 0xFFE2DE), (0x764400, 0xFFE3CB), (0x5C5000, 0xF9E99D), (0x005D24, 0xC6F4C6), (0x005960, 0xB3F3FA), (0x00528E, 0xDCE9FF), (0x5A3E9C, 0xEEE4FF), (0x84306A, 0xFFE0EF)];
const GRAY: [(u32, u32); 2] = [(0xE6E6E6, 0x3C4043), (0x3A3A3A, 0xEAEAEA)];

/// Java's `String.hashCode` modulo the number of colours, so a name has the colour it has on Android.
fn tint_index(name: &str) -> usize {
    name.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)).rem_euclid(8) as usize
}

fn dark() -> bool {
    let Some(s) = gtk4::Settings::default() else { return false };
    // GTK 4.20 and later tell the system colour scheme (2 = dark); older ones only know the theme.
    if s.find_property("gtk-interface-color-scheme").is_some() {
        return s.property_value("gtk-interface-color-scheme").get::<i32>().is_ok_and(|v| v == 2) || s.is_gtk_application_prefer_dark_theme();
    }
    s.is_gtk_application_prefer_dark_theme() || s.gtk_theme_name().is_some_and(|n| n.to_lowercase().contains("dark"))
}

thread_local! {
    static CACHE: RefCell<HashMap<String, gdk::Texture>> = RefCell::new(HashMap::new());
}

/// Icon number as stored in the database (0..=68), or the name of a symbol of the KiPass set, in a badge.
pub fn badge(id: u32, own: Option<&str>, tint: Tint) -> gio::Icon {
    let s = symbols();
    let drawable = own.and_then(|n| s.own.get(n)).or_else(|| s.standard.get(id as usize)).or_else(|| s.standard.first()).copied().unwrap_or("key");
    let dark = dark();
    let (bg, fg) = match tint {
        Tint::Name(n) => [LIGHT, DARK][dark as usize][tint_index(n)],
        Tint::Accent => [LIGHT, DARK][dark as usize][5],
        Tint::Gray => GRAY[dark as usize],
    };
    let key = format!("{drawable}/{bg:x}/{dark}");
    let texture = CACHE.with(|c| {
        if let Some(t) = c.borrow().get(&key) {
            return Some(t.clone());
        }
        let t = render(s.paths.get(drawable)?, Some(bg), fg, 64, 0.62)?;
        c.borrow_mut().insert(key, t.clone());
        Some(t)
    });
    texture.expect("built-in symbol").upcast()
}

/// Custom icon stored inside the database (PNG).
pub fn from_png(png: Vec<u8>) -> Option<gio::Icon> {
    gdk::Texture::from_bytes(&glib::Bytes::from_owned(png)).ok().map(|t| t.upcast())
}

/// Name of a symbol of the KiPass set from the name of a custom icon.
pub fn own_name(custom_icon_name: &str) -> Option<&str> {
    custom_icon_name.strip_prefix("kipass:")
}

/// Names of the KiPass set in file order.
pub fn own_names() -> &'static [&'static str] {
    &symbols().order
}

/// PNG picture (64 px, dark grey symbol without a badge, like the Android app's) of a symbol of the KiPass set, the one KeePass shows.
pub fn own_png(name: &str) -> Option<Vec<u8>> {
    let s = symbols();
    render(s.paths.get(s.own.get(name)?)?, None, 0x3C4043, 64, 0.875).map(|t| t.save_to_png_bytes().to_vec())
}

enum Tok {
    Cmd(char),
    Num(f64),
}

fn tokens(d: &str) -> Vec<Tok> {
    let b = d.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() {
            out.push(Tok::Cmd(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' || c == '.' {
            let start = i;
            i += 1;
            let mut dot = c == '.';
            while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && !dot)) {
                dot |= b[i] == b'.';
                i += 1;
            }
            out.push(Tok::Num(d[start..i].parse().unwrap_or(0.0)));
        } else {
            i += 1;
        }
    }
    out
}

/// Adds the path (960 units wide, only M, L, Q and Z) to the context, scaled by `k` and moved by `off`.
fn draw_path(cr: &cairo::Context, path: &str, k: f64, off: f64) {
    let (mut cmd, mut nums, mut cur, mut start) = (' ', Vec::<f64>::new(), (0.0, 0.0), (0.0, 0.0));
    for t in tokens(path) {
        match t {
            Tok::Cmd(c) => {
                cmd = c;
                if c == 'Z' {
                    cr.close_path();
                    cur = start;
                }
            }
            Tok::Num(n) => {
                nums.push(n);
                let p = |x: f64, y: f64| (off + x * k, off + y * k);
                match (cmd, nums.len()) {
                    ('M', 2) => {
                        cur = p(nums[0], nums[1]);
                        start = cur;
                        cr.move_to(cur.0, cur.1);
                        nums.clear();
                    }
                    ('L', 2) => {
                        cur = p(nums[0], nums[1]);
                        cr.line_to(cur.0, cur.1);
                        nums.clear();
                    }
                    ('Q', 4) => {
                        let (q, e) = (p(nums[0], nums[1]), p(nums[2], nums[3]));
                        // Cairo has cubic curves only.
                        cr.curve_to(cur.0 + 2.0 / 3.0 * (q.0 - cur.0), cur.1 + 2.0 / 3.0 * (q.1 - cur.1), e.0 + 2.0 / 3.0 * (q.0 - e.0), e.1 + 2.0 / 3.0 * (q.1 - e.1), e.0, e.1);
                        cur = e;
                        nums.clear();
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Draws the path (960 units wide, only M, L, Q and Z) of `px` pixels, `scale` of the width, on a round badge if `bg` is set.
fn render(path: &str, bg: Option<u32>, fg: u32, px: i32, scale: f64) -> Option<gdk::Texture> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, px, px).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        let rgb = |c: u32| ((c >> 16 & 255) as f64 / 255.0, (c >> 8 & 255) as f64 / 255.0, (c & 255) as f64 / 255.0);
        if let Some(bg) = bg {
            let half = px as f64 / 2.0;
            let (r, g, b) = rgb(bg);
            cr.set_source_rgb(r, g, b);
            cr.arc(half, half, half, 0.0, std::f64::consts::TAU);
            cr.fill().ok()?;
        }
        let k = px as f64 * scale / 960.0;
        draw_path(&cr, path, k, (px as f64 - 960.0 * k) / 2.0);
        let (r, g, b) = rgb(fg);
        cr.set_source_rgb(r, g, b);
        cr.fill().ok()?;
    }
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.take_data().ok()?;
    Some(gdk::MemoryTexture::new(px, px, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from(&data[..]), stride).upcast())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_standard_icon_has_a_path_that_ends_closed() {
        let s = symbols();
        assert_eq!(s.standard.len(), 69);
        for d in s.standard.iter().chain(s.own.values()) {
            let p = s.paths.get(d).unwrap_or_else(|| panic!("no path for {d}"));
            assert!(p.starts_with('M') && p.ends_with('Z'), "{d}");
            assert!(tokens(p).iter().all(|t| !matches!(t, Tok::Cmd(c) if !"MLQZ".contains(*c))), "{d}");
        }
    }

    #[test]
    fn every_symbol_of_the_set_has_a_png() {
        assert!(!own_names().is_empty());
        for n in own_names() {
            assert!(own_png(n).is_some_and(|p| p.starts_with(b"\x89PNG")), "{n}");
        }
    }

    #[test]
    fn colours_follow_the_android_hash() {
        // "abc".hashCode() = 96354 = 8 * 12044 + 2
        assert_eq!(tint_index("abc"), 2);
        assert_eq!(tint_index(""), 0);
    }
}
