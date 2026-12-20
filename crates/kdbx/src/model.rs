//! Typed, read-only views of the XML tree for the user interface.

use crate::xml::Element;
use crate::{b64_decode, Database};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub key: String,
    pub value: String,
    pub protected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub uuid: String,
    pub icon_id: u32,
    pub custom_icon: Option<String>,
    pub fg_color: String,
    pub bg_color: String,
    pub override_url: String,
    pub tags: Vec<String>,
    pub fields: Vec<Field>,
    /// Attachment names.
    pub attachments: Vec<String>,
    pub history_count: usize,
    pub created: Option<i64>,
    pub modified: Option<i64>,
    pub accessed: Option<i64>,
    pub expires: bool,
    pub expiry: Option<i64>,
    pub autotype_enabled: bool,
    /// The entry's own auto-type sequence; empty = inherit from the group.
    pub autotype_sequence: String,
    /// KeePass window associations: (window title pattern, sequence or empty).
    pub autotype_windows: Vec<(String, String)>,
}

impl Entry {
    pub fn field(&self, key: &str) -> &str {
        self.fields.iter().find(|f| f.key == key).map_or("", |f| f.value.as_str())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub uuid: String,
    pub name: String,
    pub notes: String,
    pub icon_id: u32,
    pub custom_icon: Option<String>,
    pub expanded: bool,
    pub groups: Vec<Group>,
    pub entries: Vec<Entry>,
}

/// Seconds since 1970-01-01 UTC from either KDBX time format: ISO 8601
/// (`2024-05-01T10:20:30Z`, KDBX 3) or base64 seconds since year 1 (KDBX 4).
pub fn parse_time(s: &str) -> Option<i64> {
    const YEAR1_TO_1970: i64 = 62_135_596_800;
    let s = s.trim();
    if s.contains('T') {
        let (d, t) = s.split_once('T')?;
        let mut dp = d.split('-');
        let (y, m, day): (i64, i64, i64) = (dp.next()?.parse().ok()?, dp.next()?.parse().ok()?, dp.next()?.parse().ok()?);
        let t = t.trim_end_matches('Z');
        let t = t.split(['.', '+']).next()?;
        let mut tp = t.split(':');
        let (hh, mm, ss): (i64, i64, i64) = (tp.next()?.parse().ok()?, tp.next()?.parse().ok()?, tp.next()?.parse().ok()?);
        // days from civil date (Howard Hinnant's algorithm)
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
    } else {
        let b: [u8; 8] = b64_decode(s)?.try_into().ok()?;
        Some(i64::from_le_bytes(b) - YEAR1_TO_1970)
    }
}

fn icon(e: &Element) -> u32 {
    e.child_text("IconID").parse().unwrap_or(0)
}

fn custom_icon(e: &Element) -> Option<String> {
    Some(e.child_text("CustomIconUUID").to_string()).filter(|s| !s.is_empty())
}

pub(crate) fn entry_from(e: &Element) -> Entry {
    let times = e.child("Times");
    let t = |n: &str| times.and_then(|t| parse_time(t.child_text(n)));
    Entry {
        uuid: e.child_text("UUID").into(),
        icon_id: icon(e),
        custom_icon: custom_icon(e),
        fg_color: e.child_text("ForegroundColor").into(),
        bg_color: e.child_text("BackgroundColor").into(),
        override_url: e.child_text("OverrideURL").into(),
        tags: e.child_text("Tags").split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect(),
        fields: e
            .children_named("String")
            .map(|s| {
                let v = s.child("Value");
                Field {
                    key: s.child_text("Key").into(),
                    value: v.map(|v| v.text.clone()).unwrap_or_default(),
                    protected: v.and_then(|v| v.attr("Protected")) == Some("True"),
                }
            })
            .collect(),
        attachments: e.children_named("Binary").map(|b| b.child_text("Key").to_string()).collect(),
        history_count: e.child("History").map_or(0, |h| h.children_named("Entry").count()),
        created: t("CreationTime"),
        modified: t("LastModificationTime"),
        accessed: t("LastAccessTime"),
        expires: times.is_some_and(|t| t.child_text("Expires") == "True"),
        expiry: t("ExpiryTime"),
        autotype_enabled: e.child("AutoType").is_none_or(|a| a.child_text("Enabled") != "False"),
        autotype_sequence: e.child("AutoType").map_or(String::new(), |a| a.child_text("DefaultSequence").to_string()),
        autotype_windows: e.child("AutoType").map_or(vec![], |a| a.children_named("Association").map(|x| (x.child_text("Window").to_string(), x.child_text("KeystrokeSequence").to_string())).collect()),
    }
}

fn group_from(e: &Element) -> Group {
    Group {
        uuid: e.child_text("UUID").into(),
        name: e.child_text("Name").into(),
        notes: e.child_text("Notes").into(),
        icon_id: icon(e),
        custom_icon: custom_icon(e),
        expanded: e.child_text("IsExpanded") != "False",
        groups: e.children_named("Group").map(group_from).collect(),
        entries: e.children_named("Entry").map(entry_from).collect(),
    }
}

impl Database {
    pub fn root_group(&self) -> Option<Group> {
        self.xml.child("Root")?.child("Group").map(group_from)
    }

    pub fn name(&self) -> &str {
        self.xml.child("Meta").map_or("", |m| m.child_text("DatabaseName"))
    }

    /// PNG data of a custom icon, by its base64 UUID.
    pub fn custom_icon_png(&self, uuid: &str) -> Option<Vec<u8>> {
        let icons = self.xml.child("Meta")?.child("CustomIcons")?;
        let icon = icons.children_named("Icon").find(|i| i.child_text("UUID") == uuid)?;
        b64_decode(icon.child_text("Data"))
    }

    /// Name of a custom icon, by its base64 UUID (the KiPass set is stored as `kipass:<symbol>`).
    pub fn custom_icon_name(&self, uuid: &str) -> Option<String> {
        let icons = self.xml.child("Meta")?.child("CustomIcons")?;
        let icon = icons.children_named("Icon").find(|i| i.child_text("UUID") == uuid)?;
        Some(icon.child_text("Name").to_string()).filter(|n| !n.is_empty())
    }

    /// UUID of the recycle bin group, if the database has one.
    pub fn recycle_bin(&self) -> Option<&str> {
        let m = self.xml.child("Meta")?;
        (m.child_text("RecycleBinEnabled") != "False").then(|| m.child_text("RecycleBinUUID")).filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::parse_time;

    #[test]
    fn both_time_formats() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_time("2000-03-01T12:00:01Z"), Some(951_912_001));
        // 63_000_000_000 s since year 1 as little-endian int64, base64
        let secs: i64 = 63_000_000_000;
        let b = crate::b64_encode(&secs.to_le_bytes());
        assert_eq!(parse_time(&b), Some(secs - 62_135_596_800));
    }
}
