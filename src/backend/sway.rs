use super::WindowBackend;
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::process::Command;

pub struct Sway;

pub fn parse_focused_window(json: &str) -> Option<super::WindowInfo> {
    let value: Value = serde_json::from_str(json).ok()?;
    find_focused(&value)
}

fn find_focused(node: &Value) -> Option<super::WindowInfo> {
    if node.get("focused").and_then(Value::as_bool) == Some(true) {
        if let Some(window) = window_from(node) {
            return Some(window);
        }
    }

    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node.get(key).and_then(Value::as_array) {
            for child in children {
                if let Some(window) = find_focused(child) {
                    return Some(window);
                }
            }
        }
    }
    None
}

fn window_from(node: &Value) -> Option<super::WindowInfo> {
    let id = node.get("id").and_then(Value::as_u64)?;
    let app_id = node
        .get("app_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            node.get("window_properties")
                .and_then(|properties| properties.get("class"))
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let pid = node
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|pid| u32::try_from(pid).ok());

    // Containers and workspaces also carry `focused`; a real window has at
    // least an app id/class or a pid.
    if app_id.is_none() && pid.is_none() {
        return None;
    }

    Some(super::WindowInfo {
        id: id.to_string(),
        app_id,
        title: node
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        pid,
    })
}

impl WindowBackend for Sway {
    fn name(&self) -> &'static str {
        "sway"
    }

    fn focused_window(&self) -> Option<super::WindowInfo> {
        let output = Command::new("swaymsg")
            .args(["-t", "get_tree", "--raw"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        parse_focused_window(&String::from_utf8_lossy(&output.stdout))
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        let status = Command::new("swaymsg")
            .arg(format!("[con_id={id}]"))
            .arg("focus")
            .status()
            .context("run swaymsg focus")?;
        if !status.success() {
            bail!("swaymsg focus {id} failed: {status}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = r#"{
        "id": 1, "type": "root", "focused": false,
        "nodes": [{
            "id": 2, "type": "output", "focused": false,
            "nodes": [{
                "id": 3, "type": "workspace", "focused": false,
                "nodes": [{
                    "id": 4, "type": "con", "focused": true, "pid": 4242,
                    "app_id": "org.gnome.Nautilus", "name": "Files",
                    "window_properties": {"class": "Nautilus"},
                    "nodes": [], "floating_nodes": []
                }],
                "floating_nodes": []
            }],
            "floating_nodes": []
        }],
        "floating_nodes": []
    }"#;

    #[test]
    fn finds_the_focused_leaf() {
        let w = parse_focused_window(TREE).unwrap();
        assert_eq!(w.id, "4");
        assert_eq!(w.app_id.as_deref(), Some("org.gnome.Nautilus"));
        assert_eq!(w.title, "Files");
        assert_eq!(w.pid, Some(4242));
    }

    #[test]
    fn focused_container_without_a_window_is_ignored() {
        let tree = r#"{
            "id": 1, "type": "root", "focused": true,
            "nodes": [], "floating_nodes": []
        }"#;
        assert!(parse_focused_window(tree).is_none());
    }

    #[test]
    fn xwayland_class_is_used() {
        let tree = r#"{
            "id": 1, "type": "root", "focused": false,
            "nodes": [{
                "id": 8, "type": "con", "focused": true, "pid": 7,
                "app_id": null, "name": "Old app",
                "window_properties": {"class": "XTerm"},
                "nodes": [], "floating_nodes": []
            }],
            "floating_nodes": []
        }"#;
        let w = parse_focused_window(tree).unwrap();
        assert_eq!(w.app_id.as_deref(), Some("XTerm"));
    }
}
