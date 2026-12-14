use crate::backend::{self, WindowBackend, WindowInfo};
use crate::config::Config;

use crate::history::History;
use crate::insert::{insert, RealSystem};
use crate::paths;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

pub mod grid;
pub mod model;
pub mod quick;
pub mod theme;
mod window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Quick,
    Grid,
}

#[derive(Default)]
pub(crate) struct InsertionGate {
    active: Cell<bool>,
}

impl InsertionGate {
    fn try_begin(&self) -> bool {
        !self.active.replace(true)
    }

    fn finish(&self) {
        self.active.set(false);
    }
}

pub fn run(mode: Mode) -> std::process::ExitCode {
    let config_path = paths::config_path();
    let state_path = paths::state_path();
    let cfg = Rc::new(crate::config::load(&config_path));
    let history = Rc::new(RefCell::new(History::load(&state_path, cfg.history_limit)));
    let dataset = Rc::new(crate::data::load());
    let backend: Rc<dyn WindowBackend> = Rc::from(backend::detect());
    let target = backend.focused_window();

    let app = gtk4::Application::builder()
        .application_id("dev.nii01.Emojipick")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        install_css(&cfg);
        install_icons();
        let window = match mode {
            Mode::Grid => grid::build(
                app,
                dataset.clone(),
                cfg.clone(),
                history.clone(),
                state_path.clone(),
                backend.clone(),
                target.clone(),
            ),
            Mode::Quick => quick::build(
                app,
                dataset.clone(),
                cfg.clone(),
                history.clone(),
                state_path.clone(),
                backend.clone(),
                target.clone(),
            ),
        };
        window.present();
    });

    let code = app.run_with_args(&["emojipick"]);
    std::process::ExitCode::from(code)
}

fn install_css(cfg: &Config) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&theme::css(&cfg.theme));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn install_icons() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    let theme = gtk4::IconTheme::for_display(&display);
    theme.add_search_path(paths::icons_dir());
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    if dev.is_dir() {
        theme.add_search_path(dev);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn accept(
    app: &gtk4::Application,
    window: &gtk4::Window,
    kind: window::SurfaceKind,
    backend: &Rc<dyn WindowBackend>,
    target: &Option<WindowInfo>,
    history: &Rc<RefCell<History>>,
    history_path: &Path,
    cfg: &Config,
    ch: &str,
    entry: &gtk4::SearchEntry,
    inserting: &Rc<InsertionGate>,
) {
    let Some(target) = target.clone() else {
        return;
    };
    if !inserting.try_begin() {
        return;
    }

    {
        let mut history = history.borrow_mut();
        history.record(ch, SystemTime::now());
        let _ = history.save(history_path);
    }

    if cfg.stay_open {
        window::begin_insert(kind, window);
    } else {
        window.set_visible(false);
    }
    let app = app.clone();
    let window = window.clone();
    let entry = entry.clone();
    let cfg = cfg.clone();
    let backend = backend.clone();
    let ch = ch.to_string();
    let inserting = inserting.clone();
    gtk4::glib::timeout_add_local_once(Duration::from_millis(90), move || {
        let system = RealSystem {
            backend: backend.clone(),
        };
        if let Err(err) = insert(&ch, &target, &cfg, &system) {
            eprintln!("emojipick: {err}");
            let _ = std::process::Command::new("notify-send")
                .args([
                    "--app-name=emojipick",
                    "Couldn't insert emoji",
                    "The target window may have changed. Try again.",
                ])
                .status();
        }
        if cfg.stay_open {
            window::end_insert(kind, &window);
            entry.grab_focus();
        } else {
            app.quit();
        }
        inserting.finish();
    });
}

pub(crate) fn emoji_label(ch: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(ch));
    label.add_css_class("emoji-glyph");
    label.set_xalign(0.0);
    label
}

#[cfg(test)]
mod tests {
    use super::InsertionGate;

    #[test]
    fn insertion_gate_rejects_overlapping_insertions() {
        let gate = InsertionGate::default();
        assert!(gate.try_begin());
        assert!(!gate.try_begin());
    }

    #[test]
    fn insertion_gate_allows_sequential_insertions_after_finish() {
        let gate = InsertionGate::default();
        assert!(gate.try_begin());
        gate.finish();
        assert!(gate.try_begin());
    }
}
