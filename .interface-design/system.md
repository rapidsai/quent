# Quent Interface Design System

## Direction

Quent is a dense technical workbench for inspecting query-engine behavior. Data remains the focal
surface; controls should be compact, local to the view they affect, and visually subordinate.

- Use semantic theme tokens only.
- Prefer quiet borders over shadows for structural depth.
- Use a 4px spacing base with 12px panel padding and 24px between control groups.
- Keep dynamic values and technical identifiers in tabular or monospace text.

## In-panel settings sidebar

Use this pattern for settings that belong to one chart, table, or inspector panel:

- Put Reset and a settings-icon toggle in a compact toolbar below the containing tabs.
- Open a fixed-width `20rem` sidebar as a flex sibling on the right of the primary content.
- Keep the sidebar inside the panel layout; do not use an app-level sheet or modal overlay.
- Use the same card/background surface as the panel with only a subtle left border.
- Give the primary content `min-width: 0` and notify imperative visualizations after the sidebar
  changes their available size.
- Stack control groups vertically with 24px separation.
- Within a multi-select control, use `selectedBadgesLayout="wrap"` to keep the label and dropdown
  on one row and place every selected badge on a wrapping full-width row beneath them.
- Preserve badge order with drag-and-drop when order affects the visualization.
