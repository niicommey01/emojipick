use crate::backend::{WindowBackend, WindowInfo};
use crate::config::{Config, PasteChord, Resolved};
use anyhow::{bail, Context, Result};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

pub trait System {
    fn focused_window(&self) -> Option<WindowInfo>;
    fn focus_window(&self, id: &str) -> Result<()>;
    fn type_text(&self, text: &str) -> Result<()>;
    fn send_chord(&self, chord: PasteChord) -> Result<()>;
    fn read_clipboard(&self) -> Option<String>;
    fn write_clipboard(&self, text: &str) -> Result<()>;
    fn sleep(&self, duration: Duration);
}

pub struct RealSystem {
    pub backend: Rc<dyn WindowBackend>,
}

impl System for RealSystem {
    fn focused_window(&self) -> Option<WindowInfo> {
        self.backend.focused_window()
    }

    fn focus_window(&self, id: &str) -> Result<()> {
        self.backend.focus_window(id)
    }

    fn type_text(&self, text: &str) -> Result<()> {
        let status = Command::new("wtype")
            .arg("--")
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
        let types = String::from_utf8_lossy(&types.stdout);
        let mime = [
            "text/plain;charset=utf-8",
            "text/plain",
            "UTF8_STRING",
            "STRING",
        ]
        .iter()
        .find(|candidate| types.lines().any(|line| line.trim() == **candidate))?;
        let output = Command::new("wl-paste")
            .arg("--no-newline")
            .arg("--type")
            .arg(mime)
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
        matches!(
            mime,
            "text/plain" | "text/plain;charset=utf-8" | "UTF8_STRING" | "STRING"
        )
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

pub fn insert(text: &str, target: &WindowInfo, cfg: &Config, sys: &dyn System) -> Result<()> {
    sys.focus_window(&target.id)?;
    sys.sleep(Duration::from_millis(30));
    match sys.focused_window() {
        Some(window) if window.id == target.id => {}
        _ => bail!("target window is not focused"),
    }
    match cfg.resolve_mode_for(target) {
        Resolved::Type => {
            if sys.type_text(text).is_ok() {
                // Do not re-present the picker before the virtual-key events
                // have had time to reach the target.
                sys.sleep(Duration::from_millis(50));
                return Ok(());
            }
            insert_paste(text, target, cfg, sys)
        }
        Resolved::Paste => insert_paste(text, target, cfg, sys),
    }
}

fn insert_paste(text: &str, target: &WindowInfo, cfg: &Config, sys: &dyn System) -> Result<()> {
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
    use crate::backend::WindowInfo;
    use crate::config::Config;
    use std::cell::{Cell, RefCell};

    struct Fake {
        calls: RefCell<Vec<String>>,
        sleeps: RefCell<Vec<Duration>>,
        clip: RefCell<Option<String>>,
        reads: Cell<u32>,
        steal: RefCell<Option<String>>,
        fail_type: bool,
        fail_focus: bool,
        fail_chord: bool,
        focus_id: Option<String>,
    }

    impl Fake {
        fn new(clip: Option<&str>) -> Self {
            Self {
                calls: RefCell::new(vec![]),
                sleeps: RefCell::new(vec![]),
                clip: RefCell::new(clip.map(str::to_string)),
                reads: Cell::new(0),
                steal: RefCell::new(None),
                fail_type: false,
                fail_focus: false,
                fail_chord: false,
                focus_id: None,
            }
        }

        fn steal_on_second_read(&self, text: &str) {
            self.steal.replace(Some(text.to_string()));
        }
    }

    impl System for Fake {
        fn focused_window(&self) -> Option<WindowInfo> {
            Some(WindowInfo {
                id: self.focus_id.clone().unwrap_or_else(|| "7".to_string()),
                app_id: Some("target".to_string()),
                title: "target".to_string(),
                pid: None,
            })
        }

        fn focus_window(&self, id: &str) -> anyhow::Result<()> {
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
            if self.fail_chord {
                anyhow::bail!("chord failed");
            }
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
            self.calls.borrow_mut().push(format!("clip-write:{text}"));
            self.clip.replace(Some(text.to_string()));
            Ok(())
        }

        fn sleep(&self, duration: Duration) {
            self.sleeps.borrow_mut().push(duration);
        }
    }

    fn win(app_id: &str) -> WindowInfo {
        WindowInfo {
            id: "7".to_string(),
            app_id: Some(app_id.to_string()),
            title: "target".to_string(),
            pid: None,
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
    fn type_path_waits_for_virtual_key_delivery_before_returning() {
        let f = Fake::new(Some("old"));
        insert("😂", &win("com.mitchellh.ghostty"), &Config::default(), &f).unwrap();
        assert_eq!(
            f.sleeps.borrow().as_slice(),
            [Duration::from_millis(30), Duration::from_millis(50)]
        );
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
    fn stale_focus_after_refocus_aborts_without_typing() {
        let mut f = Fake::new(Some("old"));
        f.focus_id = Some("99".to_string());
        assert!(insert("😂", &win("google-chrome"), &Config::default(), &f).is_err());
        assert!(!f
            .calls
            .borrow()
            .iter()
            .any(|c| c.starts_with("type:") || c.starts_with("chord:")));
    }

    #[test]
    fn paste_failure_keeps_emoji_on_clipboard() {
        let mut f = Fake::new(Some("old"));
        f.fail_chord = true;
        assert!(insert("😂", &win("google-chrome"), &Config::default(), &f).is_err());
        assert_eq!(f.clip.borrow().as_deref(), Some("😂"));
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
        assert!(is_text_mime("text/plain"));
        assert!(!is_text_mime("image/png\napplication/octet-stream"));
        assert!(!is_text_mime("text/html"));
        assert!(!is_text_mime("text/uri-list\nx-special/gnome-copied-files"));
    }
}
