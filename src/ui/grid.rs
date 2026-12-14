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
const INITIAL_GRID_RESULTS: usize = 32;
const MAX_GRID_RESULTS: usize = 300;

fn grid_result_limit(total: usize, requested: usize) -> usize {
    total.min(requested).min(MAX_GRID_RESULTS)
}

pub fn build(
    app: &gtk4::Application,
    dataset: Rc<Dataset>,
    cfg: Rc<Config>,
    history: Rc<RefCell<History>>,
    history_path: PathBuf,
    backend: Rc<dyn WindowBackend>,
    target: Option<WindowInfo>,
) -> gtk4::Window {
    let (window, kind) = super::window::overlay(app, 360, 360);
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    root.add_css_class("panel");
    window.set_child(Some(&root));

    let entry = gtk4::SearchEntry::new();
    entry.set_placeholder_text(Some("Search emojis"));
    root.append(&entry);

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    let initial_flow = new_flow();
    let initial_frame = gtk4::CenterBox::new();
    initial_frame.set_center_widget(Some(&initial_flow));
    scroller.set_child(Some(&initial_frame));
    root.append(&scroller);

    let category_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    category_bar.add_css_class("category-bar");
    category_bar.set_halign(gtk4::Align::Center);
    category_bar.set_margin_top(2);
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
    let inserting = Rc::new(super::InsertionGate::default());

    let rebuild: Rc<dyn Fn(usize)> = {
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
        let inserting = inserting.clone();
        Rc::new(move |requested| {
            let flow = new_flow();
            let frame = gtk4::CenterBox::new();
            frame.set_center_widget(Some(&flow));
            scroller.set_child(Some(&frame));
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
            let visible = grid_result_limit(total, requested);
            items.truncate(visible);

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
                flow.insert(&button, -1);
                buttons.borrow_mut().push(button);
                chars.borrow_mut().push(emoji.char.clone());
            }

            let suffix = if total > visible {
                format!(" · showing {visible} of {total}")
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
        image.set_pixel_size(16);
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
            rebuild(MAX_GRID_RESULTS);
        });
        category_bar.append(&button);
        category_buttons.borrow_mut().push((slug, button));
    }

    {
        let rebuild = rebuild.clone();
        entry.connect_search_changed(move |_| rebuild(MAX_GRID_RESULTS));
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

    rebuild(INITIAL_GRID_RESULTS);
    gtk4::glib::idle_add_local_once(move || rebuild(MAX_GRID_RESULTS));
    window
}

fn new_flow() -> gtk4::FlowBox {
    let flow = gtk4::FlowBox::new();
    flow.set_min_children_per_line(COLUMNS as u32);
    flow.set_max_children_per_line(COLUMNS as u32);
    flow.set_homogeneous(true);
    flow.set_hexpand(false);
    flow.set_halign(gtk4::Align::Center);
    flow.set_valign(gtk4::Align::Start);
    flow.set_row_spacing(0);
    flow.set_column_spacing(0);
    flow
}

#[cfg(test)]
mod tests {
    use super::{grid_result_limit, INITIAL_GRID_RESULTS};

    #[test]
    fn grid_result_limit_keeps_first_paint_to_32() {
        assert_eq!(grid_result_limit(300, INITIAL_GRID_RESULTS), 32);
    }

    #[test]
    fn grid_result_limit_keeps_small_categories_intact() {
        assert_eq!(grid_result_limit(12, INITIAL_GRID_RESULTS), 12);
    }

    #[test]
    fn grid_result_limit_caps_full_results_at_300() {
        assert_eq!(grid_result_limit(1914, usize::MAX), 300);
    }
}
