# emojipick — systemwide Apple emoji picker for niri

Date: 2026-11-25
Status: design, awaiting approval
Project: `~/kitchen/emojipick`

## Summary

A small GTK4 picker that shows Apple's emoji artwork systemwide, opened by two
global niri hotkeys:

- `Ctrl+Alt+E` — **quick search**: a single search field; results are matched
  against emoji names, keywords and shortcodes. Enter inserts the highlighted
  emoji into the focused application.
- `Mod+.` — **grid**: a browsable emoji grid with categories, a search field,
  recently used emojis, mouse and keyboard navigation.

Both modes insert into whatever app is focused: Chromium/Electron (WhatsApp
Web), Firefox/Zen, GTK and Qt apps, terminals, XWayland apps.

The Apple Color Emoji font is installed from the
[samuelngs/apple-emoji-ttf](https://github.com/samuelngs/apple-emoji-ttf)
Fedora RPM and made the preferred emoji font through fontconfig.

## Intent and why

niri on Fedora has no emoji picker, and typing emoji today means either a
web app's own picker or hunting codepoints. The user wants Apple's emoji look
everywhere, and wants the WhatsApp-Web interaction model: type part of an
emoji's name, get matches, press Enter, and have the emoji land in the app
they were typing in.

An inline `:shortcode` trigger was considered and rejected: it requires a
text input method and only pays off if it fires while typing. Global hotkeys
avoid that dependency entirely, so this project is a picker, not an IME.

## Goals

- Apple Color Emoji renders (in colour) in the picker and in the applications
  the user actually uses.
- `Ctrl+Alt+E` opens in well under 500 ms and can be driven entirely by
  keyboard.
- Search over names, keywords and shortcodes: `laugh`, `joy`, `face with
  tears`, `:joy:` all find 😂.
- `Mod+.` opens a category-browsable grid with recents.
- Insertion works in every app wtype can reach; plain single-codepoint emoji
  insert without touching the clipboard.
- Recent/frequently used emojis persist between invocations.
- Install is a `make` away; nothing runs in the background.

## Non-goals

- Inline `:shortcode` completion while typing, or any always-on daemon that
  observes keystrokes.
- Replacing IBus/Fcitx5, or requiring either.
- Skin-tone variant browser in v1. Tone-modified sequences are excluded from
  the index; default people emoji are included.
- Emoji upload, stickers, GIFs, custom image packs.
- Windows/macOS support.
- Runtime network access.

## Anti-goals

- Anything that could swallow or delay normal typing.
- Making the picker the user's input method.
- Replacing Noto as the fallback for non-emoji text, or removing Noto.
- Needing root for normal use (only the one-time font install does).
- Making the clipboard the primary insertion path.

## Environment and constraints (verified)

- Fedora 44, niri 26.04 (Wayland), Quickshell/DMS shell, Rust 1.95,
  Python 3.14.
- niri exposes `zwp_virtual_keyboard_v1`, `zwp_text_input_v3` and
  `zwp_input_method_v2` (checked in the binary). `niri msg --json
  focused-window` and `focused-output` are available.
- `wtype` 0.4 is packaged in Fedora; `wl-copy`/`wl-paste` are already
  installed. `gtk4-layer-shell` 1.3 runtime is installed; `gtk4-devel` and
  `gtk4-layer-shell-devel` are not yet.
- No Apple emoji font installed (`fc-match emoji` → Noto Color Emoji).
  `ibus` is installed but not running; irrelevant to this design.
- `Mod+.` is currently bound to `expel-window-from-column` in
  `~/.config/niri/dms/binds.kdl:200`. `Ctrl+Alt+E` is free.
- Apple Color Emoji is Apple artwork with unresolved redistribution terms;
  the repo's code is MIT, the assets are not. The user supplies/installs the
  font themselves via the project's installer; this design does not
  redistribute it.
- The font's README warns that some Qt apps may render it incorrectly. That
  is one reason the picker is GTK, not Quickshell.

## Approaches considered

**A. GTK4/Rust picker + gtk4-layer-shell + wtype — chosen.**
One native binary, two modes. GTK/Pango is the most dependable colour-emoji
renderer on Linux, so the picker can actually show the artwork it is picking.
Layer-shell gives a borderless overlay that takes keyboard focus without
becoming a normal window in niri's column layout. Insertion is synthetic via
`wtype`, with a clipboard fallback for stubborn sequences.

**B. Quickshell/QML picker.** Native to the user's shell and fastest to
style, but Qt's colour-font support is the known weak spot for this exact
font. A broken grid is possible and only discoverable after installing the
font. Rejected on rendering risk, not taste.

**C. Fcitx5 engine for quick search, GTK/Quickshell only for the grid.**
Native commit into the focused text-input, no synthetic keys. But it makes
Fcitx5 the user's input method, needs a DBus/`fcitx5-remote` activation dance
per hotkey, and adds a second rendering stack. The inline trigger that would
justify an IME was rejected, so this is machinery for little gain. Kept as a
fallback if `wtype` proves unreliable in Chromium.

## Architecture

```
niri bind  Ctrl+Alt+E ──spawn──> emojipick quick
niri bind  Mod+.       ──spawn──> emojipick grid
                                       │
                                       ├─ emoji index (embedded JSON)
                                       ├─ search + ranking
                                       ├─ recents/history (XDG state)
                                       ├─ GTK4 layer-shell overlay
                                       └─ on accept:
                                            hide overlay
                                            wait for focus to return
                                            wtype <emoji>
                                            (clipboard+paste fallback)
```

No daemon. Each hotkey press starts a short-lived process; it exits after
inserting or cancelling. State that must survive (history, config) lives in
files.

## Components

### 1. Font installation

`make font`:

1. Download `fonts-apple-color-emoji.rpm` from the latest GitHub release
   (currently `macos-26-20260722-484daf4e`, ~110 MB). Cache it under
   `~/.cache/emojipick/`.
2. `sudo dnf install -y <cached rpm>` (the only root step).
3. Write `~/.config/fontconfig/conf.d/60-apple-color-emoji.conf`:
   - a strong `prefer` for `Apple Color Emoji` on the `emoji` generic and on
     `sans-serif`/`serif`/`monospace` fallback lists;
   - an alias so requests for `Noto Color Emoji` resolve to Apple;
   - keep Noto installed as the fallback for anything Apple lacks.
4. `fc-cache -f` and verify `fc-match emoji` names Apple Color Emoji.

The font stays a system package, so a future Fedora update cannot silently
remove it. Document how to undo (`dnf remove fonts-apple-color-emoji` and
delete the conf file).

If fontconfig prefers Apple but GTK still falls back to Noto, the documented
escape hatch is the per-widget font stack `"Apple Color Emoji", "Noto Color
Emoji"` in the picker CSS plus a README note; that keeps the picker correct
even if a specific app misbehaves.

### 2. Emoji data pipeline

Generator: Python 3 (`tools/gen_data.py`, stdlib only), run manually with
`make data`, output committed as `data/emoji.json` so builds are offline and
reproducible.

Sources (pinned, downloaded by the generator, versions recorded in the JSON
`meta`):

- Unicode `emoji-test.txt` (v17.0): canonical list, group/subgroup, CLDR
  order, qualification status.
- CLDR `annotations/en.xml` and `annotationsDerived/en.xml` (pinned release):
  display names and search keywords for base and ZWJ sequences.
- `iamcal/emoji-data` `emoji.json` (pinned commit): shortcodes/aliases,
  category hints, `sort_order`.

Join key: uppercase hex codepoints joined by `-` (emoji-test and iamcal use
this directly); CLDR annotations are keyed the same way.

Include: `fully-qualified` entries only. Exclude: the `Component` group
(standalone skin tones, hair components, ZWJ) and any sequence containing
U+1F3FB–U+1F3FF. Default (tone-less) people and ZWJ sequences stay.

Entry shape:

```json
{
  "char": "😂",
  "name": "face with tears of joy",
  "keywords": ["face", "joy", "laugh", "tear"],
  "shortcodes": ["joy", "laughing", "tears_of_joy"],
  "category": "smileys-emotion",
  "order": 12
}
```

Metadata records source versions and entry count; the generator asserts:
every entry has a name, category and non-empty char; no duplicate chars;
count is within the expected range (the test records the exact number at
generation time).

### 3. Search and ranking

At startup the binary deserialises `emoji.json` (embedded with
`include_str!`, optionally overridden by `EMOJIPICK_DATA`) into a `Vec<Emoji>`.
The generator also emits a pre-normalised `terms` string per entry so startup
does no per-entry lowercasing.

Query normalisation: trim, lowercase, strip a leading/trailing `:`, collapse
whitespace.

Match tiers, best first:

0. exact shortcode or alias (`joy` → 😂)
1. shortcode prefix (`laugh` → 😂 via `laughing`)
2. word-prefix in name/keywords
3. substring in name/keywords
4. substring in shortcodes
5. edit distance ≤ 1 against a word/shortcode, only for queries ≥ 4 chars
   (typo tolerance)

Tie-breakers: frecency bonus (recent + frequently used, half-life ~14 days),
then CLDR order. Empty query in quick mode returns the recent list. Results
are capped at 12 in quick mode; grid mode filters the whole set.

`emojipick --search <query>` runs the same code headlessly and prints
`char<TAB>name<TAB>shortcodes` — used by tests and for scripting.

### 4. UI

Both modes are one GTK4 application using `gtk4-layer-shell`:

- namespace `emojipick` (so niri layer rules could target it),
- `Layer::Overlay`, no exclusive zone, keyboard interactivity on demand,
- opened on the monitor of niri's focused output (match by connector name;
  fall back to the default monitor),
