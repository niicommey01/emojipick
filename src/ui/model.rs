use crate::data::{Dataset, Emoji};
use crate::history::History;
use crate::search;
use std::time::SystemTime;

pub fn categories() -> Vec<(String, String)> {
    [
        ("recent", "Recent"),
        ("smileys-emotion", "Smileys & Emotion"),
        ("people-body", "People & Body"),
        ("animals-nature", "Animals & Nature"),
        ("food-drink", "Food & Drink"),
        ("travel-places", "Travel & Places"),
        ("activities", "Activities"),
        ("objects", "Objects"),
        ("symbols", "Symbols"),
        ("flags", "Flags"),
    ]
    .iter()
    .map(|(slug, label)| (slug.to_string(), label.to_string()))
    .collect()
}

pub fn icon_for(slug: &str) -> String {
    match slug {
        "recent" => "emojipick-recent-symbolic",
        "smileys-emotion" => "emojipick-smileys-emotion-symbolic",
        "people-body" => "emojipick-people-body-symbolic",
        "animals-nature" => "emojipick-animals-nature-symbolic",
        "food-drink" => "emojipick-food-drink-symbolic",
        "travel-places" => "emojipick-travel-places-symbolic",
        "activities" => "emojipick-activities-symbolic",
        "objects" => "emojipick-objects-symbolic",
        "symbols" => "emojipick-symbols-symbolic",
        "flags" => "emojipick-flags-symbolic",
        _ => "emojipick-objects-symbolic",
    }
    .to_string()
}

pub fn initial_category(history: &History, now: SystemTime) -> String {
    if history.recent(1, now).is_empty() {
        "smileys-emotion".to_string()
    } else {
        "recent".to_string()
    }
}

pub fn filtered<'a>(
    ds: &'a Dataset,
    category: &str,
    query: &str,
    history: &History,
    now: SystemTime,
) -> Vec<&'a Emoji> {
    let query = search::normalize(query);
    if !query.is_empty() {
        return search::rank(ds, &query, history, now, usize::MAX);
    }
    if category == "recent" {
        let recent = history.recent(24, now);
        return recent.iter().filter_map(|ch| ds.by_char(ch)).collect();
    }
    let mut items: Vec<&Emoji> = ds
        .emoji
        .iter()
        .filter(|emoji| emoji.category == category)
        .collect();
    items.sort_by_key(|emoji| emoji.order);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;
    use crate::history::History;
    use std::time::SystemTime;

    #[test]
    fn category_filter_keeps_only_that_group() {
        let ds = data::load();
        let hits = filtered(&ds, "flags", "", &History::new(256), SystemTime::now());
        assert!(hits.len() > 200);
        assert!(hits.iter().all(|e| e.category == "flags"));
    }

    #[test]
    fn query_ignores_the_active_category() {
        let ds = data::load();
        let hits = filtered(&ds, "flags", "laugh", &History::new(256), SystemTime::now());
        assert!(hits.iter().any(|e| e.char == "😂"));
    }

    #[test]
    fn categories_start_with_recent() {
        let cats = categories();
        assert_eq!(cats[0], ("recent".to_string(), "Recent".to_string()));
        assert_eq!(cats.len(), 10);
    }

    #[test]
    fn empty_history_starts_on_smileys() {
        assert_eq!(
            initial_category(&History::new(256), SystemTime::now()),
            "smileys-emotion"
        );
        let mut history = History::new(256);
        history.record("😂", SystemTime::now());
        assert_eq!(initial_category(&history, SystemTime::now()), "recent");
    }
}
