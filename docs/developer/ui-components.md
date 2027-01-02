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

Every word the person reads is a message in ECAD's catalogs, so it can be translated
([`localization.md`](localization.md)). The app draws everything in the language chosen in Settings ▸ Look
(`ui.language`).

- **Text:** `tr!("devices.panel.title")` in `ecad-app` (`use ecad_text_macros::tr;`). The id must be in
  `locales/en.json` or a pending file; the build checks it.
- **Text with values:** `tr!("pages.list.page_n_title", n = n, title = title)`. Values are named, never
  positional, so a translation can move them; a value is inserted as it is, never looked up.
- **Counts:** a plural message, `{"one": "{n} page", "other": "{n} pages"}`, read with `tr!("pages.count", n = n)`;
  never `page{s}` built from a plural suffix. A count inside a longer sentence is its own value:
  `tr!("pages.folder", name = name, pages = tr!("pages.count", n = n))`.
- **English kept as data:** a `const` or a table field holding a label (which tests name) keeps its English and
  is read where it is shown with `crate::text::label(SAVE)` (`format_label`, `count_label`); its English is a
  message in `en.json`, found by its text.
- **Table column titles:** `Column::read(ID, en!("history.panel.name"), …)`: the macro checks the id like `tr!` and gives
  its English, which the table reads in the language shown each time it draws, so a table kept across a change of
  language follows it.
- **Accessible names and ids:** a control's accessible name is the translated words the person sees, starting with
  its visible label. Its stable id (`ecad.props.device.tag`) is AccessKit's author id: `.author_id(ID)` on the kit's
  controls (`TextEntry`, `Select`, `Toggle`, `ValueBox`, `TextArea`), `prim::Segmented::name(n)` for its segments
  (`<n>.<text>`), and `ecad_widgets::prim::author_id(&response, ID)` for anything else. Never put an id in the
  name: a screen reader says it.
- **Widgets:** `ecad-widgets` holds no catalog. A widget calls
  `ecad_widgets::i18n::t(ui.ctx(), "Search")` (and `i18n::format` and `i18n::count` with a context), and the
  translator is held in the egui context: `ecad-app` installs the page view's lookup, which reads ECAD's catalogs by
  English, with `ecad_widgets::i18n::install` when it styles a context. With none installed (widget tests, the
  gallery on its own) the English is shown as written. There is no process-wide translator, so two test
  harnesses never share one.
- **Not translated:** ids and command text, values compared or looked up, error text (not in the catalogs yet, so it
  shows in English), and text for agents: the bridge's replies, and the sentences of typed values such as the agent
  bridge's `Busy`, whose English comes from a `const fn` and whose looked-up form is what the Agent panel shows.

`cargo xtask layers` refuses English on screen that skips the catalogs ([`guards.md`](guards.md), "On-screen text").

## The gallery

`ecad_widgets::showcase::components` draws every component in every state. The app shows it on the hidden
developer page `ui.primitives`, from the Text panel's Commands tab (Ctrl+/). The test
`shell::ui_primitives::the_component_gallery_shows_every_component_in_every_theme` (in `ecad-app`) checks it in
every theme and writes `components-<theme>.png` for each to `$ECAD_TESTER_SHOTS` when that names a folder. The copies
here come from that test.

![The components in the theme Light](components-light.png)

![The components in the theme Dark](components-dark.png)

![The components in the theme Full dark](components-full-dark.png)

Columns: **Editable**, **Hover**, **Focus**, **Read-only** (the value as read from the drawing), **Disabled**
(inside `ui.add_enabled_ui(false, …)`: kept in place, dimmed, no pointer), **Empty**.

## The components

Every box is `size.control_small` high, centred in a `size.control` row, after a label column of
`size.label_column`, so rows of mixed components line up. `control::row(ui, label, |ui| …)` lays out one row;
`panel::value_row` does it for a value that is only read there. A label too long for its column (a longer word in another language) wraps
onto more lines and the row grows; it is never cut. A single word wider than the column is set a type size
smaller (down to `panel::SMALLEST_LABEL`) so it wraps between words, not inside one.

