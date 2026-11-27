# emojipick on GNOME

Mutter has no `wlr-layer-shell`, so the picker uses a normal undecorated
window instead of a layer surface. It also needs the GNOME Shell extension
for reliable "capture the focused window / give focus back" behaviour.

## Install the extension

Copy `gnome-extension/emojipick@nii01` to
`~/.local/share/gnome-shell/extensions/emojipick@nii01`, then:

```bash
glib-compile-schemas ~/.local/share/gnome-shell/extensions/emojipick@nii01/schemas
gnome-extensions enable emojipick@nii01
```

Log out and back in once on Wayland, then check:

```bash
gnome-extensions info emojipick@nii01
```

The extension exposes `org.gnome.Shell.Extensions.Emojipick` on the session
bus and registers two shortcuts:

- `Super+Period` — grid
- `Super+Shift+Period` — quick search

Change them with `dconf-editor` under
`/org/gnome/shell/extensions/emojipick/`, or with:

```bash
gsettings --schemadir ~/.local/share/gnome-shell/extensions/emojipick@nii01/schemas \
  set org.gnome.shell.extensions.emojipick open-picker "['<Super>period']"
```

## Limits

- No backdrop blur; the panel is translucent over the wallpaper.
- The picker is a normal window, not a layer overlay, so it appears in the
  window list.
- Inline search is Fcitx5. On a stock GNOME/IBus session, install Fcitx5 and
  select it; the grid works without it.
