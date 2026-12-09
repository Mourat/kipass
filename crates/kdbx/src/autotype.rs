//! KeePass auto-type sequences: `{USERNAME}{TAB}{PASSWORD}{ENTER}` and friends,
//! turned into key presses (X11 keysyms) that the desktop then types.

use crate::xml::Element;
use crate::{Database, Entry};

pub const DEFAULT_SEQUENCE: &str = "{USERNAME}{TAB}{PASSWORD}{ENTER}";

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Press and release a key, holding the modifier keys (also keysyms) meanwhile.
    Key { keysym: u32, mods: Vec<u32> },
    /// Wait this many milliseconds.
    Delay(u32),
    /// From now on wait this many milliseconds between keys.
    KeyDelay(u32),
}

pub const SHIFT: u32 = 0xffe1;
pub const CTRL: u32 = 0xffe3;
pub const ALT: u32 = 0xffe9;
pub const SUPER: u32 = 0xffeb;
const TAB: u32 = 0xff09;
const ENTER: u32 = 0xff0d;

/// X11 keysym that produces this character.
pub fn char_keysym(c: char) -> u32 {
    match c {
        '\n' => ENTER,
        '\t' => TAB,
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32,
        _ => 0x0100_0000 + c as u32,
    }
}

fn named_key(name: &str) -> Option<u32> {
    let k = match name {
        "TAB" => TAB,
        "ENTER" => ENTER,
        "SPACE" => 0x20,
        "BS" | "BKSP" | "BACKSPACE" => 0xff08,
        "DEL" | "DELETE" => 0xffff,
        "INS" | "INSERT" => 0xff63,
        "HOME" => 0xff50,
        "END" => 0xff57,
        "PGUP" => 0xff55,
        "PGDN" => 0xff56,
        "UP" => 0xff52,
        "DOWN" => 0xff54,
        "LEFT" => 0xff51,
        "RIGHT" => 0xff53,
        "ESC" => 0xff1b,
        "WIN" | "LWIN" => SUPER,
        "RWIN" => 0xffec,
        "APPS" => 0xff67,
        "BREAK" => 0xff6b,
        "PRTSC" => 0xff61,
        "CAPSLOCK" => 0xffe5,
        "NUMLOCK" => 0xff7f,
        "SCROLLLOCK" => 0xff14,
        "ADD" => 0xffab,
        "SUBTRACT" => 0xffad,
        "MULTIPLY" => 0xffaa,
        "DIVIDE" => 0xffaf,
        "+" | "^" | "%" | "~" | "@" | "{" | "}" | "(" | ")" | "[" | "]" => name.chars().next()? as u32,
        _ => {
            if let Some(n) = name.strip_prefix("NUMPAD").and_then(|n| n.parse::<u32>().ok()).filter(|n| *n <= 9) {
                return Some(0xffb0 + n);
            }
            let n = name.strip_prefix('F')?.parse::<u32>().ok().filter(|n| (1..=16).contains(n))?;
            0xffbe + n - 1
        }
    };
    Some(k)
}

/// Value of a placeholder such as `USERNAME` or `S:Custom`; `None` if unknown.
fn placeholder(name: &str, e: &Entry, now: i64) -> Option<String> {
    if let Some(field) = name.get(..2).filter(|p| p.eq_ignore_ascii_case("S:")).map(|_| &name[2..]) {
        return Some(e.field(field).to_string());
    }
    let std = |k: &str| Some(e.field(k).to_string());
    match name.to_ascii_uppercase().as_str() {
        "TITLE" => std("Title"),
        "USERNAME" => std("UserName"),
        "PASSWORD" => std("Password"),
        "URL" => std("URL"),
        "NOTES" => std("Notes"),
        "TIMEOTP" | "TOTP" => crate::otp::Totp::from_entry(e).map(|t| t.code(now)),
        _ => None,
    }
}

