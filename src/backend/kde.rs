use super::WindowBackend;
use anyhow::{bail, Context, Result};
use std::process::Command;

pub struct Kde;

fn kdotool(args: &[&str]) -> Option<String> {
    super::output("kdotool", args)
}

impl WindowBackend for Kde {
    fn name(&self) -> &'static str {
        "kde"
    }

    fn focused_window(&self) -> Option<super::WindowInfo> {
        let id = kdotool(&["getactivewindow"])?;
        if id.is_empty() {
            return None;
        }
        let app_id = kdotool(&["getwindowclassname", &id]).filter(|class| !class.is_empty());
        let title = kdotool(&["getwindowname", &id]).unwrap_or_default();
        let pid = kdotool(&["getwindowpid", &id])
            .and_then(|pid| pid.parse::<u32>().ok())
            .filter(|pid| *pid > 0);
        Some(super::WindowInfo {
            id,
            app_id,
            title,
            pid,
        })
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        let status = Command::new("kdotool")
            .args(["windowactivate", id])
            .status()
            .context("run kdotool windowactivate")?;
        if !status.success() {
            bail!("kdotool windowactivate {id} failed: {status}");
        }
        Ok(())
    }
}
