# UI components: the style guide for values in panels and dialogs

One component per kind of control, all in `ecad_widgets` and all drawn from its tokens (`ecad_widgets::tokens`;
the values are in [`../reference/tokens.md`](../reference/tokens.md)). Panels and dialogs use these and nothing
hand-rolled. `cargo xtask layers` fails on any raw `egui::TextEdit` or `ComboBox` in an ECAD UI crate
([`guards.md`](guards.md#ui-style)).

## The rule

**Anything the person can change looks editable at a glance:** a filled, rounded box that answers the pointer
(hairline on hover, focus ring when focused). **A value read from the drawing never looks like an input:**
plain grey text, no box. The contrast between the two is the point. Never show a bare dash where the person can
set a value: an empty editable value still has its box, with a placeholder or the dash inside it.

## On-screen text

Every word the person reads goes through CADCraft's display-time lookup, so a catalog can translate it later.
The English text is its own key; there is no catalog yet, so the lookup returns the English as written.

- **Text:** `i18n::t("Project menu")` in `ecad-app` (`use cadcraft_ui_egui::i18n;`).
- **Text with values:** `i18n::format("Page {n}: {title}", &[("n", n.to_string()), ("title", title)])`. Values
  are named, never positional, so a translation can move them; a value is inserted as it is, never looked up.
- **Counts:** `i18n::count(n, "{n} page", "{n} pages")`, never `page{s}` built from a plural suffix. A count inside
  a longer sentence is its own value: `i18n::format("Folder {name}: {pages}", &[…, ("pages", i18n::count(…))])`.
- **Menu entries:** `i18n::menu("Save As…")`.
- **Consts keep the English:** a `const` holding a label (which tests name) is translated where it is shown:
  `ui.button(i18n::t(SAVE))`. A const or a static table's field carried to the code that draws it is looked up
  there (the table translates its column titles, chips and empty text).
- **Widgets:** `ecad-widgets` holds no catalog and does not depend on CADCraft. A widget calls
  `ecad_widgets::i18n::t(ui.ctx(), "Search")` (and `i18n::format` and `i18n::count` with a context), and the
  translator is held in the egui context: `ecad-app` installs `cadcraft_ui_egui::i18n::t` and `i18n::count` with
  `ecad_widgets::i18n::install` when it styles a context. With none installed (widget tests, the gallery on its own) the English is shown as written.
  There is no process-wide translator, so two test harnesses never share one.
- **Not translated:** ids and command text, values compared or looked up, error text (decided with the first
  catalog), and text for agents: the bridge's replies, and the sentences of typed values such as the agent
  bridge's `Busy`, whose English comes from a `const fn` and whose looked-up form is what the Agent panel shows.

`cargo xtask layers` refuses English on screen that skips the lookup ([`guards.md`](guards.md), "On-screen text").

## The gallery

`ecad_widgets::showcase::components` draws every component in every state. The app shows it on the hidden
developer page `ui.primitives`, from the Text panel's Commands tab (Ctrl+/). The test
`shell::ui_primitives::the_component_gallery_shows_every_component_in_both_themes` (in `ecad-app`) checks it in
both themes and writes `components-dark.png` and `components-light.png` to `$ECAD_TESTER_SHOTS` when that names a
folder. The copies here come from that test.

![The components on the Graphite shell](components-dark.png)

![The components on the light shell](components-light.png)

Columns: **Editable**, **Hover**, **Focus**, **Read-only** (the value as read from the drawing), **Disabled**
(inside `ui.add_enabled_ui(false, …)`: kept in place, dimmed, no pointer), **Empty**.

## The components

Every box is `size.control_small` high, centred in a `size.control` row, after a label column of
`size.label_column`, so rows of mixed components line up. `control::row(ui, label, |ui| …)` lays out one row;
`panel::value_row` does it for a value with its kind.

| Component | For | Use it rather than another when | API |
| --- | --- | --- | --- |
| Text entry | Free text typed here: a tag, a description | The value is typed and has no fixed list | `control::TextEntry` (`code(true)`: a command or a path, in the code font; `char_limit(n)`) |
| Number with unit | A number typed here, with its unit: `2.5 mm²`, `12 m`, `4 A`, `24 V`, `40 °C` | The value is a quantity. The unit is drawn after the number and never typed. Anything that isn't a number shows as invalid | `TextEntry::number(unit)` |
| Selector | One of a list longer than about five, or of names: a wire type, a cable type | The choices don't fit side by side, or come from a catalogue | `control::Select` (box and chevron, opens the list) |
| Segmented choice | One of two to six short choices, all visible: basis, scope, a text size | Every choice should be seen at once | `prim::Segmented` |
| Toggle | On or off, applied at once: label shown, bold, sample, snap | The setting is a yes or no that takes effect without a Save | `control::Toggle` |
| Colour | A wire or core colour: a swatch before the code (`▬ BK`) | The value is a colour code | `ValueBox`, `TextEntry` or `Select` with the `Decor` swatch |
| Value with hint | A value set on this object but edited elsewhere (the table, the page, a dialog), with where it comes from: `auto`, `from the drawing`, `from category` (a wire's value from its wire type), `set by hand` | The panel shows it but its editor is elsewhere. It still looks editable and takes a click | `control::ValueBox` (the `Decor` hint) |
| Read value | A value read from the drawing: from, to, cores used | The person can't change it here or anywhere but its page | `control::read_text`, or `prim::read_value` when it goes to its page |
| Link value | A go-to that names its target: `→ 2/C1` | The value is somewhere to go | `control::link` |
| Status pill | One line of status: `✓ No checks on L2-03`, `1 warning` | The status of the object shown, in its tone | `panel::status_pill` |
| State pill | A state in short words with its status mark: `◉ Changing` | A state that must read without colour (the agent's) | `panel::state_pill`; `panel::state_pill_pulsing` with a pulse phase |
| Section header | A folding section: chevron, title, right-aligned summary (`18.8 A ≥ 4 A`) | A group of rows in a panel | `panel::section_header` |
| Buttons | Primary (one per view), secondary, quiet, danger; small in panels | An action, not a value | `prim::Button` |
| Dialog | A popup that asks for something: a table to edit, a choice to confirm. Opaque `panel` box with the shadow over the dimmed page; title and close cross; the footer's buttons right-aligned, tight to the bottom edge. Esc and the cross close it; a click on the page does not | Something must be answered before going on | `dialog::Dialog` |

### Table and layout pieces

| Component | For | API |
| --- | --- | --- |
| Text area | Several lines typed here (a rating table's CSV rows): the entry box, taller, in the code font | `control::TextArea` |
| Splitter | Resizing two stacked regions: a clearly defined double line across the width (a filled band between two lines) with a grip, a resize cursor and a hover highlight | `ecad_widgets::splitter::horizontal(ui, name)` |
| Colour cell | A colour in a table cell: the colour bar, then the code | `ecad_widgets::table` `Cell::Colour(bars, code)` |
| Toggle cell | On or off in a table row (a core's Not used): `control::Toggle` in the cell; a click reports `TableEvent::Button` | `ecad_widgets::table` `Cell::Toggle(on)` |
| Tree cell | A row of a tree flattened into rows (a source under the source that feeds it): indented by depth, a fold chevron when it has rows under it (a click, or Left to fold and Right to unfold on the cursor's row, reports `TableEvent::Button` 0; the chevron shows a focus ring at the cursor), the text in bold. The table keeps no tree: the source leaves out folded rows | `ecad_widgets::table` `Cell::Tree { depth, open, text }` |
| Choice column | A set column whose value is one of a few words, edited with `control::Select` in the cell: a pick commits at once, Up and Down step through the words, Enter commits, Esc reverts; an empty word shows as "none" | `ecad_widgets::table` `Column::choice(id, title, width, words)` (`Editor::Choice`) |
| Meter cell | A share against a limit (a source's running ÷ capacity): a thin bar, a tick at the warn level, the percent after it; accent fill, warning above the tick, error over 100 %. Sorts by the share. Larger on a card: `table::cells::meter` | `ecad_widgets::table` `Cell::Meter { value, mark }` |

A colour shown as a panel value uses the `Decor` swatch; one in a table uses `Cell::Colour`. Both show a bar
before the code. All four are in the gallery.

### Lists, text and dialog pieces

| Component | For | API |
| --- | --- | --- |
| Folding section | A section header that keeps its fold state, with a summary or a quiet action at the right (`New branch`) | `prim::SectionHeader` |
| Property rows | A label in the label column and its value; a grid of them with no gap | `prim::property_row`, `prim::PropertyGrid` |
| List row | A selectable row of a list: text, a trailing count or page, dim when archived | `prim::ListRow` |
| Text styles | A dialog's heading, body text, a section's caption, a short note in a status tone (an error under a field) | `prim::heading`, `prim::body`, `prim::caption`, `prim::note` |
| Checkbox | A yes or no confirmed with the dialog's button (a setting applied at once is a Toggle) | `prim::Checkbox` |
| Radio | One of a few choices that each need words (for short choices, Segmented) | `prim::Radio` |
| Choice cards | One of two to four choices that each need a title and a line (what an agent may do): side by side, stacked when narrow; a radio group (arrow keys choose), the chosen card outlined in the accent with a filled dot; disabled with a reason | `prim::choice_cards` with `prim::ChoiceCard` |
| Switch row | A switch with its words after it, wrapping so no language cuts them (the agent access switch, Remember this choice) | `control::switch_row` |
| Status mark | A small shape beside a state's colour (slash, ring, dot, dot in a ring, dots, bars, alert), `size.status_mark`. The dot in a ring can pulse (`mark::paint_pulsing` with `mark::pulse`): only the dot's size moves, never the colour; the caller passes `mark::STEADY` when the system asks for reduced motion | `prim::mark`, `prim::Mark` |
| Popover | A small non-modal panel under its button: Tab cycles inside, Esc or a click elsewhere closes it and gives the focus back | `popover::Popover` |
| Live region | Words a screen reader says politely when they change (the agent's state, a refusal) | `live::region` and `live::announce` |
| Search field | The search box with its lens (an id when another part of the app gives it the focus, a character limit) | `prim::SearchField` |
| In-place field | A name typed over its own row (renaming a page in a list): the code font, an `accent` outline (`error` while refused), the old text selected when it opens | `control::InPlace` |
| Code view | Text to read and copy in the code font: a command's reply, a project snapshot | `control::code_view` |
| Dialog footer | A dialog's buttons: one primary (or danger when it deletes), Cancel secondary | `dialog::action`; widths `Dialog::small` / `medium` (`size.dialog_s`, `size.dialog_m`) |

Ink on the accent is `shell.on_accent`; the `AI` chip's letters are `shell.ai_ink`. There is one error red
(`shell.error`) and one warning colour (`shell.warning`).

### Details that make a value read right

- **Key identity value** (a wire's number, a device's tag, a cable's tag): bold (`Decor` `bold`).
- **Choice fields** (wire type, cable type): the box carries a chevron (`ValueBox::chevron`, `Select`).
- **Units on values:** `2.5 mm²`, not `2.5`; lengths in `m` (`Decor` `unit`, `control::with_unit`).
- **Hints:** right-aligned in `text_3`, and only where the panel knows where the value comes from.
- **Provisional values:** `prim::provisional`, everywhere.

## Reviewing a panel or dialog

- Every value the person can change is a `TextEntry`, `TextArea`, `Select`, `Segmented`, `Toggle` or `ValueBox`
  (in a table: an input cell or `Cell::Toggle`), never a bare `ui.label`.
- Every read value is `read_text` or `read_value`, never boxed.
- No raw `egui::TextEdit`, `ComboBox` or hand-drawn switch. `cargo xtask layers` checks the first two.
- Every word on screen goes through the lookup ("On-screen text"); a label read from a static table's field is
  looked up where it is drawn, which the guard cannot see.
- Light and dark both checked: the gallery test, or the panel's own screenshot test.
- A component that is missing is added to `ecad_widgets` and to `showcase::components`, not drawn in the panel.
