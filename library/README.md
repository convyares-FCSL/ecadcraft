# Libraries

What the program comes with, as text: `iso`, the symbols, terminal types, supplies, potentials and values of ISO, and `base`, which it stands on, the lists and the values that
every standard shares. [`ecad-iso`](../crates/ecad-iso/README.md) makes a library file of each while the program is built, and the program reads from those, so nothing here is
looked for on the computer it runs on.

A folder like `library/iso` is a library's **source folder**: text that people write, read and keep in git. Any other library is written the same
way, and [commands](../docs/agents/libraries.md) check it, make one file of it (`.ecadlib`) and write such a file out as a folder again.

```text
library.toml                    who the library is; the only file that must be there
defaults.toml                   default values, and fields of styles
symbols/<group>/<key>.toml      one symbol, named after its key
terminal_types.csv              one row for each type of terminal
connector_families.csv          one row for each family of connectors
supplies.csv, potentials.csv    the supplies offered; the potentials of a new project, and the names that are known
conductor_colours.csv           the colours of wires, their codes and what they are drawn in
core_schemes.csv                how the cores of a cable are coloured
wire_sizes.csv                  the wire sizes offered
channel_points.csv              the points of a PLC channel, for each way it is wired
papers.csv                      the papers to print on, and the sheets they are
reports/<key>.toml              one ready-made report, named after its key
parts/*.csv                     one row for each part
part_terminals/*.csv            one row for each terminal of a part
images/                         pictures and data sheets: PNG, JPEG or PDF
README.md, LICENSE              for people; they are not read
```

[The library file](../docs/design/library-file.md) says what else will stand in one.

## The header

| Word of `library.toml` | What it says |
| --- | --- |
| `format` | How the folder is written: `1` |
| `id` | What the library is known by, for good: 32 of `0-9` and `a-f`, no other library's |
| `short`, `name` | The word other files call it by, and its name for people |
| `version` | Numbers with dots, as a text: `"1.2"` |
| `made_by`, `language`, `licence` | Who made it, the language of its texts (English when left out), and what others may do with it |
| `stands_on` | The `id` of the library below. With it the library can be a project's standard, and one that stands on the base gives every value that the base does not have; without it, it is only picked from |
| `[source]` | `from`: where its data comes from. `may_be_shared`: `"yes"` or `"no"` |
| `[uses]` | The other libraries it names, each a word with an `id` |

## One symbol