/// Turn a sequence into key presses for entry `e`. Unknown or unsupported parts are an error,
/// so nothing unexpected is ever typed.
pub fn compile(seq: &str, e: &Entry, now: i64) -> Result<Vec<Action>, String> {
    let mut out = Vec::new();
    let mut mods: Vec<u32> = Vec::new();
    let mut chars = seq.chars().peekable();
    let push = |out: &mut Vec<Action>, mods: &mut Vec<u32>, keysym: u32| out.push(Action::Key { keysym, mods: std::mem::take(mods) });
    while let Some(c) = chars.next() {
        match c {
            '+' => mods.push(SHIFT),
            '^' => mods.push(CTRL),
            '%' => mods.push(ALT),
            '@' => mods.push(SUPER),
            '~' => push(&mut out, &mut mods, ENTER),
            '(' | ')' => return Err("Группы в скобках ( ) пока не поддерживаются.".into()),
            '{' => {
                let mut inner = String::new();
                // "{}}" and "{{}" are the braces themselves
                if let Some(&c2) = chars.peek() {
                    if c2 == '}' || c2 == '{' {
                        inner.push(c2);
                        chars.next();
                    }
                }
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => inner.push(c),
                        None => return Err(format!("Нет закрывающей скобки после «{{{inner}»")),
                    }
                }
                // "{S:Field name}" may contain spaces; other commands take an argument after a space or "=".
                let is_field = inner.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("S:"));
                let (name, arg) = match inner.split_once([' ', '=']) {
                    Some((n, a)) if !is_field => (n.to_string(), Some(a.trim().to_string())),
                    _ => (inner.clone(), None),
                };
                let upper = name.to_ascii_uppercase();
                if upper == "DELAY" {
                    let ms = arg.as_deref().and_then(|a| a.parse::<u32>().ok()).ok_or("{DELAY} ждёт число миллисекунд.")?;
                    out.push(if inner.contains('=') { Action::KeyDelay(ms) } else { Action::Delay(ms) });
                    continue;
                }
                if let Some(k) = named_key(&upper) {
                    let times = match arg {
                        Some(a) => a.parse::<u32>().map_err(|_| format!("«{{{inner}}}»: после имени клавиши нужно число повторов."))?,
                        None => 1,
                    };
                    let held = std::mem::take(&mut mods);
                    for _ in 0..times.min(100) {
                        out.push(Action::Key { keysym: k, mods: held.clone() });
                    }
                    continue;
                }
                if !mods.is_empty() {
                    return Err(format!("Клавиши-модификаторы перед «{{{inner}}}» не поддерживаются."));
                }
                let value = placeholder(&inner, e, now).ok_or_else(|| format!("Неизвестная или неподдерживаемая команда «{{{inner}}}»."))?;
                out.extend(value.chars().map(|c| Action::Key { keysym: char_keysym(c), mods: vec![] }));
            }
            c => push(&mut out, &mut mods, char_keysym(c)),
        }
    }
    if !mods.is_empty() {
        return Err("Последовательность заканчивается клавишей-модификатором (+ ^ % @).".into());
    }
    Ok(out)
}

/// Group path (root first) to the entry, or `None` if it is not found.
fn group_path<'a>(g: &'a Element, uuid: &str, path: &mut Vec<&'a Element>) -> bool {
    path.push(g);
    if g.children_named("Entry").any(|e| e.child_text("UUID") == uuid) {
        return true;
    }
    for s in g.children_named("Group") {
        if group_path(s, uuid, path) {
            return true;
        }
    }
    path.pop();
    false
}

/// KeePass window pattern: `*` and `?` wildcards, or `//regex//`; case does not matter.
pub fn window_matches(pattern: &str, title: &str) -> bool {
    let p = pattern.trim();
    let re = if p.len() > 4 && p.starts_with("//") && p.ends_with("//") {
        p[2..p.len() - 2].to_string()
    } else {
        let mut r = String::from("^");
        for c in p.chars() {
            match c {
                '*' => r.push_str(".*"),
                '?' => r.push('.'),
                c => r.push_str(&regex::escape(&c.to_string())),
            }
        }
        r.push('$');
        r
    };
    !p.is_empty() && regex::RegexBuilder::new(&re).case_insensitive(true).build().is_ok_and(|r| r.is_match(title))
}

fn collect<'a>(g: &'a crate::Group, skip: Option<&str>, out: &mut Vec<&'a crate::Group>) {
    if Some(g.uuid.as_str()) == skip {
        return;
    }
    out.push(g);
    g.groups.iter().for_each(|s| collect(s, skip, out));
}

