# ecad-electrical

Layer: Core

## Purpose
What an electrical project **means**. The document (`ecad-model`) says that a line runs from here to there; this crate says that it is a wire, which potential it
carries, what feeds it, whether it is thick enough, what it is called, which lists it is in and what is wrong with it. It is where an electrical
engineer's knowledge stands, and the largest crate of the program.

It is given a document and gives back plain data: positions in millimetres, texts, rows, ids, or the changes to make. The same document always gives the same
answer.

## What it is not
- **Not the file or the document.** What is stored, and what a valid document is, are `ecad-model`'s and `ecad-file`'s.
- **Not the drawing on screen.** It says where a label goes; `ecad-engine` makes the shape and `ecad-canvas` shows it.
- **Not the look.** Fonts, text styles and the built-in title block are `ecad-drawing-style`'s.
- **Not the session.** The cursor, the selection, clicks, undo and saving are the engine's.
- **Not the simulation.** What a circuit does when a button is pressed is `ecad-simulation`'s, which reads the circuits from here.
- **Not a window.** Panels, buttons and what stands where on them are `ecad-app`'s. A rule never waits for one to be open.

## How it is divided
Ten parts. Each uses only the parts before it, so a rule never has to know about what is built on it. When you add something, ask which
row it belongs to; the last column says when it is in the wrong one.

| # | Part | Responsible for | May never know |
| --- | --- | --- | --- |
| 1 | **Words** | Sentences, languages, errors, how input is read | Any electrical object |
| 2 | **Library** | Symbols, types, defaults: what a project draws with | Who uses it |
| 3 | **Equipment** | Devices, places, strips, connectors, wires, cables, PLC slots and channels, enclosures: what is there and what it is called | A page's look, a text's width |
| 4 | **Circuits** | What conducts to what, what feeds a wire, load, protection, volt drop, heat | Where anything is drawn |
| 5 | **On the sheet** | Lines, symbol texts, wire labels, a cable's look, cross references, PLC frames | Lists, checks |
| 6 | **Lists** | Parts, wires, cables, terminals, inputs and outputs, the plan of a strip, tag tables | How a page prints them |
| 7 | **Panel** | Layout, holes, the exchange with 3D | Checks |
| 8 | **Book** | Pages, frames, title blocks, revisions, printed lists | Checks |
| 9 | **Checks** | What is wrong, and where | The command that puts it right |
| 10 | **Commands** | What a person or an agent does | |

**What is still in the way.** `cargo xtask layers` knows the part of every file and refuses a use of a later part. 11 pairs of files still have one (TOOL-67
in the [roadmap](../../docs/roadmap.md)); they are on its list, which only gets shorter. A name whose place moved can often still be reached by its old path,
through a `pub use`: put new code, and new uses, where the thing now stands. Why it is divided so, and in what order the rest goes:
[How `ecad-electrical` is divided](../../docs/design/electrical-modules.md).

## How it works together
**An edit.** Someone picks another wire type in the list of wires, or an agent asks for it:

1. The app or the agent names a **command** and its parameters. The command is declared here (`wires/commands/`): what it takes, which pages it touches, what it
   answers ([`Generic`](src/commands/run.rs)).
2. The engine's one runner reads the parameters and hands the command the project to read. The command asks the **rules** (is there such a type, what does the wire take
   from its potential) and gives back the edit, or a refusal in words. It writes nothing itself.
3. The engine commits the edit as one step of the history, and tells this crate's [`Views`](src/views/mod.rs) what changed.
4. The views bring up to date what the page on screen needs. **Checks, sizes and loads follow a moment later,** for what changed only. **Lists are worked out when
   someone reads them.** So an edit stays quick however large the project is.

**A question.** "What feeds this wire?" goes from Circuits to Equipment and never to the drawing: Circuits walks from the wire's ends through terminals and closed
paths to a supply. Its answer is used by the size of the wire, the power budget, the checks, the lists and the simulation. A question
like this is to have one answer in one place; where it still has several, the roadmap says so (TOOL-70).

**A finding.** A check reads the equipment and the circuits, and gives a row: what it is about, a sentence and, where there is one, a fix. The fix names a command; the check
does not carry it out.

**What holds it together:** everything is worked out from the document, and nothing worked out is stored in it. If a view is in doubt it can be built
again from nothing and must come out the same; tests hold it to that.

