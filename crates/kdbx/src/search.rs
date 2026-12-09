//! Search over entries, like KeePass "Find" and the quick-find box.

use crate::Entry;
use regex::Regex;

#[derive(Clone, Debug)]
pub struct Query {
    pub text: String,
    pub title: bool,
    pub user: bool,
    pub password: bool,
    pub url: bool,
    pub notes: bool,
    /// Custom string fields.
    pub other: bool,
    pub tags: bool,
    pub group_name: bool,
    pub case_sensitive: bool,
    pub regex: bool,
    pub exclude_expired: bool,
}

impl Default for Query {
    /// Quick-find defaults: everything except the password, case-insensitive.
    fn default() -> Self {
        Query { text: String::new(), title: true, user: true, password: false, url: true, notes: true, other: true, tags: true, group_name: false, case_sensitive: false, regex: false, exclude_expired: false }
    }
}

enum Pattern {
    Regex(Regex),
    /// All terms must be found (KeePass: space separated, "quoted phrases" allowed).
    Terms(Vec<String>),
}

pub struct Matcher {
    q: Query,
    pat: Pattern,
}

impl Matcher {
    pub fn new(q: &Query) -> Result<Matcher, String> {
        let pat = if q.regex {
            Pattern::Regex(regex::RegexBuilder::new(&q.text).case_insensitive(!q.case_sensitive).build().map_err(|e| e.to_string())?)
        } else {
            let fold = |s: &str| if q.case_sensitive { s.to_string() } else { s.to_lowercase() };
            Pattern::Terms(split_terms(&q.text).iter().map(|t| fold(t)).collect())
        };
        Ok(Matcher { q: q.clone(), pat })
    }

    pub fn matches(&self, e: &Entry, group_name: &str, now: i64) -> bool {
        let q = &self.q;
        if q.exclude_expired && e.expires && e.expiry.is_some_and(|t| t < now) {
            return false;
        }
        let mut hay: Vec<&str> = Vec::new();
        for f in &e.fields {
            let on = match f.key.as_str() {
                "Title" => q.title,
                "UserName" => q.user,
                "Password" => q.password,
                "URL" => q.url,
                "Notes" => q.notes,
                _ => q.other,
            };
            if on {
                hay.push(&f.value);
            }
        }
        let tags = e.tags.join(" ");
        if q.tags {
            hay.push(&tags);
        }
        if q.group_name {
            hay.push(group_name);
        }
        match &self.pat {
            Pattern::Regex(r) => hay.iter().any(|h| r.is_match(h)),
            Pattern::Terms(terms) => {
                let hay: Vec<String> = hay.iter().map(|h| if q.case_sensitive { h.to_string() } else { h.to_lowercase() }).collect();
                terms.iter().all(|t| hay.iter().any(|h| h.contains(t.as_str())))
            }
        }
    }
}

fn split_terms(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted) = (String::new(), false);
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

    fn entry() -> Entry {
        let f = |k: &str, v: &str| Field { key: k.into(), value: v.into(), protected: k == "Password" };
        Entry { fields: vec![f("Title", "Mail account"), f("UserName", "alice"), f("Password", "s3cret"), f("URL", "https://example.org"), f("Notes", "work")], tags: vec!["blue".into()], ..Default::default() }
    }

    fn hit(q: Query) -> bool {
        Matcher::new(&q).unwrap().matches(&entry(), "Email", 0)
    }

    #[test]
    fn terms_are_anded_and_case_insensitive() {
        assert!(hit(Query { text: "MAIL alice".into(), ..Default::default() }));
        assert!(!hit(Query { text: "mail bob".into(), ..Default::default() }));
        assert!(hit(Query { text: "\"mail account\"".into(), ..Default::default() }));
    }

    #[test]
    fn password_and_group_only_when_asked() {
        assert!(!hit(Query { text: "s3cret".into(), ..Default::default() }));
        assert!(hit(Query { text: "s3cret".into(), password: true, ..Default::default() }));
        assert!(hit(Query { text: "email".into(), title: false, group_name: true, ..Default::default() }));
    }

    #[test]
    fn regex_and_case() {
        assert!(hit(Query { text: "^ali.e$".into(), regex: true, ..Default::default() }));
        assert!(!hit(Query { text: "ALICE".into(), case_sensitive: true, ..Default::default() }));
        assert!(Matcher::new(&Query { text: "(".into(), regex: true, ..Default::default() }).is_err());
    }
}
