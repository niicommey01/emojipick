# emojipick

A macOS-Spotlight-style emoji picker for Wayland desktops, using Apple Color
Emoji everywhere.

- `Mod+.` — grid: category icons, search, recents, keyboard and mouse.
- `Ctrl+Alt+E` — inline emoji search through Fcitx5 Quick Phrase (types into
  the focused text box, candidate popup at the caret).
- `Ctrl+Alt+Shift+E` — the overlay quick search, kept as a fallback for apps
  that do not route input to Fcitx.

The grid runs on niri, Sway, Hyprland, KDE Plasma 6 and GNOME 45+. It uses a
layer-shell overlay where the compositor supports it, and a normal window on
GNOME. Selections are typed into the focused app with `wtype`;
Chromium/Electron apps use clipboard-paste because they can ignore synthetic
key events. No daemon runs in the background.

## Desktop support

Wayland only.

| Desktop | Overlay | Target/focus | Blur | Setup |
|---|---|---|---|---|
| niri | layer-shell | niri IPC | native layer-rule | `niri/emojipick.kdl` |
| Sway | layer-shell | `swaymsg` | none (SwayFX only) | `desktop/sway.conf` |
| Hyprland | layer-shell | `hyprctl` | native `layerrule` | `desktop/hyprland.conf` |
| KDE Plasma 6 | layer-shell | `kdotool` | best-effort | `desktop/kde.md` |
| GNOME 45+ | normal window | GNOME Shell extension | none | `desktop/gnome.md` |

Inline Fcitx5 works on any of these desktops once Fcitx5 is your input method.
On stock GNOME/IBus, inline needs Fcitx5 installed and selected; the grid
works without it.

## Install

From a checkout:

```bash
./install.sh
```

Hosted build:

```bash
curl -fsSL https://emojipick.niicommey.me/install.sh | bash
```

For your own host, replace the URL; the installer is host-agnostic. Users can
still compile instead of downloading the prebuilt binary:

```bash
curl -fsSL https://emojipick.niicommey.me/install.sh | bash -s -- --source-only
```

The default install is the **core grid picker**: binary, icons, desktop
hotkey and the system Noto Color Emoji font. It does not download an emoji
font, does not change Fcitx, and does not add the quick-overlay keybinding.
It backs up every config it touches and can be removed with:

```bash
./install.sh --uninstall
```

Add-ons:

```bash
./install.sh --quick        # quick overlay on Ctrl+Alt+Shift+E
./install.sh --fcitx        # Fcitx inline search on Ctrl+Alt+E
./install.sh --font-lite    # 48px Apple font, 14 MB, all glyphs
./install.sh --font-full    # full eight-strike Apple font, 116 MB
./install.sh --all          # quick + inline + lite font (~17 MB total)
```

Core install is under 1 MB to download. The 48px lite font keeps every glyph
and the `morx` table (flags, family/ZWJ sequences) and only removes the higher
bitmap resolutions. Useful flags: `--dry-run`, `--yes`, `--font-path FILE`,
`--no-desktop`, `--desktop niri|sway|hyprland|kde|gnome`, `--no-reload`.

Build a release locally on Ubuntu 24.04 (or a matching container) with
`scripts/package-release.sh`; the prebuilt binary then runs on Fedora 40+,
Ubuntu 24.04+, Debian 13+ and Arch. NixOS is not supported by this installer
(use a flake).

## Hosting the curl endpoint without GitHub

The curl command needs a stable HTTPS URL for `install.sh`, and either a
prebuilt tarball or the source archive. You do not need a GitHub account or
GitHub Actions:

- **Codeberg / GitLab / SourceHut** — free source hosting, raw file URLs,
  releases and CI. No GitHub.
- **Cloudflare R2 / Backblaze B2 / Bunny** — cheap static object storage for
  `install.sh`, the tarball and `SHA256SUMS`; use a custom domain.
- **Your own VPS + Caddy/nginx** — the only option with no third-party forge
  account; you still need a domain or free subdomain.

Build the binary on your machine (or a neutral CI) with:

```bash
scripts/package-release.sh
```

That writes `dist/emojipick-v<version>-linux-<arch>.tar.gz`, a
`dist/emojipick-v<version>-source.tar.gz` for users who compile, and
`dist/SHA256SUMS`. Upload those plus `install.sh` to the host.

Set `BASE_URL` at the top of `install.sh` before uploading it, or pass it at
install time:

```bash
# Prebuilt tarball:
curl -fsSL https://your-host/emojipick/install.sh |
  EMOJIPICK_BASE_URL=https://your-host/emojipick \
  bash

# Source-only, users compile it:
curl -fsSL https://your-host/emojipick/install.sh |
  EMOJIPICK_BASE_URL=https://your-host/emojipick \
  bash -s -- --source-only
```

`EMOJIPICK_BASE_URL` is expected to contain:

```text
install.sh
v<version>/emojipick-v<version>-linux-<arch>.tar.gz
v<version>/emojipick-v<version>-source.tar.gz
v<version>/SHA256SUMS
```

### VPS + Caddy

Point the DNS A/AAAA record at the VPS, open ports 80/443, and serve a
directory with Caddy:

```caddyfile
emojipick.example.com {
    root * /srv/emojipick
    file_server
    encode gzip
}
```

Then publish from the checkout:

```bash
# Fast installs: upload the prebuilt binary and source fallback.
scripts/publish-vps.sh you@vps.example.com https://emojipick.example.com /srv/emojipick

# Users compile on their machine; no binary downloads.
scripts/publish-vps.sh --source-only you@vps.example.com https://emojipick.example.com /srv/emojipick
```

The script builds the release, writes an `install.sh` with `BASE_URL` (and,
with `--source-only`, `SOURCE_ONLY=1`) baked in, uploads it with the tarballs
and checksum, and prints the user-facing one-liner. Caddy obtains the
certificate automatically. Make sure the Caddy user can read
`/srv/emojipick` (for example `sudo chown -R caddy:caddy /srv/emojipick`).
For nginx, use the same directory as `root` and a normal
`location / { try_files $uri =404; }`.

Other useful overrides:

- `EMOJIPICK_FONT_URL` / `EMOJIPICK_FONT_SHA256` — mirror the third-party font
  on your host instead of using the default GitHub release.
- `EMOJIPICK_FCITX5_SOURCE_URL` / `FCITX5_SOURCE_BASE` — mirror the Fcitx5
  source archive used to build the patched module.
- `EMOJIPICK_SOURCE_SHA256` — pin the source tarball when using
  `--source-only`.

Do not use a pastebin, gist or IPFS gateway as the install endpoint; those
URLs are not stable enough for a system installer.

Version URLs are immutable. Bump `Cargo.toml` before rebuilding and
republishing; Cloudflare (or any CDN) may keep serving the previous tarball
under the same `v<version>` path. The installer verifies `SHA256SUMS`, so a
mismatch fails safely instead of installing the wrong file.

## Manual build

- Linux, Wayland, GTK 4.12+.
- Build: `gtk4-devel`, `gtk4-layer-shell-devel`.
- Runtime: `wtype`, `wl-clipboard`; `kdotool` on KDE; the GNOME Shell
  extension on GNOME.

```bash
make build
make install          # binary + icon set in ~/.local
```

## Apple emoji as the default emoji font

`make font` installs the **48px lite** Apple Color Emoji font (14 MB): every
glyph and the `morx` table are preserved, only the 20–96px bitmap strikes
above 48px are removed. `make font-full` installs the original eight-strike
font (116 MB). Both write
`~/.config/fontconfig/conf.d/60-apple-color-emoji.conf`. The preference is
scoped to the emoji family, the `Noto Color Emoji` alias and the `und-zsye`
emoji fallback, so ordinary text and symbols are not recoloured. No sudo is
needed.

The lite font is generated reproducibly from the full TTF with
`scripts/make-lite-font.py`. The installer’s `--font-lite` downloads the
hosted 48px font; `--font-full` uses the original full font.

It also runs `make font-flatpaks`, which writes the same preference into each
installed Flatpak app's own fontconfig, because sandboxes do not read
`~/.config/fontconfig`. The font is visible to Flatpak at
`/run/host/user-fonts` (or `/run/host/fonts` if installed system-wide).

Verify:

```bash
fc-match emoji                     # Apple Color Emoji
flatpak run --command=sh app.zen_browser.zen -c 'fc-match emoji'
```

Undo:

```bash
rm ~/.local/share/fonts/AppleColorEmoji.ttf
rm ~/.config/fontconfig/conf.d/60-apple-color-emoji.conf
rm -f ~/.var/app/*/config/fontconfig/conf.d/60-apple-emoji.conf
fc-cache -f
```