impl Database {
    /// Entries for auto-typing into a window with this title, with the sequence to use:
    /// a matching window association, or an entry title found inside the window title (as KeePass does).
    /// The recycle bin and entries or groups with auto-type off are left out.
    /// With no window title, every entry that may be auto-typed is returned.
    pub fn autotype_matches(&self, window_title: Option<&str>) -> Vec<(Entry, String)> {
        let Some(root) = self.root_group() else { return vec![] };
        let mut groups = Vec::new();
        collect(&root, self.recycle_bin(), &mut groups);
        let title = window_title.unwrap_or("").to_lowercase();
        let mut out = Vec::new();
        for g in groups {
            for e in &g.entries {
                let Ok(default) = self.autotype_sequence(e) else { continue };
                let Some(window_title) = window_title else {
                    out.push((e.clone(), default));
                    continue;
                };
                let assoc = e.autotype_windows.iter().find(|(w, _)| window_matches(w, window_title));
                let seq = match assoc {
                    Some((_, s)) if !s.trim().is_empty() => s.clone(),
                    Some(_) => default,
                    None => {
                        let t = e.field("Title").trim().to_lowercase();
                        if t.is_empty() || !title.contains(&t) {
                            continue;
                        }
                        default
                    }
                };
                out.push((e.clone(), seq));
            }
        }
        out
    }