| Component | For | Use it rather than another when | API |
| --- | --- | --- | --- |
| Text entry | Free text typed here: a tag, a description | The value is typed and has no fixed list | `control::TextEntry` (`code(true)`: a command or a path, in the code font; `char_limit(n)`; `secret(true)`: a password, a dot for each letter) |
| Number with unit | A number typed here, with its unit: `2.5 mm²`, `12 m`, `4 A`, `24 V`, `40 °C` | The value is a quantity. The unit is drawn after the number and never typed. Anything that isn't a number shows as invalid | `TextEntry::number(unit)` |
| Selector | One of a list longer than about five, or of names: a wire type, a cable type | The choices don't fit side by side, or come from a catalogue | `control::Select` (box and chevron, opens the list) |
| Tree pick | A function or location from the project's list, inside a typed box's drop-down, or standing in a card (`within`): a search, then the tags indented by depth, each after what stands above it, with their descriptions; the arrow keys and Enter pick, and a code typed whole that is not there can be offered | The value is a code of a tree (it may also be typed) | `control::TreePick` (in the drop-down of the box's chevron) |
| Colour picker | The usual colours of a wire as tiles, each a small picture of the wire with its name, then a mix of up to three made by clicks; a code typed in its field is taken too | The value is the colour of a wire, a wire type's line or a core, wherever it stands | `crate::wires::colour` makes the list (`list`, `single`, and `entry` for a typed box with it at the chevron); drawn by `ecad_widgets::colour` for a `pick::PickList` with a `mix` |
| Segmented choice | One of two to six short choices, all visible: basis, scope, a text size | Every choice should be seen at once | `prim::Segmented` |
| Tabs | The subjects of a page or a panel, one shown at a time (a settings page names them on its lines: `Line::tab`) | A page has several subjects and is longer than its room; one long list has the pager | `prim::tabs` |
| Toggle | On or off, applied at once: label shown, bold, sample, snap | The setting is a yes or no that takes effect without a Save | `control::Toggle` |
| Slider | A number slid from step to step: a spacing | The value is also typed in the box beside it | `control::slider` (steps as large as its first place; the arrow keys go one step) |
| Colour | A wire or core colour: a swatch before the code (`▬ BK`) | The value is a colour code | `TextEntry`, `Select` or `read_text` with the `Decor` swatch |
| Value that opens its editor | A value in a box that turns into its entry, or opens its list, when it is clicked, with where it comes from: `auto`, `set by hand` | A click changes the value from here. A value changed elsewhere is a read value with the hint | `control::ValueBox` (the `Decor` hint) |
| Read value | A value read here: from, to, cores used, or one set in the table, with where it comes from as its hint | The person can't type or pick it here | `panel::value_row`, `control::read_text`, or `prim::read_value` when it goes to its page |
| Link value | A go-to that names its target: `→ 2/C1` | The value is somewhere to go; one wider than its room goes on in the next line | `control::link` |
| Status pill | One line of status: `✓ No checks on L2-03`, `1 warning` | The status of the object shown, in its tone | `panel::status_pill` |
| State pill | A state in short words with its status mark: `◉ Changing` | A state that must read without colour (the agent's) | `panel::state_pill`; `panel::state_pill_pulsing` with a pulse phase |
| Section header | A folding section: chevron, title, right-aligned summary (`18.8 A ≥ 4 A`) | A group of rows in a panel | `panel::section_header` |
| Buttons | Primary (one per view), secondary, quiet, danger; small in panels; with an icon before the words, and lit when it is the chosen one of a few | An action, not a value | `prim::Button` |
| Dialog | A popup that asks for something: a table to edit, a choice to confirm. Opaque `panel` box with the shadow over the dimmed page; title and close cross; the footer's buttons right-aligned, tight to the bottom edge. Esc and the cross close it; a click on the page does not | Something must be answered before going on | `dialog::Dialog` |

### Table and layout pieces

| Component | For | API |
| --- | --- | --- |
| Text area | Several lines typed here (a rating table's CSV rows): the entry box, taller, in the code font | `control::TextArea` |
| Splitter | Resizing two stacked regions: a clearly defined double line across the width (a filled band between two lines) with a grip, a resize cursor and a hover highlight | `ecad_widgets::splitter::horizontal(ui, name)` |
| Colour cell | A colour in a table cell: the colour bar, then the code | `ecad_widgets::table` `Cell::Colour(bars, code)` |
| Swatches cell | A row of colours to tick (the colours a size of wire is used in): one that is on is full and framed, one that is off is faint; hovering names it, a click reports its place as `TableEvent::Button`. The text of the cell is the codes that are on | `ecad_widgets::table` `Cell::Swatches(Vec<Swatch>)` |
| Toggle cell | On or off in a table row (a core's Not used): `control::Toggle` in the cell; a click reports `TableEvent::Button`. The cell holds the `bool`: it sorts by it (off first), and the filter, the row's accessible name and the CSV read it as yes or no in the language shown (`table::Words`) | `ecad_widgets::table` `Cell::Toggle(on)` |
| Tree cell | A row of a tree flattened into rows (a source under the source that feeds it): indented by depth, a fold chevron when it has rows under it (a click, or Left to fold and Right to unfold on the cursor's row, reports `TableEvent::Button` 0; the chevron shows a focus ring at the cursor), the text in bold, or in a field to type in with `set`. The table keeps no tree: the source leaves out folded rows | `ecad_widgets::table` `Cell::Tree { depth, open, text, set }`; rows dropped on each other: `Table::row_drop` |
| Choice column | A set column whose value is one of a few words, edited with `control::Select` in the cell: a pick commits at once, Up and Down step through the words, Enter commits, Esc reverts; an empty word shows as "none" | `ecad_widgets::table` `Column::choice(id, title, width, words)` (`Editor::Choice`) |
| Meter cell | A share against a limit (a source's running ÷ capacity): a thin bar, a tick at the warn level, the percent after it; accent fill, warning above the tick, error over 100 %. Sorts by the share. Larger on a card: `table::cells::meter` | `ecad_widgets::table` `Cell::Meter { value, mark }` |
| Terminal cell | A strip's terminal drawn in a table: its body with its label in bold, a ring each side (green and yellow bars for PE, in the drawing's earth colours), the rail above the strip's first and below its last, a multi-level position's levels joined with the level's number at the left; faint when not drawn yet. Editable in place in a set column when `editable` | `ecad_widgets::table` `Cell::Terminal(TerminalCell)` |
| Group header line | A group's row that says more than its value and count: its title in bold, its words after it, a summary at the right (a terminal strip: `-X01  Motor terminals … +CP1 · 3 positions · 1 link`) | `TableSource::group_head` returning `GroupHead` |
| Check cell | A tick in a table, for a yes or no that belongs to the row (a channel's Not used, a safe state of on or off); a click reports the cell's button | `ecad_widgets::table` `Cell::Check(bool)` |
| Group strip | Tiles over a table, one per group (a PLC node's slots): the place at the head's left, the title and one mark at its right (go to it, or add it to the project), a description, what it is, and at the foot a grid of marks as wide as the tile, eight a row and at most two rows, a count of the rest in the room of the last two. One row or two; an arrow at each end pages along; a newly selected tile is brought into view. Ctrl or Shift with a click picks more tiles (`StripEvent::Also`, `Tile::also`); `menu` is handed each tile, to hang a right-click menu on | `ecad_widgets::table::strip` `show` (`Tile`, `GoKind`, `Arrows`, `Shown`) |
| Picker | A row of small tiles between the same paging arrows, to choose what a strip shows, ending in a dashed tile that adds one more; a single tile also stands on its own (a node in a network drawing) | `ecad_widgets::table::strip` `picker`, `pick_tile` (`Pick`, `PickEvent`) |
| Pager | The pages of a list too long for its room: Prev, the page numbers with the one shown filled, Next, then the range (`1–10 of 48`) | `ecad_widgets::panel::pager` |
| Work-in-progress watermark | `WIP`, large, slanted and faint in the warning tone over what has no data behind it yet; it takes no room, so the layout under it is the final one | `ecad_widgets::panel::wip_watermark` |
| Column chooser | A table's columns with a tick each, at the table's top right: hidden ones are remembered per table and person, at least one stays shown. Opened by the ribbon's Columns or a right-click on a column title; a column whose title alone is ambiguous gives a longer name (`From cable`) | `Table::columns_open`, `Column::long` |

The UI kit looks its words up (its own, and a column's title or a band's caption) through the translator the
app installs, which is ECAD's catalog alone (`text::label`): a word already in the language shown is not taken
for one of the page view's English words, as German "Last" (the load) would be for "Last". A column given `Width::Initial(w)` starts at `w` or at its heading's width (with padding and the sort
arrow's room), whichever is wider, so a heading is never cut off in a longer language.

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
| Live region | Words a screen reader says politely when they change (the agent's state, a refusal) | `live::region`, `live::announce`, and `live::announce_new` for a message that stands while shown |
| Search field | The search box with its lens (an id when another part of the app gives it the focus, a character limit) | `prim::SearchField` |
| In-place field | A name typed over its own row (renaming a page in a list): the code font, an `accent` outline (`error` while refused), the old text selected when it opens | `control::InPlace` |
| Code view | Text to read and copy in the code font: a command's reply, a project snapshot | `control::code_view` |
| Dialog footer | A dialog's buttons: one primary (or danger when it deletes), Cancel secondary | `dialog::action`; widths `Dialog::small` / `medium` (`size.dialog_s`, `size.dialog_m`) |
| Ribbon button | A ribbon tool: its icon over its label (beside it in one row), its key's mini cap at the icon, lit while its tool runs or its mode is on, greyed in place when it cannot run; its name is its label with its key, `Wire (W)` | `ribbon::RibbonButton` (`show_at` a rect the shell lays out) |
| Ribbon tab | A ribbon tab: the open one filled with the accent | `ribbon::RibbonTab` |
| Painted key cap | A key's cap drawn on another control (a ribbon button's key, the switcher's Ctrl+3), regular where there is room, mini at a ribbon button's icon; the control names the key | `prim::paint_keycap`, `prim::keycap_width` with `prim::KeycapSize` |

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
- Every read value is `read_text` or `read_value`, never boxed: a box takes typing or a pick
  (`shell::boxes_take_typing` holds the lists' panels to it).
- No raw `egui::TextEdit`, `ComboBox` or hand-drawn switch. `cargo xtask layers` checks the first two.
- Every word on screen goes through the lookup ("On-screen text"); a label read from a static table's field is
  looked up where it is drawn, which the guard cannot see.
- Light and dark both checked: the gallery test, or the panel's own screenshot test.
- A component that is missing is added to `ecad_widgets` and to `showcase::components`, not drawn in the panel.