Ghostty hardcodes Noto Emoji on Linux by design. `make font-ghostty` adds a
`font-family = Apple Color Emoji` fallback to `~/.config/ghostty/config`
(backed up; restart Ghostty). Telegram Desktop draws its own emoji images and
cannot use the font. Some Qt apps render colour fonts poorly; the picker
itself is GTK and falls back to Noto rather than tofu.

## niri bindings, blur and shadow

1. Copy `niri/emojipick.kdl` to `~/.config/niri/emojipick.kdl`.
2. Add this line to `~/.config/niri/config.kdl` **after** the
   `dms/*.kdl` includes, so the later `binds` block wins on `Mod+Period`:

   ```kdl
   include optional=true "emojipick.kdl"
   ```

3. Validate and reload:

   ```bash
   niri validate -c ~/.config/niri/config.kdl
   ```

The file wraps the binds in a `binds { }` block (required by niri 26.04) and
adds the layer rule that gives the picker Gaussian blur and a soft shadow:

```kdl
layer-rule {
    match namespace="^emojipick$"
    geometry-corner-radius 18
    background-effect {
        blur true
        xray false
    }
    shadow { on; softness 40; spread 8; offset x=0 y=10; color "#00000066" }
}
```

The existing `Mod+Period { expel-window-from-column; }` in
`~/.config/niri/dms/binds.kdl` is overridden by this later block. To keep
expel, add `Mod+Shift+Period { expel-window-from-column; }` inside the
`binds` block in `emojipick.kdl`. DMS may rewrite its own file, so keeping the
override in your config is safer.

Without the layer rule the panel still works, but it is only translucent —
the wallpaper behind it is sharp.

`make print-binds` prints the file. `Ctrl+Alt+E` is intentionally not in the
niri binds: it belongs to Fcitx so it can insert inline. `Ctrl+Alt+Shift+E`
opens the overlay quick search as a fallback.

## Other desktops

**Sway** — copy `desktop/sway.conf` to `~/.config/sway/emojipick.conf` and
`include` it from your Sway config. Sway has no backdrop blur; the panel is
translucent. `Mod4+Period` opens the grid.

**Hyprland** — copy `desktop/hyprland.conf` to
`~/.config/hypr/emojipick.conf` and `source` it. It binds `Super+Period`,
`Ctrl+Alt+Shift+E`, and adds the blur layer rules.

**KDE Plasma 6** — install `kdotool` and add `emojipick grid` as a Custom
Shortcut (`Meta+Period`). KWin 6.6+ supports layer-shell; blur is
best-effort. See `desktop/kde.md`.

**GNOME 45+** — install the extension in
`gnome-extension/emojipick@nii01`, compile its schemas, and enable it. The
extension supplies the focused-window bridge and the `Super+Period` /
`Super+Shift+Period` shortcuts. There is no backdrop blur and the picker is
a normal window. See `desktop/gnome.md`.

## Inline emoji search (Fcitx5)

```bash
make fcitx
```

This writes the Fcitx environment (`XMODIFIERS`, `GTK_IM_MODULE`,
`QT_IM_MODULE`), copies the Fcitx autostart entry, and sets Quick Phrase's
trigger to `Ctrl+Alt+E`. Log in once (or restart the app) so it reads the
environment.

Type in any text box:

```
Ctrl+Alt+E   →   laugh   →   choose 😂 / 😆   →   Enter
```

Candidates are emoji-only (spell suggestions, kaomoji and LaTeX tables are
disabled), shown left-to-right in a dark translucent panel with a Gaussian
blur behind it. Pressing the trigger shows a `:` marker in the text box, the
old “Quick Phrase:” label is gone, and **Enter inserts the highlighted
emoji** — not the typed text. Matching uses a generated alias table (names,
keywords and shortcodes) with prefix and substring fallback; multi-word
queries use their last word.
`make fcitx` builds a user-local patched quickphrase module for this and loads
it through `FCITX_ADDON_DIRS`; rerun it after a Fcitx update. Fcitx's emoji
addon supplies the candidates; focus never leaves the field. The same environment is also in niri's
`environment {}` block for apps spawned after a config reload.

The trigger lives in `[TriggerKey]` as `0=Control+Alt+E`; a `TriggerKey=` line
under `[QuickPhrase]` is silently ignored by Fcitx.

