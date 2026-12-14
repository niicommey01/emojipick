use super::model;
use crate::backend::{WindowBackend, WindowInfo};
use crate::config::Config;
use crate::data::Dataset;
use crate::history::History;
use crate::search;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

pub fn build(
    app: &gtk4::Application,
    dataset: Rc<Dataset>,
    cfg: Rc<Config>,
    history: Rc<RefCell<History>>,
    history_path: PathBuf,
    backend: Rc<dyn WindowBackend>,
    target: Option<WindowInfo>,
) -> gtk4::Window {
    let (window, kind) = super::window::overlay(app, 640, 520);
    super::window::anchor_top(kind, &window, 110);

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    root.add_css_class("panel");
    window.set_child(Some(&root));

    let entry = gtk4::SearchEntry::new();
    entry.set_placeholder_text(Some("Search emoji names"));
    root.append(&entry);

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_vexpand(true);
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    scroller.set_child(Some(&list));
    root.append(&scroller);

    let footer = gtk4::Label::new(None);
    footer.add_css_class("footer");
    footer.set_xalign(0.5);
    root.append(&footer);

    let selected = Rc::new(Cell::new(0usize));
    let rows: Rc<RefCell<Vec<gtk4::ListBoxRow>>> = Rc::new(RefCell::new(Vec::new()));
    let chars: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let inserting = Rc::new(super::InsertionGate::default());

    let rebuild: Rc<dyn Fn()> = {
        let list = list.clone();
        let entry = entry.clone();
        let footer = footer.clone();
        let selected = selected.clone();
        let rows = rows.clone();
        let chars = chars.clone();
        let dataset = dataset.clone();
        let cfg = cfg.clone();
        let history = history.clone();
        let history_path = history_path.clone();
        let target = target.clone();
        let backend = backend.clone();
        let app = app.clone();
        let window = window.clone();
        let entry = entry.clone();
        let inserting = inserting.clone();
        Rc::new(move || {
            list.remove_all();
            rows.borrow_mut().clear();
            chars.borrow_mut().clear();
            selected.set(0);

            let query = entry.text().to_string();
            let items = if search::normalize(&query).is_empty() {
                model::filtered(&dataset, "recent", "", &history.borrow(), SystemTime::now())
            } else {
                search::rank(
                    &dataset,
                    &query,
                    &history.borrow(),
                    SystemTime::now(),
                    cfg.max_results,
                )
            };

            for (index, emoji) in items.iter().enumerate() {
                let row = gtk4::ListBoxRow::new();
                let button = gtk4::Button::new();
                button.add_css_class("result-row");

                let content = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
                content.append(&super::emoji_label(&emoji.char));

                let text = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let name = gtk4::Label::new(Some(&emoji.name));
                name.add_css_class("result-name");
                name.set_xalign(0.0);
                let meta_text = if emoji.shortcodes.is_empty() {
                    emoji.keywords.join(" · ")
                } else {
                    format!(
                        "{} · {}",
                        emoji.shortcodes.join(", "),
                        emoji.keywords.join(" · ")
                    )
                };
                let meta = gtk4::Label::new(Some(&meta_text));
                meta.add_css_class("result-meta");
                meta.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                meta.set_xalign(0.0);
                text.append(&name);
                text.append(&meta);
                content.append(&text);
                button.set_child(Some(&content));
                row.set_child(Some(&button));

                let app = app.clone();
                let window = window.clone();
                let target = target.clone();
                let backend = backend.clone();
                let history = history.clone();
                let history_path = history_path.clone();
                let cfg = cfg.clone();
                let ch = emoji.char.clone();
                let entry = entry.clone();
                let inserting = inserting.clone();
                button.connect_clicked(move |_| {
                    super::accept(
                        &app,
                        &window,
                        kind,
                        &backend,
                        &target,
                        &history,
                        &history_path,
                        &cfg,
                        &ch,
                        &entry,
                        &inserting,
                    );
                });

                list.append(&row);
                rows.borrow_mut().push(row);
                chars.borrow_mut().push(emoji.char.clone());
                if index == 0 {
                    if let Some(first) = rows.borrow().first() {
                        list.select_row(Some(first));
                    }
                }
            }

            footer.set_text(&if target.is_none() {
                "No text target — Esc, click a text box, reopen".to_string()
            } else if items.is_empty() {
                if search::normalize(&entry.text()).is_empty() {
                    "Type a name to search".to_string()
                } else {
                    "No matches".to_string()
                }
            } else {
                "↑↓ select · ↵ insert · esc close".to_string()
            });
        })
    };

    {
        let rebuild = rebuild.clone();
        entry.connect_search_changed(move |_| rebuild());
    }

    {
        let app = app.clone();
        let window = window.clone();
        entry.connect_stop_search(move |_| {
            window.close();
            app.quit();
        });
    }

    {
        let app = app.clone();
        let window = window.clone();
        let target = target.clone();
        let backend = backend.clone();
        let history = history.clone();
        let history_path = history_path.clone();
        let cfg = cfg.clone();
        let selected = selected.clone();
        let chars = chars.clone();
        let entry_for_focus = entry.clone();
        let inserting = inserting.clone();
        entry.connect_activate(move |_| {
            let index = selected.get();
            if let Some(ch) = chars.borrow().get(index).cloned() {
                super::accept(
                    &app,
                    &window,
                    kind,
                    &backend,
                    &target,
                    &history,
                    &history_path,
                    &cfg,
                    &ch,
                    &entry_for_focus,
                    &inserting,
                );
            }
        });
    }

    {
        let selected = selected.clone();
        let rows = rows.clone();
        list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                if let Some(index) = rows.borrow().iter().position(|candidate| candidate == row) {
                    selected.set(index);
                }
            }
        });
    }

    let key = gtk4::EventControllerKey::new();
    key.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let app = app.clone();
        let window = window.clone();
        let entry = entry.clone();
        let selected = selected.clone();
        let chars = chars.clone();
        let rows = rows.clone();
        let list = list.clone();
        key.connect_key_pressed(move |_, keyval, _, _| {
            use gtk4::gdk::Key;
            match keyval {
                Key::Escape => {
                    window.close();
                    app.quit();
                    gtk4::glib::Propagation::Stop
                }
                Key::Left | Key::Right => gtk4::glib::Propagation::Proceed,
                Key::Up | Key::Down => {
                    let len = chars.borrow().len();
                    if len == 0 {
                        return gtk4::glib::Propagation::Stop;
                    }
                    let current = selected.get();
                    let next = match keyval {
                        Key::Up => current.saturating_sub(1),
                        Key::Down => (current + 1).min(len - 1),
                        _ => current,
                    };
                    selected.set(next);
                    if let Some(row) = rows.borrow().get(next) {
                        list.select_row(Some(row));
                    }
                    entry.grab_focus();
                    gtk4::glib::Propagation::Stop
                }
                _ => gtk4::glib::Propagation::Proceed,
            }
        });
    }
    window.add_controller(key);

    {
        let entry = entry.clone();
        gtk4::glib::idle_add_local_once(move || {
            entry.grab_focus();
        });
    }

    rebuild();
    window
}
