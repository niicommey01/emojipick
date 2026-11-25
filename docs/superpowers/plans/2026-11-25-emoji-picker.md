# emojipick Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A GTK4 emoji picker on niri that shows Apple emoji artwork and inserts the selected emoji into the focused app from two hotkeys (`Mod+.` grid, `Ctrl+Alt+E` search).

**Architecture:** One Rust binary with pure, unit-tested modules (data, search, history, config, niri IPC, insertion) and a thin GTK4 layer-shell UI. Emoji data is generated offline from Unicode/CLDR/iamcal and embedded. Insertion types via `wtype` or pastes via `wl-copy` + a `wtype` chord, chosen by app-id.

**Tech Stack:** Rust 1.95, `gtk4` 0.11, `gtk4-layer-shell` 0.9, serde/serde_json/toml, `fs2`, Python 3.14 (data generator + its unittest suite), `wtype` 0.4, `wl-clipboard`.

**Spec:** `docs/superpowers/specs/2026-11-25-emoji-picker-design.md`

## Global Constraints

- Platform: Fedora 44, Wayland, niri 26.04. No X11-only code paths.
- GTK is 4.22.5; use crate `gtk4 = "0.11"` and `gtk4-layer-shell = "0.9"`.
- Binary and crate name: `emojipick`. App id: `dev.nii01.Emojipick`. Layer namespace: `emojipick`.
- Emoji data: Unicode 17.0 `emoji-test.txt`, CLDR `release-48` annotations, `iamcal/emoji-data` `emoji.json`. Fully-qualified only; no `Component` group; no codepoint in U+1F3FB–U+1F3FF. Exact entry count: **1914**.
- Font family: `Apple Color Emoji`; font stack in the picker: `"Apple Color Emoji", "Noto Color Emoji"`.
- Insertion defaults: `auto` = type in native apps, paste in `chrome`/`chromium`/`brave`/`microsoft-edge`/`electron`; paste chord is `ctrl+v`, or `ctrl+shift+v` for `ghostty`/`kitty`/`alacritty`/`wezterm`/`foot`.
- Quick results cap: 12. History cap: 256 entries. Frecency half-life: 14 days.
- State: `~/.local/state/emojipick/history.json`. Config: `~/.config/emojipick/config.toml`. Single-instance lock: `$XDG_RUNTIME_DIR/emojipick.lock`.
- No daemon, no runtime network access, no root except the one-time font install.
- `cargo clippy -- -D warnings` and `cargo fmt --check` must pass before each commit.
- Theme defaults: background `#1e1e24`, foreground `#e8e8ea`, accent `#8ab4f8`, radius `14`.

## Review Focus

These are the inputs/failures most likely to bite a real user; each has a test in the owning task.

1. The target window closed or changed between opening the picker and inserting: `focus_window` fails and nothing may be typed into the picker or another surface (Task 8).
2. Clipboard currently holds an image or binary: it must not be read as text or restored as garbage (Task 8).
3. `wtype` missing or failing: automatic paste fallback; if paste also fails, a clean error and the emoji left on the clipboard (Task 8).
4. Query is only punctuation/`:`: no panic, empty/recents state (Task 5).
5. A second hotkey press while the overlay is open: the lock makes it exit without stacking overlays (Task 9).

---

### Task 1: Scaffold, dependencies, and the font go/no-go

**Files:**
- Create: `Cargo.toml`, `src/main.rs`, `src/lib.rs`, `.gitignore`, `scripts/install-font.sh`, `scripts/apple-emoji.conf`
- Test: manual verification (no code test)

**Interfaces:**
- Produces: `emojipick --version` prints `emojipick 0.1.0`; `scripts/install-font.sh` installs the font and prints `fc-match emoji`.

- [ ] **Step 1: Install build and runtime prerequisites**

```bash
sudo dnf install -y gtk4-devel gtk4-layer-shell-devel wtype wl-clipboard
```

Expected: succeeds; `pkg-config --modversion gtk4` prints `4.22.5` and `pkg-config --exists gtk4-layer-shell` exits 0.

- [ ] **Step 2: Create `Cargo.toml`**

```toml
[package]
name = "emojipick"
version = "0.1.0"
edition = "2021"

[lib]
name = "emojipick"
path = "src/lib.rs"

[[bin]]
name = "emojipick"
path = "src/main.rs"

[dependencies]
anyhow = "1"
fs2 = "0.4"
gtk4 = "0.11"
gtk4-layer-shell = "0.9"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "1"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 3: Create minimal `src/lib.rs` and `src/main.rs`**

`src/lib.rs` is empty for now. `src/main.rs`:

```rust
fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("emojipick 0.1.0");
        return std::process::ExitCode::SUCCESS;
    }
    eprintln!("emojipick: not implemented");
    std::process::ExitCode::FAILURE
}
```

`.gitignore`: `/target`.

- [ ] **Step 4: Build and verify the scaffold**

Run: `cargo build`
Expected: compiles. Then `target/debug/emojipick --version` prints `emojipick 0.1.0`.

- [ ] **Step 5: Write `scripts/apple-emoji.conf`**

```xml
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <alias binding="same">
    <family>emoji</family>
    <prefer><family>Apple Color Emoji</family></prefer>
  </alias>
  <match target="pattern">
    <test name="family"><string>Noto Color Emoji</string></test>
    <edit name="family" mode="prepend" binding="strong"><string>Apple Color Emoji</string></edit>
  </match>
  <match target="pattern">
    <test name="lang" compare="contains"><string>und-zsye</string></test>
    <edit name="family" mode="prepend" binding="strong"><string>Apple Color Emoji</string></edit>
  </match>
