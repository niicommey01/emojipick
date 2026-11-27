//! Compositor-specific window discovery and focus.
//!
//! The picker itself is portable. Only "which window was focused before the
//! overlay opened, and how do I give it focus back" is desktop-specific.

use anyhow::Result;
use std::process::Command;

pub mod gnome;
pub mod hyprland;
pub mod kde;
pub mod niri;
pub mod sway;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    /// Opaque backend id. niri/sway/gnome use numeric ids, Hyprland an
    /// address, KDE a KWin UUID, all kept as strings.
    pub id: String,
    pub app_id: Option<String>,
    pub title: String,
    pub pid: Option<u32>,
}

pub trait WindowBackend {
    fn name(&self) -> &'static str;
    fn focused_window(&self) -> Option<WindowInfo>;
    fn focus_window(&self, id: &str) -> Result<()>;
}

/// Pick the backend from the session environment. The fallback is niri so a
/// niri session works even if `NIRI_SOCKET` is missing from the environment.
pub fn detect() -> Box<dyn WindowBackend> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    let has = |key: &str| {
        std::env::var_os(key)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
    };

    if has("NIRI_SOCKET") || desktop.contains("niri") {
        Box::new(niri::Niri)
    } else if has("SWAYSOCK") || desktop.contains("sway") {
        Box::new(sway::Sway)
    } else if has("HYPRLAND_INSTANCE_SIGNATURE") || desktop.contains("hyprland") {
        Box::new(hyprland::Hyprland)
    } else if has("KDE_FULL_SESSION") || desktop.contains("kde") || desktop.contains("plasma") {
        Box::new(kde::Kde)
    } else if has("GNOME_DESKTOP_SESSION_ID") || desktop.contains("gnome") {
        Box::new(gnome::Gnome)
    } else {
        Box::new(niri::Niri)
    }
}

/// Chromium and Electron ignore synthetic virtual-keyboard events without
/// reporting an error, so those apps need the clipboard-paste path. Detect
/// them from the process rather than an app-id list.
pub fn is_chromium_like(pid: Option<u32>) -> bool {
    let Some(pid) = pid else {
        return false;
    };
    let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
        return false;
    };
    let name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if matches!(
        name.as_str(),
        "chrome"
            | "chromium"
            | "electron"
            | "msedge"
            | "brave"
            | "vivaldi"
            | "opera"
            | "yandex"
            | "thorium"
    ) {
        return true;
    }

    // Resolve the executable inside a Flatpak/sandbox root and look for the
    // Chromium sandbox helper that every Chromium/Electron bundle ships.
    let root = std::path::PathBuf::from(format!("/proc/{pid}/root"));
    let host_exe = if exe.is_absolute() {
        root.join(exe.strip_prefix("/").unwrap_or(&exe))
    } else {
        exe
    };
    if host_exe
        .parent()
        .map(|dir| dir.join("chrome-sandbox").exists())
        .unwrap_or(false)
    {
        return true;
    }

    std::fs::read_to_string(format!("/proc/{pid}/maps"))
        .map(|maps| maps.contains("libcef.so") || maps.contains("libelectron"))
        .unwrap_or(false)
}

/// Run a command and return trimmed stdout when it succeeds.
pub(crate) fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_processes_are_not_chromium() {
        assert!(!is_chromium_like(None));
        assert!(!is_chromium_like(Some(std::process::id())));
    }
}
