use emojipick::data::load;

#[test]
fn embedded_dataset_is_complete_and_clean() {
    let ds = load();
    assert_eq!(ds.emoji.len(), 1914);
    assert_eq!(ds.meta.count, 1914);
    for e in &ds.emoji {
        assert!(!e.char.is_empty());
        assert!(!e.name.is_empty());
        assert!(!e.category.is_empty());
        assert!(!e.words.is_empty());
        assert!(!e
            .char
            .chars()
            .any(|c| ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)));
    }
    let mut seen = std::collections::HashSet::new();
    for e in &ds.emoji {
        assert!(seen.insert(e.char.clone()), "duplicate {}", e.char);
    }
    let joy = ds.by_char("😂").expect("😂 present");
    assert_eq!(joy.name, "face with tears of joy");
    assert!(joy.keywords.iter().any(|k| k == "laugh"));
    assert!(ds.by_char("🇳🇬").is_some());
    assert!(ds.by_char("👨‍👩‍👧‍👦").is_some());
}
