# How `ecad-electrical` is divided

What stands on what inside `ecad-electrical`, how it should stand, and the steps from one to the other. Nothing in it changes what the
program does. The crates and their layers are in [Architecture](../developer/architecture.md), the folders in [Source layout](layout.md).

## As it is

Counted before the first step below.

The crate has 461 files and 176,127 lines in 33 modules (folders and single files), 143,298 lines of them code. **29 of the 33 modules
stand in one circle:** each of them reaches every other. Outside it are `error`, `hover`, `merge` and the test counters (`dev`). There
are 411 arrows from one module to another, and 118 pairs of modules use each other directly. File by file, one circle holds 316 of the 461 files.

| Lines | Modules |
| --- | --- |
| Over 12,000 | `circuits` 16,373 · `panel` 14,472 · `plc` 14,219 · `wires` 13,726 · `reports` 13,460 · `devices` 12,539 · `terminal_strips` 12,155 |
| 5,000 to 10,000 | `checks` 9,660 · `cables` 8,260 · `styles` 8,244 · `symbols` 7,943 · `pages` 7,876 · `references` 6,147 |
| 1,000 to 5,000 | `locations` 4,472 · `properties` 4,394 · `defaults` 3,771 · `lists` 3,458 · `connectors` 3,142 · `releases` 2,860 · `continuations` 1,707 · `commands` 1,652 |
| Under 1,000 | `numbering`, `views`, `required_fields`, `images`, `title_blocks`, `language`, `error`, `fields`, `user_fields`, `dev`, `hover`, `merge` |

**The circle is mostly a matter of where things stand.** Taken part by part (a function, or a type with its methods: 8,252 parts, 24,343
arrows), only five circles go over the border of a module, with 429 parts:

| Parts | Lines | What it is |
| --- | --- | --- |
| 272 | 2,602 | The list of defaults names every default and catalogue, and each of those reads its value from the list |
| 125 | 11,511 | The kept models: reports, the pages made from them, PLC, checks, and the views that hold them all |
| 23, 7 and 2 | 1,924 | Symbols with PLC slot types, connector families and terminal types; a cable type with its cores |

So it is things of two kinds in one file that tie the modules together, above all these:

- `checks` holds what a finding is (its row, sentence and fix, which every module makes) and also the list that asks every module for its findings.
- `commands` holds how typed input is read, which rules use too, and the runner, which holds all the views.
- `devices`, `reports`, `cables` and `styles` each hold small facts everyone needs (a tag in words, a table cell, a cable size) beside
  commands that need everything.
- The type of a PLC slot, a terminal or a connector pin stands with the rules of that feature, though the symbols are drawn from it.

**How it was counted.** A script outside the repository reads the sources with comments, texts and `#[cfg(test)]` code taken out. It follows
each `use` and each path through `pub use` to where the thing is defined, and counts who names whom. Links in comments, counted too, bring one module more
into the circle, `dev`: 30. A method called on a value is not seen by its name, but its type is, and a type counts with all its methods.
The least to move was worked out as a minimum cut at each border. The compiler has the last word at each step.

## What was decided since: ten parts, not six

A fresh look (TOOL-68) read the code by its subjects before it read this plan. It agrees with the moves, with one crate and with the check, and
not with two of the six layers: **Drawing is three subjects, and so is Sheets.** The owner has agreed to ten parts. Each uses only those before it. Where the
rest of this page says six layers, this table holds. `cargo xtask layers` holds the code to it.

| # | Part | Responsible for | May never know |
| --- | --- | --- | --- |
| 1 | **Words** | Sentences, languages, errors, how input is read | Any electrical object |
| 2 | **Library** | Symbols, types, defaults: what a project draws with | Who uses it |
| 3 | **Equipment** | Devices, places, strips, connectors, wires, cables, PLC slots and channels, enclosures: what is there, what it is called, what belongs to what | A page's look, a text's width |
| 4 | **Circuits** | What conducts to what, what feeds a wire, load, protection, volt drop, heat | Where anything is drawn |
| 5 | **On the sheet** | Lines, symbol texts, wire labels, a cable's look, cross references, PLC frames | Lists, checks |
| 6 | **Lists** | Parts, wires, cables, terminals, inputs and outputs, the plan of a strip, tag tables | How a page prints them |
| 7 | **Panel** | Layout, holes, the exchange with 3D | Checks |
| 8 | **Book** | Pages, frames, title blocks, revisions, printed lists | Checks |
| 9 | **Checks** | What is wrong, and where | The command that puts it right |
| 10 | **Commands** | What a person or an agent does | |

