//! Interface texts in English (the default), Russian or French, chosen by the system language.
//! KeePass texts come from KeePass 2.62 (GPL-2.0-or-later): English from its source (`data/en.tsv`),
//! Russian and French from its official translations (`data/ru.tsv`, `data/fr.tsv`).
//! KiPass's own texts are in `data/app.tsv`: English, Russian, French.

use gtk4::glib;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    En,
    Ru,
    Fr,
}

/// Russian or French when the system language is one of them, English otherwise.
pub fn lang() -> Lang {
    static L: OnceLock<Lang> = OnceLock::new();
    *L.get_or_init(|| {
        let first = glib::language_names().first().map(|s| s.to_string()).unwrap_or_default();
        if first.starts_with("ru") {
            Lang::Ru
        } else if first.starts_with("fr") {
            Lang::Fr
        } else {
            Lang::En
        }
    })
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\")
}

fn parse(text: &'static str) -> HashMap<&'static str, String> {
    text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k, unescape(v))).collect()
}

fn keepass(l: Lang) -> &'static HashMap<&'static str, String> {
    static EN: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    static RU: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    static FR: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    match l {
        Lang::En => EN.get_or_init(|| parse(include_str!("../data/en.tsv"))),
        Lang::Ru => RU.get_or_init(|| parse(include_str!("../data/ru.tsv"))),
        Lang::Fr => FR.get_or_init(|| parse(include_str!("../data/fr.tsv"))),
    }
}

/// KiPass's own texts: English -> (Russian, French).
fn app() -> &'static HashMap<String, (String, String)> {
    static T: OnceLock<HashMap<String, (String, String)>> = OnceLock::new();
    T.get_or_init(|| {
        include_str!("../data/app.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((unescape(c.next()?), (unescape(c.next()?), unescape(c.next()?))))
            })
            .collect()
    })
}

/// A KiPass text, written in English in the code, in the interface language.
pub fn tr(en: &'static str) -> &'static str {
    let found = match lang() {
        Lang::En => None,
        Lang::Ru => app().get(en).map(|v| &v.0),
        Lang::Fr => app().get(en).map(|v| &v.1),
    };
    found.filter(|s| !s.is_empty()).map_or(en, |s| s.as_str())
}

/// Like `tr` for a message built at run time (errors from the kdbx library): an exact match,
/// or a table entry with one `{}` whose text around it matches.
pub fn tr_msg(msg: &str) -> String {
    tr_msg_in(lang(), msg)
}

fn tr_msg_in(lang: Lang, msg: &str) -> String {
    let pick = |v: &(String, String)| if lang == Lang::Ru { v.0.clone() } else { v.1.clone() };
    if lang == Lang::En {
        return msg.to_string();
    }
    if let Some(v) = app().get(msg) {
        return pick(v);
    }
    for (en, v) in app() {
        if let Some((pre, post)) = en.split_once("{}") {
            if let Some(arg) = msg.strip_prefix(pre).and_then(|r| r.strip_suffix(post)) {
                return pick(v).replacen("{}", arg, 1);
            }
        }
    }
    msg.to_string()
}

/// Text for a key like `KPRes.Title`, with `&` mnemonic markers still in place.
pub fn raw(key: &str) -> Option<&'static str> {
    let ok = |s: &&String| !s.is_empty() && *s != "<>" && *s != "<DYN>";
    keepass(lang()).get(key).filter(ok).or_else(|| keepass(Lang::En).get(key).filter(ok)).map(|s| s.as_str())
}

/// Text without mnemonic markers.
pub fn plain(key: &str, fallback: &str) -> String {
    strip(raw(key).unwrap_or(fallback))
}

/// Text for a menu or button: KeePass `&x` becomes GTK `_x`.
pub fn mnemonic(key: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut it = raw(key).unwrap_or(fallback).chars().peekable();
    while let Some(c) = it.next() {
        match (c, it.peek()) {
            ('&', Some('&')) => {
                out.push('&');
                it.next();
            }
            ('&', _) => out.push('_'),
            ('_', _) => out.push_str("__"),
            _ => out.push(c),
        }
    }
    out
}