</fontconfig>
```

The `und-zsye` rule exists because `fc-match ':charset=1f602'` currently returns the monochrome `Symbola` on this machine; without it Pango can pick Symbola for emoji presentation. Text generics are deliberately untouched. `fc-match ':charset=1f602'` may still report Symbola afterwards — that query does not set the emoji language; the rule applies when Pango asks for emoji presentation, which the `pango-view` render in Step 7 checks.

- [ ] **Step 6: Write `scripts/install-font.sh`**

```bash
#!/usr/bin/env bash
set -euo pipefail
repo=samuelngs/apple-emoji-ttf
cache="${XDG_CACHE_HOME:-$HOME/.cache}/emojipick"
mkdir -p "$cache"
url=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" \
  | python3 -c 'import json,sys; print(next(a["browser_download_url"] for a in json.load(sys.stdin)["assets"] if a["name"].endswith(".rpm")))')
rpm="$cache/fonts-apple-color-emoji.rpm"
[ -s "$rpm" ] || curl -fL --progress-bar -o "$rpm" "$url"
sudo dnf install -y "$rpm"
install -Dm644 "$(dirname "$0")/apple-emoji.conf" "$HOME/.config/fontconfig/conf.d/60-apple-color-emoji.conf"
fc-cache -f
fc-match emoji
```

- [ ] **Step 7: Run the font spike**

Run: `chmod +x scripts/install-font.sh && ./scripts/install-font.sh`
Expected: `fc-match emoji` prints `AppleColorEmoji…: "Apple Color Emoji"`. Then:

```bash
pango-view -q --font='sans 48' --text='😂👨‍👩‍👧‍👦🇳🇬' -o /tmp/opencode/font-spike.png
```

Open `/tmp/opencode/font-spike.png` and confirm the three glyphs are Apple's colour artwork (😂 has the blue-tear, the family is the Apple family, the flag has Apple's flag shape). If they are monochrome or Noto, adjust the fontconfig rules and re-run `fc-cache -f` until Apple wins. **If Apple artwork cannot render in GTK/Pango, stop and report — do not build the UI.**

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml Cargo.lock src/main.rs src/lib.rs .gitignore scripts
git commit -m "chore: scaffold emojipick and install Apple emoji font"
```

---

### Task 2: Emoji data generator

**Files:**
- Create: `tools/gen_data.py`, `tools/test_gen_data.py`
- Generated: `data/emoji.json` (committed)

**Interfaces:**
- Produces: `data/emoji.json` with `{ "meta": {"unicode","cldr","count","sources"}, "emoji": [{"char","name","keywords","shortcodes","category","order","words"}] }`; `category` is a slug (`smileys-emotion`, `people-body`, `animals-nature`, `food-drink`, `travel-places`, `activities`, `objects`, `symbols`, `flags`); `words` is the deduplicated lowercase union of name tokens and keywords.

- [ ] **Step 1: Write failing generator tests**

`tools/test_gen_data.py` (stdlib `unittest`):

```python
import unittest
from gen_data import parse_emoji_test, parse_cldr, slugify_group, merge

EMOJI_TEST = """# group: Smileys & Emotion
# subgroup: face-smiling
1F602 ; fully-qualified # 😂 E0.6 face with tears of joy
1F3FB ; component # 🏻 E1.0 light skin tone
1F9D1 200D 1F4BB ; fully-qualified # 🧑‍💻 E12.1 technologist
# group: Flags
1F1F3 1F1EC ; fully-qualified # 🇳🇬 E2.0 flag: Nigeria
"""

class GenDataTest(unittest.TestCase):
    def test_parse_skips_components_but_keeps_zwj(self):
        entries = parse_emoji_test(EMOJI_TEST)
        chars = [e["char"] for e in entries]
        self.assertEqual(chars, ["😂", "🧑‍💻", "🇳🇬"])

    def test_slugify_group(self):
        self.assertEqual(slugify_group("Smileys & Emotion"), "smileys-emotion")
        self.assertEqual(slugify_group("Food & Drink"), "food-drink")

    def test_merge_uses_cldr_name_and_keywords(self):
        entries = parse_emoji_test(EMOJI_TEST)
        cldr = parse_cldr(
            '<ldml><annotations>'
            '<annotation cp="😂" type="tts">face with tears of joy</annotation>'
            '<annotation cp="😂">face | joy | laugh | tear</annotation>'
            '</annotations></ldml>'
        )
        merged = merge(entries, cldr, {})
        joy = next(e for e in merged if e["char"] == "😂")
        self.assertEqual(joy["name"], "face with tears of joy")
        self.assertIn("laugh", joy["keywords"])
        self.assertIn("laugh", joy["words"])
```

Run: `cd tools && python3 -m unittest test_gen_data -v`
Expected: FAIL (no module `gen_data`).

- [ ] **Step 2: Implement `tools/gen_data.py`**

Pin the sources as constants:

```python
EMOJI_TEST_URL = "https://unicode.org/Public/17.0.0/emoji/emoji-test.txt"
CLDR_URLS = [
    "https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotations/en.xml",
    "https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotationsDerived/en.xml",
]
IAMCAL_URL = "https://raw.githubusercontent.com/iamcal/emoji-data/master/emoji.json"
SKIN = range(0x1F3FB, 0x1F400)
```

Parsing rules:
- `parse_emoji_test(text)`: track `# group:`; accept status exactly `fully-qualified`; skip group `Component`; skip any sequence containing a `SKIN` codepoint; key is uppercase hex codepoints joined by `-`; keep insertion index as fallback `order`.
- `parse_cldr(*xml_texts)`: return `{char: {"name": str, "keywords": [str]}}`; `type="tts"` is the name, otherwise pipe-split keywords; first name wins across files.
- `merge(entries, cldr, iamcal)`: iamcal key is `entry["unified"].upper()`; shortcodes from `short_names`; `order` from `sort_order`; `name` = CLDR name else iamcal `name.replace("_"," ").lower()`; `keywords` = CLDR keywords else `[]`; `words` = dedup lowercased tokens of `name` + `keywords` (split on non-alphanumeric, keep tokens of length ≥ 2); `category` = slug of the group.
- `slugify_group`: lowercase, `&`→ and-space collapse, non-alphanumerics → `-`.
- `main`: download each URL, record its sha256 in `meta.sources`, assert `meta.count == len(entries)`, and write pretty JSON to `--out`.

