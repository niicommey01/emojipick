use crate::data::{Dataset, Emoji};
use crate::history::History;
use std::cmp::Ordering;
use std::time::SystemTime;

pub fn normalize(query: &str) -> String {
    let mut text = query.trim();
    if let Some(rest) = text.strip_prefix(':') {
        text = rest;
    }
    if let Some(rest) = text.strip_suffix(':') {
        text = rest;
    }
    text.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn tier(query: &str, e: &Emoji) -> Option<u8> {
    if query.is_empty() {
        return None;
    }
    if e.shortcodes.iter().any(|code| code == query) {
        return Some(0);
    }
    if e.shortcodes.iter().any(|code| code.starts_with(query)) {
        return Some(1);
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    if words
        .iter()
        .all(|word| e.words.iter().any(|candidate| candidate.starts_with(word)))
    {
        return Some(2);
    }
    if e.name.contains(query) || e.keywords.iter().any(|keyword| keyword.contains(query)) {
        return Some(3);
    }
    if e.shortcodes.iter().any(|code| code.contains(query)) {
        return Some(4);
    }
    if query.len() >= 3
        && words.iter().any(|word| {
            e.words
                .iter()
                .any(|candidate| damerau_levenshtein_le1(word, candidate))
                || e.shortcodes
                    .iter()
                    .any(|code| damerau_levenshtein_le1(word, code))
        })
    {
        return Some(5);
    }
    None
}

pub fn rank<'a>(
    ds: &'a Dataset,
    query: &str,
    history: &History,
    now: SystemTime,
    limit: usize,
) -> Vec<&'a Emoji> {
    let query = normalize(query);
    if query.is_empty() {
        let recent = history.recent(limit, now);
        return recent
            .iter()
            .filter_map(|ch| ds.by_char(ch))
            .take(limit)
            .collect();
    }

    let mut scored: Vec<(u8, f64, u32, &Emoji)> = ds
        .emoji
        .iter()
        .filter_map(|e| {
            tier(&query, e).map(|tier| (tier, history.frecency(&e.char, now), e.order, e))
        })
        .collect();
    scored.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal))
            .then_with(|| a.2.cmp(&b.2))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, _, e)| e)
        .collect()
}

pub fn damerau_levenshtein_le1(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (m, n) = (a.len(), b.len());
    let mut prev2 = vec![0usize; n + 1];
    let mut prev: Vec<usize> = (0..=n).collect();
    for i in 1..=m {
        let mut current = vec![0usize; n + 1];
        current[0] = i;
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (prev[j] + 1)
                .min(current[j - 1] + 1)
                .min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(prev2[j - 2] + 1);
            }
            current[j] = value;
        }
        prev2 = std::mem::replace(&mut prev, current);
    }
    prev[n] <= 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{self, Dataset, Emoji, Meta};
    use crate::history::History;
    use std::time::SystemTime;

    fn emoji(ch: &str, name: &str, order: u32) -> Emoji {
        Emoji {
            char: ch.to_string(),
            name: name.to_string(),
            keywords: vec![],
            shortcodes: vec![],
            category: "test".to_string(),
            order,
            words: name.split_whitespace().map(str::to_string).collect(),
        }
    }

    #[test]
    fn normalize_strips_colons_and_lowercases() {
        assert_eq!(normalize("  :Joy:  "), "joy");
        assert_eq!(normalize("face  with   tears"), "face with tears");
        assert_eq!(normalize(" : "), "");
    }

    #[test]
    fn exact_shortcode_wins_for_joy() {
        let ds = data::load();
        let hits = rank(&ds, "joy", &History::new(256), SystemTime::now(), 5);
        assert_eq!(hits[0].char, "😂");
    }

    #[test]
    fn laugh_finds_the_laughing_set() {
        let ds = data::load();
        let hits = rank(&ds, "laugh", &History::new(256), SystemTime::now(), 20);
        assert!(
            hits.iter().any(|e| e.char == "😂"),
            "😂 missing from {hits:?}"
        );
    }

    #[test]
    fn description_search_finds_joy() {
        let ds = data::load();
        assert_eq!(
            rank(&ds, ":joy:", &History::new(256), SystemTime::now(), 1)[0].char,
            "😂"
        );
        assert_eq!(
            rank(
                &ds,
                "face with tears",
                &History::new(256),
                SystemTime::now(),
                1
            )[0]
            .char,
            "😂"
        );
    }

    #[test]
    fn typo_distance_is_one_transposition() {
        assert!(damerau_levenshtein_le1("jyo", "joy"));
        assert!(!damerau_levenshtein_le1("laugh", "joy"));
        let ds = data::load();
        let hits = rank(&ds, "jyo", &History::new(256), SystemTime::now(), 20);
        assert!(
            hits.iter().any(|e| e.char == "😂"),
            "😂 missing from {hits:?}"
        );
    }

    #[test]
    fn punctuation_only_query_is_empty_not_panic() {
        assert!(rank(
            &data::load(),
            " : ",
            &History::new(256),
            SystemTime::now(),
            5
        )
        .is_empty());
    }

    #[test]
    fn frecency_breaks_ties() {
        let now = SystemTime::now();
        let ds = Dataset {
            meta: Meta {
                unicode: "17.0".to_string(),
                cldr: "release-48".to_string(),
                count: 2,
            },
            emoji: vec![emoji("🙂", "same one", 1), emoji("🙃", "same two", 2)],
        };
        let mut history = History::new(256);
        history.record("🙃", now);
        assert_eq!(rank(&ds, "same", &history, now, 10)[0].char, "🙃");
    }
}
