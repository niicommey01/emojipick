use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    #[serde(default)]
    pub app_id: Option<String>,
    #[serde(default)]
    pub title: String,
}

pub fn parse_focused_window(json: &str) -> Option<WindowInfo> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.is_null() {
        return None;
    }
    serde_json::from_value(value).ok()
}

pub fn parse_focused_output(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.get("name")?.as_str().map(str::to_string)
}

pub fn focused_window() -> Option<WindowInfo> {
    let output = Command::new("niri")
        .args(["msg", "--json", "focused-window"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_focused_window(&String::from_utf8_lossy(&output.stdout))
}

pub fn focused_output() -> Option<String> {
    let output = Command::new("niri")
        .args(["msg", "--json", "focused-output"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_focused_output(&String::from_utf8_lossy(&output.stdout))
}

pub fn focus_window_args(id: u64) -> Vec<String> {
    vec![
        "msg".to_string(),
        "action".to_string(),
        "focus-window".to_string(),
        "--id".to_string(),
        id.to_string(),
    ]
}

pub fn focus_window(id: u64) -> Result<()> {
    let status = Command::new("niri")
        .args(focus_window_args(id))
        .status()
        .context("run niri focus-window")?;
    if !status.success() {
        bail!("niri focus-window {id} failed: {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_focused_window() {
        let j = r#"{"id":3,"title":"x","app_id":"google-chrome","pid":1}"#;
        let w = parse_focused_window(j).unwrap();
        assert_eq!(w.id, 3);
        assert_eq!(w.app_id.as_deref(), Some("google-chrome"));
    }

    #[test]
    fn null_and_garbage_are_none() {
        assert!(parse_focused_window("null").is_none());
        assert!(parse_focused_window("not json").is_none());
        assert!(parse_focused_window(r#"{"title":"no id"}"#).is_none());
    }

    #[test]
    fn parses_output_name() {
        assert_eq!(
            parse_focused_output(r#"{"name":"eDP-1"}"#).as_deref(),
            Some("eDP-1")
        );
    }

    #[test]
    fn focus_args_are_exact() {
        let args = focus_window_args(42);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_eq!(args, ["msg", "action", "focus-window", "--id", "42"]);
    }
}
