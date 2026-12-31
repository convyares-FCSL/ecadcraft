# ecad-widgets

Layer: UI kit

## Purpose
ECAD's widgets and screen tokens: how a value, button, table, panel or dialog looks and behaves,
and the shell colours, spacing, sizes, radii, shadows, icon names, UI type sizes and screen strokes
they are built from. Panels and dialogs in the app build only from these, so every value looks the
same everywhere. It knows nothing about projects, documents or commands. The canvas palette (sheet
colours, markers, line weights, the sheet font) is `ecad_model::palette`.

## What it is not
- **Not a screen.** Which fields a panel has, and in which order, is `ecad-app`'s.
- **Not where a value is changed.** A component says that a person typed something. Whoever shows it runs the command.
- **Not the look of the page.** That is `ecad-drawing-style`'s, and the colours of the sheet are the palette's.
- **Not the words.** The catalogs are the app's.

## How it works together
**At the start** the app calls `set_theme`, `style::apply` and `fonts::install_with`, and hands in its translator (`i18n::install`) and its way of
hearing Escape (`keys::install`). From then on every component takes its colours and sizes from the tokens of that theme. Change a token, and it
changes everywhere.

**A cell of a table is changed.**

1. The app gives `table::Table` its rows through a source, each with a key.
2. `Table::show` draws the rows in sight, and takes care of sorting, filters, selection and typing.
3. It gives back what happened as `TableEvent`s: "`Commit`: this row, this column, this text", or "go to this row".
4. The app runs the command for it, and tells the table which rows changed (`Table::update`). Only those are read again. If the command is refused,
   the row shows what the project still has.

## Contents
- `tokens`: the screen tokens as `const` data: `shell` (each theme's colours, with contrast checks: a further theme is
  one more table), `fade` (how strong a faded colour is), `ui_type`, `space`, `size`, `radius`, `shadow`, `wheel`, `line` (screen
  strokes in pixels) and `icon` (the names of the shell's icons).
- `style`: sets egui's visuals, spacing and text styles from the tokens (`style::apply`); `set_theme`, which chooses the theme, is in `lib.rs`.
- `colour`: the one picker of a wire's or a core's colour.
- `control`: components for values: `TextEntry`, `Select`, `Toggle`, `ValueBox`, `TextArea`, `read_text`, `link`.
- `prim`: primitives such as `Button`, `IconButton`, `Segmented`, `Field`, `ListRow`, `PropertyGrid`.
- `panel`: section headers, value rows, `status_pill`.
- `table`: the one table every manager uses (sort, filter, group, inline edit, CSV).
- `paging`: how a list longer than its room is shown (the "Long lists" setting: pages with a page bar, or scrolling); the
  table uses it, and any other list of rows goes through `paging::list` or `paging::rows` (a test fails on a
  `ScrollArea` outside its short allowlist).
- `pick`: one value picked from a long list, with a search. `popover`: a small panel under the control that opened it. `ribbon`: a tool button and a tab.
- `live`: words a screen reader says once when they change.
- `dialog`, `splitter`, `wheel`, `icons`, `fonts`: dialogs, panes, the wheel, icons painted in code, embedded fonts.
- `showcase`: a gallery page of every component in every state, used for screenshots.
- `i18n`: on-screen text through the translator the app installs in the egui context (`install`, `t`,
  `format`, `count`); the English is shown as written when none is installed. No catalog lives here.
- `keys`: Escape through the reader the app installs in the egui context (`install`, `escape_pressed`,
  `take_escape`), so a dialog and the wheel hear the Escape the host gives its window; egui's own key when none is
  installed.

## Must not depend on
UI kit rule: only `egui`, `epaint` and `ecad-model` (for the canvas palette and its `Color`). No
canvas, no Engine, no other Core crate. Colours, sizes and fonts come from here and never
from local values (`cargo xtask layers` checks this, and refuses new raw `egui::TextEdit` or
`ComboBox`).

## Key types
`control::TextEntry`, `control::Select`, `prim::Button`, `prim::Segmented`, `table::Table`,
`tokens::Shell`, `tokens::Icon`. A missing component is added here and to `showcase` (see
`docs/developer/ui-components.md`).

## How to test
```bash
cargo test -p ecad-widgets
```
Tests are in `tests/all/` and run egui headlessly. Slow tests are marked `#[ignore = "slow: …"]`.
The doc-sync test (`tokens::doc_sync`) compares every row of the token tables in
`docs/reference/tokens.md` with the token constants, so edit the doc and the code together.
