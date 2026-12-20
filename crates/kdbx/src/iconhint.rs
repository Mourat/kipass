//! Pick KiPass icons that fit a title or a web address, from the word list in `data/icon-words.tsv`.

const WORDS: &str = include_str!("../data/icon-words.tsv");

/// Names of the icons that fit `text`, best first (at most `max`). Empty when no word matches.
pub fn suggest(text: &str, max: usize) -> Vec<&'static str> {
    let text = text.to_lowercase();
    let tokens: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
    // Multi-word keys ("google_drive") are matched against the text with single spaces.
    let flat = tokens.join(" ");
    let mut hits: Vec<(usize, usize, &'static str)> = Vec::new();
    for (order, line) in WORDS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        let Some((name, words)) = line.split_once('\t') else { continue };
        let best = words
            .split(' ')
            .filter(|w| !w.is_empty())
            .filter(|w| {
                let w = w.replace('_', " ");
                let w = w.trim();
                if w.chars().count() >= 4 || w.contains(' ') { flat.contains(w) || text.contains(w) } else { tokens.iter().any(|t| t.starts_with(w)) }
            })
            .map(|w| w.trim_matches('_').chars().count())
            .max();
        if let Some(len) = best {
            hits.push((len, order, name));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().take(max).map(|h| h.2).collect()
}

#[cfg(test)]
mod tests {
    use super::suggest;

    fn first(t: &str) -> Option<&'static str> {
        suggest(t, 1).first().copied()
    }

    #[test]
    fn picks_by_meaning() {
        assert_eq!(first("Сбербанк Онлайн"), Some("account_balance"));
        assert_eq!(first("Gmail"), Some("mail"));
        assert_eq!(first("https://github.com/login"), Some("code"));
        assert_eq!(first("Госуслуги"), Some("badge"));
        assert_eq!(first("SSH сервер Hetzner"), Some("dns"));
        assert_eq!(first("Steam"), Some("sports_esports"));
        assert_eq!(first("Air France"), Some("flight"));
        assert_eq!(first("Водительские права"), Some("id_card"));
        assert_eq!(first("Wi-Fi дома"), Some("wifi"));
        assert_eq!(first("Яндекс Диск"), Some("cloud"));
        assert_eq!(first("Telegram"), Some("chat"));
        assert_eq!(first("Banque Populaire"), Some("account_balance"));
        assert_eq!(first("Netflix"), Some("movie"));
        assert_eq!(first("Doctolib"), Some("medical_services"));
        assert_eq!(first("Карта Тинькофф"), Some("account_balance"));
    }

    #[test]
    fn nothing_for_unknown_words() {
        assert!(suggest("Qwzx", 5).is_empty());
        assert!(suggest("", 5).is_empty());
    }

    #[test]
    fn every_line_names_an_icon_and_has_words() {
        for l in super::WORDS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (name, words) = l.split_once('\t').expect(l);
            assert!(!name.is_empty() && !words.trim().is_empty(), "{l}");
        }
    }
}
