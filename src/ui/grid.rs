use super::model;
use crate::config::Config;
use crate::data::Dataset;
use crate::history::History;
use crate::niri::WindowInfo;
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
    target: Option<WindowInfo>,
    monitor: Option<&gtk4::gdk::Monitor>,
) -> gtk4::Window {
    let window = super::window::overlay(app, 760, 560, monitor);
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    root.set_margin_top(10);
    root.set_margin_bottom(10);
    window.set_child(Some(&root));

    let entry = gtk4::SearchEntry::new();
    entry.set_placeholder_text(Some("Search emojis"));
    entry.set_margin_start(8);
    entry.set_margin_end(8);
    root.append(&entry);

    let chip_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    chip_bar.set_margin_start(8);
    chip_bar.set_margin_end(8);
    let chips_scroll = gtk4::ScrolledWindow::new();
    chips_scroll.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Never);
    chips_scroll.set_child(Some(&chip_bar));
    chips_scroll.set_min_content_height(38);
    root.append(&chips_scroll);

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    let flow = gtk4::FlowBox::new();
    flow.set_min_children_per_line(8);
    flow.set_max_children_per_line(8);
    flow.set_homogeneous(true);
    flow.set_hexpand(true);
    flow.set_valign(gtk4::Align::Start);
    flow.set_selection_mode(gtk4::SelectionMode::None);
    flow.set_activate_on_single_click(true);
    flow.set_row_spacing(2);
    flow.set_column_spacing(2);
    flow.set_margin_start(8);
    flow.set_margin_end(8);
    scroller.set_child(Some(&flow));
    root.append(&scroller);

    let footer = gtk4::Label::new(None);
    footer.add_css_class("footer");
    footer.set_xalign(0.0);
    root.append(&footer);

    let category = Rc::new(RefCell::new("recent".to_string()));
    let selected = Rc::new(Cell::new(0usize));
    let chars: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let buttons: Rc<RefCell<Vec<gtk4::Button>>> = Rc::new(RefCell::new(Vec::new()));

    let rebuild: Rc<dyn Fn()> = {
        let flow = flow.clone();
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
        let app = app.clone();
        let window = window.clone();
        Rc::new(move || {
            while let Some(child) = flow.first_child() {
                flow.remove(&child);
            }
            buttons.borrow_mut().clear();
            chars.borrow_mut().clear();
            selected.set(0);

            let query = entry.text().to_string();
            let items = model::filtered(
                &dataset,
                &category.borrow(),
                &query,
                &history.borrow(),
                SystemTime::now(),
            );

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
                let history = history.clone();
                let history_path = history_path.clone();
                let cfg = cfg.clone();
                let ch = emoji.char.clone();
                button.connect_clicked(move |_| {
                    super::accept(&app, &window, &target, &history, &history_path, &cfg, &ch);
                });
                flow.insert(&button, -1);
                buttons.borrow_mut().push(button);
                chars.borrow_mut().push(emoji.char.clone());
            }

            footer.set_text(&super::target_footer(&target, items.len()));
        })
    };

    let chip_buttons: Rc<RefCell<Vec<(String, gtk4::Button)>>> = Rc::new(RefCell::new(Vec::new()));
    for (slug, label) in model::categories() {
        let button = gtk4::Button::with_label(&label);
        button.add_css_class("chip");
        if slug == "recent" {
            button.add_css_class("chip-active");
        }
        let rebuild = rebuild.clone();
        let category = category.clone();
        let chip_buttons_for_click = chip_buttons.clone();
        let entry = entry.clone();
        let slug_for_click = slug.clone();
        button.connect_clicked(move |_| {
            *category.borrow_mut() = slug_for_click.clone();
            for (chip_slug, chip) in chip_buttons_for_click.borrow().iter() {
                if chip_slug == &slug_for_click {
                    chip.add_css_class("chip-active");
                } else {
                    chip.remove_css_class("chip-active");
                }
            }
            entry.grab_focus();
            rebuild();
        });
        chip_bar.append(&button);
        chip_buttons.borrow_mut().push((slug, button));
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
        let history = history.clone();
        let history_path = history_path.clone();
        let cfg = cfg.clone();
        let selected = selected.clone();
        let chars = chars.clone();
        entry.connect_activate(move |_| {
            let index = selected.get();
            if let Some(ch) = chars.borrow().get(index).cloned() {
                super::accept(&app, &window, &target, &history, &history_path, &cfg, &ch);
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
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    let len = chars.borrow().len();
                    if len == 0 {
                        return gtk4::glib::Propagation::Stop;
                    }
                    let current = selected.get();
                    let next = match keyval {
                        Key::Left => current.saturating_sub(1),
                        Key::Right => (current + 1).min(len - 1),
                        Key::Up => current.saturating_sub(8),
                        Key::Down => (current + 8).min(len - 1),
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
