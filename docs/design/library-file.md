# The library file

A library is what a project draws with, in a folder that anyone can read, write and share. **Nothing on this page is built yet.** It waits for the
[five questions](#12-questions-for-the-owner) at its end.

**The choices are in chapters 4, 5 and 12;** the rest is how it is done.

- A thing is known by its library and its key.
- A project has its own copy of what it uses, so a drawing never changes because a library did (for default values this waits for question 2).
- An update is asked for, shown first, taken in one step and undone in one.
- What is not known or not there is said. Nothing is put in its place in silence.

**In the code today**

| Subject | Today | Where |
| --- | --- | --- |
| Symbols | 170, drawn by code. A project embeds each one it uses, with its library, its number there and a hash of its content | `ecad-electrical/src/symbols/`; `Definition`, `Origin` in `ecad-model/src/document/doc/` |
| Values and tables | 445 default values, connector families, core colours, glands, supplies: 25 TOML files in the program | `defaults/` of three crates |
| Terminal types | 11, in code | `ecad-electrical/src/terminal_strips/terminal_blocks.rs` |
| Wire and cable types, title blocks | Records of the project or its standard, which don't say where they came from | `ecad-model/src/objects/styles.rs` |
| A house style | One **standard** in a project, copied from another project. Its place for a library is always empty | `Standard`, `StandardOrigin`, same file |
| Parts | Typed on each device | `PartLine` in `ecad-model/src/objects/parts.rs` |
| A newer version | Told and taken for the built-in symbols alone | `ecad-electrical/src/symbols/starter_update.rs` |

## 1. What is in the folder

Only `library.toml` must be there. A library of one cable is a library.

```
example.ecadlib/
  library.toml            the header
  defaults.toml           values that differ from the layer below
  symbols/                a place kept: see below
  terminal_types.csv      connector_families.toml   core_colours.toml
  cables.csv              wire_types.csv            wire_sizes.csv      glands.csv
  parts/*.csv             part_terminals/*.csv
  title_blocks/*.toml     reports/*.toml            snippets/*.toml
  images/                 logos and pictures, named by the files that use them
  README.md, LICENSE      for people; the program does not read them
```

| File | Holds | Filled by |
| --- | --- | --- |
| `library.toml` | Who and what ([header](#2-the-header)) | SYM-4 |
| `defaults.toml` | Default values, text styles, page types, frames, tag letters, checks on or off | SYM-37, SET-19, SET-20 |
| `symbols/` | Symbols, how each works, later their panel symbols | SYM-69, SYM-67, SYM-68, SYM-27 |
| `terminal_types.csv` | Levels, what is bridged, what breaks, which level is PE | SYM-37, TER-14 |
| `connector_families.toml`, `core_colours.toml`, `glands.csv` | As the program has them now | SYM-37 |
| `cables.csv`, `wire_types.csv`, `wire_sizes.csv` | Types; and one row for each size and colour of a wire | SYM-37, then SYM-43 |
| `parts/*.csv` | One row for each part: numbers, figures, its symbol | SYM-10, SYM-35, SYM-11, TER-51 |
| `part_terminals/*.csv` | One row for each terminal of a part: the point of the symbol and the PLC channel it is | SYM-35, SYM-12 |
| `title_blocks/`, `reports/`, `snippets/` | One file each | SYM-4, REP-31, SYM-13 |

**How one symbol is written is not settled here** (SYM-69, SYM-67, SYM-68). This page needs only four things of it: a key, connection points with
keys, the `replaces` of [chapter 4](#4-layers), and that a symbol is read by itself.

`defaults.toml` is written as the built-in values are now:

```toml
[values]
"symbol.coil.prefix" = "K"

[styles.text.tag]
height = 2.5
```

`terminal_types.csv`:

```csv
key,name,symbol,levels,bridged,breaks,pe_level
feed,Feed-through terminal,terminal_block,1,,no,
double,Two-level terminal,terminal_block2,"1,2",,no,
```

`parts/breakers.csv`. The kind of a part stands in its row, never in the name of the file:

```csv
manufacturer,manufacturer_part_no,description,device_type,symbol,poles,curve,rated_current (A),width (mm)
Example Works,EX-B106,"Circuit breaker, 1-pole, B 6 A",protection.mcb,standard:mcb1,1,B,6,17.5
Example Works,EX-B110,"Circuit breaker, 1-pole, B 10 A",protection.mcb,standard:mcb1,1,B,10,17.5
```

`part_terminals/relays.csv`:

```csv
manufacturer,manufacturer_part_no,terminal,point
Example Works,EX-R24,A1,A1
Example Works,EX-R24,A2,A2
```

The heads are the stored words of [Fields](../reference/fields.md).

## 2. The header

```toml
format = 1
id = "7d1e4c0a9b3f42d68a5507c1e2f3a4b5"
short = "example"
name = "Example Works"
kind = "parts"
version = "1.2"
made_by = "The example team"
language = "english"
licence = "CC0-1.0"

[source]
from = "Made up for the tests"
may_be_shared = "yes"

[uses]
connectors = "0c5b2f7e81d94a36b1f0a2c3d4e5f607"
```

| Field | What it is |
| --- | --- |
| `format` | How the folder is written. A higher number than the program knows is not opened, and that is said |
| `id` | What the library is known by. The app makes it. A copy made with **New from this** gets one of its own |
| `short` | The word by which its own files, and people, call it. Two libraries may have the same one |
| `kind` | `standard`: a style that a project is drawn in, and can stand on. `parts`: things to pick from, and no style |
| `version` | Numbers with dots, set by its maker. 1.10 comes after 1.9 |
| `stands_on` | For a `standard` only: the ID of the one below. Left out by the base |
| `licence`, `source` | In words. Whether a maker's data may be shared is settled by SYM-34; left blank, it is shown as not said |
| `uses` | The other libraries it names, each a word with an ID |

**A version is not trusted to say that nothing changed.** The content of each thing has a hash, worked out from what was read as `definition_hash`
does for symbols, so comments, spaces and order do not count. The hash says **whether** something differs, the version **which is newer**.

## 3. Names, and how things point at each other

| Thing | Known by |
| --- | --- |
| Symbol, type, title block, report | Its **key** in its library: `a-z`, `0-9` and `_`, up to 32 characters, as built-in styles have now |
| Part | Manufacturer and Manufacturer Part No, compared as the BOM does. No second key |
| Connection point, terminal | Its key in its symbol; its printed text on its part |

| Written | Means |
| --- | --- |
| `coil` | The one in this library, else in the one it stands on |
| `connectors:m12_plug` | The one in the library that `[uses]` calls `connectors` |
| `standard:coil` | The coil of the standard the project is drawn in: a maker's relay gets the ISO coil in one project and the US coil in another |

- **Each link is written once,** by the thing that needs the other: a part names its symbol. Which parts a symbol has is worked out.
- **In the project** a thing keeps the form it has now: the library's ID and a number. The number is worked out from the ID, the kind and the key,
  so nobody types one.
- **A terminal type names its symbol,** so a terminal whose symbol is redrawn in the project keeps its type (TER-42).
- **A key that changes** leaves its old one in `was = ["old_key"]`. Without it, it is another thing.
- **Names in other languages** stand beside the first, as a location's descriptions do now: `names = { german = "Spule" }`, and in a CSV a column
  `description.german`. One that is missing shows the library's own language.

**When the other is not there**

| Case | What happens |
| --- | --- |
| A part names a symbol that is not there | The part can be picked and bought. To place it, a person picks a symbol. The row says which one is missing |
| The library in `uses` is not on this computer | The same, with its word and ID. Everything else works |
| Two things have one key | Neither is offered; both places are named |
| Two libraries have the same part | Both are listed, each with its library. The person picks |
| A project's library is gone | Nothing changes in the drawing. Updates can't be looked for, and Libraries says so |

## 4. Layers

A project picks **one standard**. What that stands on, down to the base, comes with it: base, ISO, then a company's; or base, ISO, UK, then a
company's. Libraries of parts stand beside, and change nothing in it.

| What | How a layer changes it |
| --- | --- |
| A value | It gives one. The nearest wins: **base → standard → company → project → page → object** |
| A field of a style | The same, field by field. What it does not give comes from below |
| A symbol, type, title block or report | A whole one that says `replaces = "coil"`. It must have the points of the one it replaces; the checker names any that is missing |
| Something new | A key of its own, with no `replaces` |

- **The same key without `replaces`** is a mistake that the checker names. The lower one stays in use.
- **Where a value came from** is in **Settings ▸ Standard**, which already shows a value level by level: the levels get the names of the libraries.
  A symbol, type or part shows its library and version on its tile and in Properties.
- **It costs nothing to read.** The layers are joined once, when a project opens or its standard changes; after that a value is one look, as now.

## 5. What a project stores, and updates

| Stored | Today | With libraries |
| --- | --- | --- |
| The libraries it uses | Nothing | A list: ID, name, version when last taken, and which are the layers of its standard |
| Symbols it uses | A copy with its origin | The same |
| Types, title blocks and reports it uses | Copies without an origin | Copies with one |
| Parts it uses | Typed on each device | One copy of each, and the device names it. What is typed on the device stays, over it (SYM-10, SYM-35) |
| Default values | Only what the project or its standard sets; the rest is the program's | Those of its layers, once each ([question 2](#12-questions-for-the-owner)) |

**Only what is used is copied**, with what it points at. A project never needs the library to open, print or be edited.

**How it is told.** When a project is open, each copy's hash is held against the library on this computer, in the background. Nothing is fetched
from the internet.

| What is found | What Libraries says |
| --- | --- |
| Other content, higher version | `1.3 is there, this project has 1.2. 4 things differ` |
| Other content, same version | `Changed since this project took it. 1 thing differs` |
| Other content, lower version | `This computer has an older one.` Nothing is offered |

**How it is taken** (SYM-31)

1. **Look at the update** lists what changes: each symbol before and after, each value and figure old and new, what is new and what is gone.
2. Under each stand the devices it reaches, by tag and page, from the lists the project already keeps of who uses what. A value that reaches every
   page says that, and lists no devices.
3. **Update** takes all of it, in one step of undo.

| An update may change | It never changes |
| --- | --- |
| A symbol's drawing, and the places of its texts that nobody moved | Tags, wires, wire numbers, cables, terminal numbers, where things stand |
| The figures a part gives | What is typed on a device, a page or in the project |
| Types, title blocks, reports, default values | Things of the project's own, and copies that were edited in it |
| | What was issued: a revision shows what it showed |

- **A clash** is a copy whose update would lose a connection that is used. It keeps its older version, is listed first with its wire, and the rest
  goes in, as **Edit symbol** has it. The update of built-in symbols refuses the whole step today.
- **A thing the library no longer has** stays in the project, and is listed.
- **Placing something the project has already** uses the project's copy. Today the program's newer one goes in beside the older, and one drawing can
  show a symbol in two ways.
- **Two branches** that took different versions: the merge asks once for each library, not for each thing.

## 6. Writing back

**Save to library** and the Libraries tab write into files that people also write by hand.

| Way | Comments and order | Cost |
| --- | --- | --- |
| **A. Change only the fields that changed** (recommended) | Kept. A comment beside a line that goes, goes with it | The package `toml_edit`, in `Cargo.lock` already through others ([question 5](#12-questions-for-the-owner)) |
| B. Write the file anew, in a fixed order | Comments are lost, own order too. Only a field `note` stays | Least code. The first save changes the whole file, so its history in git is no use there |
| C. The app never changes a file, it only adds new ones | Kept | A correction needs a text editor. Old and new versions pile up |

- **A CSV** has no comments. Only the rows that changed are written anew, new ones go at the end, and a column `note` is there for people.
- **Words the program does not know** stay in the file.
- **If the file changed since it was read,** nothing is written. The app reads it again and shows both, so two people on one shared folder lose
  nothing.
- **The file is written beside the old one and then takes its place,** so a power cut leaves one whole.
- **The libraries in the program** can't be written to. **New from this** makes one that stands on it.

## 7. Sending one

| Way | For | Against |
| --- | --- | --- |
| A. The folder alone | Nothing to build | Mail and chat take no folders. People zip it anyway, and the app would not open that |
| **B. The same folder in a ZIP** (recommended) | Any computer opens it without ECADCraft. The package `zip` is in use already for Excel files | It is a copy, so it is unpacked before it can be edited |
| C. A packed format of our own | One file to double-click | A second format to write down and keep, and a black box |

**Send out…** writes `example-1.2.ecadlib.zip`. **Open** takes the folder or the ZIP, and unpacks a ZIP into the person's library folder. A ZIP with
a path that leads out of its folder, a link, or more than 256 MB unpacked is refused. In git and on a shared drive a library is always the folder.

## 8. Units

**In a CSV the unit stands in the head,** in brackets: `width (mm)`, `width (in)`, `rated_current (A)`, `size (AWG)`. A cell is then a bare number
with a decimal point. **In a TOML file** a bare number is in the unit its field has, as in the defaults now (millimetres for a length), and text
with a unit, `"24 V DC"`, is read as it says.

| Case | What happens |
| --- | --- |
| A known unit of the right kind | Changed to ECADCraft's own by one shared table, and shown in the project's. The tables of wire do it now (`lists/wire_types.rs`) |
| No unit, where the figure needs one | The column is not read: `parts/breakers.csv, column 8: rated_current has no unit. Write rated_current (A)` |
| A unit that is not known, or of another kind, `width (A)` | The column is not read, and the units it can have are named |
| A unit in a cell, `6 A`, under a head with one | Read when both are the same kind; the cell's counts |
| `1,234` in a cell | Not read, as it may be a thousand. It is named by row and column |
| Counts and words, such as poles or curve | No unit, and none asked for |

A column that is not read leaves its figures blank, and the rest of the row goes in. **The app writes commas and points on every computer.** A file
with semicolons is read as imported lists are; its decimal commas then count as points.

## 9. The checker

One checker, for the app, for an agent and for the libraries' own repository. It gives the file, the row or line, what is wrong and what to write.

| It refuses the library | It leaves one thing out, and says so | It gives a note |
| --- | --- | --- |
| No `library.toml`, or one that can't be read | A file that is not TOML or CSV: all that is in it | A blank licence or source |
| A higher `format` | A thing with no key, or a key used twice | A word it does not know |
| An `id` that another open library has | A value of the wrong kind or out of range: that value | A link to something that is not there |
| A layer that stands on itself, or on more than eight | A column whose unit is not known | A `replaces` that lacks a point |
| A path or link out of the folder | A picture that can't be read | The content changed and the version did not |
| Too large ([below](#10-how-it-stays-quick)) | | A unit, a symbol or a figure not given, **only when asked for** |

- **Blank is not wrong.** A part with a number alone is a good part.
- **A bad file never stops the others,** and never a project: that has its copies.
- **Only values stand in a library.** What a value may be, and its range, stay in the program, as they do now for the defaults. No file can widen
  them.

## 10. How it stays quick

**The sizes in this table are estimates, except the two marked measured. No time was measured, so none is given.**

| Library | Files | Size as text | How it was reached |
| --- | --- | --- | --- |
| ISO: 170 symbols (measured: number) | About 200 | 0.4 MB | 2 kB a symbol |
| ISO: defaults and tables | 25 now | 42 kB (measured) | The TOML files there are |
| A company's | 10 to 50 | Under 0.2 MB | It holds what differs |
| A maker's with 2,000 parts | 10 to 300 | 1 to 3 MB | 300 bytes a part, 40 a terminal, 20 terminals each |
| All that one person has open | Under 2,000 | Under 20 MB | Five to ten makers |

| When | What is read |
| --- | --- |
| The program starts | The header of each library that is on. ISO is in the program and reads no disk |
| A project opens | No library file. In the background, the hashes of what it uses are held against the cached list of the next row |
| Library, or a search, is first opened | A list of keys, names, words and hashes, kept in a cache on this computer. Only files whose size or time changed are read again. The cache can be deleted |
| A symbol is shown or placed | That symbol |
| A part is picked | Its row and its terminals, by the place the list keeps |

- **To look for an update** costs one comparison for each thing the project uses; to take it, what changed and the copies it reaches.
- **Limits** guard against harm and are no targets: 256 kB for a TOML file (as now), 32 MB and 200,000 rows for a CSV, 10,000 files, 256 MB in all.
  An imported list stops at 20,000 rows, too few for a maker's terminals.
- **A guard counts work, not time:** twice the parts may cost twice the reads, and an edit on a page reads no library.

## 11. The order of building

Each step works by itself. Two things come first: the symbols as files (SYM-69) and the crate `ecad-library` (TOOL-69), or the reader is written in
one place and moved to another ([why](electrical-modules.md#what-becomes-a-crate)).

| # | Step | What works then | Rows |
| --- | --- | --- | --- |
| 1 | The header, the reader of both kinds of file, units, the checker, and a made-up library to test with | A folder can be checked, by a command | SYM-4 |
| 2 | The values and tables the program has as TOML, and the 11 terminal types, become files of the base and of ISO | The app looks the same, to the last line; the format is proven on real data | SYM-37, in part |
| 3 | What a project stores: its libraries, its layers, an origin on every copy. Record version 21, once | A project says where each thing came from | SYM-4, TER-14, TER-42 |
| 4 | **Library ▸ Libraries:** open, turn on and off, place from one | Someone else's library can be used | SYM-31, in part |
| 5 | Layers: a standard is picked by name. Tested with a made-up second one | A house style works from a folder | SYM-5 |
| 6 | The update: told, shown, taken | A correction reaches a project | SYM-31, in part |
| 7 | Make one, save to it, send it out | A person's own things serve every project | SYM-31 |
| 8 | Title blocks, then reports and snippets | The rest of what a project starts from | SYM-4, SET-20, SYM-13, REP-31 |

After these: parts and their terminals (0.5.1), then the US and company libraries (0.5.2), then the makers' (0.6.0). Each fills files that are read
by then. Step 3 stores the whole list of layers although only the base and ISO are there, so that step 5 stores nothing new. Parts are stored from
0.5.1 on, which is outside version 21.

## 12. Questions for the owner

**1. What is in the neutral base, and where is it kept?** The layers start with a neutral base, but only ISO is said to stay in this repository.
Nothing says what is in the base.

| Option | Cost |
| --- | --- |
| **A. A small library of values only, beside ISO in this repository** (recommended). Every symbol is whole in ISO, and whole in US, under the same key | How a coil works is written twice, once for each standard. A check holds the two to the same keys and points |
| B. The base has each symbol's points and how it works; ISO and US add the drawing | Written once, but a symbol is read from two files, and the way a symbol is written, now being settled, has to allow it |
| C. No base: US stands on ISO | Least to make. A US drawing takes an ISO symbol wherever US has none |

With A a symbol stays readable in one file, and the work on how a symbol is written can go on.

**2. Does a project keep the default values it was made with?** Today a value that nobody set follows the program: a new version can change how an
old drawing prints.

| Option | Cost |
| --- | --- |
| **A. The project keeps a copy of its layers' values, once** (recommended) | An estimated 5 to 15 kB for each project. A better default reaches an old project only by **Update**. The rule in [Defaults](defaults.md#what-a-saved-project-means) changes |
| B. It keeps the library's name and version, and the program knows every old version | Smallest file. The program carries all old versions, and a company's is not in it |
| C. As today | Nothing to build. Drawings go on changing by themselves, unlike symbols, which wait to be asked |

A treats values as symbols are treated. It also does most of FIL-8, planned for 0.6.0.

**3. Can the company's style be changed inside a project?** Today a project's standard is edited in the project itself.

| Option | Cost |
| --- | --- |
| **A. No: a project's copy of a library is only read** (recommended). A change is made for this project, or in the library with **Save to library** | **Make a standard…** makes a library instead, and **Promote to standard** becomes **Save to library** |
| B. Yes, as now | At each update someone has to say, value by value, whose change stays. Two projects on "the same" style differ and nobody sees it |

**4. Is a library sent as a ZIP of its folder?** A library is a folder, and mail and chat take only files. The options and what each costs are in
[chapter 7](#7-sending-one). Recommended: **B, a ZIP that the app writes and opens.** Any computer can open it, and there is no second format to
keep.

**5. May the app use the package `toml_edit`, to keep people's comments?** Comments are where people write why a value is what it is. A new package
needs a yes; this one is MIT or Apache-2.0. The options and what each costs are in [chapter 6](#6-writing-back). Recommended: **A, yes.** A file
that loses its comments at the first save is not one that people will write by hand.
