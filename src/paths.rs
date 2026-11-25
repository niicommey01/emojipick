use std::path::{Path, PathBuf};

pub fn config_path_in(xdg_config: Option<&Path>, home: &Path) -> PathBuf {
    match xdg_config {
        Some(xdg) => xdg.join("emojipick/config.toml"),
        None => home.join(".config/emojipick/config.toml"),
    }
}

pub fn state_path_in(xdg_state: Option<&Path>, home: &Path) -> PathBuf {
    match xdg_state {
        Some(xdg) => xdg.join("emojipick/history.json"),
        None => home.join(".local/state/emojipick/history.json"),
    }
}

pub fn config_path() -> PathBuf {
    config_path_in(env_path("XDG_CONFIG_HOME").as_deref(), &home())
}

pub fn state_path() -> PathBuf {
    state_path_in(env_path("XDG_STATE_HOME").as_deref(), &home())
}

pub fn icons_dir() -> PathBuf {
    env_path("XDG_DATA_HOME")
        .unwrap_or_else(|| home().join(".local/share"))
        .join("emojipick/icons")
}

pub fn lock_path() -> PathBuf {
    env_path("XDG_RUNTIME_DIR")
        .unwrap_or_else(std::env::temp_dir)
        .join("emojipick.lock")
}

fn home() -> PathBuf {
    env_path("HOME").unwrap_or_else(|| PathBuf::from("."))
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_xdg_then_home() {
        let xdg = std::path::Path::new("/xdg");
        let home = std::path::Path::new("/home/u");
        assert_eq!(
            config_path_in(Some(xdg), home),
            xdg.join("emojipick/config.toml")
        );
        assert_eq!(
            config_path_in(None, home),
            home.join(".config/emojipick/config.toml")
        );
        assert_eq!(
            state_path_in(Some(xdg), home),
            xdg.join("emojipick/history.json")
        );
        assert_eq!(
            state_path_in(None, home),
            home.join(".local/state/emojipick/history.json")
        );
    }
}
