# Defaults: built-in values as data, and what a saved project means

A default is any value a project uses until someone chooses another: a text height, a show rule, a
gap, a wire label rule, a sheet size, a tag's padding. This note says where defaults live, how a
value is resolved, and what a project stores. The user's side (Standards, project defaults) is in
[../user/styles.md](../user/styles.md); the list of entries is what the `defaults` command prints.

## The rule for what is a default

A value a company might reasonably want different, and which changes how a drawing looks or reads,
is a **default** and lives in data. These stay constants in code, beside what they guard:

- bounds that guard against hostile input (every `MAX_*` and `MIN_*`, an entry's allowed range);
- contracts other data depends on: the grids symbols are drawn on (5 mm, `SYMBOL_GRID_MM`,
  `POINT_GRID_MM`: changing one breaks every library symbol);
- an algorithm's tuning and font metrics;
- the app's own screen sizes (those are the UI kit's tokens);
- words and keys.

The sizes inside a computed page (the built-in title block's rows and columns, the cover, report tables, terminal strip
pages, the weights of cables and busbars) are defaults. Each has a range within which the page still holds together, whatever
the others are set to; what follows from another size (the title block's bottom row, the Function and Location boxes) is
worked out, not set. The title block itself is a file of the base library, and its height is the one drawn there.

## One entry per default, values in a library

- **The registry** (`ecad-model/src/registry/`) is the mechanism: an `Entry` has a stable key
  (`text.tag.height`, never renamed once released), words for the Standard page, a kind with its
  range (length, number, choice, switch, text, parsed text, style), the levels that may override it,
  and where the project level is stored.
- **Each crate declares the entries it knows**, in a data set of its own: electrical the electrical
  ones, drawing-style the look ones. `ecad-drawing-style` assembles them into one
  `REGISTRY`; the engine passes it to commands and views.
- **The values are in the libraries inside the program** ([the library file](library-file.md#6-iso-in-the-program)):
  `library/iso/defaults.toml` has what only ISO can say, `library/base/defaults.toml` the rest. Every data
  set reads the two, ISO first. Tag letters, level names and descriptions of terminals are said by their
  symbol or terminal type. The program never reads the disk for its built-ins, so a damaged or partial
  install still has them.
- **Eight values have a second way in.** ecad-model computes with them (tags, wire numbers, colour codes,
  the sheet, page numbers, references) and lies below the reader of libraries, so it reads the same two
  files as text. A test holds both ways to each other.
- **Only values live in data.** Kind, range, levels and words stay in the Rust `Entry`, so no data
  file can widen what is allowed. Keys under `[values]` are registry keys exactly as a project
  stores them and as `setdefault` takes them; lengths are millimetres with no unit in the value;
  `[styles.<catalogue>.<id>]` sets a built-in style's field values.

Why TOML: it is what Rust projects use for configuration, it is plain enough for a person to edit,
and its parser is already in the dependency tree.

Why per area: a new entry's value goes into its area's file, so work on different areas never edits
the same file.

## How a value is resolved

Narrowest level first, only the levels the entry allows:

```
object → page → project → standard (the company's layer) → the libraries below it → built-in
```

The libraries below are the project's own copies, the nearest first; a group of a library that is off is passed over. **Built-in** is the
program's value, for a key that no copy has.

A stored value that does not parse, is out of range, or names a style that does not exist counts
as absent, and the next level is used. So a hostile file never gives a value outside the entry's
range. Code asks `resolve` (or a typed reader over it) and never writes the number where it uses
it. The data is parsed once, on first use, and each entry keeps its value in a slot, so resolving
is a field read, not a lookup by key.

## What a saved project means

- **A project has its own copy of what its standard says.** `Document.libraries` has each library the project
  uses, and a copy of each that is a layer of its standard: every default value by its registry key, tag letters
  and the names of terminals with them, the fields of styles, the built-in styles, and the lists a drawing is
  read by (conductor colours, core schemes, points of a channel, potentials). A new project takes ISO and the
  base in the step that makes it (`ecad_electrical::libraries`); one made from a template has the template's.
- **The copy is read, not the program's built-ins** (`ecad-model/src/registry/layers.rs`): default values, fields of styles, check
  switches, field rules, conductor colours, core schemes, points of a channel and potentials. So a project keeps the look it was made
  with. What the copies say *otherwise* than the program is worked out once for a set of copies and kept with the document; where
  they say the same, the ready-made value is used. Only a changed library works it out again.
- **Code asks the project:** `registry::resolve`, `registry::default_of`, `styles::field`, `Document::colours`, `known_potentials`,
  `standard_checks`, `standard_fields`, `said_list`. Guard G16 of `cargo xtask layers` refuses a question to the program's own values
  outside a list of files: the readers themselves, and what has no project at hand (the dialog of a new project, the pictures of the library).
- **What is stored and typed is read by the program's words.** A conductor colour is stored by the program's code; a project's library says what
  it is called and how it is drawn.
- **"Not set" is stored as not set, never as "equal to the built-in".** A project setting with a
  built-in is optional in the file: absent means the project follows its standard; present means the
  project chose it, even when the value equals the standard's today.
- **A value that no copy says** is the program's: a default that came later than the copy, and one whose group is off in every copy that
  has it. For a project whose standard does not stand on ISO the program's values are those of the base alone: a value that only ISO's library says
  is never read for it, and such a standard has to give each itself ([library file](library-file.md#8-layers)). A built-in style that says nothing is in the copy as it is, so what a later version says of it changes no old project.
- **A project never picks up a machine's files.** A library reaches a project only as a copy inside it, by an
  explicit edit that is recorded and can be undone (`SetLibrary`, and `SetStandard` for the one that is picked).
  No library is read on open.
- **An edit never writes a copy again.** The ops that write at the Standard level write one value, in the
  company's layer; only `SetLibrary` changes another one, and it records the fields that changed.

## Broken or hostile data never crashes

One loader (`ecad-model/src/registry/data.rs`) reads a data file and returns the values it accepts
and a list of problems. It never panics and never returns a value outside an entry's range:

| Problem | What happens |
| --- | --- |
| File larger than 256 KiB, or nested deeper than 16 | Refused before parsing |
| Not TOML | Whole file refused, with line and column |
| Unknown key | Ignored and listed (the first 50, then a count) |
| Wrong kind, out of range, not finite, unknown word, control characters, too long | That value refused; the level below is used |

Tests check every shipped file, so a tested build always loads its built-ins. A built-in that still
fails to load takes its kind's safe value and the Checks list shows `defaults-damaged`. The errors
carry the file and the byte span, ready for a report that underlines the place.

A value of the project, a page or an object that its entry does not accept is a row of the Checks list, `value-unread`
([checks.md](checks.md)); the level below is used.

## Drawn text reads its style

Every text that drawing or layout code puts on a page takes its height, weight, font and colour
from its text kind's style. No literal text height, style name or text-size constant remains in the
drawing crates outside the places that define styles and their data. Exempt by location: symbol
definitions (their glyph text is line art in symbol units), screen-only overlays (pixels),
user-imported title block items (their sizes are the user's data) and the style modules
themselves. `cargo xtask layers` enforces this at zero (`tools/xtask/src/drawn_text.rs`).