Chromium under XWayland (Ardia's default) needs `GTK_IM_MODULE=fcitx` and a
restart to use the GTK input module. Native-Wayland Chromium needs:

```bash
chromium --ozone-platform=wayland --enable-wayland-ime --wayland-text-input-version=3
```

If an app does not route to Fcitx, use `Ctrl+Alt+Shift+E` for the overlay.

## Configuration

Optional `~/.config/emojipick/config.toml`:

```toml
max_results = 12
insertion = "auto"   # auto | type | paste
history_limit = 256
stay_open = true     # keep the panel open for several insertions; Esc closes

[theme]
background = "#1e1e24"
foreground = "#e8e8ea"
accent = "#0a84ff"
radius = 14

[[app_rules]]        # first match wins; substring, case-insensitive
match = "chrome"
insert = "paste"
paste_chord = "ctrl_v"   # ctrl_v | ctrl_shift_v
```

The paste decision is made from the focused process, not a browser list:
a bundle containing `chrome-sandbox` (Chrome, Chromium, Electron, Ardia,
Slack, Obsidian, VS Code, ...) or an executable/maps identifying Chromium
uses clipboard-paste; everything else is typed. A short app-id fallback list
covers sandboxes that hide the process, and `app_rules` always overrides.
Terminals use `ctrl_shift_v` on the paste path.

History lives in `~/.local/state/emojipick/history.json`. Surface, icons and
state paths use the XDG variables.

## Behaviour and limits

- The grid keeps four tightly packed columns in a 360×360 square on a soft
  translucent surface. Its first paint builds 32 cells, then fills the current
  category/search results in an idle pass. Gaussian blur comes from the
  compositor support listed above.
- After inserting, the panel stays open so you can insert several emoji in a
  row (`stay_open = true`). Each insert briefly hands focus to the target, then
  explicitly re-presents the overlay and restores search focus, so a sequential
  Enter inserts another emoji rather than sending Return to the target.
  Overlapping activations are ignored while a focus handoff is in progress.
- Type path: single emoji are typed directly; the clipboard is untouched.
- Paste path: only a plain-text clipboard is snapshotted and restored, and
  only if it still holds the emoji; rich or file clipboard contents are
  replaced. `wl-copy` keeps a small process serving the clipboard after the
  picker exits, as usual for wl-clipboard.
- With no focused text target the panel says so and inserts nothing.
- Esc closes. niri 26.04 keeps an exclusive layer surface focused when another
  window is clicked, so click-away does not dismiss the picker; press Esc
  before switching windows. The insertion target is captured when the panel
  opens.
- If the target window disappears, insertion aborts rather than typing into
  the wrong surface; a desktop notification reports the failure.
- Skin-tone variants are not in the index yet.
- `laugh` shows the laughing set; there is no popularity ranking, so 😂 is not
  guaranteed first.

## Acceptance checks

Run these on the live session, in order:

1. `fc-match emoji` and the Flatpak check above both report Apple Color Emoji.
2. `Mod+.` opens a blurred, translucent panel with category icons and
   recents; clicking an emoji inserts it and leaves the panel open; Esc
   closes it and `niri validate` passes.
3. Inline: in a text box, `Ctrl+Alt+E`, type `laugh`, pick 😂/😆, Enter — the
   emoji lands at the caret.
4. WhatsApp Web in Ardia or `google-chrome`: pick an emoji from the overlay
   (`Mod+.`) → it lands in the message box (paste path), and the plain-text
   clipboard is restored. Ardia is detected as Chromium from its bundle.
4. Ghostty, Zen, a GTK app and a Qt app: the same insertion.
5. `Ctrl+Alt+E`: type `laugh`, Enter inserts a laughing emoji.
6. `👨‍👩‍👧‍👦` and `🇳🇬` insert as single graphemes.
7. `emojipick --search laugh` prints laughing emoji, tab-separated.
8. Recents persist after a restart.
9. Esc inserts nothing and normal typing is unaffected. (Click-away does not
   dismiss on niri 26.04; use Esc.)
10. Opening from overview or an empty workspace shows the no-target hint.
11. In Chrome/Ardia, an emoji in a text box renders as Apple artwork, not
    Noto; a fresh Ghostty window does too after `make font-ghostty`.

## Development

```bash
make test     # cargo tests + generator tests + niri bind validation
make lint     # fmt + clippy
make data     # regenerate data/emoji.json from Unicode/CLDR/iamcal
```

Data is generated from Unicode 17.0 `emoji-test.txt`, CLDR `release-48`
annotations and `iamcal/emoji-data`, keeping 1914 fully-qualified
tone-less entries. The JSON is committed so builds are offline.

Category icons are from [Bootstrap Icons](https://icons.getbootstrap.com/) (MIT).
