# Soft UI, Startup, and Focus Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the existing compact picker softer and faster to appear while ensuring sequential Enter presses insert emoji instead of leaking into the target app.

**Architecture:** Retain the GTK4/Rust application and four-column FlowBox. Add a per-window insertion gate and explicit layer-surface reactivation, defer the expensive full grid rebuild until after the initial paint, and centralize the softer visual treatment in the existing theme generator.

**Tech Stack:** Rust 2021, GTK4 4.12+, gtk4-layer-shell, niri, existing Rust unit tests.

**Spec:** `docs/superpowers/specs/2026-12-14-soft-ui-startup-focus-design.md`

## Global Constraints

- Keep a 360×360 square window (follow-up user request), four columns, current search behavior, and 300-result maximum.
- Do not add dependencies, a daemon, or a new UI toolkit.
- Preserve plain-text clipboard restoration and existing insertion policies.
- Do not perform git commits or other git mutations; none were requested.
- UI values come from `src/ui/theme.rs`; avoid hard-coded duplicate colors in widgets.

## Review Focus

- Rapid double activation: `InsertionGate::try_begin` must reject a second overlapping operation; Task 1 unit test.
- Missing target or insertion error: the picker must return to a usable, focused state; Task 1 callback paths and live check.
- Early typing before the deferred rebuild: the idle callback must read the current entry; Task 2 implementation and live check.
- Fewer than 32 results and more than 300 results: both limits must remain correct; Task 2 unit tests.
- Compositor without layer-shell: Toplevel behavior must continue using `present()`; Task 1 preserves that branch and Task 4 runs the suite.

---

### Task 1: Serialize insertion and reclaim overlay focus

**Files:**
- Modify: `src/ui/mod.rs`
- Modify: `src/ui/window.rs`
- Modify: `src/ui/grid.rs`
- Modify: `src/ui/quick.rs`

**Interfaces:**
- Produces: `InsertionGate::default()`, `try_begin() -> bool`, and `finish()` in `src/ui/mod.rs`.
- Consumes: the existing `accept(...)`, extended with `inserting: &Rc<InsertionGate>`; both picker modes share one gate across all their buttons and Enter activation.

- [ ] **Step 1: Write the failing insertion-gate test**

Add a unit test in `src/ui/mod.rs` proving the first `try_begin()` succeeds, an overlapping begin fails, `finish()` releases the gate, and a later sequential begin succeeds.

- [ ] **Step 2: Run the test and confirm the missing behavior fails**

Run: `cargo test insertion_gate -- --nocapture`
Expected: FAIL because `InsertionGate` does not exist.

- [ ] **Step 3: Implement the gate and wire it through both modes**

Implement `InsertionGate` with `Cell<bool>`. Create one `Rc<InsertionGate>` in each of `grid::build` and `quick::build`, clone it into every acceptance path, and return early from `accept` when `try_begin()` is false. Call `finish()` after either successful or failed insertion, before the callback exits.

- [ ] **Step 4: Re-present the layer surface after insertion**

In `window::end_insert`, retain `KeyboardMode::Exclusive` and add `window.present()` for `SurfaceKind::Layer`; keep `entry.grab_focus()` in the caller after `end_insert`. Leave the Toplevel branch's existing `present()` intact.

- [ ] **Step 5: Verify the unit test and check the real handoff**

Run: `cargo test insertion_gate -- --nocapture`
Expected: PASS.

Live niri check against a disposable text target: search `joy`, press Enter, wait for insertion, then type a probe. The probe must appear in picker search, not the target. Repeat Enter sequentially and confirm two emoji with no Return delivered to the target.

### Task 2: Make the first grid paint lightweight

**Files:**
- Modify: `src/ui/grid.rs`

**Interfaces:**
- Produces: `INITIAL_GRID_RESULTS: usize = 32` and `grid_result_limit(total: usize, requested: usize) -> usize`.
- Consumes: the existing `rebuild` closure, changed from `Fn()` to `Fn(usize)`; the deferred rebuild still reads the current search text and active category.

- [ ] **Step 1: Write failing grid-limit tests**

Test that a nonempty category shows at most 32 initial results, a category with fewer results keeps all of them, and a full rebuild remains capped at 300.

- [ ] **Step 2: Run the tests and confirm they fail**

Run: `cargo test grid_result_limit -- --nocapture`
Expected: FAIL because the limit helper does not exist.

- [ ] **Step 3: Implement initial and deferred rebuilds**

Add the helper and constants. Make `rebuild(limit)` truncate to `grid_result_limit(total, limit)`. Category/search callbacks request `MAX_GRID_RESULTS`. At the end of `build`, request `INITIAL_GRID_RESULTS`, then schedule one `idle_add_local_once` callback requesting `MAX_GRID_RESULTS`; do not capture a stale query or item list.

- [ ] **Step 4: Verify limits and startup behavior**

Run: `cargo test grid_result_limit -- --nocapture`
Expected: PASS.

Live check: the first useful grid appears before the full result set finishes constructing; typing immediately still produces results for the latest query, arrow navigation stays within rendered buttons, and the footer retains the existing total/cap wording.

### Task 3: Apply the soft, tighter visual treatment

**Files:**
- Modify: `src/ui/theme.rs`
- Modify: `src/ui/grid.rs`

**Interfaces:**
- Consumes: existing `theme::css(&Theme) -> String` and `new_flow()`.
- Produces: the same CSS interface; no configuration schema changes.

- [ ] **Step 1: Update theme tests with the visual invariants**

Assert the generated CSS uses background alpha `0.68`, 58 px minimum emoji cells, 32 px emoji glyphs, 12 px cell radius, and no inset selected-cell outline. Retain checks for configured foreground and radius.

- [ ] **Step 2: Run the focused test and confirm it fails**

Run: `cargo test theme_css -- --nocapture`
Expected: FAIL against the current 0.84 background, 64 px cells, 34 px glyphs, and inset outline.

- [ ] **Step 3: Implement the soft compact theme**

Reduce panel/root/category spacing, set FlowBox row and column spacing to zero, soften surface/hairline/accent alphas, remove heavy button shadows/outlines, and use the tested dimensions. Keep Apple/Noto emoji fallback fonts and readable configured foreground colors. Do not change column count. Use a 360×360 window and 16 px category icons with tighter category buttons so the square layout fits.

- [ ] **Step 4: Verify the theme test and inspect the live panel**

Run: `cargo test theme_css -- --nocapture`
Expected: PASS.

Live niri check: the existing namespace layer rule supplies Gaussian blur; cells are tighter, selected/hover states remain visible without a hard outline, search and footer remain legible, and category icons fit without wrapping.

### Task 4: Documentation and full verification

**Files:**
- Modify: `README.md`
- Check: `docs/superpowers/specs/2026-12-14-soft-ui-startup-focus-design.md`

- [ ] **Step 1: Update user-facing behavior notes**

Document the softer translucent compact grid, lightweight initial paint, and explicit focus restoration for sequential insertions without claiming blur exists on unsupported desktops.

- [ ] **Step 2: Run all automated checks**

Run: `make test`
Expected: all Rust tests, generator tests, shell syntax checks, and niri validation pass.

Run: `make lint`
Expected: `cargo fmt --check` and clippy with `-D warnings` pass.

- [ ] **Step 3: Build the release binary and perform final live acceptance**

Run: `cargo build --release`
Expected: success.

Using that binary on niri, verify two sequential Enter insertions, typed search after each insertion, Esc behavior, immediate typing during startup, all category buttons, and the final blurred/tight visual treatment. Report any environment-dependent check that could not be exercised instead of claiming it passed.
