use super::WindowBackend;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::process::Command;

pub struct Niri;

#[derive(Deserialize)]
struct RawWindow {
    id: u64,
    #[serde(default)]
    app_id: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pid: Option<u32>,
}

pub fn parse_focused_window(json: &str) -> Option<super::WindowInfo> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.is_null() {
        return None;
    }
    let raw: RawWindow = serde_json::from_value(value).ok()?;
    Some(super::WindowInfo {
        id: raw.id.to_string(),
        app_id: raw.app_id,
        title: raw.title,
        pid: raw.pid,
    })
}

impl WindowBackend for Niri {
    fn name(&self) -> &'static str {
        "niri"
    }

    fn focused_window(&self) -> Option<super::WindowInfo> {
        let output = Command::new("niri")
            .args(["msg", "--json", "focused-window"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        parse_focused_window(&String::from_utf8_lossy(&output.stdout))
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        let status = Command::new("niri")
            .args(focus_window_args(id))
            .status()
            .context("run niri focus-window")?;
        if !status.success() {
            bail!("niri focus-window {id} failed: {status}");
        }
        Ok(())
    }
}

pub fn focus_window_args(id: &str) -> Vec<String> {
    vec![
        "msg".to_string(),
        "action".to_string(),
        "focus-window".to_string(),
        "--id".to_string(),
        id.to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_focused_window() {
        let j = r#"{"id":3,"title":"x","app_id":"google-chrome","pid":1}"#;
        let w = parse_focused_window(j).unwrap();
        assert_eq!(w.id, "3");
        assert_eq!(w.app_id.as_deref(), Some("google-chrome"));
        assert_eq!(w.pid, Some(1));
    }

    #[test]
    fn null_and_garbage_are_none() {
        assert!(parse_focused_window("null").is_none());
        assert!(parse_focused_window("not json").is_none());
        assert!(parse_focused_window(r#"{"title":"no id"}"#).is_none());
    }

    #[test]
    fn focus_args_are_exact() {
        let args = focus_window_args("42");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_eq!(args, ["msg", "action", "focus-window", "--id", "42"]);
    }
}
