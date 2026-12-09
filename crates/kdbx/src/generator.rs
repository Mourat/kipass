//! Password generator (KeePass "Generate Password" character sets).

use crate::crypto::random;

#[derive(Clone, Debug)]
pub struct Options {
    pub length: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub minus: bool,
    pub underline: bool,
    pub space: bool,
    pub special: bool,
    pub brackets: bool,
    /// Extra characters to draw from.
    pub custom: String,
    /// Characters that are never used, even if a set above contains them.
    pub exclude: String,
    /// Leave out characters that look alike: O 0 l 1 I |
    pub exclude_lookalike: bool,
    /// Use every character at most once.
    pub unique: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { length: 20, upper: true, lower: true, digits: true, minus: false, underline: false, space: false, special: false, brackets: false, custom: String::new(), exclude: String::new(), exclude_lookalike: true, unique: false }
    }
}

impl Options {
    pub fn alphabet(&self) -> Vec<char> {
        let mut set: Vec<char> = Vec::new();
        let mut add = |on: bool, chars: &str| {
            if on {
                set.extend(chars.chars());
            }
        };
        add(self.upper, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        add(self.lower, "abcdefghijklmnopqrstuvwxyz");
        add(self.digits, "0123456789");
        add(self.minus, "-");
        add(self.underline, "_");
        add(self.space, " ");
        add(self.special, "!\"#$%&'*+,./:;=?@\\^`|~");
        add(self.brackets, "[]{}()<>");
        set.extend(self.custom.chars());
        if self.exclude_lookalike {
            set.retain(|c| !"O0l1I|".contains(*c));
        }
        set.retain(|c| !self.exclude.contains(*c));
        let mut seen = std::collections::HashSet::new();
        set.retain(|c| seen.insert(*c));
        set
    }

    /// Strength in bits (length * log2 of the alphabet size).
    pub fn bits(&self) -> f64 {
        let n = self.alphabet().len();
        if n < 2 {
            return 0.0;
        }
        if self.unique {
            (0..self.length.min(n)).map(|i| ((n - i) as f64).log2()).sum()
        } else {
            self.length as f64 * (n as f64).log2()
        }
    }
}

pub fn generate(o: &Options) -> Result<String, &'static str> {
    let mut set = o.alphabet();
    if set.is_empty() {
        return Err("no characters selected");
    }
    if o.unique && o.length > set.len() {
        return Err("not enough different characters for this length");
    }
    let mut out = String::new();
    let mut pool = Vec::new();
    for _ in 0..o.length {
        let i = below(set.len(), &mut pool);
        out.push(if o.unique { set.swap_remove(i) } else { set[i] });
    }
    Ok(out)
}

/// Uniform random number in 0..n without modulo bias.
fn below(n: usize, pool: &mut Vec<u8>) -> usize {
    let n = n as u64;
    let limit = u64::MAX - (u64::MAX % n);
    loop {
        if pool.len() < 8 {
            *pool = random(256);
        }
        let v = u64::from_le_bytes(pool.split_off(pool.len() - 8).try_into().unwrap());
        if v < limit {
            return (v % n) as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_length_and_sets() {
        let o = Options { length: 64, upper: false, lower: false, digits: true, ..Default::default() };
        let p = generate(&o).unwrap();
        assert_eq!(p.chars().count(), 64);
        assert!(p.chars().all(|c| c.is_ascii_digit() && !"01".contains(c)));
    }

    #[test]
    fn unique_and_errors() {
        let o = Options { length: 8, unique: true, ..Default::default() };
        let p = generate(&o).unwrap();
        assert_eq!(p.chars().collect::<std::collections::HashSet<_>>().len(), 8);
        assert!(generate(&Options { length: 99, digits: true, upper: false, lower: false, unique: true, ..Default::default() }).is_err());
        assert!(generate(&Options { upper: false, lower: false, digits: false, ..Default::default() }).is_err());
    }

    #[test]
    fn exclude_removes_characters() {
        let o = Options { length: 200, exclude: "abcdefghijklmnopqrstuvwxyz".into(), upper: false, digits: true, ..Default::default() };
        assert!(generate(&o).unwrap().chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn bits_are_sane() {
        let o = Options { length: 10, upper: false, lower: false, digits: true, exclude_lookalike: false, ..Default::default() };
        assert!((o.bits() - 10.0 * 10f64.log2()).abs() < 1e-9);
    }
}
