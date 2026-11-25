use serde::Deserialize;
use std::path::Path;

const PASTE_APPS: &[&str] = &[
    "chrome",
    "chromium",
    "brave",
    "microsoft-edge",
    "electron",
    "slack",
    "discord",
    "obsidian",
    "spotify",
    "notion",
    "figma",
    "visualstudio.code",
];
const TERMINALS: &[&str] = &["ghostty", "kitty", "alacritty", "wezterm", "foot"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InsertionMode {
    #[default]
    Auto,
    Type,
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteChord {
    CtrlV,
    CtrlShiftV,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppRule {
    #[serde(rename = "match")]
    pub match_: String,
    pub insert: InsertionMode,
    #[serde(default)]
    pub paste_chord: Option<PasteChord>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub radius: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: "#1e1e24".to_string(),
            foreground: "#e8e8ea".to_string(),
            accent: "#0a84ff".to_string(),
            radius: 14,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub max_results: usize,
    pub insertion: InsertionMode,
    pub history_limit: usize,
    pub theme: Theme,
    pub app_rules: Vec<AppRule>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_results: 12,
            insertion: InsertionMode::Auto,
            history_limit: 256,
            theme: Theme::default(),
            app_rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    Type,
    Paste,
}

pub fn load(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(config) => config,
            Err(err) => {
                eprintln!("emojipick: config: {err}");
                Config::default()
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(err) => {
            eprintln!("emojipick: config: {err}");
            Config::default()
        }
    }
}

impl Config {
    pub fn resolve_mode(&self, app_id: Option<&str>) -> Resolved {
        match self.insertion {
            InsertionMode::Type => return Resolved::Type,
            InsertionMode::Paste => return Resolved::Paste,
            InsertionMode::Auto => {}
        }

        let app = app_id.unwrap_or_default().to_lowercase();
        for rule in &self.app_rules {
            if rule.match_.is_empty() || !app.contains(&rule.match_.to_lowercase()) {
                continue;
            }
            match rule.insert {
                InsertionMode::Type => return Resolved::Type,
                InsertionMode::Paste => return Resolved::Paste,
                InsertionMode::Auto => break,
            }
        }

        if PASTE_APPS.iter().any(|name| app.contains(name)) {
            Resolved::Paste
        } else {
            Resolved::Type
        }
    }

    pub fn paste_chord(&self, app_id: Option<&str>) -> PasteChord {
        let app = app_id.unwrap_or_default().to_lowercase();
        for rule in &self.app_rules {
            if rule.match_.is_empty() || !app.contains(&rule.match_.to_lowercase()) {
                continue;
            }
            if let Some(chord) = rule.paste_chord {
                return chord;
            }
        }

        if TERMINALS.iter().any(|name| app.contains(name)) {
            PasteChord::CtrlShiftV
        } else {
            PasteChord::CtrlV
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_stable() {
        let c = Config::default();
        assert_eq!(c.max_results, 12);
        assert_eq!(c.history_limit, 256);
        assert_eq!(c.insertion, InsertionMode::Auto);
        assert_eq!(c.theme.radius, 14);
    }

    #[test]
    fn chrome_pastes_and_ghostty_types() {
        let c = Config::default();
        assert_eq!(c.resolve_mode(Some("google-chrome")), Resolved::Paste);
        assert_eq!(
            c.resolve_mode(Some("com.mitchellh.ghostty")),
            Resolved::Type
        );
        assert_eq!(
            c.resolve_mode(Some("md.obsidian.Obsidian")),
            Resolved::Paste
        );
        assert_eq!(c.resolve_mode(Some("com.slack.Slack")), Resolved::Paste);
        assert_eq!(
            c.paste_chord(Some("com.mitchellh.ghostty")),
            PasteChord::CtrlShiftV
        );
        assert_eq!(c.paste_chord(Some("google-chrome")), PasteChord::CtrlV);
    }

    #[test]
    fn rules_override_defaults() {
        let toml = r#"
insertion = "auto"
[[app_rules]]
match = "chrome"
insert = "type"
"#;
        let c: Config = toml::from_str(toml).unwrap();
        assert_eq!(c.resolve_mode(Some("google-chrome")), Resolved::Type);
    }

    #[test]
    fn malformed_config_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "not = [valid").unwrap();
        assert_eq!(load(&p).max_results, 12);
    }
}