## Contents
One folder per feature under `src/`. **A folder is a feature, a part is a kind of knowledge:** `cables/` has files in several parts (what a cable is, how
it looks on the sheet, its commands). The crate doc in `src/lib.rs` gives one line for each folder.

| Folders | What they hold | Parts they reach |
| --- | --- | --- |
| `devices/`, `symbols/`, `locations/`, `numbering/` | Devices and tags, kinds and ratings, the rules for symbols (the built-in ones are in the library file of `ecad-iso`), locations and designations, renumbering; where a symbol's texts go is `devices/text_place.rs` | Library, Equipment, Circuits, On the sheet, Lists, Commands |
| `wires/`, `cables/`, `terminal_strips/`, `connectors/` | Wires and routes, cables and cable slash, strips with their terminal blocks and jumper bars, connectors | Library, Equipment, Circuits (what a wire takes), On the sheet, Lists (the plan of a strip), Commands |
| `plc/` | Nodes, slots and channels, the I/O list and tag tables, and the checks of them | Library, Equipment, On the sheet, Lists, Checks, Commands |
| `references/`, `continuations/` | Device and cable references, continuation arrows | On the sheet, Commands |
| `circuits/` | What feeds what, load, the size of a wire or cable, volt drop, the power budget | Equipment (what is rated, which points make a pole), Circuits, Checks (the rows of a rating), Commands |
| `panel/` | Enclosures, faces, what stands on them, heat, the files to and from 3D | Equipment, Circuits (heat), Panel, Checks, Commands |
| `reports/` | The parts list and the other lists | Lists, Commands |
| `pages/`, `title_blocks/`, `releases/`, `images/` | Page types, frames, generated pages, what a title block shows; revisions, issue and release; the images a project keeps | Book, Checks, Commands |
| `checks/`, `required_fields/`, `views/` | The Checks list, which fields a complete object needs, how the derived views are kept up to date | Words, Equipment, Checks |
| `styles/`, `defaults/`, `language/` | The catalogues of wires, pages, cables and rating tables, the default values, the language pages print in | Library, Circuits (who uses a style), Commands |
| `commands/`, `properties/`, `lists/` | The generic command runner and its JSON input, the rows of the Properties palette, lists read from and written to spreadsheets | Words, Equipment (a row of the palette), On the sheet (what a change shows in it), Commands |

- `error.rs`, `fields.rs`, `hover.rs`, `phrases.rs`, `user_fields.rs`: the crate's errors, the grammars of text typed into a field, a line of a hover, small
  pieces of a sentence (a text cut to a length, a list of names), the fields a company names itself. `merge.rs`: what a value typed in a merge conflict is stored as. `template.rs`: what a project made from another one holds of it.
- `dev.rs`: test counters. `checks/dev.rs`: three readings of a device's poles, for the test that compares them all (`references::poles` in
  `ecad-mcp`). Built only with the `test-counts` feature, which the tests of the engine and of `ecad-mcp` turn on.
- `defaults/`, beside `src/`: the built-in data as TOML. `examples/check_panel_drawing.rs`: reads a panel drawing file, for the SolidCraft plugin's tests.

The look (text styles, fonts, the text, location and frame catalogues, the built-in title block)
is `ecad-drawing-style`; the rules reach it only through `ecad_model::look::Look` and the
`Registry` the engine passes in.

## Must not depend on
Anything of the screen or the computer. Core rules: no canvas, no UI, no OS access (no files, clock, environment or process:
callers pass the time in) and no font lookup. It uses only `ecad-model`, `ecad-store` and
`ecad-file` (for `definition_hash`), the Core crates before it. The Core crates after it use it,
and it knows nothing of them.

## Key types
`checks::Check` and `checks::Fix` (a Checks row and its fix), `commands::run::Generic` (a
generic command), `views::Views` (the derived views of a project), and
`checks::nets::page_checks`, which starts from a `Document`.

## How to test
```bash
cargo test -p ecad-electrical
```
Unit tests sit inside the modules; the integration tests are one executable, `tests/all/main.rs`,
with one folder per feature area (`tests/all/<area>/`), so `cargo test -p ecad-electrical <area>`
runs one area. Behaviour that needs the engine is covered by `ecad-engine`'s tests. Slow tests are
marked `#[ignore = "slow: …"]` and run only at the QA gate.