- fixed size, centred horizontally. Quick mode sits ~96 px from the top;
  grid mode is centred.

**Quick mode** (`emojipick quick`): ~560 px wide, up to ~460 px tall.
A borderless search entry at the top; 12 result rows, each with the emoji at
28 px, name in primary text, shortcodes/keywords dimmed; the first row is
selected by default. A footer shows `↵ insert · esc close`. Typing re-ranks
live; ↑/↓ move; Enter inserts; Esc closes; click inserts. Empty query shows
recents; no matches shows a quiet "no match" line.

**Grid mode** (`emojipick grid`): ~760×560. Search entry, a row of category
chips (Recent, then the CLDR groups: Smileys & Emotion, People & Body,
Animals & Nature, Food & Drink, Travel & Places, Activities, Objects,
Symbols, Flags), and a scrollable 8-column grid. Arrow keys move the
selection, Enter inserts, typing jumps focus to search, Esc clears the query
first and closes on the second press. Hover/focus shows the name in a status
line. Click inserts.

Visual language: dark rounded surface (`#1e1e24`-ish, configurable), 14 px
radius, Adwaita Sans for UI text, a subtle border, 44 px grid cells. The
emoji widget font stack is `"Apple Color Emoji", "Noto Color Emoji"` so a
fontconfig failure degrades to Noto rather than tofu. All colours and sizes
come from CSS generated from config at startup.

