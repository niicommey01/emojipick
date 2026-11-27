use super::WindowBackend;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::process::Command;

pub struct Gnome;

const BUS: &str = "org.gnome.Shell";
const OBJECT: &str = "/org/gnome/Shell/Extensions/Emojipick";
const INTERFACE: &str = "org.gnome.Shell.Extensions.Emojipick";

fn gdbus(method: &str, args: &[&str]) -> Option<String> {
    let output = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            BUS,
            "--object-path",
            OBJECT,
            "--method",
            &format!("{INTERFACE}.{method}"),
        ])
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// gdbus prints a single string return as `('...',)`; undo GVariant's
/// single-quoted string escaping so serde can read the JSON inside.
pub fn parse_gdbus_string(output: &str) -> Option<String> {
    let text = output.trim();
    let text = text.strip_prefix('(')?.strip_suffix(')')?.trim();
    let text = text.strip_suffix(',').unwrap_or(text).trim();
    let text = text.strip_prefix('\'')?.strip_suffix('\'')?;
    Some(unescape_gvariant(text))
}

fn unescape_gvariant(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[derive(Deserialize)]
struct RawWindow {
    id: u32,
    #[serde(default)]
    app_id: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pid: Option<i32>,
}

pub fn parse_focused_window(json: &str) -> Option<super::WindowInfo> {
    if json.trim() == "null" {
        return None;
    }
    let raw: RawWindow = serde_json::from_str(json).ok()?;
    Some(super::WindowInfo {
        id: raw.id.to_string(),
        app_id: raw.app_id.filter(|class| !class.is_empty()),
        title: raw.title,
        pid: raw
            .pid
            .filter(|pid| *pid > 0)
            .and_then(|pid| u32::try_from(pid).ok()),
    })
}

impl WindowBackend for Gnome {
    fn name(&self) -> &'static str {
        "gnome"
    }

    fn focused_window(&self) -> Option<super::WindowInfo> {
        let output = gdbus("GetFocusedWindow", &[])?;
        let json = parse_gdbus_string(&output)?;
        parse_focused_window(&json)
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        let id: u32 = id.parse().context("GNOME window id is not numeric")?;
        let output = gdbus("ActivateWindow", &[&format!("uint32 {id}")])
            .context("call GNOME emojipick extension")?;
        if !output.contains("true") {
            bail!("GNOME refused to activate window {id}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_a_gdbus_string_tuple() {
        let raw = r#"('{"id":7,"app_id":"org.gnome.Nautilus","title":"Home","pid":123}',)"#;
        let json = parse_gdbus_string(raw).unwrap();
        assert_eq!(
            json,
            r#"{"id":7,"app_id":"org.gnome.Nautilus","title":"Home","pid":123}"#
        );
        let w = parse_focused_window(&json).unwrap();
        assert_eq!(w.id, "7");
        assert_eq!(w.app_id.as_deref(), Some("org.gnome.Nautilus"));
        assert_eq!(w.pid, Some(123));
    }

    #[test]
    fn null_window_is_none() {
        assert!(parse_focused_window("null").is_none());
    }

    #[test]
    fn negative_pid_is_ignored() {
        let w = parse_focused_window(r#"{"id":7,"app_id":"x","pid":-1}"#).unwrap();
        assert_eq!(w.pid, None);
    }

    #[test]
    fn escaped_quotes_survive() {
        let json = r#"{"id":7,"app_id":"x","title":"a\"b"}"#;
        let raw = format!("('{}',)", json);
        let parsed = parse_gdbus_string(&raw).unwrap();
        assert_eq!(parsed, json);
    }
}
