use crate::config::Config;

use crate::history::History;
use crate::insert::{insert, RealSystem};
use crate::niri::WindowInfo;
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

pub fn run(mode: Mode) -> std::process::ExitCode {
    let config_path = paths::config_path();
    let state_path = paths::state_path();
    let cfg = Rc::new(crate::config::load(&config_path));
    let history = Rc::new(RefCell::new(History::load(&state_path, cfg.history_limit)));
    let dataset = Rc::new(crate::data::load());
    let target = crate::niri::focused_window();
    let output = crate::niri::focused_output();

    let app = gtk4::Application::builder()
        .application_id("dev.nii01.Emojipick")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        install_css(&cfg);
        install_icons();
        let monitor = find_monitor(output.as_deref());
        let window = match mode {
            Mode::Grid => grid::build(
                app,
                dataset.clone(),
                cfg.clone(),
                history.clone(),
                state_path.clone(),
                target.clone(),
                monitor.as_ref(),
            ),
            Mode::Quick => quick::build(
                app,
                dataset.clone(),
                cfg.clone(),
                history.clone(),
                state_path.clone(),
                target.clone(),
                monitor.as_ref(),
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

fn find_monitor(name: Option<&str>) -> Option<gtk4::gdk::Monitor> {
    let name = name?;
    let display = gtk4::gdk::Display::default()?;
    let monitors = display.monitors();
    for index in 0..monitors.n_items() {
        let Some(object) = monitors.item(index) else {
            continue;
        };
        let Ok(monitor) = object.downcast::<gtk4::gdk::Monitor>() else {
            continue;
        };
        if monitor.connector().as_deref() == Some(name) {
            return Some(monitor);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn accept(
    app: &gtk4::Application,
    window: &gtk4::Window,
    target: &Option<WindowInfo>,
    history: &Rc<RefCell<History>>,
    history_path: &Path,
    cfg: &Config,
    ch: &str,
    accepted: &Rc<Cell<bool>>,
) {
    let Some(target) = target.clone() else {
        return;
    };

    accepted.set(true);
    {
        let mut history = history.borrow_mut();
        history.record(ch, SystemTime::now());
        let _ = history.save(history_path);
    }

    window.set_visible(false);
    let app = app.clone();
    let cfg = cfg.clone();
    let ch = ch.to_string();
    gtk4::glib::timeout_add_local_once(Duration::from_millis(90), move || {
        if let Err(err) = insert(&ch, &target, &cfg, &RealSystem) {
            eprintln!("emojipick: {err}");
            let _ = std::process::Command::new("notify-send")
                .args([
                    "--app-name=emojipick",
                    "Couldn't insert emoji",
                    "The target window may have changed. Try again.",
                ])
                .status();
        }
        app.quit();
    });
}

pub(crate) fn close_on_focus_loss(
    app: &gtk4::Application,
    window: &gtk4::Window,
    _target_id: Option<u64>,
    accepted: Rc<Cell<bool>>,
) {
    let app = app.clone();
    let was_active = Rc::new(Cell::new(false));
    window.connect_notify_local(Some("is-active"), move |window, _| {
        if window.is_active() {
            was_active.set(true);
            return;
        }
        if was_active.get() && !accepted.get() {
            window.close();
            app.quit();
        }
    });
}

pub(crate) fn emoji_label(ch: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(ch));
    label.add_css_class("emoji-glyph");
    label.set_xalign(0.0);
    label
}
