use super::model;
use crate::backend::{WindowBackend, WindowInfo};
use crate::config::Config;
use crate::data::Dataset;
use crate::history::History;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

const COLUMNS: usize = 4;
const MAX_GRID_RESULTS: usize = 300;

pub fn build(
    app: &gtk4::Application,
    dataset: Rc<Dataset>,
    cfg: Rc<Config>,
    history: Rc<RefCell<History>>,
    history_path: PathBuf,
    backend: Rc<dyn WindowBackend>,
    target: Option<WindowInfo>,
) -> gtk4::Window {
    let (window, kind) = super::window::overlay(app, 460, 620);
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    root.add_css_class("panel");
    window.set_child(Some(&root));

    let entry = gtk4::SearchEntry::new();
    entry.set_placeholder_text(Some("Search emojis"));
    root.append(&entry);

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    scroller.set_child(Some(&new_flow()));
    root.append(&scroller);

    let category_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
    category_bar.add_css_class("category-bar");
    category_bar.set_halign(gtk4::Align::Center);
    category_bar.set_margin_top(4);
    root.append(&category_bar);

    let footer = gtk4::Label::new(None);
    footer.add_css_class("footer");
    footer.set_xalign(0.5);
    root.append(&footer);

    let initial = model::initial_category(&history.borrow(), SystemTime::now());
    let category = Rc::new(RefCell::new(initial));
    let selected = Rc::new(Cell::new(0usize));
    let chars: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let buttons: Rc<RefCell<Vec<gtk4::Button>>> = Rc::new(RefCell::new(Vec::new()));

    let rebuild: Rc<dyn Fn()> = {
        let scroller = scroller.clone();
        let entry = entry.clone();
        let footer = footer.clone();
        let category = category.clone();
        let selected = selected.clone();
        let chars = chars.clone();
        let buttons = buttons.clone();
        let dataset = dataset.clone();
        let cfg = cfg.clone();
        let history = history.clone();
        let history_path = history_path.clone();
        let target = target.clone();
        let backend = backend.clone();
        let app = app.clone();
        let window = window.clone();
        let entry = entry.clone();
        Rc::new(move || {
            let flow = new_flow();
            scroller.set_child(Some(&flow));
            buttons.borrow_mut().clear();
            chars.borrow_mut().clear();
            selected.set(0);

            let query = entry.text().to_string();
            let mut items = model::filtered(
                &dataset,
                &category.borrow(),
                &query,
                &history.borrow(),
                SystemTime::now(),
            );
            let total = items.len();
            items.truncate(MAX_GRID_RESULTS);

            for (index, emoji) in items.iter().enumerate() {
                let button = gtk4::Button::with_label(&emoji.char);
                button.add_css_class("emoji-cell");
                button.set_tooltip_text(Some(&emoji.name));
                if index == 0 {
                    button.add_css_class("selected");
                }
                let app = app.clone();
                let window = window.clone();
                let target = target.clone();
                let backend = backend.clone();
                let history = history.clone();
                let history_path = history_path.clone();
                let cfg = cfg.clone();
                let ch = emoji.char.clone();
                let entry = entry.clone();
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
                    );
                });
                flow.insert(&button, -1);
                buttons.borrow_mut().push(button);
                chars.borrow_mut().push(emoji.char.clone());
            }

            let suffix = if total > MAX_GRID_RESULTS {
                format!(" · showing {MAX_GRID_RESULTS} of {total}")
            } else {
                String::new()
            };
            footer.set_text(&if target.is_none() {
                "No text target — Esc, click a text box, reopen".to_string()
            } else if total == 0 {
                "No matches".to_string()
            } else {
                format!("{total} emojis{suffix} · ↑↓←→ select · ↵ insert · esc close")
            });
        })
    };

    let category_buttons: Rc<RefCell<Vec<(String, gtk4::Button)>>> =
        Rc::new(RefCell::new(Vec::new()));
    for (slug, label) in model::categories() {
        let image = gtk4::Image::from_icon_name(&model::icon_for(&slug));
        image.set_pixel_size(18);
        let button = gtk4::Button::new();
        button.set_child(Some(&image));
        button.add_css_class("category-button");
        button.set_tooltip_text(Some(&label));
        if slug == *category.borrow() {
            button.add_css_class("active");
        }
        let rebuild = rebuild.clone();
        let category = category.clone();
        let category_buttons_for_click = category_buttons.clone();
        let entry = entry.clone();
        let slug_for_click = slug.clone();
        button.connect_clicked(move |_| {
            *category.borrow_mut() = slug_for_click.clone();
            for (chip_slug, chip) in category_buttons_for_click.borrow().iter() {
                if chip_slug == &slug_for_click {
                    chip.add_css_class("active");
                } else {
                    chip.remove_css_class("active");
                }
            }
            entry.grab_focus();
            rebuild();
        });
        category_bar.append(&button);
        category_buttons.borrow_mut().push((slug, button));
    }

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
                );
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
        let buttons = buttons.clone();
        key.connect_key_pressed(move |_, keyval, _, _| {
            use gtk4::gdk::Key;
            match keyval {
                Key::Escape => {
                    if entry.text().is_empty() {
                        window.close();
                        app.quit();
                    } else {
                        entry.set_text("");
                    }
                    gtk4::glib::Propagation::Stop
                }
                Key::Left | Key::Right if entry.has_focus() => gtk4::glib::Propagation::Proceed,
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    let len = chars.borrow().len();
                    if len == 0 {
                        return gtk4::glib::Propagation::Stop;
                    }
                    let current = selected.get();
                    let next = match keyval {
                        Key::Left => current.saturating_sub(1),
                        Key::Right => (current + 1).min(len - 1),
                        Key::Up => current.saturating_sub(COLUMNS),
                        Key::Down => (current + COLUMNS).min(len - 1),
                        _ => current,
                    };
                    selected.set(next);
                    for (index, button) in buttons.borrow().iter().enumerate() {
                        if index == next {
                            button.add_css_class("selected");
                        } else {
                            button.remove_css_class("selected");
                        }
                    }
                    if let Some(button) = buttons.borrow().get(next) {
                        button.grab_focus();
                    }
                    let entry = entry.clone();
                    gtk4::glib::idle_add_local_once(move || {
                        entry.grab_focus();
                    });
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

fn new_flow() -> gtk4::FlowBox {
    let flow = gtk4::FlowBox::new();
    flow.set_min_children_per_line(COLUMNS as u32);
    flow.set_max_children_per_line(COLUMNS as u32);
    flow.set_homogeneous(true);
    flow.set_hexpand(true);
    flow.set_valign(gtk4::Align::Start);
    flow.set_row_spacing(2);
    flow.set_column_spacing(2);
    flow
}