- [ ] **Step 3: Run tests, then generate**

Run: `cd tools && python3 -m unittest test_gen_data -v`
Expected: PASS.

Run: `cd tools && python3 gen_data.py --out ../data/emoji.json`
Expected: exits 0 and reports `1914` entries. Assert with:

```bash
python3 -c 'import json;d=json.load(open("data/emoji.json"));print(len(d["emoji"]), d["emoji"][0]["char"], next(e["name"] for e in d["emoji"] if e["char"]=="😂"))'
```

Expected: `1914 😀 face with tears of joy`.

- [ ] **Step 4: Spot-check the hard cases**

```bash
python3 - <<'PY'
import json
d=json.load(open("data/emoji.json")); by={e["char"]:e for e in d["emoji"]}
for ch in ("😂","🇳🇬","👨‍👩‍👧‍👦"):
    print(ch, by[ch]["category"], by[ch]["name"], by[ch]["keywords"][:5])
PY
```

Expected: all three present; 😂 keywords include `laugh`; 🇳🇬 is in `flags`; the family is `people-body`.

- [ ] **Step 5: Commit**

```bash
git add tools data/emoji.json
git commit -m "feat: generate emoji index from Unicode, CLDR and iamcal"
```

---

### Task 3: Dataset model and embedded loading

**Files:**
- Create: `src/data.rs`, `src/lib.rs`, `tests/data.rs`

**Interfaces:**
- Produces:
  - `pub struct Emoji { pub char: String, pub name: String, pub keywords: Vec<String>, pub shortcodes: Vec<String>, pub category: String, pub order: u32, pub words: Vec<String> }`
  - `pub struct Meta { pub unicode: String, pub cldr: String, pub count: usize }`
  - `pub struct Dataset { pub meta: Meta, pub emoji: Vec<Emoji> }`
  - `pub fn load_from(json: &str) -> anyhow::Result<Dataset>`
  - `pub fn load() -> Dataset` (embedded, panics only on corrupt build data)
  - `impl Dataset { pub fn by_char(&self, ch: &str) -> Option<&Emoji> }`

- [ ] **Step 1: Write the failing integration test**

`tests/data.rs`:

```rust
use emojipick::data::load;

#[test]
fn embedded_dataset_is_complete_and_clean() {
    let ds = load();
    assert_eq!(ds.emoji.len(), 1914);
    assert_eq!(ds.meta.count, 1914);
    for e in &ds.emoji {
        assert!(!e.char.is_empty());
        assert!(!e.name.is_empty());
        assert!(!e.category.is_empty());
        assert!(!e.words.is_empty());
        assert!(!e.char.chars().any(|c| ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)));
    }
    let mut seen = std::collections::HashSet::new();
    for e in &ds.emoji { assert!(seen.insert(e.char.clone()), "duplicate {}", e.char); }
    let joy = ds.by_char("😂").expect("😂 present");
    assert_eq!(joy.name, "face with tears of joy");
    assert!(joy.keywords.iter().any(|k| k == "laugh"));
    assert!(ds.by_char("🇳🇬").is_some());
    assert!(ds.by_char("👨‍👩‍👧‍👦").is_some());
}
```

Run: `cargo test --test data -v`
Expected: FAIL to compile (`emojipick::data` missing).

- [ ] **Step 2: Implement `src/data.rs`**

Serde structs matching the JSON (`#[serde(rename = "char")] pub char: String`). `load_from` parses and asserts the meta count matches. `load()` uses `include_str!("../data/emoji.json")` and `.expect("embedded emoji data")`. `by_char` does a linear scan (1,914 entries is fine).

Add `pub mod data;` to `src/lib.rs`.

- [ ] **Step 3: Run the test**

Run: `cargo test --test data -v`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add src/data.rs src/lib.rs tests/data.rs
git commit -m "feat: load and validate the embedded emoji dataset"
```

---

### Task 4: History and frecency

**Files:**
- Create: `src/history.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Produces:
  - `pub struct Entry { pub count: u32, pub last_used: u64 }` (serde)
  - `pub struct History` with `new(limit: usize)`, `load(path: &Path, limit: usize) -> History`, `save(&self, path: &Path) -> io::Result<()>`, `record(&mut self, ch: &str, now: SystemTime)`, `frecency(&self, ch: &str, now: SystemTime) -> f64`, `recent(&self, limit: usize, now: SystemTime) -> Vec<String>`
- Frecency: `count as f64 * 0.5_f64.powf(age_secs / (14.0 * 86400.0))`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn record_and_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let mut h = History::new(256);
    h.record("😂", SystemTime::UNIX_EPOCH);
    h.save(&path).unwrap();
    let loaded = History::load(&path, 256);
    assert_eq!(loaded.recent(5, SystemTime::UNIX_EPOCH), vec!["😂"]);
}

#[test]
fn corrupted_history_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    std::fs::write(&path, "{not json").unwrap();
    assert!(History::load(&path, 256).recent(5, SystemTime::UNIX_EPOCH).is_empty());
}