The files are [TOML](https://toml.io). Lengths are millimetres on paper, x to the right and y up. A word that is not in these tables,
or a key or a number used twice, stops the build, which names the file and the line. In any other library such a symbol is left out, and the check
says why.

| Word | What it says |
| --- | --- |
| `format` | How the file is written: `1` |
| `key` | Its short name, typed at a prompt; the file has the same name |
| `number` | Its own for good. A project finds the symbol by the library's `id` and this number, so it is never changed or used again |
| `version` | Goes up by one when the symbol changes, and a project is offered the newer one |
| `name`, `search`, `group` | What a list shows, the other words that find it, and where it is listed |
| `names` | Its name in other languages: `{ german = "Spule" }` |
| `replaces`, `was` | The key of the symbol of the library below whose place it takes, and keys it had before. Not for the built-in library |
| `size_of` | The key of the smart symbol of this library that draws the same when it is told its number: `"mcb1"` for an MCB with 3 poles. Such a ready size is in no list, no search and no tile. A project that has it keeps it, and it can be placed by its key. Not for one whose ways differ, as NO and NC |
| `letter` | What its tag starts with; left out for one with no tag |
| `joins` | How it joins a device: see below |
| `poles` | The contacts it draws: `"no"`, `"nc"`, `"co"`, and `"no power"` for a main one. Left out for a single contact |
| `may_stay_unwired`, `needs_wire` | Every point may stay without a wire, or all but these |
| `part`, `device`, `defaults`, `bridges` | What is stored with it: its part in its device, the kind of device, and the points joined inside |
| `terminals` | Where wires join: the `key` of each, `at` its place, and `label` where another name is printed (`""`: none) |
| `drawing` | What is drawn, in order |
| `texts` | Where texts of its device stand, for the few symbols that say it |
| `works`, `also_works.<name>` | What it does in the [simulation](../docs/design/behaviour.md) |

`joins` is `device` (the one main symbol of a device), `part` (one beside others), `contact that closes`, `contact that opens`,
`change-over contact`, `terminal`, `slot terminal`, `channel` with the type of a PLC channel (`di`, `dq`, `ai`, `ao`, `rtd`,
`thermocouple`, `iol`), `socket half`, `plug half`, `both halves`, `cable` (a mark on its cores), or `nothing` (a reference arrow).

Each entry of `drawing` is one of these:

| Entry | Draws |
| --- | --- |
| `{ line = [x1, y1, x2, y2] }` | A line |
| `{ path = [[x, y], ...] }` | Lines from point to point |
| `{ shape = [[x, y], ...] }` | The same, closed |
| `{ circle = [x, y, radius] }` | A circle |
| `{ arc = [x, y, radius, start, end] }` | An arc, anticlockwise; the angles in radians |
| `{ point = [x, y] }` | A dot |
| `{ shape = [...], bulges = [0, 0.5, ...] }` | A path or shape with round sides: a number for each point, 0 for a straight side after it and 1 for half a circle |
| `{ dashed = [x1, y1, x2, y2] }` | A link, level or upright. `dash` and `gap` set its lengths, 0.75 and 0.5 when left out |
| `{ text = "M", at = [x, y], height = 1.5 }` | A text |

There are no fills, colours or line weights. A filled area is drawn as shapes inside one another, 0.12 mm apart, and a dot as three circles.

`drawn_for` says which drawing the symbol is made for: `schematic` (left out), `single_line` or `panel`. Only one for a schematic can be placed on a page. The built-in ones for a
single line have keys that begin with `sl`, and their points have keys of their own (`SL-IN`, `SL-OUT`), which no schematic symbol has.

`panel` is how its device stands on a panel. Each part is left out while nobody has said it; lengths are in mm, and a device's own values come first.

| Word in `panel` | What it says |
| --- | --- |
| `size` | `{ width = 28, height = 35, depth = 12 }`, as mounted; `depth` may be left out |
| `mounting` | `rail`, `plate`, `door`, `wall` or `elsewhere` |
| `shape` | `"round"`, `{ stepped = { nose = 45, shoulder = 44 } }` (a raised middle that high, and the depth above and below it), or `{ custom = { blocks = [...] } }`, each block `{ at = { x = 0, y = 0 }, size = { width = 18, height = 90 }, depth = 44 }`; left out for a plain box |
| `rail_at` | For one on a rail: how far the middle of the rail is above the lower edge of the front. Left out: the rail is behind its middle |
| `cut_out` | The hole in the door or wall: `{ round = { diameter = 22.5 } }` or `{ rect = { width = 92, height = 92 } }` |
| `behind` | How far it reaches behind that door or wall |
| `seats` | Where terminals are printed, by their keys: `{ A1 = { edge = "top", row = 1, place = 1 } }`, counted from the edge and from the left or the top |

## A symbol that draws itself

One symbol for every number of ways ([design](../docs/design/symbol-builder.md)). `drawing` and `terminals` are then what is drawn **once**, and the rest is
worked out.

| Word | What it says |
| --- | --- |
| `repeat` | `{ spacing = 10, allowed = { fewest = 1, most = 12 }, count = 4 }`: how far apart, how many there may be (or a list, `[9, 15, 25]`), and how many it starts with. `direction = "down"` goes down; `numbers` is `count_on` (left out), `by_tens`, `behind` or `alike` |
| `more`, on an entry of `drawing` or `terminals` | What it does when there are more: `repeats`, `between` (from each to the next), `stretches` or `end`. Left out: it is drawn once |
| `contacts` | `{ at = [0, 0], spacing = 10, worked_by = "turn" }`: contacts that are ready drawn, beside one another. Which there are is said by `ways` of `works`: the points of the first are `c1-1` and `c1-2`, those of the second `c2-1` and `c2-2` |

In the third of what repeats, terminal `2` has the key `2-3`. Such a key can't be given to another terminal.

- **What it does is said for the most it can have.** `ways` and `bridges` name the points of every repeat that `allowed` has (`11`, `11-2`, `11-3`), and those that
  are not drawn count for nothing. So a contact that is added works in the simulation as the first does.
- **Repeat or contacts?** `repeat` is for a symbol that starts with one contact or pole and can have more of the same. `contacts` is for a fixed set that can be of
  different kinds, closed in different positions; a placed symbol draws all of it or a part.
- **A box that grows** starts as wide as one repeat and `stretches`; what stands at its far side goes to the `end`.

## Tables

A CSV has the names of its columns in the first row: the stored words of [Fields](../docs/reference/fields.md). Save it as **CSV UTF-8**.

- **A figure has its unit in the head:** `width (mm)`, `rated_current (A)`, `rated_voltage (V AC)`. Any known unit of the right kind will do. A
  column without one is not read. A unit in a cell counts over the head's. The figure is kept as it is written.
- **Points for decimals.** A comma in a number is read only in a file with semicolons or tabs between its cells.
- **A cell with a comma in it** has quotation marks around it.
- **Another language** is a column more: `description.german`.

| File | Columns |
| --- | --- |
| `parts/*.csv` | `manufacturer`, `manufacturer_part_no` (the one a row must have), `supplier`, `supplier_part_no`, `description`, `datasheet`, `link`, `unit`, `pack_size`, `stock_length`, `on_bom`, `wire_sizes`, `contacts`, `device_type`, `symbol`, `width`, `height`, `depth`, `mounting` (`rail`, `plate`, `door`…), `rail_at` (the rail's centre above its lower edge), `cut_out` (`22.5`, `92x92`), `behind`, `pitch`, `heat_loss`, `current_drawn`, `inrush`, `boost`, `part_type` (what it is as an accessory: `contact_block`, `suppressor`…), `comes_with` (the numbers of the parts bought with it each time: `"EX-S2,2 x EX-L1"`), `accessories` (those that fit it, to pick from), `note`, and the ratings of its device type |
| `part_terminals/*.csv` | `manufacturer`, `manufacturer_part_no`, `terminal` (what is printed at it), `point` (of the symbol; none for a contact, whose numbers are in `contacts`), `front` (where it is on the front: the edge, the row and the place, `top 1 3`), `channel`, `note` |
| `terminal_types.csv` | `key`, `name`, `short_name` (in a sentence), `code` (in a count: `PE` in `12+2PE`), `symbol`, `levels` (the names of one deck, `"1,2"`), `decks` (when more than one repeats them), `bridged` (levels joined, by number: `"1,2"`, with `/` between two bridges), `breaks`, `pe_level`, `order` (its place in a list), `rated_current (A)` and `rated_voltage (V)`, `wire_sizes` (what a clamp takes: `"0.14-4, 26-12 AWG"`), `replaces`, `was` |
| `connector_families.csv` | `key`, `name`, `group` (its heading in the list), `pins` (the usual numbers of them), `pin_names` (for each number whose pins are not just numbered), `earth` (`yes`: the last pin is PE), `socket` and `plug` (what each half is called, with `{n}` for the pins; the name and the usual words when left out), `picture` (`plain`, `m12`, `dsub`), `one_piece` (the symbol of one with no halves; it has no `pins` then), `also` (other words it is typed by), `order`, `replaces` |
| `supplies.csv` | `key`, `phases` (`3` or `1`), `line_to_line (V AC)`, `line_to_neutral (V AC)`, `frequency (Hz)`, or `direct (V DC)` alone; `incoming` and `simulation` (its place among those a project is fed with, and among those a circuit is tried with), `source`, `replaces` |
| `potentials.csv` | `name`, `kind` (blank for a voltage, whose name says it), and for one that a new project has: `prefix` and `numbered` (its wire numbers), `wire_type`, `colours`, `smallest_size`, `line_colour`, `line_weight (mm)`, `order`; `replaces` |
| `conductor_colours.csv` | `key`, `name`, `code` (two letters, which a project stores), `code3`, `swatch`, `on_paper` and `on_dark` (what it is drawn in: `#RRGGBB`, or `ink`), `replaces`. The keys are the 14 colours of IEC 60757 |
| `core_schemes.csv` | `key`, `with_earth` and `without_earth` (the colours of a cable, a list for each number of cores), and for other numbers `sequence` or `core`, with `earth` for the last, `then` (the scheme that says the rest), `replaces`. The keys are the schemes the program knows |
| `wire_sizes.csv` | `size` (`2.5`, `14 AWG`, `250 kcmil`), `order`, `replaces` |
| `channel_points.csv` | `key` (`di`, `dq`, `ai`, `ao`, `rtd`, `thermocouple`, `iol`), `points` (as its cell draws them, in order), `replaces` |
| `papers.csv` | `name` (`A3`; the sheet on its short side is `A3 portrait`), `long (mm)` and `short (mm)`, `columns` and `rows` of the grid on its long side, `series` (`iso_a`: a sheet of no paper's size prints on the smallest of these that holds it; `us`), `also` (another name it is known by), `print_name` (what a printer calls it, by PWG 5101.1), `order`, `replaces` |

| `cables.csv` | `key`, `name`, and what a cable type of a project has: `manufacturer`, `manufacturer_part_no`, `description`, `cores`, `size`, `core_colours`, `core_scheme`, `shield`, `armoured`, `outer_diameter (mm)`, `rated_voltage`, `rated_current (A)`, `rated_at (°C)`, `max_temperature (°C)`, `material`, `conductor_class`, `sheath`, `approval`, `supplied`, `pack_size`, `on_bom`, `supplier`, `supplier_part_no`, `datasheet`, `link`; `order`, `replaces` |
| `wire_types.csv` | `key`, `name`, and what a wire type of a project has: `description`, `insulation`, `material`, `conductor_class`, `rated_voltage`, `rated_at (°C)`, `max_temperature (°C)`, `amps_are`, `allowance (m)`, `manufacturer`, `supplier`, `pack_size`, `on_bom`, `datasheet`, `link`; `order`, `replaces`. The sizes it is made in are the project's |

A cell with more than one value has commas between them, and `;` between two lists: `"BN,BU;BN,BK,GY"`. The rows of a list stand in their `order`, the others
by their keys.

`device_type` is a group, or a group and a kind of it: `motor`, `motor.dc`, `protection.mcb`, `power_supply.psu`, `switching.coil`,
`switching.manual`. A rating that holds more than one value is written as a drawing shows it: `voltages` of a supply (`230 V AC / 24 V DC`),
`control` of a coil (`24 V DC, 1 W`). `poles` are `1p`, `1p+n`, `2p`, `3p`, `3p+n` or `4p`.

`symbol` names one symbol, or several in order with commas between them, and the first that is there is taken. Each is a key of this library or of one it stands on (`coil`), of the standard a project is drawn in (`standard:coil`), or of a library in
`[uses]` (`connectors:m12_plug`).

## One report

A file of `reports/`. What is not in this table stops the build, with the file and the line.

| Word | What it says |
| --- | --- |
| `format` | How the file is written: `1` |
| `key` | Its short name; the file has the same name. The program offers 12, as a project stores a number for each (`KEYS`, `ecad-model/src/objects/shipped_reports.rs`) |
| `name`, `order` | What it is called, and its place in the list |
| `in_release` | `true`: a release writes it until its tick is taken off |
| `lists` | What a row is: `wires`, `cable_types`, `wire_types`, `fuses`, `cables`, `parts`, `connector_pins`, `devices`, `terminals`, `plc_channels` |
| `place` | `"between_cabinets"`, for wires: those from one cabinet to another. Left out for the whole project |
| `form` | `"ruled"`: boxed by column rules. Left out for a plain list |
| `columns`, `sort` | The columns in order, and those it is sorted by, by their stored words |
| `group` | The column whose values are headings |

## Changing a value or a row of a list

1. Change it in `defaults.toml`, or in its row. What only a standard can say stands in `iso`, everything else in `base`, and no value in both. A new value
   needs its entry in the program first, which says what it may be.
2. Build the program. A row that can't be what it says stops the build, with the file and the row: a colour that is not known, a family with no pins, a supply of
   0 V, a terminal type whose levels do not fit. A value out of its range, one it does not know and one that is missing stop a test, with the line.
3. Run `cargo test -p ecad-drawing-style built_in`. The test that holds every value names yours. Put the new line it gives in
   `crates/ecad-drawing-style/tests/all/built_in.txt`. For a row of a list but the terminal types run `cargo test -p ecad-electrical built_in`, and put it in
   `crates/ecad-electrical/tests/all/built_in.txt`; the papers, the line types and the reports stand in `built_in_pages.txt` beside it.

## Changing a symbol

1. Change its file, and add one to `version` if what is drawn, its points, its texts or what it does changes.
2. Run `cargo test -p ecad-iso -p ecad-electrical`. The test that holds the content of each symbol names yours.
3. Look at it in the program, then put the new line the test gives in `crates/ecad-electrical/tests/all/symbols/iso.txt`.
