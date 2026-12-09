//! Minimal XML tree for the KDBX payload.
//!
//! KDBX XML is machine-generated and simple: elements, attributes, text and the
//! five standard entities. Keeping the whole document as a generic tree means
//! elements this program does not understand survive a load/save cycle intact.

use crate::Error;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
    /// Text of a leaf element. Elements with children carry no text.
    pub text: String,
}

impl Element {
    pub fn new(name: &str) -> Self {
        Element { name: name.into(), ..Default::default() }
    }

    pub fn leaf(name: &str, text: &str) -> Self {
        Element { name: name.into(), text: text.into(), ..Default::default() }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn set_attr(&mut self, name: &str, value: &str) {
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some(a) => a.1 = value.into(),
            None => self.attrs.push((name.into(), value.into())),
        }
    }

    pub fn remove_attr(&mut self, name: &str) {
        self.attrs.retain(|(k, _)| k != name);
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.children.iter_mut().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Text of the named child, or "" when it is absent.
    pub fn child_text(&self, name: &str) -> &str {
        self.child(name).map(|c| c.text.as_str()).unwrap_or("")
    }

    /// Visit every element in document order, parents before children.
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Element)) {
        f(self);
        for c in &mut self.children {
            c.walk_mut(f);
        }
    }
}

pub fn parse(input: &[u8]) -> Result<Element, Error> {
    let s = std::str::from_utf8(input).map_err(|_| Error::format("XML is not valid UTF-8"))?;
    let s = s.strip_prefix('\u{feff}').unwrap_or(s);
    let mut p = Parser { s, pos: 0 };
    p.skip_misc()?;
    let root = p.element()?;
    p.skip_misc()?;
    if p.pos != s.len() {
        return Err(Error::format("trailing data after XML root"));
    }
    Ok(root)
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.pos..]
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.rest().starts_with(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn skip_ws(&mut self) {
        let t = self.rest().trim_start();
        self.pos = self.s.len() - t.len();
    }

    fn skip_until(&mut self, end: &str) -> Result<(), Error> {
        match self.rest().find(end) {
            Some(i) => {
                self.pos += i + end.len();
                Ok(())
            }
            None => Err(Error::format("unterminated XML construct")),
        }
    }

    /// Skip whitespace, the XML declaration, comments and processing instructions.
    fn skip_misc(&mut self) -> Result<(), Error> {
        loop {
            self.skip_ws();
            if self.eat("<?") {
                self.skip_until("?>")?;
            } else if self.eat("<!--") {
                self.skip_until("-->")?;
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Result<String, Error> {
        let r = self.rest();
        let end = r
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '='))
            .unwrap_or(r.len());
        if end == 0 {
            return Err(Error::format("bad XML name"));
        }
        self.pos += end;
        Ok(r[..end].to_string())
    }

    fn element(&mut self) -> Result<Element, Error> {
        if !self.eat("<") {
            return Err(Error::format("expected XML element"));
        }
        let mut el = Element::new(&self.name()?);
        loop {
            self.skip_ws();
            if self.eat("/>") {
                return Ok(el);
            }
            if self.eat(">") {
                break;
            }
            let k = self.name()?;
            self.skip_ws();
            if !self.eat("=") {
                return Err(Error::format("bad XML attribute"));
            }
            self.skip_ws();
            let q = self.rest().chars().next().ok_or_else(|| Error::format("bad XML attribute"))?;
            if q != '"' && q != '\'' {
                return Err(Error::format("bad XML attribute quote"));
            }
            self.pos += 1;
            let end = self.rest().find(q).ok_or_else(|| Error::format("bad XML attribute"))?;
            let v = unescape(&self.rest()[..end])?;
            self.pos += end + 1;
            el.attrs.push((k, v));
        }
        let mut text = String::new();
        loop {
            let r = self.rest();
            if r.is_empty() {
                return Err(Error::format("unexpected end of XML"));
            }
            if self.eat("</") {
                let n = self.name()?;
                self.skip_ws();
                if n != el.name || !self.eat(">") {
                    return Err(Error::format("mismatched XML end tag"));
                }
                break;
            } else if self.eat("<!--") {
                self.skip_until("-->")?;
            } else if self.eat("<![CDATA[") {
                let i = self.rest().find("]]>").ok_or_else(|| Error::format("bad CDATA"))?;
                text.push_str(&self.rest()[..i]);
                self.pos += i + 3;
            } else if r.starts_with('<') {
                el.children.push(self.element()?);
            } else {
                let i = r.find('<').unwrap_or(r.len());
                text.push_str(&unescape(&r[..i])?);
                self.pos += i;
            }
        }
        // Whitespace between child elements is indentation, not content.
        if el.children.is_empty() {
            el.text = text;
        }
        Ok(el)
    }
}

fn unescape(s: &str) -> Result<String, Error> {
    if !s.contains('&') {
        return Ok(s.to_string());
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let end = rest.find(';').ok_or_else(|| Error::format("bad XML entity"))?;
        let ent = &rest[..end];
        match ent {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let n = if let Some(h) = ent.strip_prefix("#x") {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = ent.strip_prefix('#') {
                    d.parse().ok()
                } else {
                    None
                };
                out.push(n.and_then(char::from_u32).ok_or_else(|| Error::format("bad XML entity"))?);
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn escape(s: &str, attr: bool, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\t' | '\n' if attr => out.push_str(if c == '\t' { "&#9;" } else { "&#10;" }),
            c => out.push(c),
        }
    }
}

pub fn serialize(root: &Element) -> Vec<u8> {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\"?>\n");
    write_el(root, 0, &mut out);
    out.into_bytes()
}

fn write_el(el: &Element, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push('\t');
    }
    out.push('<');
    out.push_str(&el.name);
    for (k, v) in &el.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape(v, true, out);
        out.push('"');
    }
    if el.children.is_empty() {
        if el.text.is_empty() {
            out.push_str(" />\n");
        } else {
            out.push('>');
            escape(&el.text, false, out);
            out.push_str("</");
            out.push_str(&el.name);
            out.push_str(">\n");
        }
    } else {
        out.push_str(">\n");
        for c in &el.children {
            write_el(c, depth + 1, out);
        }
        for _ in 0..depth {
            out.push('\t');
        }
        out.push_str("</");
        out.push_str(&el.name);
        out.push_str(">\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_escapes_and_nesting() {
        let src = "<?xml version=\"1.0\"?>\n<A x=\"1&amp;2\">\n <B>a &lt; b &#x26; c</B>\n <C/>\n <D>  </D>\n</A>";
        let t = parse(src.as_bytes()).unwrap();
        assert_eq!(t.attr("x"), Some("1&2"));
        assert_eq!(t.child_text("B"), "a < b & c");
        assert_eq!(t.child_text("D"), "  ");
        let t2 = parse(&serialize(&t)).unwrap();
        assert_eq!(t, t2);
    }

    #[test]
    fn rejects_mismatched_tags() {
        assert!(parse(b"<A><B></A></B>").is_err());
    }
}