#[test]
fn cap_and_decay() {
    let mut h = History::new(2);
    h.record("a", SystemTime::UNIX_EPOCH);
    h.record("b", SystemTime::UNIX_EPOCH);
    h.record("c", SystemTime::UNIX_EPOCH);
    assert_eq!(h.recent(9, SystemTime::UNIX_EPOCH), vec!["c", "b"]);
    let t0 = SystemTime::UNIX_EPOCH;
    let later = t0 + Duration::from_secs(14 * 86400);
    assert!(h.frecency("c", t0) > h.frecency("c", later));
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test history:: -v`
Expected: FAIL (`History` missing).

- [ ] **Step 3: Implement**

`save`: create parent dirs, write to `path.with_extension("json.tmp")`, `rename` over `path`. `load`: missing/corrupt → empty `History` with the requested limit. `record`: count += 1, last_used = unix secs, then evict lowest-frecency entries down to `limit`. `recent`: sort by frecency desc, take `limit`.

- [ ] **Step 4: Run tests**

Run: `cargo test history:: -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/history.rs src/lib.rs
git commit -m "feat: persistent emoji history with frecency"
```

---

### Task 5: Search and ranking

**Files:**
- Create: `src/search.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `data::{Dataset, Emoji}`, `history::History`.
- Produces:
  - `pub fn normalize(query: &str) -> String`
  - `pub fn tier(query: &str, e: &Emoji) -> Option<u8>`
  - `pub fn rank<'a>(ds: &'a Dataset, query: &str, history: &History, now: std::time::SystemTime, limit: usize) -> Vec<&'a Emoji>`
  - `pub fn damerau_levenshtein_le1(a: &str, b: &str) -> bool`

Tier meanings: 0 exact shortcode, 1 shortcode prefix, 2 word prefix, 3 name/keyword substring, 4 shortcode substring, 5 typo (DL ≤ 1 for queries ≥ 4 chars). Sort by `(tier, -frecency, order)`.

- [ ] **Step 1: Write failing tests in `src/search.rs`**

```rust
#[test]
fn normalize_strips_colons_and_lowercases() {
    assert_eq!(normalize("  :Joy:  "), "joy");
    assert_eq!(normalize("face  with   tears"), "face with tears");
    assert_eq!(normalize(" : "), "");
}

#[test]
fn exact_shortcode_wins_for_joy() {
    let ds = data::load();
    let hits = rank(&ds, "joy", &History::new(256), SystemTime::now(), 5);
    assert_eq!(hits[0].char, "😂");
}

#[test]
fn laugh_finds_the_laughing_set() {
    let ds = data::load();
    let hits = rank(&ds, "laugh", &History::new(256), SystemTime::now(), 3);
    assert!(hits.iter().any(|e| e.char == "😂"), "😂 missing from {hits:?}");
}

#[test]
fn description_search_finds_joy() {
    let ds = data::load();
    assert_eq!(rank(&ds, ":joy:", &History::new(256), SystemTime::now(), 1)[0].char, "😂");
    assert_eq!(rank(&ds, "face with tears", &History::new(256), SystemTime::now(), 1)[0].char, "😂");
}

#[test]
fn typo_distance_is_one_transposition() {
    assert!(damerau_levenshtein_le1("jyo", "joy"));
    assert!(!damerau_levenshtein_le1("laugh", "joy"));
    let ds = data::load();
    assert_eq!(rank(&ds, "jyo", &History::new(256), SystemTime::now(), 1)[0].char, "😂");
}

#[test]
fn punctuation_only_query_is_empty_not_panic() {
    assert!(rank(&data::load(), " : ", &History::new(256), SystemTime::now(), 5).is_empty());
}

#[test]
fn frecency_breaks_ties() {
    // Build a 2-entry Dataset inline with two emoji whose names both start
    // with "same", rank "same", record the second one with a fresh History,
    // and assert it moves to the front:
    // assert_eq!(rank(&ds, "same", &h, now, 10)[0].char, "🙃");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test search:: -v`
Expected: FAIL to compile (`normalize` missing).

- [ ] **Step 3: Implement search**

`normalize`: trim, strip a leading `:` and a trailing `:` after trimming, lowercase, split_whitespace+join(" "). Empty after normalisation → `rank` returns `history.recent(limit, now)` mapped through `by_char`, skipping unknown chars.

`tier`: operate on pre-lowercased data; `words` drives tier 2, `name`+`keywords` drive tier 3, `shortcodes` drive 0/1/4. Tier 5 only when `query.len() >= 4` and a query word has a `words`/shortcode entry within DL ≤ 1. `damerau_levenshtein_le1` uses the optimal-string-alignment variant with a cutoff of 1 (two `u8` rows, no full matrix).

Sort: `tier.cmp(&other_tier).then_with(|| other_frec.partial_cmp(&frec).unwrap_or(Equal)).then_with(|| order.cmp(&other_order))`. Truncate to `limit`.

- [ ] **Step 4: Run tests**

Run: `cargo test search:: -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/search.rs src/lib.rs
git commit -m "feat: tiered emoji search with frecency tie-breaks"
```

---

### Task 6: Configuration and insertion policy

**Files:**
- Create: `src/config.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Produces:
  - `pub enum InsertionMode { Auto, Type, Paste }` (serde lowercase, `Default = Auto`)
  - `pub enum PasteChord { CtrlV, CtrlShiftV }` (serde snake_case)
  - `pub struct AppRule { pub match_: String, pub insert: InsertionMode, pub paste_chord: Option<PasteChord> }` (`#[serde(rename = "match")]`)
  - `pub struct Config { pub max_results: usize, pub insertion: InsertionMode, pub history_limit: usize, pub theme: Theme, pub app_rules: Vec<AppRule> }`
  - `pub struct Theme { pub background: String, pub foreground: String, pub accent: String, pub radius: u32 }`
  - `pub fn load(path: &Path) -> Config` (missing/malformed → defaults)
  - `pub enum Resolved { Type, Paste }`
  - `impl Config { pub fn resolve_mode(&self, app_id: Option<&str>) -> Resolved; pub fn paste_chord(&self, app_id: Option<&str>) -> PasteChord }`

`resolve_mode`: forced global mode wins; else config `app_rules` in order (substring case-insensitive), else built-in paste app list, else `Type`. `paste_chord`: matching rule's chord, else terminal list → `CtrlShiftV`, else `CtrlV`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn defaults_are_stable() {
    let c = Config::default();
    assert_eq!(c.max_results, 12);
    assert_eq!(c.history_limit, 256);
    assert_eq!(c.insertion, InsertionMode::Auto);
    assert_eq!(c.theme.radius, 14);
}

