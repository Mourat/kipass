//! Russian texts taken from the official KeePass 2.62 Russian translation
//! (`data/ru.tsv`, generated from Russian.lngx; GPL-2.0-or-later).

use std::{collections::HashMap, sync::OnceLock};

fn table() -> &'static HashMap<&'static str, String> {
    static T: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    T.get_or_init(|| {
        include_str!("../data/ru.tsv")
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(k, v)| (k, v.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\")))
            .collect()
    })
}

/// Text for a key like `KPRes.Title`, with `&` mnemonic markers still in place.
pub fn raw(key: &str) -> Option<&'static str> {
    table().get(key).map(|s| s.as_str()).filter(|s| !s.is_empty() && *s != "<>")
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
        "m_menuEntryCopyPassword" => "Копировать &пароль",
        "m_menuEntryEdit" => "&Изменить/Просмотреть запись...",
        "m_menuEntryEditQuick" => "Б&ыстрое изменение",
        "m_menuEntryDuplicate" => "&Дублировать запись...",
        "m_menuEntryDelete" => "&Удалить запись",
        "m_menuEntryMoveToTop" => "Переместить запись в &начало",
        "m_menuEntryMoveOneUp" => "Переместить запись на одну позицию &вверх",
        "m_menuEntryMoveOneDown" => "Переместить запись на одну позицию в&низ",
        "m_menuEntryMoveToBottom" => "Переместить запись в &конец",
        "m_menuEntryClipCopy" => "&Копировать запись (с шифрованием)",
        "m_menuEntryClipCopyPlain" => "Копировать запись (&без шифрования)",
        "m_menuEntryClipPaste" => "&Вставить запись",
        "m_menuEntryPrint" => "Пе&чать записи...",
        "m_menuEntryExport" => "&Экспорт записи...",
        _ => "",
    }
}
