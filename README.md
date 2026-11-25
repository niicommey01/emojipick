# emojipick

A systemwide emoji picker for niri, using Apple Color Emoji.

- `Mod+.` — grid (primary): categories, search, recents, keyboard and mouse.
- `Ctrl+Alt+E` — quick search (secondary): type names/keywords, Enter inserts.

Selections are typed into whatever app has focus with `wtype`; Chromium and
Electron apps use a clipboard-paste path because they can ignore synthetic
key events. No daemon runs in the background.

## Requirements

- Fedora with niri 26.04 (Fedora 44 tested). Wayland only.
- Build: `gtk4-devel`, `gtk4-layer-shell-devel`.
- Runtime: `wtype`, `wl-clipboard`.

```bash
sudo dnf install -y gtk4-devel gtk4-layer-shell-devel wtype wl-clipboard
make install          # -> ~/.local/bin/emojipick
```

## Apple emoji font

```bash
make font
fc-match emoji        # must print "Apple Color Emoji"
```

The script downloads the Fedora RPM from
[samuelngs/apple-emoji-ttf](https://github.com/samuelngs/apple-emoji-ttf),
installs it, and writes
`~/.config/fontconfig/conf.d/60-apple-color-emoji.conf`. The preference is
scoped to the emoji family and a `Noto Color Emoji` alias; text fallback
order is untouched, so ©/®/™ and arrows do not change.

Undo:

```bash
sudo dnf remove fonts-apple-color-emoji
rm ~/.config/fontconfig/conf.d/60-apple-color-emoji.conf
fc-cache -f
```

Flatpaks do not read the host fontconfig. Zen can be fixed per-app; Telegram
Desktop draws its own emoji images and cannot use the font at all.

## niri bindings

1. Add to `~/.config/niri/config.kdl`:

   ```kdl
   include optional=true "emojipick.kdl"
   ```

2. Copy `niri/emojipick.kdl` to `~/.config/niri/emojipick.kdl` (or paste its
   two binds into your config).
3. `Mod+.` is already `expel-window-from-column` in
   `~/.config/niri/dms/binds.kdl`. Change that line to
   `Mod+Shift+Period`, and let the picker own `Mod+.`. DMS may rewrite its
   file, so keep the change in your own config if you can.

`make print-binds` prints the snippet.

## Configuration

Optional `~/.config/emojipick/config.toml`:

```toml
max_results = 12
insertion = "auto"   # auto | type | paste
history_limit = 256

[theme]
background = "#1e1e24"
foreground = "#e8e8ea"
accent = "#8ab4f8"
radius = 14

[[app_rules]]        # first match wins; substring, case-insensitive
match = "chrome"
insert = "paste"
paste_chord = "ctrl_v"   # ctrl_v | ctrl_shift_v
```

Defaults already paste in Chrome/Chromium/Brave/Edge/Electron and type
everywhere else. Terminals use `ctrl_shift_v` on the paste path.

History lives in `~/.local/state/emojipick/history.json`.

## Behaviour and limits

- Single-codepoint emoji are typed directly; the clipboard is untouched on
  that path.
- On the paste path, plain-text clipboards are restored only if they still
  hold the emoji; rich multi-MIME clipboards are replaced.
- With no focused text target (overview, DMS surface), the picker shows a
  hint and inserts nothing.
- Skin-tone variants are not in the index yet.
- `laugh` shows the laughing set (😆/😂/🤣); there is no popularity ranking,
  so 😂 is not guaranteed first.
- Known issue: some Qt apps render Apple emoji poorly or not at all. The
  picker itself is GTK and falls back to Noto rather than tofu.

## Acceptance checks

1. WhatsApp Web in `google-chrome`: `Mod+.` → pick → Enter → emoji lands in
   the message box.
2. Ghostty, Zen, a GTK app and a Qt app: same.
3. `Ctrl+Alt+E`: type `laugh`, Enter inserts a laughing emoji.
4. `👨‍👩‍👧‍👦` and `🇳🇬` insert as single graphemes.
5. Recents persist after a restart.
6. Esc and the no-target case insert nothing.
7. `fc-match emoji` reports Apple; host apps show Apple artwork.

## Development

```bash
make test     # cargo tests + generator tests
make lint     # fmt + clippy
make data     # regenerate data/emoji.json from Unicode/CLDR/iamcal
```

Data is generated from Unicode 17.0 `emoji-test.txt`, CLDR `release-48`
annotations and `iamcal/emoji-data`, keeping 1914 fully-qualified
tone-less entries. The JSON is committed so builds are offline.