#[test]
fn chrome_pastes_and_ghostty_types() {
    let c = Config::default();
    assert_eq!(c.resolve_mode(Some("google-chrome")), Resolved::Paste);
    assert_eq!(c.resolve_mode(Some("com.mitchellh.ghostty")), Resolved::Type);
    assert_eq!(c.paste_chord(Some("com.mitchellh.ghostty")), PasteChord::CtrlShiftV);
    assert_eq!(c.paste_chord(Some("google-chrome")), PasteChord::CtrlV);
}

#[test]
fn rules_override_defaults() {
    let toml = r#"
insertion = "auto"
[[app_rules]]
match = "chrome"
insert = "type"
"#;
    let c: Config = toml::from_str(toml).unwrap();
    assert_eq!(c.resolve_mode(Some("google-chrome")), Resolved::Type);
}

#[test]
fn malformed_config_falls_back() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("config.toml");
    std::fs::write(&p, "not = [valid").unwrap();
    assert_eq!(load(&p).max_results, 12);
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test config:: -v`
Expected: FAIL to compile (`Config` missing).

- [ ] **Step 3: Implement**

`#[serde(default)]` on every `Config` field, with `Default` supplying the values in Global Constraints and a `Theme::default()`. `load` returns defaults and prints `emojipick: config: {err}` to stderr on any read/parse failure. `resolve_mode` and `paste_chord` are pure and case-insensitive.

- [ ] **Step 4: Run tests**

Run: `cargo test config:: -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/config.rs src/lib.rs
git commit -m "feat: config and app-aware insertion policy"
```

---

### Task 7: niri IPC

**Files:**
- Create: `src/niri.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Produces:
  - `pub struct WindowInfo { pub id: u64, pub app_id: Option<String>, pub title: String }`
  - `pub fn parse_focused_window(json: &str) -> Option<WindowInfo>`
  - `pub fn parse_focused_output(json: &str) -> Option<String>`
  - `pub fn focused_window() -> Option<WindowInfo>`
  - `pub fn focused_output() -> Option<String>`
  - `pub fn focus_window(id: u64) -> anyhow::Result<()>`
  - `pub fn focus_window_args(id: u64) -> Vec<String>`

Real shapes (captured on this machine): focused window is `{"id":3,"title":"…","app_id":"ardia","pid":4183,…}`; focused output is `{"name":"eDP-1","make":"LG Display",…}`.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn parses_focused_window() {
    let j = r#"{"id":3,"title":"x","app_id":"google-chrome","pid":1}"#;
    let w = parse_focused_window(j).unwrap();
    assert_eq!(w.id, 3);
    assert_eq!(w.app_id.as_deref(), Some("google-chrome"));
}

#[test]
fn null_and_garbage_are_none() {
    assert!(parse_focused_window("null").is_none());
    assert!(parse_focused_window("not json").is_none());
    assert!(parse_focused_window(r#"{"title":"no id"}"#).is_none());
}

#[test]
fn parses_output_name() {
    assert_eq!(parse_focused_output(r#"{"name":"eDP-1"}"#).as_deref(), Some("eDP-1"));
}

#[test]
fn focus_args_are_exact() {
    let args: Vec<&str> = focus_window_args(42).iter().map(String::as_str).collect();
    assert_eq!(args, ["action", "focus-window", "--id", "42"]);
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test niri:: -v`
Expected: FAIL to compile (`parse_focused_window` missing).

- [ ] **Step 3: Implement**

Serde structs with `#[serde(default)]` on `app_id` and `title`; `id` is required. `parse_focused_window` returns `None` on `null`, parse errors or a missing `id`. The process wrappers use `std::process::Command::new("niri")` with `["msg","--json",…]`, and `focus_window` runs `niri msg action focus-window --id <id>`.

- [ ] **Step 4: Run tests**

Run: `cargo test niri:: -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/niri.rs src/lib.rs
git commit -m "feat: niri IPC for focus and output"
```

---

### Task 8: Insertion engine

**Files:**
- Create: `src/insert.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `config::{Config, PasteChord, Resolved}`, `niri::WindowInfo`.
- Produces:
  - `pub trait System` with `focus_window(&self, id: u64) -> anyhow::Result<()>`, `type_text(&self, text: &str) -> anyhow::Result<()>`, `send_chord(&self, chord: PasteChord) -> anyhow::Result<()>`, `read_clipboard(&self) -> Option<String>`, `write_clipboard(&self, text: &str) -> anyhow::Result<()>`, `sleep(&self, d: Duration)`
  - `pub struct RealSystem; impl System for RealSystem`
  - `pub fn insert(text: &str, target: &WindowInfo, cfg: &Config, sys: &dyn System) -> anyhow::Result<()>`
  - `pub fn is_text_mime(list_types: &str) -> bool`
  - `pub fn chord_args(chord: PasteChord) -> &'static [&'static str]`

Exact behavior: focus the target first; `Type` = `wtype <text>`, falling back to paste on error; `Paste` = snapshot clipboard, `wl-copy <text>`, sleep 60 ms, send chord, sleep 350 ms, restore only if the snapshot was `Some` and the clipboard still equals `text`.

- [ ] **Step 1: Write the failing tests with a fake System**

The fake records each call as a string (`focus:<id>`, `type:<text>`, `chord:ctrlv`, `clip-write:<text>`, `clip-read`), keeps a `clip`, and has `fail_type`/`fail_focus` flags. `read_clipboard` returns the clip; on its **second** call it first applies `steal_on_second_read` (simulating the user copying during the wait) so the restore check sees new data.

```rust
#[test]
fn type_path_never_touches_clipboard() {
    let f = Fake::new(Some("old"));
    insert("😂", &win("com.mitchellh.ghostty"), &Config::default(), &f).unwrap();
    let calls = f.calls.borrow();
    assert_eq!(calls[0], "focus:7");
    assert_eq!(calls[1], "type:😂");
    assert!(!calls.iter().any(|c| c.starts_with("clip-write")));
}

