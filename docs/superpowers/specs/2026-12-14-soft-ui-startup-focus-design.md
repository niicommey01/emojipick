# Soft compact UI, faster first paint, and reliable focus

Date: 2026-12-14
Status: implementation direction accepted (`cook`)

## Intent

Keep emojipick's current compact four-column grid, but make it feel softer and
more Apple-like, reduce the delay before it appears, and stop Enter from
reaching the target chat when the user intends to insert another emoji.

## Goals

- Preserve the existing four-column grid, reduce visual/cell spacing, and use a
  360×360 square window that trims the side margins (follow-up user request).
- Use a more translucent panel so niri's existing Gaussian backdrop blur is
  visible, with quiet borders and soft hover/selected/category states.
- Present a useful initial grid before constructing the full result set of up to
  300 GTK buttons.
- Restore the overlay's compositor-level focus, not only the search widget's GTK
  focus, after every insertion.
- Reject overlapping acceptance callbacks so rapid input cannot start competing
  focus handoffs.
- Preserve current insertion, clipboard restoration, recents, search, and
  `stay_open` behavior.

## Non-goals

- Redesigning the layout, increasing the column count, or replacing GTK.
- Adding a resident daemon or new dependency.
- Changing compositor blur support on desktops that do not provide it.
- Changing the captured target or typing/pasting policy.

## Approaches

1. **Chosen: focused GTK changes.** Adjust the existing CSS and grid spacing;
   render an initial result window synchronously and finish the full grid from
   an idle callback; explicitly present the layer surface when returning from
   insertion. This keeps the change small and preserves the current UI.
2. **Rejected: virtualized GTK GridView.** It would reduce widget cost for very
   large result sets, but requires a model/selection rewrite disproportionate to
   the 300-result cap and this polish pass.
3. **Rejected: longer focus delays.** Another fixed sleep would slow repeated
   insertion without addressing the missing compositor-level reactivation.

## Builder calls

- Use a 68%-opaque configured background, subtle foreground-derived surfaces,
  no heavy selected-cell outline, 58 px minimum cells, 32 px emoji, and zero
  FlowBox row/column spacing. These values may receive small visual corrections
  without changing the design.
- Use a 360×360 window with 16 px category icons and tighter category buttons;
  the scrollable grid shows fewer rows rather than clipping the rest of the UI.
- Build 32 results for the first paint, then rebuild the current query/category
  at the existing 300-result cap from one idle callback. The deferred rebuild
  reads the entry at execution time, so early typing cannot show stale results.
- Share one insertion gate per picker window. A second click/activate while an
  insertion is active is ignored; normal sequential insertion remains available
  immediately after focus is restored.
- In layer-shell mode, set exclusive keyboard mode and call `window.present()`
  when insertion finishes. Widget focus is restored afterward.

## Verification

- Unit-test the insertion gate, grid result limits, and generated theme CSS.
- Run `make test` and `make lint`.
- On niri, insert with Enter twice in sequence into a disposable text target;
  both emoji must arrive, no Return may reach the target, and typing after each
  insertion must go back to the picker search.
- Compare first-paint responsiveness and inspect the panel on the live session.
