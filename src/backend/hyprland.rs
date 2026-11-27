use super::WindowBackend;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::process::Command;

pub struct Hyprland;

#[derive(Deserialize)]
struct RawWindow {
    address: Option<String>,
    class: Option<String>,
    title: Option<String>,
    pid: Option<u32>,
}

pub fn parse_active_window(json: &str) -> Option<super::WindowInfo> {
    let raw: RawWindow = serde_json::from_str(json).ok()?;
    let address = raw.address.filter(|address| !address.is_empty())?;
    Some(super::WindowInfo {
        id: address,
        app_id: raw.class.filter(|class| !class.is_empty()),
        title: raw.title.unwrap_or_default(),
        pid: raw.pid,
    })
}

impl WindowBackend for Hyprland {
    fn name(&self) -> &'static str {
        "hyprland"
    }

    fn focused_window(&self) -> Option<super::WindowInfo> {
        let output = Command::new("hyprctl")
            .args(["-j", "activewindow"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        parse_active_window(&String::from_utf8_lossy(&output.stdout))
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        let status = Command::new("hyprctl")
            .args(["dispatch", "focuswindow", &format!("address:{id}")])
            .status()
            .context("run hyprctl focuswindow")?;
        if !status.success() {
            bail!("hyprctl focuswindow {id} failed: {status}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_an_active_window() {
        let json = r#"{
            "address": "0x55f0e0c2a8a0",
            "class": "kitty",
            "title": "vim",
            "pid": 1234
        }"#;
        let w = parse_active_window(json).unwrap();
        assert_eq!(w.id, "0x55f0e0c2a8a0");
        assert_eq!(w.app_id.as_deref(), Some("kitty"));
        assert_eq!(w.pid, Some(1234));
    }

    #[test]
    fn empty_object_is_none() {
        assert!(parse_active_window("{}").is_none());
    }

    #[test]
    fn empty_address_is_none() {
        assert!(parse_active_window(r#"{"address":""}"#).is_none());
    }
}
