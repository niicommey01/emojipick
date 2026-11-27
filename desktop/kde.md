# emojipick on KDE Plasma 6

KWin supports `wlr-layer-shell` (Plasma 6.6+), so the overlay keeps the
layer-shell look. Focus is handled through `kdotool`, which uses KWin's
scripting API.

## Dependencies

```bash
sudo dnf install kdotool        # Fedora
sudo pacman -S kdotool          # Arch
```

## Shortcut

Add a custom shortcut in System Settings → Keyboard → Shortcuts → Custom
Shortcuts:

- Command: `emojipick grid` (or the absolute path)
- Key: `Meta+Period`

For the quick overlay, add `emojipick quick` on `Ctrl+Alt+Shift+E`.

Scripting KDE shortcuts is version-sensitive; the GUI is the reliable path.
If you write `~/.config/kglobalshortcutsrc` directly, log out and back in
before expecting the binding to work.

## Blur

The panel is translucent. KWin blur on layer-shell surfaces depends on the
Plasma version and the active blur effect; if it does not apply, the panel
will still be readable but without the niri-style backdrop blur.