#[test]
fn paste_restores_previous_text_only_if_unchanged() {
    let f = Fake::new(Some("old"));
    insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
    assert_eq!(f.calls.borrow().iter().filter(|c| c.starts_with("clip-write")).count(), 2);
    assert_eq!(f.clip.borrow().as_deref(), Some("old"));
}

#[test]
fn paste_leaves_a_newer_clipboard_alone() {
    let f = Fake::new(Some("old"));
    f.steal_on_second_read("new");
    insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
    assert_eq!(f.clip.borrow().as_deref(), Some("new"));
}

#[test]
fn image_clipboard_is_not_restored() {
    let f = Fake::new(None); // read_clipboard returns None for non-text
    insert("😂", &win("google-chrome"), &Config::default(), &f).unwrap();
    assert_eq!(f.clip.borrow().as_deref(), Some("😂"));
}

#[test]
fn stale_target_aborts_without_typing() {
    let mut f = Fake::new(Some("old"));
    f.fail_focus = true;
    assert!(insert("😂", &win("google-chrome"), &Config::default(), &f).is_err());
    assert!(!f.calls.borrow().iter().any(|c| c.starts_with("type:") || c.starts_with("chord:")));
}

#[test]
fn type_failure_falls_back_to_paste() {
    let mut f = Fake::new(Some("old"));
    f.fail_type = true;
    insert("😂", &win("com.mitchellh.ghostty"), &Config::default(), &f).unwrap();
    assert!(f.calls.borrow().iter().any(|c| c == "chord:ctrlshiftv"));
}

