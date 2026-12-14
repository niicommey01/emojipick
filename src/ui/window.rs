use gtk4::prelude::*;
use gtk4_layer_shell::{is_supported, Edge, KeyboardMode, Layer, LayerShell};

/// Layer-shell gives the Spotlight overlay on niri, Sway, Hyprland and KWin.
/// GNOME/Mutter has no layer-shell, so the same GTK window is used as a
/// regular undecorated toplevel there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Layer,
    Toplevel,
}

pub fn overlay(app: &gtk4::Application, width: i32, height: i32) -> (gtk4::Window, SurfaceKind) {
    let window = gtk4::Window::builder()
        .application(app)
        .decorated(false)
        .resizable(false)
        .default_width(width)
        .default_height(height)
        .build();

    let force_toplevel = std::env::var_os("EMOJIPICK_FORCE_TOPLEVEL").is_some();
    if is_supported() && !force_toplevel {
        window.init_layer_shell();
        window.set_namespace(Some("emojipick"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_exclusive_zone(0);
        (window, SurfaceKind::Layer)
    } else {
        // Mutter: a normal window. Presenting it takes focus; hiding it
        // returns focus to the target while an emoji is typed.
        window.set_hide_on_close(false);
        (window, SurfaceKind::Toplevel)
    }
}

pub fn anchor_top(kind: SurfaceKind, window: &gtk4::Window, margin: i32) {
    if kind == SurfaceKind::Layer {
        window.set_anchor(Edge::Top, true);
        window.set_margin(Edge::Top, margin);
    }
}

pub fn begin_insert(kind: SurfaceKind, window: &gtk4::Window) {
    match kind {
        SurfaceKind::Layer => window.set_keyboard_mode(KeyboardMode::None),
        SurfaceKind::Toplevel => window.set_visible(false),
    }
}

pub fn end_insert(kind: SurfaceKind, window: &gtk4::Window) {
    match kind {
        SurfaceKind::Layer => {
            window.set_keyboard_mode(KeyboardMode::Exclusive);
            window.present();
        }
        SurfaceKind::Toplevel => window.present(),
    }
}