**Why.** The size of a wire does depend on what feeds it, and that keeps Circuits beside the equipment, not beside the drawing: no circuit rule uses a
label, a line or a reference. Where the six layers would have left a circle of 88 files in Drawing, the ten parts leave none larger than 43, once the pairs
on the check's list are gone: that is the list of defaults, in Library, which does no harm. Then come 37 files in Equipment and 33 in Circuits, which is one
calculation.

**The order,** once no other branch is open and the drawings of the built-in symbols are out of the code (SYM-69):

1. **The names first, then the table. Built.** 73 names stood in a file of another subject (such as a page's number among the cable references). They have moved,
   and the check has taken the ten parts.
2. **Commands out of the rules, then each folder's own pairs,** by four people side by side, each with whole folders: wires, cables, references,
   continuations, numbering, symbols, connectors and places; devices and PLC; circuits, checks, views, required fields, releases, images, panel, title blocks and
   properties; strips, reports, pages, styles and defaults. A pair that crosses from one group to another mostly goes with them: whoever has the file that
   gives something up moves it, leaves a `pub use` behind, and so touches no file of anyone else.
3. **The pairs that are left,** nine by the count of today, by one person. Seven of them are of the exchange with 3D and wait until that work agrees.
4. **What is worked out in several ways, once,** each with a test first, as a result can change: which points make a pole or a contact (built:
   `devices/poles.rs`, where there were five readings), what a wire is called, whether a line crosses a box.
5. **The crate `ecad-library`.**

**What the first of these gave,** counted by the check's own reader:

| | Before the names moved | After |
| --- | --- | --- |
| Pairs of files where the first uses a later layer, six layers | 162 | 115 |
| Pairs of files where the first uses a later part, ten parts | 188 | 102 |
| The largest circle of files, all uses counted | 266 of 488 | 268 of 505 |

The circle does not fall yet: the pairs that are left still hold it together. Of the 102, 43 point at a command.

## The first plan: six layers

Six layers. A file uses its own layer and those before it, never one after it.

| # | Layer | What is in it | Lines of code |
| --- | --- | --- | --- |
| 1 | **Words** | Errors, sentences, what a finding points at, the tables a report is shown in, the kinds of typed input, user fields | 1,492 |
| 2 | **Library** | What a project draws and starts with: defaults, style catalogues, built-in symbols, the types of terminals, connectors and PLC slots, the languages | 11,841 |
| 3 | **Drawing** | Devices, wires, cables, terminal strips, connectors, references, locations, circuits; a row of the list of checks, as its fix names their types | 47,167 |
| 4 | **Sheets** | PLC, panel, pages, title blocks, reports | 28,605 |
| 5 | **Checks** | The list of checks, required fields, releases, the views that are kept | 11,849 |
| 6 | **Commands** | The runner, every command, the properties, imported lists, numbering | 42,344 |

The folders stay as they are, one for each feature. A layer is a property of a file: `cables/` is Drawing, `cables/commands/` is Commands, and
`cables/cores.rs` is Library.

**The least that has to change** is 513 parts, 8,970 lines (6 % of the code) in 126 files, to another file in their feature's folder or to the folder they
belong to, and four real changes:

| Today | Instead | Without it, more to move |
| --- | --- | --- |
| A row of the I/O list writes the command its edit runs (`plc/iolist.rs`) | The command's module makes the line from the row | 7,600 lines, at the border before Checks |
| A check's key asks every source of checks whether its rows stay on pages with checks off (`checks/mod.rs`) | The list of checks asks that; the key only names | 2,100 lines there, 1,300 after Drawing |
| The marks on PLC and panel tiles read the kept list of checks themselves (`checks/marks.rs`) | The list hands them what changed | 7,300 lines there |
| The wire catalogue walks the circuits to find the potential that feeds a wire (`styles/wire.rs`) | The wires' own module finds it and hands it in | 700 lines of circuit rules into the library |

After that no part uses a layer after its own. The largest circle of files goes from 315 to 88, all in Drawing, and from 116,560 lines
to 34,017 (arrows between parts alone).

## What becomes a crate

**One: `ecad-library`, layers 1 and 2 together,** 13,333 lines, between `ecad-file` and `ecad-electrical` in the order of Core. The reader of
library files goes there, and what is built in goes out of it bit by bit.

- **For the libraries.** A library file has to be read, checked and shown without knowing what a wire or a report is. Behind Cargo's border
  it can't come to need them; inside one crate only our own check says so.
- **What a change can reach.** The library is built and tested by itself: 13,333 lines of code and not 143,298.
- **Build time gains little.** Of the last 198 commits that changed `ecad-electrical`, 136 left these layers alone and would have
  spared their 9 %. A change in the library still builds everything above it, as now.

The rest stays one crate, because a border there gains nothing that the check does not give:

| Border | Commits that would have stayed above it | Code not built again | Names used across it, of those not public today |
| --- | --- | --- | --- |
| Above Library | 136 of 198 | 9 % | 550, 171 |
| Above Drawing | 61 of 198 | 42 % | 1,419, 527 |
| Above Sheets | 23 of 198 | 62 % | 1,529, 532 |
| Above Checks | 12 of 198 | 70 % | 1,272, 403 |

A commit is put in the lowest layer it touches, and a file in the layer most of its lines belong to; one that is gone since, in the layer its folder suggests. With one of its files touched,
a build of the app takes 39 s of processor time for all crates, and `ecad-electrical` is the longest of them (274 s of 6 minutes by the clock, on a
machine busy with other work). What a border would save on a quiet machine was not timed, so the shares above are of lines, not of seconds.

## The way there

Each step compiles, passes the tests and can be joined alone. The last column is the check's list: pairs of files where the first uses a layer after its own.
For a step that is built it is what the check counts; for the others it was worked out part by part, with 256 at the start, and shows how far each step gets.

**Built:** steps 1 to 4.

| # | Step | Size | Gain | List |
| --- | --- | --- | --- | --- |
| 1 | The check, with today's list | A table of files, a reader and its tests in `xtask`; no product code | It gets no worse from here on | 264 |
| 2 | Words: findings and sentences leave `checks`, reading input leaves the runner | 35 parts, some 1,000 lines, out of 8 files into 6 new ones; `checks/counted.rs` as it stood | A rule can make a finding without the list of checks | 240 |
| 3 | Library: slot, terminal and connector types, cable cores and sizes go to their own files | 167 parts, 1,873 lines, 41 files | Symbols and catalogues stand on the library alone, but for the wire catalogue (step 4) | 168 |
| 4 | The four changes above | Four small changes in code that works, each with a test of its own | The only step that can change what the program does | 162 |
| 5 | Commands: those that stand in rule files go up, helpers that rules use go down | 105 parts, 1,880 lines, 39 files | The rules know no command | 118 |
| 6 | Between Drawing, Sheets and Checks | 217 parts, 4,385 lines, 53 files; best a feature at a time | The list is empty | 0 |
| 7 | The crate `ecad-library` | 13,333 lines from 92 files (46 whole); 1,539 paths in 538 files outside; 171 names made public; its tests, defaults and the guards that name their folder | The border is Cargo's | 0 |

Step 2 was counted as 24 parts, as the count had these in Words already: what a check points at, the report tables and their cells. A row
(`checks/check.rs`) is in Drawing and not in Words: its fixes name types of locations, cables and circuits. They name types of PLC, panel, pages and
reports too, five pairs on the list until step 6. Reading a command's parameters (`commands/parameters.rs`) is in Library, as a refusal says what kind of
name a parameter takes.

Step 3 went both ways: what the library needs came down into it (the kinds of slot and channel, connector pins and families, tag prefixes, the
columns of a list), and what a drawing does with a type went up out of the catalogues: a cable with its type
(`cables/type_cores.rs`), a wire with its type (`wires/draws.rs`), who uses a style (`styles/users.rs`).

The four changes, as built: `plc/commands/channel.rs` makes the line of an edited I/O row; what a check belongs to is in `checks/key.rs`,
which names and asks nobody, and `checks/kept.rs` says whose rows stay on a page with checks off; `checks/kept.rs` hands the marks what
changed; `styles/users.rs` asks `wires/draws.rs` who is given a wire type. The key and the marks are in Sheets, as the key names what a
parts list belongs to. That a circuit's power checks name their key is one pair on the list until step 6.

Steps 2, 3, 5 and 6 only move code. Step 7 needs 2, 3 and the change to the wire catalogue, not 5 and 6. In steps 2 to 6 a name that another crate uses keeps its path through a
`pub use` inside the crate, so no other crate changes; step 7 changes the paths of what goes to the new crate, all at once.

**What clashes with other work**

- **Simulation and the PLC link:** step 7 changes 66 paths in 36 files of `ecad-simulation`. Steps 3, 5 and 6 move about 1,200 lines in `plc/`,
  and the first of the four changes is there.
  Each is joined when no branch there is open, and brought into the next one at once.
- **The 3D link:** steps 5 and 6 move 165 lines of `panel/from_3d`. They are left in the list until that work agrees.
- **The library file:** steps 1 to 4 and then 7 come before it. If it came first, it would be written on the circle and moved afterwards.
- **The words both this crate and the app use** are to get a small crate below both. It takes the languages out of `ecad-library`, and hinders no step here.

## The check that keeps it so

A rule in `cargo xtask layers`, in a file of its own beside the crate table (`tools/xtask/src/electrical_layers.rs`; [what it can't see](../developer/guards.md#the-parts-of-ecad-electrical)):

- **A table** gives each folder its part, and a file its own where it differs. A file with no part fails.
- **It reads** each `use` and path of `ecad-electrical/src` as the count above does, and follows `pub use` to where the thing is defined. A use of a
  later part fails, with its line and both parts. A `pub use` alone is a door and no use, so a name can keep its path when its thing moves to a later part.
- **A list of what is still allowed** names pairs of files: 264 at the start, with six layers. That was 8 more than the count function by function, which had put the
  findings and the table cells in Words already, and a type's methods in the file of the type; the check gives a file one part, for all that stands in it.
  An entry nobody needs any more fails until it is taken out, and the length of
  the list is written beside it: a longer list fails. Whoever raises that number does so in one line, in plain sight.
- **At the end** the list is empty and goes. The table stays for Equipment to Commands; Cargo holds the border of the library.

## What not to do

- **A crate for each feature.** Cables, wires, strips and references are one subject: a core is a wire that lands on a terminal block. They would
  need a crate of shared types between them, and most changes would touch several.
- **A crate for the commands.** 12 of 198 commits touched nothing else, and 403 names would become public for it.
- **Drawing without circuits.** 26 arrows go from the drawing to the circuits and 90 back: the size of a wire depends on what feeds it.
- **Taking the list of defaults apart.** Its circle is one table and its rows. In one layer it does no harm.
- **Traits put between two modules only to turn an arrow round.** Moving the thing is shorter and easier to read.
- **Tidying on the way.** A step that moves code changes nothing else in it, so anyone who reads it can see that it only moved.

## What the owner has agreed

1. **The crate `ecad-library`,** in Core between `ecad-file` and `ecad-electrical`: for the libraries, not for the build time.
2. **Its folders carry the names of the features they come from,** so a feature such as `plc` has a folder in both crates. The source layout
   gives a feature one folder in `ecad-electrical`; that rule gets this one exception.