#[test]
fn mime_detection() {
    assert!(is_text_mime("text/plain;charset=utf-8\ntext/html"));
    assert!(!is_text_mime("image/png\napplication/octet-stream"));
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test insert:: -v`
Expected: FAIL to compile (`System`/`insert` missing).

- [ ] **Step 3: Implement**

- `RealSystem::read_clipboard`: run `wl-paste --list-types`; if `is_text_mime`, run `wl-paste --no-newline` and return UTF-8; any failure → `None`.
- `RealSystem::type_text`: `Command::new("wtype").arg(text)`.
- `chord_args`: `CtrlV` → `["-M","ctrl","-k","v","-m","ctrl"]`; `CtrlShiftV` → `["-M","ctrl","-M","shift","-k","v","-m","shift","-m","ctrl"]`.
- `insert`: `sys.focus_window(target.id)?` first; `Type` falls back to `insert_paste` only when `type_text` errors; on paste/chord failure return the error (caller prints it) and do not restore.

- [ ] **Step 4: Run tests**

Run: `cargo test insert:: -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/insert.rs src/lib.rs
git commit -m "feat: app-aware emoji insertion with clipboard fallback"
```

---

### Task 9: CLI including headless search and single instance

**Files:**
- Create: `src/cli.rs`, `src/headless.rs`, `src/single_instance.rs`, `src/paths.rs`, `src/ui/mod.rs` (stub)
- Modify: `src/lib.rs`, `src/main.rs`

**Interfaces:**
- Produces:
  - `pub enum Command { Grid, Quick, Search { query: String, limit: usize }, Version, Help }` (derive `Debug`)
  - `pub fn parse(args: impl Iterator<Item = String>) -> Result<Command, String>`
  - `pub fn search_lines(query: &str, limit: usize) -> Vec<String>` → `"{char}\t{name}\t{shortcodes joined \",\"}"`
  - `pub fn try_acquire(path: &Path) -> Option<File>` (holds an `flock`; `None` if already held)
  - `pub fn config_path() -> PathBuf`, `state_path() -> PathBuf`, `lock_path() -> PathBuf`, and the testable `config_path_in(xdg: Option<&Path>, home: &Path) -> PathBuf`, `state_path_in(xdg: Option<&Path>, home: &Path) -> PathBuf`
  - `pub enum ui::Mode { Quick, Grid }`, `pub fn ui::run(mode: Mode) -> std::process::ExitCode` (stub until Task 10)

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn parses_modes() {
    assert!(matches!(parse(["grid".into()].into_iter()), Ok(Command::Grid)));
    assert!(matches!(parse(["quick".into()].into_iter()), Ok(Command::Quick)));
    assert!(matches!(parse(["--version".into()].into_iter()), Ok(Command::Version)));
    assert!(parse(["--nope".into()].into_iter()).is_err());
}

#[test]
fn parses_search_and_limit() {
    match parse(["--search".into(), "laugh".into(), "--limit".into(), "3".into()].into_iter()).unwrap() {
        Command::Search { query, limit } => { assert_eq!(query, "laugh"); assert_eq!(limit, 3); }
        other => panic!("{other:?}"),
    }
}

#[test]
fn search_lines_are_tab_separated() {
    let lines = search_lines("joy", 1);
    assert!(lines[0].starts_with("😂\tface with tears of joy\t"));
}

#[test]
fn second_instance_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("lock");
    let first = try_acquire(&p).expect("first");
    assert!(try_acquire(&p).is_none());
    drop(first);
    assert!(try_acquire(&p).is_some());
}

#[test]
fn paths_follow_xdg_then_home() {
    let xdg = std::path::Path::new("/xdg");
    let home = std::path::Path::new("/home/u");
    assert_eq!(config_path_in(Some(xdg), home), xdg.join("emojipick/config.toml"));
    assert_eq!(config_path_in(None, home), home.join(".config/emojipick/config.toml"));
    assert_eq!(state_path_in(Some(xdg), home), xdg.join("emojipick/history.json"));
    assert_eq!(state_path_in(None, home), home.join(".local/state/emojipick/history.json"));
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test cli:: paths:: single_instance:: -v`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

`parse` rules: no args → `Help`; `grid`/`quick`; `--version`; `--help`/`-h`; `--search <q>` with optional `--limit <n>` (default `Config::default().max_results`); anything else → `Err`.
`search_lines`: `data::load()`, `search::rank` with an empty `History`, `limit`; join each as `"{char}\t{name}\t{shortcodes.join(\",\")}"`.
`try_acquire`: open/create the file, `fs2::FileExt::try_lock_exclusive`; keep the `File` alive; `None` on `WouldBlock`.
`paths`: `config_path_in`/`state_path_in` as tested; wrappers read `XDG_CONFIG_HOME`/`XDG_STATE_HOME`/`HOME`; `lock_path` reads `XDG_RUNTIME_DIR` and falls back to `/tmp`.
`ui` stub: `Mode` plus `run` printing `ui not implemented` and returning `std::process::ExitCode::FAILURE`.
`main`: parse; `Version` prints `emojipick 0.1.0`; `Help` prints usage; `Search` prints `search_lines`; GUI modes take the lock then call `ui::run(mode)`.

- [ ] **Step 4: Run tests and verify manually**

Run: `cargo test -v`
Expected: PASS.

Run: `cargo run -- --search laugh --limit 3`
Expected: three tab-separated lines; the set includes 😂/😆/🤣.

- [ ] **Step 5: Commit**

```bash
git add src/cli.rs src/headless.rs src/single_instance.rs src/paths.rs src/ui/mod.rs src/lib.rs src/main.rs
git commit -m "feat: CLI, headless search and single-instance lock"
```

---

### Task 10: Grid UI (primary)

**Files:**
- Create: `src/ui/mod.rs`, `src/ui/model.rs`, `src/ui/theme.rs`, `src/ui/window.rs`, `src/ui/grid.rs`
- Modify: `src/lib.rs`, `src/main.rs`
- Test: `src/ui/model.rs` unit tests, `src/ui/theme.rs` unit test

**Interfaces:**
- Consumes: `data`, `search`, `history`, `config`, `niri`, `insert`, and `ui::Mode` from Task 9.
- Produces:
  - `pub fn run(mode: Mode) -> std::process::ExitCode` (replaces the stub)
  - `pub fn css(theme: &config::Theme) -> String`
  - `pub fn categories() -> Vec<(String, String)>` (`(slug, label)`, Recent first)
  - `pub fn filtered<'a>(ds: &'a Dataset, category: &str, query: &str, history: &History, now: SystemTime) -> Vec<&'a Emoji>`

`filtered`: non-empty query searches the whole dataset via `search::rank` (ignores category); empty query + `recent` uses `history.recent`; otherwise filters by `category` sorted by `order`.

- [ ] **Step 1: Write failing model/theme tests**

```rust
#[test]
fn category_filter_keeps_only_that_group() {
    let ds = data::load();
    let hits = filtered(&ds, "flags", "", &History::new(256), SystemTime::now());
    assert!(hits.len() > 200);
    assert!(hits.iter().all(|e| e.category == "flags"));
}

#[test]
fn query_ignores_the_active_category() {
    let ds = data::load();
    let hits = filtered(&ds, "flags", "laugh", &History::new(256), SystemTime::now());
    assert!(hits.iter().any(|e| e.char == "😂"));
}

#[test]
fn categories_start_with_recent() {
    let cats = categories();
    assert_eq!(cats[0], ("recent".to_string(), "Recent".to_string()));
    assert_eq!(cats.len(), 10);
}

#[test]
fn theme_css_uses_configured_values() {
    let css = css(&config::Theme::default());
    assert!(css.contains("#1e1e24"));
    assert!(css.contains("border-radius: 14px"));
}
```

- [ ] **Step 2: Run to fail**

Run: `cargo test ui:: -v`
Expected: FAIL to compile.

- [ ] **Step 3: Implement model and theme, run the tests**

`src/ui/mod.rs` declares `pub mod model; mod theme; mod window; mod grid;` and re-exports `css`, `categories`, `filtered`. `src/ui/model.rs` and `src/ui/theme.rs` are pure; run `cargo test ui:: -v` → PASS.

- [ ] **Step 4: Implement the window and grid**

`src/ui/window.rs`:

```rust
pub fn overlay(app: &gtk4::Application, width: i32, height: i32, centered: bool, monitor: Option<&gtk4::gdk::Monitor>) -> gtk4::Window
```

- `gtk4::Window::builder().application(app).decorated(false).resizable(false).default_width(width).default_height(height).build()`
- `window.init_layer_shell()`, `set_namespace(Some("emojipick"))`, `set_layer(Layer::Overlay)`, `set_keyboard_mode(KeyboardMode::Exclusive)`, `set_exclusive_zone(0)`, `set_monitor(monitor)`.
- Grid: no anchors (centres on the monitor). The trait `gtk4_layer_shell::LayerShell` must be imported for these methods.
- Apply CSS from `ui::theme::css` via `gtk4::CssProvider` on the default display.
- `ui::run` loads `data::load()`, `config::load(paths::config_path())`, `History::load(paths::state_path(), cfg.history_limit)`, then captures `niri::focused_window()` and `niri::focused_output()` **before** presenting; match the output name to `gtk4::gdk::Display::monitors()` via `gtk4::gdk::prelude::MonitorExt::connector()`; unmatched → `None`.
- No target → build the UI with a visible `No text target — click into a text box first` footer and make `accept` a no-op.
- Click-away: connect `notify::is-active` on the window and quit when it turns false; verify in Task 12, and document Esc-only if niri does not report it for layer surfaces.
- `run`: build the `gtk4::Application` (`dev.nii01.Emojipick`), connect `activate`, and convert `app.run()`'s `glib::ExitCode` with `std::process::ExitCode::from(code.value() as u8)`.

`src/ui/grid.rs`:
- Header: `gtk4::SearchEntry` + `gtk4::Box` of category `gtk4::ToggleButton`s.
- Body: `gtk4::FlowBox` (`set_max_children_per_line(8)`, `set_min_children_per_line(8)`, `set_selection_mode(SelectionMode::None)`, `set_activate_on_single_click(true)`) inside a `gtk4::ScrolledWindow`.
- Cells are `gtk4::Button` with the emoji as label, CSS class `emoji-cell`; `connect_clicked` calls `accept`.
- Rebuild the FlowBox on category/search change from `filtered` (max ~270 widgets at once).
- `EventControllerKey` on the window: Esc clears the query first, then quits; Ctrl+Q quits; typing that is not Enter focuses the entry.
- Footer shows the focused/hovered emoji name.

`accept(app, window, target, history, config, ch)`: record history + save, `window.set_visible(false)`, `glib::timeout_add_local_once(Duration::from_millis(90), move || { if let Some(t) = target { if let Err(e) = insert::insert(&ch, &t, &cfg, &RealSystem) { eprintln!("emojipick: {e}"); } } app.quit(); })`.

- [ ] **Step 5: Build and run manually**

Run: `cargo build && ./target/debug/emojipick grid`
Expected: a centred overlay with colour emoji, category chips switch the grid, typing filters, clicking an emoji closes the picker. Insertion may require Task 11 wiring; if so, verify the window/UI first and keep the test in Task 12.

- [ ] **Step 6: Commit** `git add src/ui src/lib.rs src/main.rs && git commit -m "feat: grid picker overlay"`.

---

### Task 11: Quick search UI (secondary)

**Files:**
- Create: `src/ui/quick.rs`
- Modify: `src/ui/mod.rs`

**Interfaces:**
- Produces: `fn build(app: &gtk4::Application, ...) -> gtk4::Window` for quick mode; `ui::run(Mode::Quick)` dispatches to it.

Quick mode is a 560×460 overlay anchored top-centre (`Edge::Top`, margin 96). One `SearchEntry` plus a `ListBox` of up to `config.max_results` rows. Each row is a `gtk4::ListBoxRow` containing a `gtk4::Box` with the emoji label (28 px), name, and dimmed shortcodes/keywords. The first row is selected on every rebuild. `EventControllerKey`: Up/Down changes the selected row, Enter accepts the selected row, Esc quits, any other printable key goes to the entry (default GTK handling).

- [ ] **Step 1: Implement by reusing `ui::model::filtered` and `ui::window::overlay`.** No new pure logic beyond row selection: keep selection index in a `Rc<Cell<usize>>`, clamp to `len-1` on rebuild.
- [ ] **Step 2: Build and run**

Run: `./target/debug/emojipick quick`
Expected: top-centre overlay; typing `laugh` shows laughing emojis; Up/Down moves; Esc closes.

- [ ] **Step 3: Commit** `git add src/ui && git commit -m "feat: quick search overlay"`.

---

### Task 12: Installation, bindings, README, acceptance

**Files:**
- Create: `Makefile`, `README.md`, `niri/emojipick.kdl`
- Modify: `scripts/install-font.sh` (only if the spike required fixes)

**Interfaces:**
- Produces `make install`, `make test`, `make data`, `make font`, `make print-binds`.

- [ ] **Step 1: Write `Makefile`**

Targets: `build` (`cargo build --release`), `test` (`cargo test` + `cd tools && python3 -m unittest test_gen_data -v`), `lint` (`cargo fmt --check && cargo clippy -- -D warnings`), `data` (`cd tools && python3 gen_data.py --out ../data/emoji.json`), `font` (`./scripts/install-font.sh`), `install` (build + `install -Dm755 target/release/emojipick ~/.local/bin/emojipick`), `print-binds` (`cat niri/emojipick.kdl`), `uninstall`.

- [ ] **Step 2: Write `niri/emojipick.kdl`**

```kdl
// emojipick — add `include optional=true "emojipick.kdl"` to ~/.config/niri/config.kdl
Mod+Period { spawn "emojipick" "grid"; }
Ctrl+Alt+E { spawn "emojipick" "quick"; }
```

README must state: move `expel-window-from-column` from `Mod+Period` to `Mod+Shift+Period` in `~/.config/niri/dms/binds.kdl` (line 200) so the bind does not conflict, and that DMS may rewrite that file.

- [ ] **Step 3: Write `README.md`**

Include install, font install/undo, bind steps, config example, the acceptance matrix from the spec in its priority order, the Telegram/Flatpak limitation, and clipboard behaviour on the paste path (plain text restored; rich clipboard replaced).

- [ ] **Step 4: Full verification**

Run: `make lint && make test`
Expected: all PASS.

Run: `make install && make print-binds`

Then the acceptance matrix manually, in order:
1. WhatsApp Web in `google-chrome`: `Mod+.` → pick → Enter → emoji appears in the message box.
2. Ghostty, Zen, a GTK app and a Qt app: same.
3. `Ctrl+Alt+E`: type `laugh`, Enter inserts a laughing emoji.
4. Recents persist after restart.
5. Esc and the no-target case insert nothing.
6. `fc-match emoji` reports Apple; host apps show Apple artwork.

Record any app that ignores insertion in the README under "Known issues".

- [ ] **Step 5: Commit**

```bash
git add Makefile README.md niri/emojipick.kdl
git commit -m "feat: install, bindings and acceptance docs"
```

---

## Self-review notes

- Every spec section maps to a task: font (1), data (2–3), history (4), search (5), config (6), niri (7), insertion (8), CLI/lock/paths (9), grid (10), quick (11), install/acceptance (12).
- Type names are consistent across tasks (`Emoji.char`, `Config.resolve_mode`, `System.type_text`, `PasteChord`, `ui::Mode`).
- The spec's `terms` field is implemented as `words` (pre-tokenised) because tiering needs word boundaries; same purpose, documented in Task 2's interface.
- Review Focus items have tests in Tasks 8 (three), 5 (punctuation) and 9 (single instance).
- Path resolution lives in Task 9 (`paths.rs`) so the GUI and headless paths use one source of truth.
- Acceptance correction: the spec said `laugh` puts 😂 first. With CLDR keywords 😆, 😂 and 🤣 tie at the same tier, and there is no popularity source, so the plan asserts 😂 is in the top 3. A curated popularity table can be added later if first place matters.
