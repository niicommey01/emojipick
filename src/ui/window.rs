
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};

pub fn overlay(
    app: &gtk4::Application,
    width: i32,
    height: i32,
    monitor: Option<&gtk4::gdk::Monitor>,
) -> gtk4::Window {
    let window = gtk4::Window::builder()
        .application(app)
        .decorated(false)
        .resizable(false)
        .default_width(width)
        .default_height(height)
        .build();
    window.init_layer_shell();
    window.set_namespace(Some("emojipick"));
    window.set_layer(Layer::Overlay);
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(0);
    window.set_monitor(monitor);
    window
}
