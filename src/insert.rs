use crate::config::{Config, PasteChord, Resolved};
use crate::niri::WindowInfo;
use anyhow::{bail, Context, Result};
use std::process::Command;
use std::time::Duration;

pub trait System {
    fn focus_window(&self, id: u64) -> Result<()>;
    fn type_text(&self, text: &str) -> Result<()>;
    fn send_chord(&self, chord: PasteChord) -> Result<()>;
    fn read_clipboard(&self) -> Option<String>;
    fn write_clipboard(&self, text: &str) -> Result<()>;
    fn sleep(&self, duration: Duration);
}

pub struct RealSystem;

impl System for RealSystem {
    fn focus_window(&self, id: u64) -> Result<()> {
        crate::niri::focus_window(id)
    }

    fn type_text(&self, text: &str) -> Result<()> {
        let status = Command::new("wtype")
            .arg(text)
            .status()
            .context("run wtype")?;
        if !status.success() {
            bail!("wtype failed: {status}");
        }
        Ok(())
    }

    fn send_chord(&self, chord: PasteChord) -> Result<()> {
        let status = Command::new("wtype")
            .args(chord_args(chord))
            .status()
            .context("run wtype chord")?;
        if !status.success() {
            bail!("wtype chord failed: {status}");
        }
        Ok(())
    }

    fn read_clipboard(&self) -> Option<String> {
        let types = Command::new("wl-paste").arg("--list-types").output().ok()?;
        if !types.status.success() {
            return None;
        }
        if !is_text_mime(&String::from_utf8_lossy(&types.stdout)) {
            return None;
        }
        let output = Command::new("wl-paste")
            .arg("--no-newline")
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8(output.stdout).ok()
    }