### 5. Insertion

Selection flow:

1. Record the use in history (so a failed injection still counts as intent).
2. `window.set_visible(false)`, then a short GLib timeout (~90 ms) to let
   niri return focus to the previously focused window.
3. Spawn `wtype -- <char>`. wtype uploads a temporary keymap and sends the
   character's keysym, so this works for arbitrary Unicode and does not touch
   the clipboard.
4. If `wtype` exits non-zero, or the emoji is flagged multi-codepoint and the
   user has `insertion = "paste"`, fall back:
   - read the current text clipboard with `wl-paste --no-newline` (if it is
     text),
   - `wl-copy <char>`,
   - send the paste chord with `wtype`: `ctrl+v`, or `ctrl+shift+v` when
     `niri msg --json focused-window` reports a terminal app-id
     (`ghostty`, `kitty`, `alacritty`, `wezterm`, `foot`),
   - after ~350 ms, restore the saved text clipboard; if the old clipboard
     was not text, leave the emoji in place.
5. Exit 0. Cancel exits 0 without inserting.

Multi-codepoint sequences (flags, ZWJ families) are expected to work through
wtype because the app receives the codepoints contiguously into the same
text buffer and shape them as one grapheme; the implementation must verify
this early and the paste fallback is the safety net.

The picker never steals focus permanently: it is a layer surface that is
hidden before injection.

### 6. Config and state

- `~/.config/emojipick/config.toml` (optional, all keys defaulted):
  `max_results`, `insertion = "type" | "paste"`, theme colours, font family,
  history size, `paste_key_overrides`.
- `~/.local/state/emojipick/history.json`: `{char: {count, last_used}}`,
  capped at 256 entries, atomic write (temp + rename).
- Unknown/malformed config or history: log to stderr, fall back to defaults,
  never fail to open.

### 7. Hotkeys and install