pub fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '&' {
            if let Some('&') = it.peek() {
                out.push('&');
                it.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Menu texts that the Russian translation leaves to the program (it builds them at run time).
pub fn menu_fallback(name: &str) -> &'static str {
    match name {
        "m_menuFileNewAgents" => tr("Create agents' data&base..."),
        "m_menuEntryCopyPassword" => tr("Copy &Password"),
        "m_menuEntryEdit" => tr("&Edit/View Entry..."),
        "m_menuEntryEditQuick" => tr("&Quick Edit"),
        "m_menuEntryDuplicate" => tr("D&uplicate Entry..."),
        "m_menuEntryDelete" => tr("&Delete Entry"),
        "m_menuEntryMoveToTop" => tr("Move Entry to &Top"),
        "m_menuEntryMoveOneUp" => tr("Move Entry One &Up"),
        "m_menuEntryMoveOneDown" => tr("Move Entry One &Down"),
        "m_menuEntryMoveToBottom" => tr("Move Entry to &Bottom"),
        "m_menuEntryClipCopy" => tr("&Copy Entry (Encrypted)"),
        "m_menuEntryClipCopyPlain" => tr("Copy Entry (&Unencrypted)"),
        "m_menuEntryClipPaste" => tr("&Paste Entry"),
        "m_menuEntryPrint" => tr("&Print Entry..."),
        "m_menuEntryExport" => tr("&Export Entry..."),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// String literals in the program sources, with the text just before each one.
    fn literals() -> Vec<(String, String)> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut out = Vec::new();
        for f in std::fs::read_dir(dir).unwrap() {
            let src = std::fs::read_to_string(f.unwrap().path()).unwrap();
            let src = src.split("#[cfg(test)]").next().unwrap().to_string();
            let b = src.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'"' && (i == 0 || b[i - 1] != b'\\' && b[i - 1] != b'\'') {
                    let start = i + 1;
                    let mut j = start;
                    while j < b.len() && b[j] != b'"' {
                        j += if b[j] == b'\\' { 2 } else { 1 };
                    }
                    let lit = src[start..j].replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\");
                    out.push((src[i.saturating_sub(4)..i].to_string(), lit));
                    i = j + 1;
                } else {
                    i += 1;
                }
            }
        }
        out
    }

    #[test]
    fn every_own_text_is_translated() {
        let mut n = 0;
        for (before, lit) in literals() {
            let b = before.as_bytes();
            let is_tr = before.ends_with("tr(") && (b.len() < 4 || !(b[0].is_ascii_alphanumeric() || b[0] == b'_'));
            if is_tr {
                n += 1;
                let v = app().get(&lit).unwrap_or_else(|| panic!("no translation for {lit:?} in data/app.tsv"));
                assert!(!v.0.is_empty() && !v.1.is_empty(), "empty translation for {lit:?}");
            }
        }
        assert!(n > 100, "found only {n} tr() calls");
    }

    #[test]
    fn every_keepass_key_has_english_text() {
        let mut missing = Vec::new();
        for (_, lit) in literals() {
            let Some((head, rest)) = lit.split_once('.') else { continue };
            let is_key = head == "KPRes" || head == "KLRes" || (head.ends_with("Form") && head.chars().all(|c| c.is_ascii_alphabetic()));
            // Keys that no KeePass translation has either fall back to an own English text.
            if is_key && !rest.is_empty() && keepass(Lang::Ru).contains_key(lit.as_str()) {
                if !keepass(Lang::En).contains_key(lit.as_str()) {
                    missing.push(lit);
                }
            }
        }
        assert!(missing.is_empty(), "missing in data/en.tsv: {missing:?}");
    }

    #[test]
    fn library_messages_are_translated_with_their_argument() {
        assert_eq!(tr_msg_in(Lang::Ru, "Unknown or unsupported command “{FOO}”."), "Неизвестная или неподдерживаемая команда «{FOO}».");
        assert_eq!(tr_msg_in(Lang::Fr, "Entry not found."), "Entrée introuvable.");
        assert_eq!(tr_msg_in(Lang::En, "Entry not found."), "Entry not found.");
        assert_eq!(tr_msg_in(Lang::Ru, "something else"), "something else");
    }
}