    /// The sequence auto-type uses for this entry (its own, else inherited from its groups,
    /// else the default), or an error text when auto-type is turned off for it.
    pub fn autotype_sequence(&self, e: &Entry) -> Result<String, String> {
        if !e.autotype_enabled {
            return Err("Автонабор выключен в этой записи (Правка записи → Автонабор).".into());
        }
        let root = self.xml.child("Root").and_then(|r| r.child("Group")).ok_or("В базе нет корневой группы.")?;
        let mut path = Vec::new();
        if !group_path(root, &e.uuid, &mut path) {
            return Err("Запись не найдена.".into());
        }
        let mut seq = DEFAULT_SEQUENCE.to_string();
        for g in &path {
            if g.child_text("EnableAutoType").eq_ignore_ascii_case("false") {
                return Err(format!("Автонабор выключен для группы «{}».", g.child_text("Name")));
            }
            if !g.child_text("DefaultAutoTypeSequence").trim().is_empty() {
                seq = g.child_text("DefaultAutoTypeSequence").to_string();
            }
        }
        if !e.autotype_sequence.trim().is_empty() {
            seq = e.autotype_sequence.clone();
        }
        Ok(seq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

    fn entry() -> Entry {
        let f = |k: &str, v: &str| Field { key: k.into(), value: v.into(), protected: false };
        Entry { fields: vec![f("UserName", "Bob"), f("Password", "p@ss Ф"), f("PIN", "12")], autotype_enabled: true, ..Default::default() }
    }

    fn keys(a: &[Action]) -> Vec<u32> {
        a.iter().filter_map(|a| if let Action::Key { keysym, .. } = a { Some(*keysym) } else { None }).collect()
    }

    #[test]
    fn default_sequence() {
        let a = compile(DEFAULT_SEQUENCE, &entry(), 0).unwrap();
        let mut want: Vec<u32> = "Bob".chars().map(char_keysym).collect();
        want.push(TAB);
        want.extend("p@ss Ф".chars().map(char_keysym));
        want.push(ENTER);
        assert_eq!(keys(&a), want);
        assert_eq!(char_keysym('Ф'), 0x0100_0424);
        // Values are typed literally: "@" in the password is not the Win key.
        assert!(a.iter().all(|a| matches!(a, Action::Key { mods, .. } if mods.is_empty())));
    }

    #[test]
    fn keys_modifiers_delays_and_fields() {
        let a = compile("{S:PIN}{TAB 2}^a{DELAY 300}{DELAY=50}{{}{}}~{F5}", &entry(), 0).unwrap();
        assert_eq!(
            a,
            vec![
                Action::Key { keysym: '1' as u32, mods: vec![] },
                Action::Key { keysym: '2' as u32, mods: vec![] },
                Action::Key { keysym: TAB, mods: vec![] },
                Action::Key { keysym: TAB, mods: vec![] },
                Action::Key { keysym: 'a' as u32, mods: vec![CTRL] },
                Action::Delay(300),
                Action::KeyDelay(50),
                Action::Key { keysym: '{' as u32, mods: vec![] },
                Action::Key { keysym: '}' as u32, mods: vec![] },
                Action::Key { keysym: ENTER, mods: vec![] },
                Action::Key { keysym: 0xffc2, mods: vec![] },
            ]
        );
    }

    #[test]
    fn unknown_commands_are_refused() {
        for bad in ["{CLEARFIELD}", "{USERNAME", "(abc)", "abc^", "{TAB x}", "^{USERNAME}"] {
            assert!(compile(bad, &entry(), 0).is_err(), "{bad}");
        }
    }

    #[test]
    fn window_patterns() {
        assert!(window_matches("*Mail*", "Inbox - mail.example.com - Firefox"));
        assert!(window_matches("Bank?", "bank1"));
        assert!(!window_matches("Bank?", "bank12"));
        assert!(window_matches("//^Gi.+Lab//", "GitLab"));
        assert!(!window_matches("", "anything"));
        assert!(window_matches("a.b", "A.B") && !window_matches("a.b", "aXb"));
    }

    #[test]
    fn matches_by_title_and_association() {
        let mut db = Database::new(4, "AT");
        let root = db.root_group().unwrap().uuid;
        let add = |db: &mut Database, title: &str| {
            let mut e = db.new_entry();
            e.fields[0].value = title.into();
            db.add_entry(&root, &e, 0).unwrap()
        };
        add(&mut db, "GitHub");
        let gone = add(&mut db, "GitHub old");
        add(&mut db, "Bank");
        db.delete_entry(&gone, 1, "Recycle Bin").unwrap();
        // A KeePass association with its own sequence.
        let bank = db.root_group().unwrap().entries.iter().find(|e| e.field("Title") == "Bank").unwrap().uuid.clone();
        let el = crate::edit::find_entry_mut(db.xml.child_mut("Root").unwrap().child_mut("Group").unwrap(), &bank).unwrap();
        let mut a = Element::new("Association");
        a.children.push(Element::leaf("Window", "*Online Banking*"));
        a.children.push(Element::leaf("KeystrokeSequence", "{PASSWORD}{ENTER}"));
        el.child_mut("AutoType").unwrap().children.push(a);

        let m = db.autotype_matches(Some("Sign in to GitHub · GitHub — Mozilla Firefox"));
        assert_eq!(m.iter().map(|(e, _)| e.field("Title")).collect::<Vec<_>>(), ["GitHub"]); // not the one in the bin
        assert_eq!(m[0].1, DEFAULT_SEQUENCE);
        let m = db.autotype_matches(Some("My Online Banking - Chromium"));
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].1, "{PASSWORD}{ENTER}");
        assert!(db.autotype_matches(Some("Terminal")).is_empty());
        assert_eq!(db.autotype_matches(None).len(), 2);
    }

    #[test]
    fn sequence_is_inherited_from_groups() {
        let mut db = Database::new(4, "AT");
        let root = db.root_group().unwrap().uuid;
        let g = db.add_group(&root, "G", 48, "", 0).unwrap();
        let mut e = db.new_entry();
        let id = db.add_entry(&g, &e, 0).unwrap();
        e = db.root_group().unwrap().groups[0].entries.iter().find(|x| x.uuid == id).unwrap().clone();
        assert_eq!(db.autotype_sequence(&e).unwrap(), DEFAULT_SEQUENCE);
        let ge = crate::edit::find_group_mut(&mut db, &g);
        crate::edit::set_child(ge, "DefaultAutoTypeSequence", "{PASSWORD}{ENTER}");
        assert_eq!(db.autotype_sequence(&e).unwrap(), "{PASSWORD}{ENTER}");
        e.autotype_sequence = "{USERNAME}".into();
        assert_eq!(db.autotype_sequence(&e).unwrap(), "{USERNAME}");
        let ge = crate::edit::find_group_mut(&mut db, &g);
        crate::edit::set_child(ge, "EnableAutoType", "false");
        assert!(db.autotype_sequence(&e).is_err());
        e.autotype_enabled = false;
        assert!(db.autotype_sequence(&e).is_err());
    }
}