- `make install` → binary in `~/.local/bin/emojipick`.
- Font/binds are separate: `make font`, `make print-binds` (never edits the
  user's niri config automatically).
- Binds to add (a new `~/.config/niri/emojipick.kdl` included from the main
  config, or pasted into `dms/binds.kdl`):

  ```kdl
  Ctrl+Alt+E { spawn "emojipick" "quick"; }
  Mod+Period { spawn "emojipick" "grid"; }
  ```

- Because `Mod+Period` is already `expel-window-from-column`, the installer
  prints the exact change: move expel to `Mod+Shift+Period` (currently free)
  and give `Mod+Period` to the picker. This is a user decision; the README
  documents both options (rebind expel, or choose a different picker key).
- Dependencies: `gtk4-devel`, `gtk4-layer-shell-devel` at build time; `wtype`
  and `wl-clipboard` at runtime.

## Error handling and edge cases

- No display / not Wayland: exit with a clear message.
- Font missing: picker still opens with Noto; footer shows a one-line hint
  once, and stderr explains `make font`.
- `wtype` missing: offer clipboard fallback automatically; if that also
  fails, put the emoji on the clipboard and print a message so the user can
  paste manually.
- Query with no match: no crash, Enter is a no-op.
- Multi-monitor: open on the focused output; if the connector cannot be
  matched, GTK's default monitor.
- Another picker instance already running: second invocation exits quietly
  (single-instance lock) rather than stacking overlays.
- Escape, focus loss, or clicking away closes without inserting.
- Very large history: capped; corrupted JSON ignored.
- Non-text clipboard content is never destroyed by the restore step.

## Testing and acceptance

Automated:

- Rust unit tests: tiered ranking (the 😂/`laugh` case), frecency
  tie-breaking, query normalisation, paste-chord selection by app-id,
  history atomic writes and corruption handling.
- Data tests: required fields, unique chars, expected count, no tone
  modifiers, ZWJ sequences included.
- `cargo test`, `make data-check`, `cargo clippy -- -D warnings`.

Manual acceptance matrix (README):

1. `fc-match emoji` reports Apple Color Emoji.
2. `emojipick --search laugh` → 😂 first.
3. Ghostty: `Ctrl+Alt+E`, type `laugh`, Enter → 😂 typed; clipboard unchanged.
4. WhatsApp Web (Chromium): same, emoji lands in the message box.
5. Zen/Firefox and a GTK app: same.
6. `Mod+.`: colour grid, categories switch, arrows + Enter insert.
7. 👨‍👩‍👧‍👦 and 🇳🇬 insert as single graphemes (type or paste path).
8. Recents appear on the next open and survive a reboot.
9. Esc/click-away inserts nothing and normal typing is unaffected.

## Milestones

1. **Font spike**: install RPM, verify `fc-match`, render a GTK sample with
   😂 and a ZWJ family. If GTK cannot render Apple colour glyphs, stop and
   report before building the UI.
2. **Data + search**: generator, committed JSON, headless `--search`, tests.
3. **Quick mode + insertion**: layer-shell window, search UI, wtype/paste,
   niri bind, WhatsApp Web test.
4. **Grid mode**: categories, recents, keyboard navigation, theming.
5. **Install/polish**: Makefile, README with acceptance matrix, config,
   bind instructions, edge-case handling.

## Risks

| Risk | Mitigation |
|------|------------|
| Apple font renders wrong in some apps | GTK picker; font stack fallback to Noto; document Qt caveat. |
| `wtype` blocked/ignored by an app | Clipboard+paste fallback; app-id paste chord. |
| Layer surface keeps focus after hiding | 90 ms focus window, verify with `niri msg focused-window`, increase timeout if needed. |
| Fontconfig change affects system text | Scope preference to emoji family/generic fallbacks only; undo instructions. |
| Mod+. conflict | Rebind expel to Mod+Shift+Period (documented, user's choice). |
| Clipboard restore races | Restore after 350 ms, only if previous content was text. |
| Startup latency | Embed data; measure; if GTK cold start is too slow, add an opt-in resident mode later (not v1). |

## Decisions made in conversation

- Picker, not an input method; hotkeys `Ctrl+Alt+E` and `Mod+.`.
- Approach A: GTK4/Rust + gtk4-layer-shell + wtype.
- Apple font from `samuelngs/apple-emoji-ttf` RPM.
- Names/descriptions/keywords drive search (WhatsApp-style), not only
  `:shortcodes`.

## Calls made by the builder (check these while reading)

- Binary/repo name `emojipick`; data embedded in the binary.
- History as JSON in XDG state rather than SQLite.
- No resident daemon in v1.
- Move `expel-window-from-column` to `Mod+Shift+Period` to free `Mod+.`.
- Quick overlay at the top-centre, not at the text caret (Wayland gives no
  caret geometry to unrelated apps).
- Tone variants excluded from the v1 index.
