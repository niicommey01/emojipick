use anyhow::{bail, Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Emoji {
    #[serde(rename = "char")]
    pub char: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub shortcodes: Vec<String>,
    pub category: String,
    pub order: u32,
    pub words: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Meta {
    pub unicode: String,
    pub cldr: String,
    pub count: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dataset {
    pub meta: Meta,
    pub emoji: Vec<Emoji>,
}

pub fn load_from(json: &str) -> Result<Dataset> {
    let dataset: Dataset = serde_json::from_str(json).context("parse emoji data")?;
    if dataset.meta.count != dataset.emoji.len() {
        bail!(
            "meta.count {} does not match {} entries",
            dataset.meta.count,
            dataset.emoji.len()
        );
    }
    Ok(dataset)
}

pub fn load() -> Dataset {
    load_from(include_str!("../data/emoji.json")).expect("embedded emoji data")
}

impl Dataset {
    pub fn by_char(&self, ch: &str) -> Option<&Emoji> {
        self.emoji.iter().find(|e| e.char == ch)
    }
}