    fn write_clipboard(&self, text: &str) -> Result<()> {
        let status = Command::new("wl-copy")
            .arg(text)
            .status()
            .context("run wl-copy")?;
        if !status.success() {
            bail!("wl-copy failed: {status}");
        }
        Ok(())
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

pub fn is_text_mime(list_types: &str) -> bool {
    list_types.lines().map(str::trim).any(|mime| {
        mime.starts_with("text/") || matches!(mime, "UTF8_STRING" | "STRING" | "TEXT")
    })
}

pub fn chord_args(chord: PasteChord) -> &'static [&'static str] {
    match chord {
        PasteChord::CtrlV => &["-M", "ctrl", "-k", "v", "-m", "ctrl"],
        PasteChord::CtrlShiftV => &[
            "-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl",
        ],
    }
}

pub fn insert(
    text: &str,
    target: &WindowInfo,
    cfg: &Config,
    sys: &dyn System,
) -> Result<()> {
    sys.focus_window(target.id)?;
    match cfg.resolve_mode(target.app_id.as_deref()) {
        Resolved::Type => {
            if sys.type_text(text).is_ok() {
                return Ok(());
            }
            insert_paste(text, target, cfg, sys)
        }
        Resolved::Paste => insert_paste(text, target, cfg, sys),
    }
}

fn insert_paste(
    text: &str,
    target: &WindowInfo,
    cfg: &Config,
    sys: &dyn System,
) -> Result<()> {
    let previous = sys.read_clipboard();
    sys.write_clipboard(text)?;
    sys.sleep(Duration::from_millis(60));
    sys.send_chord(cfg.paste_chord(target.app_id.as_deref()))?;
    sys.sleep(Duration::from_millis(350));

    if let Some(previous) = previous {
        if sys.read_clipboard().as_deref() == Some(text) {
            sys.write_clipboard(&previous)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::niri::WindowInfo;
    use std::cell::{Cell, RefCell};

    struct Fake {
        calls: RefCell<Vec<String>>,
        clip: RefCell<Option<String>>,
        reads: Cell<u32>,
        steal: RefCell<Option<String>>,
        fail_type: bool,
        fail_focus: bool,
    }

    impl Fake {
        fn new(clip: Option<&str>) -> Self {
            Self {
                calls: RefCell::new(vec![]),
                clip: RefCell::new(clip.map(str::to_string)),
                reads: Cell::new(0),
                steal: RefCell::new(None),
                fail_type: false,
                fail_focus: false,
            }
        }

        fn steal_on_second_read(&self, text: &str) {
            self.steal.replace(Some(text.to_string()));
        }
    }

    impl System for Fake {
        fn focus_window(&self, id: u64) -> anyhow::Result<()> {
            self.calls.borrow_mut().push(format!("focus:{id}"));
            if self.fail_focus {
                anyhow::bail!("focus failed");
            }
            Ok(())
        }

        fn type_text(&self, text: &str) -> anyhow::Result<()> {
            self.calls.borrow_mut().push(format!("type:{text}"));
            if self.fail_type {
                anyhow::bail!("wtype missing");
            }
            Ok(())
        }

        fn send_chord(&self, chord: PasteChord) -> anyhow::Result<()> {
            let name = match chord {
                PasteChord::CtrlV => "chord:ctrlv",
                PasteChord::CtrlShiftV => "chord:ctrlshiftv",
            };
            self.calls.borrow_mut().push(name.to_string());
            Ok(())
        }

        fn read_clipboard(&self) -> Option<String> {
            self.calls.borrow_mut().push("clip-read".to_string());
            let reads = self.reads.get() + 1;
            self.reads.set(reads);
            if reads == 2 {
                if let Some(text) = self.steal.borrow_mut().take() {
                    self.clip.replace(Some(text));
                }
            }
            self.clip.borrow().clone()
        }

        fn write_clipboard(&self, text: &str) -> anyhow::Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("clip-write:{text}"));
            self.clip.replace(Some(text.to_string()));
            Ok(())
        }

        fn sleep(&self, _duration: Duration) {}
    }

    fn win(app_id: &str) -> WindowInfo {
        WindowInfo {
            id: 7,
            app_id: Some(app_id.to_string()),
            title: "target".to_string(),
        }
    }

    #[test]
    fn type_path_never_touches_clipboard() {
        let f = Fake::new(Some("old"));
        insert("😂", &win("com.mitchellh.ghostty"), &Config::default(), &f).unwrap();
        let calls = f.calls.borrow();
        assert_eq!(calls[0], "focus:7");
        assert_eq!(calls[1], "type:😂");
        assert!(!calls.iter().any(|c| c.starts_with("clip-write")));
    }

    #[test]
    fn paste_restores_previous_text_only_if_unchanged() {
        let f = Fake::new(Some("old"));
        insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
        assert_eq!(
            f.calls
                .borrow()
                .iter()
                .filter(|c| c.starts_with("clip-write"))
                .count(),
            2
        );
        assert_eq!(f.clip.borrow().as_deref(), Some("old"));
    }

    #[test]
    fn paste_leaves_a_newer_clipboard_alone() {
        let f = Fake::new(Some("old"));
        f.steal_on_second_read("new");
        insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
        assert_eq!(f.clip.borrow().as_deref(), Some("new"));
    }

    #[test]
    fn image_clipboard_is_not_restored() {
        let f = Fake::new(None);
        insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
        assert_eq!(f.clip.borrow().as_deref(), Some("😂"));
    }

    #[test]
    fn stale_target_aborts_without_typing() {
        let mut f = Fake::new(Some("old"));
        f.fail_focus = true;
        assert!(insert("😂", &win("google-chrome"), &Config::default(), &f).is_err());
        assert!(!f
            .calls
            .borrow()
            .iter()
            .any(|c| c.starts_with("type:") || c.starts_with("chord:")));
    }

    #[test]
    fn type_failure_falls_back_to_paste() {
        let mut f = Fake::new(Some("old"));
        f.fail_type = true;
        insert("😂", &win("com.mitchellh.ghostty"), &Config::default(), &f).unwrap();
        assert!(f.calls.borrow().iter().any(|c| c == "chord:ctrlshiftv"));
    }

    #[test]
    fn mime_detection() {
        assert!(is_text_mime("text/plain;charset=utf-8\ntext/html"));
        assert!(!is_text_mime("image/png\napplication/octet-stream"));
    }
}
