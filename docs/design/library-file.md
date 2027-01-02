# The library file

A library is what a project draws with: symbols, types, values and parts, in one file, `us.ecadlib`. **Built so far:** the symbols of ISO as text,
the reader and checker of a source folder, and the file with **Build** and **Write out as text**, [as commands](../agents/libraries.md). Every built-in
symbol, terminal type and default value comes out of such a file, [inside the program](#6-iso-in-the-program).

- **One file,** on the same container as a project file. In git a library is a folder of text that the file is built from, and the app writes any
  library out as that text again.
- **It holds things and values, never program code.** "Volt drop limit 4 %" is in a library; how volt drop is worked out is in the program. So a
  library from a stranger can't run anything.
- **ISO is a library like any other.** It is inside the program as a file, opened by the same code, with the same checker, screens and update. It is
  the test and the reference: what ISO can't say in a library, no library can.
- **A project has its own copy of what it uses,** so a drawing never changes because a library did. A newer one is told, shown first, taken in one
  step and undone in one.

| Look for | Chapter |
| --- | --- |
| What a library holds, and turning a part of it off | [1](#1-the-groups), [2](#2-on-and-off) |
| The file and its text | [3](#3-the-file), [4](#4-the-source-folder), [5](#5-text-to-file-and-back) |
| ISO inside the program | [6](#6-iso-in-the-program) |
| Names, layers, updates | [7](#7-the-header-and-names), [8](#8-layers), [9](#9-what-a-project-stores-and-updates) |
| What still has to leave the code | [12](#12-what-still-has-to-leave-the-code) |
| The order of building, and who decides what is offered | [13](#13-the-order-of-building), [14](#14-who-decides-what-a-library-offers) |

## 1. The groups

Every group is optional in every library. A company's library can hold all of them, a maker's one, and each holds only what differs from what it
stands on.

| Group | Holds |
| --- | --- |
| **Symbols** | Drawing, points, texts, how each works, its front on a panel, its variants |
| **Tags and numbering** | Tag letters, digits, separators, wire numbers |
| **Electrical rules** | Supplies, the potentials a project starts with, current tables, volt drop limits, diversity, checks on or off |
| **Wires and cables** | Types, sizes, colours, core colours, glands |
| **Terminals and connectors** | Types, accessories of a strip, connector families |
| **PLC** | Slot wiring, colours, addresses, later the cards |
| **Pages** | Sizes, grids, borders, title blocks, the cover, page types |
| **Text and lines** | Text styles, line weights and types, print styles |
| **Panel** | Rails, trunking, enclosure sizes, heat transfer |
| **Reports** | Lists with their columns, order and filter; which of them a release writes |
| **Parts** | Numbers, figures, terminals, pictures, data sheets |
| **Saved circuits** | Pieces of circuit to place again |
| **Company** | Logo, required fields, names of fields, revision columns |

**A starter project is not in a library.** It is a `.ecadproj` that **New project** offers from a folder of the person or the company, and like any
project it names the libraries that its copies came from.

## 2. On and off

**Library ▸ Libraries** lists each library with the groups it holds. That list is worked out from its contents, never typed. Two different things can
be switched, so there are two switches, each in one place:

| Switch | Belongs to | What it does | Groups |
| --- | --- | --- | --- |
| **Offered** | The person's computer | What stands in the lists to pick from. It never changes a drawing | All that hold things to pick: symbols, wires and cables, terminals and connectors, PLC, pages, panel, reports, parts, saved circuits; the supplies |
| **In this project** | The project, for the layers of its standard | Whose values and replaced things count. Shown first as an update is, one step of undo, the same for everybody who opens it | All but parts and saved circuits |

- **All groups are on** when a library is opened or a standard is picked. ISO's can be turned off too. The base can't, as it gives the last answer.
- **What a project uses already stays,** from its own copy, whichever switch goes off, and an update of it is still told. Values are not things that
  are used one by one: turned off **In this project**, they give way to the layer below, which is what is shown before.
- **A part whose symbol is off.** A part may name several symbols in order, `"breaker1,standard:mcb1"`, and the first that is there and on is taken.
  With none left the part can still be picked and bought; to place it, a person picks a symbol, and the row says which group is off. So a maker's
  parts can be on and its symbols off, and its breakers are drawn as the project's standard has them.
- **The header has no `kind`.** A library that says what it stands on can be picked as a standard. One that does not is only picked from; if it has
  values that could never count, the checker notes it.

## 3. The file

One redb database, as a project file is, with other tables. `meta.format` is `"ecad-library"`, so neither is taken for the other.

| Table | Key | Value |
| --- | --- | --- |
| `meta` | Name | JSON: `format`, versions of the container and the records, codec, the [header](#7-the-header-and-names), the build that wrote it |
| `list` | Kind and key: `symbol/coil`, `part/example works/ex-b106` | The hash of the whole thing with its key, then what a list shows and a search reads, in the compact form |
| `things` | The same | The rest of it, in the compact form; no row for a thing that has said all in `list` |
| `values` | Registry key: `symbol.coil.prefix`; a field of a style as `styles.text.tag.height` | Its hash and the value |
| `assets` | SHA-256 of the bytes | Pictures and data sheets, as in a project |

- **One symbol or one part is read alone:** its row in `list`, its row in `things`, and a picture only when it is shown. Nothing stands in both rows.
- **A list or a search** reads `list` and no drawing.
- **A thing is kept as its text says it,** word by word and each figure with its unit. It is read by the reader of a source folder, so there is one
  reader and one list of words.

| Thing | In `list` | In `things` |
| --- | --- | --- |
| `symbol/<key>` | Every word that says what it is: name, words, group, tag letter, number, version, how it joins, its contacts | Its points, drawing, texts, device and how it works |
| `terminal_type/<key>` | All of it | |
| `part/<manufacturer>/<number>`, in lower case, and the description where there is no manufacturer | Manufacturer, number, description, kind of device, symbols | Its figures, ratings and how it is sold, **with its terminals**: so its hash covers them |
| `part_terminals/<manufacturer>/<number>` | Whose they are | Terminals of a part that is not in this library |
| `file/<path>` | | A file that is kept as it was written (cables, reports, title blocks), whole and as it was read |
| `picture/<path>` | Its media type, size and the hash of its bytes | |

**A tag letter stands with its symbol,** not in `values`. What registry key it has follows from the numbers of ISO, which another library's symbol
doesn't have.

| Piece | Shared? |
| --- | --- |
| `ecad-store`: opening, transactions, the guard against damaged pages, the writer lock, making a file whole and replacing one | Shared, with one small backend for bytes that are in the program |
| `ecad-file`: the compact form, canonical form and content hash, compression, how an asset is stored, `meta`, telling a project from a library, refusing an unknown version | Shared (`ecad_file::container`) |
| `ecad-file`: steps, chain, branches, snapshots, undo stacks, the recovery journal, `Binding` | Not used |
| Tables, records and checker of a library | In `ecad-library` |

**Does a library need the history of a project?**

| Option | For | Cost |
| --- | --- | --- |
| **A. No history: only the things as they are now** (recommended) | Smallest file, a few tables. Git keeps the history of a source folder, each project the versions it uses | A mistake is taken back from a copy, not by undo |
| B. The whole of a project file: steps, chain, branches, snapshots | Undo and "who changed this" for each thing | An op and an undo for each kind of thing in 13 groups; a file that only grows; two histories where the library is in git too |
| C. A plain list of saves: when, who, which keys | Answers "who" | One more table, no undo. Can be added to A later |

With A a **Save to library** makes the file anew beside itself, checks it and puts it in its place, so a power cut leaves the old file or the new one and no journal
is needed. Not built: the first save of a day puts a copy of the library beside the daily copies of projects.

**Never a black box.** The inspector opens an `.ecadlib` as it does a project: tables, sizes, each row **Raw** and **Readable**. Anyone else has
**Write out as text**, with nothing but the app.

**Two people, one shared drive**

| What | How |
| --- | --- |
| Reading | From a copy on each computer, made anew when the file has changed. No one holds the shared file open, and a drive that goes away stops nobody |
| Saving | The writer lock is held for that one save, not for the session |
| Both save, different things | Both go in |
| Both save the same thing | The second is told that it has changed since it was read, sees both, and nothing is written until a choice is made |
| No right to write there | It is read, and **Save to library** says why it is off |

The lock on a network drive is the one that projects use. That it holds for a library between two Windows computers has to be tried.

## 4. The source folder

Only `library.toml` must be there. A library of one cable is a library.

```
example/
  library.toml            the header
  defaults.toml           values, styles and page types that differ from below
  symbols/<group>/<key>.toml
  terminal_types.csv      connector_families.csv    supplies.csv        potentials.csv
  conductor_colours.csv   core_schemes.csv          wire_sizes.csv      channel_points.csv
  papers.csv
  cables.csv              wire_types.csv            glands.csv
  parts/*.csv             part_terminals/*.csv
  title_blocks/*.toml     reports/*.toml            snippets/*.toml
  images/                 pictures and data sheets, named by the files that use them
  README.md, LICENSE      for people; not read
```

The names `rails` and `trunking` are kept for what may come of them; a file so named is not read, and the checker notes it. Of
`glands.csv` and `snippets/` only the form is checked, and that is noted too. A report and a title block are read by their words, and kept in the file as
they were written. A project's copy of a layer has the title blocks of that layer. A picture is PNG or JPEG and a data sheet PDF, known by
its first bytes. Text is UTF-8. How a symbol is written is
in [Libraries](../../library/README.md). `defaults.toml` is as the built-in values are now:

```toml
[values]
"symbol.coil.prefix" = "K"

[styles.text.tag]
height = 2.5
```

`terminal_types.csv`, `parts/breakers.csv` and `part_terminals/relays.csv`, with the stored words of [Fields](../reference/fields.md) as heads:

```csv
key,name,short_name,code,symbol,levels,decks,bridged,breaks,pe_level,order
double,Two-level terminal,two-level,x2,terminal_block2,"1,2",,,no,,3
```

```csv
manufacturer,manufacturer_part_no,description,device_type,symbol,poles,curve,rated_current (A),width (mm)
Example Works,EX-B106,"Circuit breaker, 1-pole, B 6 A",protection.mcb,"breaker1,standard:mcb1",1p,B,6,17.5
```

```csv
manufacturer,manufacturer_part_no,terminal,point
Example Works,EX-R24,A1,A1
```

`front` is where a terminal is on the front of its part: the edge, the row inwards from it and the place along it, `top 1 3`. `comes_with` is what is bought
with a part each time and `accessories` what fits it, each by its number and, when there is more than one, `2 x EX-L1`. What a project keeps of a part is its own copy.

`levels` are the names of one deck, and `decks` says how many times they stand. Level 2 of `terminal_block2` alone is drawn by the symbol `terminal_block2.2`.
`code` is what a count of terminals names the type by (`2x2`), blank for the one that a bare number means. `order` is its place in a list.

**The lists** are the eight tables of the first two lines. Each row has a key, and its place in `order` where a list shows it. They are read, checked,
built and written out by one piece of code, so a ninth needs its columns and no more. A cell with several values has commas between them, and `;`
between two lists: `"BN,BU,GN/YE;BN,BK,GY,GN/YE"` are the cores of a cable of 3 and of one of 4. A potential and a wire size are known by their names,
`L1` and `2.5`.

**Units.** In a CSV the unit stands in the head, `width (mm)`, `size (AWG)`, and a cell is a bare number with a decimal point. In TOML a bare number is
in the unit its field has, and `"24 V DC"` is read as it says.

| Case | What happens |
| --- | --- |
| A known unit of the right kind | Kept as written, `0.5 in`, and changed by one shared table when it is used, so writing it out gives the same number |
| No unit, one not known, or one of another kind, `width (A)` | The column is not read, and the message says what to write |
| A rating with AC or DC in it, `rated_voltage (V)` | The cell says which, `24 V DC`, or the head does, `rated_voltage (V AC)` |
| A unit in a cell, `6 A`, under a head with one | Read when both are of one kind; the cell's counts |
| `1,234` in a cell | Not read, as it may be a thousand. Named by row and column |
| Counts and words, such as poles or curve | No unit, and none asked for |

A column that is not read leaves its figures blank, and the rest of the row goes in. A file with semicolons is read as imported lists are, with decimal
commas.

## 5. Text to file and back

Two commands, in the app, for an agent and for a repository's own checks: **Build** (folder to file) and **Write out as text** (file to folder).
Build runs the [checker](#10-the-checker) first.

| Way | What is the same | Held by |
| --- | --- | --- |
| File → text → file | Every thing, value and picture, by its hash. The bytes of the two files may differ | A test for the base, ISO and the made-up library, thing by thing |
| Text → file → text | The text, line for line, comments and blank lines apart, for a folder in the app's own order. A file with no agreed fields yet is the same to the byte | The same test compares the folders. It names the first line that differs |

- **The app has one order** of files, fields and rows: a symbol in the folder of its group, parts in one CSV for each kind of device
  (`parts/protection_mcb.csv`, and `parts/other.csv` where none is given) with their terminals in one of the same name, rows by manufacturer and number.
  A head has the unit of its first cell, and a cell in another says its own. A number has no idle noughts: `5.0` is written `5`. A folder written in another order gives the same library, and is in the app's order once it has been written out.
- **A tag letter** is written in its symbol's file when the library has the symbol, and in `defaults.toml` when it only changes one from below.
- **Comments live in the source folder.** The file doesn't have them, so **Write out** only writes to a new or an empty folder and never over one, and
  says that the text has none. A reason that should travel goes in the field `note`, where the kind of thing has one: a symbol has none yet.
- **Build replaces** a library file only when it has the same ID. The new one is read back whole before it takes the name.
- **Who leads.** For a library kept in git, the folder: edit it and build. For any other, the file.
- **A word the program doesn't know** is a note at Build and does not go into the file. In a symbol it leaves the symbol out ([chapter 10](#10-the-checker)).

**Sending one** is sending the file. **Send out…** writes a tidy copy, `example-1.2.ecadlib`.

## 6. ISO in the program

| Question | Answer |
| --- | --- |
| From what | `library/iso`: every symbol whole (US has them whole again), the terminal types, the supplies, the potentials, and the values that only a standard can say. `library/base`, which it stands on: the other lists and the values that every standard shares |
| When, by what | While the program is built. The build script of a small crate, `ecad-iso`, calls the reader, the checker and the Build of `ecad-library`, as `--build-library` does, and the crate puts the file inside the program. Anything found in the folders stops the build, and is named with its file and line. What a value may be is known above that crate, so a test of `ecad-drawing-style` checks the values: done in a build, it would compile `ecad-electrical` twice. |
| Why a crate of its own | A build script can't use the crate it belongs to. The cost: a build compiles four Core crates a second time, for the script |
| Not chosen | Files built by hand and kept in git: a binary in every change, and it can be out of step. Built at first start: slower for everyone |
| How it is opened | As any library, over its bytes and for reading only. **New from this** makes a library that stands on it |

**How redb reads it.** `Builder::open_read_only_with_backend` takes any `StorageBackend`, and `ecad-store` has one over `&'static [u8]`
(`Database::from_fixed`), which gives its length and copies a range.

- Opening reads the header and the table of free pages; after that only the pages asked for are copied. The whole file is not.
- redb's own `InMemoryBackend` would copy the whole file. `ecad-store` opens its databases in the mode with byte locks, so our backend answers those
  calls with yes, as its `MemoryBackend` does.
- A database that was not closed cleanly is refused, not repaired, so Build closes the file and opens it once as the program will.
- Build compacts the file: ISO takes 205 kB, as much as its text, and the base 86 kB, as redb gives each table a page of its own at least.

**What is read, and when**

| When | What |
| --- | --- |
| The program starts | The default values of both, and nothing of a symbol unless the first picture shows one |
| A list, a search or a tag letter is first wanted | The file is opened and `list` is read once, for all three. It is kept |
| A symbol is first wanted | Its two rows. Its definition is hashed and kept |

The values of both libraries are read at once when the first is wanted, written as the text of `defaults.toml`, and read by the one reader of such a file. Each
value is kept after its first read. The tag letters, and the names of levels and descriptions of terminal types, join them as more values, which are made when
one of those is first asked for.

**Eight values and two lists are read from the text of the source folders instead,** which is put in the program for that: those that `ecad-model` computes with
itself (tags, wire numbers, the codes of colours, the sheet, page numbers and references; the conductor colours and the potentials). It stands below the crate
that reads libraries. What a cell of the two lists may be is said there once, for both readers, and tests hold them to the library files. They come from the project's own copy with [step 5](#13-the-order-of-building).

**Measured** with a release build, 40 readings each (24 for the start), by turns with the same program on a table compiled into it, while other work
kept the computer busy:

| | From the file: median, worst | From a compiled table: median, worst |
| --- | --- | --- |
| Start to the first picture, no project | 721 ms, 783 ms | 710 ms, 802 ms |
| Start to the first picture, with the demo | 1,084 ms, 4,458 ms | 1,085 ms, 2,274 ms |
| First list of the symbols | 4.2 ms, 5.0 ms | 0.03 ms, 0.05 ms |
| First symbol placed, the list read already | 19.4 ms, 22.4 ms | 18.6 ms, 20.3 ms |
| First symbol placed, with the list | 23.6 ms, 26.8 ms | 18.6 ms, 20.4 ms |
| Another symbol placed for the first time | 1.2 to 1.7 ms, 5.0 ms | 1.0 to 1.5 ms, 8.2 ms |
| The same symbol placed again | 0.8 ms, 2.4 ms | 0.7 ms, 5.5 ms |

- These are of the symbols alone, before the values and the terminal types came from the files. With those, 30 readings by turns with the program before them,
  the computer busy: a new project 5.6 ms (worst 7.7) where it took 3.6 (4.6), the first list of the symbols 1.6 ms (4.3) where it took 2.7 (6.7), and the
  first symbol placed, with the list, 17.3 ms (21.2) where it took 18.0 (21.4). A page opens as it did, in 3.1 ms.
- A start with no project reads no symbol, so what differs there is the computer. One with a project lists the symbols and reads the
  drawings of some: about 20 while the demo opens. Now and then a project took seconds to open, with either program; why is not known.
- A list that is read again and again takes 1.4 ms; the first one in a program takes longer, as nothing is in the processor's memory yet.

**A library that does not read** is a failed test, never a panic: the program then has a row for each symbol with its key for a name, and says that it
can't be prepared when it is placed. `StarterKey`, the list of 170 keys that 55 source files name, is held to the library by a test. It goes with the last
use of that list.

## 7. The header and names

```toml
format = 1
id = "7d1e4c0a9b3f42d68a5507c1e2f3a4b5"
short = "example"
name = "Example Works"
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
| `format` | How it is written. A higher number than the program knows is not opened, and that is said |
| `id` | What the library is known by. The app makes it. **New from this** gives a new one |
| `short` | The word its own files, and people, call it by. Two libraries may have the same one |
| `version` | Numbers with dots, set by its maker. 1.10 comes after 1.9 |
| `stands_on` | The ID of the library below. With it the library can be a standard; the base and a library only to pick from have none |
| `licence`, `source` | In words. Left blank, they are shown as not said (SYM-34) |
| `language` | What its texts are in: a language of the program, English when left out |
| `uses` | The other libraries it names, each a word with an ID. The word can't be `standard`, which means the project's own |

**A version is not trusted to say that nothing changed.** The hash of each thing says whether it differs, the version which is newer.

| Thing | Known by |
| --- | --- |
| Symbol, type, title block, report, saved circuit | Its **key** in its library: `a-z`, `0-9`, `_` and `.`, up to 32 characters. A symbol also has a `number` in its file, its own for good |
| Part | Manufacturer and Manufacturer Part No, compared as the BOM does |
| Connection point, terminal | Its key in its symbol; its printed text on its part |

| Written | Means |
| --- | --- |
| `coil` | The one in this library, else in the one it stands on |
| `connectors:m12_plug` | The one in the library that `[uses]` calls `connectors` |
| `standard:coil` | The coil of the project's standard: a maker's relay gets the ISO coil in one project and the US coil in another |

- **Each link is written once,** by the thing that needs the other: a part names its symbol. The way back is worked out.
- **A terminal type names its symbol,** so a terminal whose symbol is redrawn in the project keeps its type (TER-42).
- **A key that changes** leaves its old one in `was = ["old_key"]`. Without it, it is another thing.
- **Names in other languages** stand beside the first: `names = { german = "Spule" }`, or a column `description.german`.

| When the other is not there | What happens |
| --- | --- |
| A part's symbol, or the library in `uses` | The part can be picked and bought. To place it, a person picks a symbol. What is missing is named |
| Two things have one key | Neither is offered; both places are named |
| Two libraries have the same part | Both are listed, each with its library |
| A project's library is gone | Nothing changes in the drawing. Updates can't be looked for, and Libraries says so |

## 8. Layers

A project picks **one standard**. What that stands on comes with it: base, ISO, then a company's; or base, US, then a company's. Any other library
stands beside, and is only picked from.

| What | How a layer changes it |
| --- | --- |
| A value, or a field of a style | It gives one. The nearest wins: **base → standard → company → project → page → object** |
| A symbol, type, title block or report | A whole one that says `replaces = "coil"`. It must have the points of the one it replaces |
| Something new | A key of its own, with no `replaces` |

- **A standard with a symbol of its own for a built-in key** (a second standard's `coil`) draws that one, where it is the same thing: a contact for a
  contact, a terminal for a terminal. The program knows it by its key from then on, and its points by theirs, never by their place. It is copied with that key.
- **Only a device or a part of one may replace a symbol under another key.** What is numbered and joined by what it is (contacts, terminals, channels, halves)
  has the key of the program.
- **The project notes which symbols replace which,** and copies a symbol when it is first placed.
- **The same key without `replaces`** is a mistake that the checker names. The lower one stays in use.
- **Where a value came from** is in **Settings ▸ Standard**, level by level, with the names of the libraries. A symbol, type or part shows its
  library and version on its tile and in Properties.
- **A standard that stands on the base owes ISO nothing.** What just ISO says, its values, potentials, supplies, tag letters and symbols, is read only
  in a project whose standard is ISO or stands on it. So such a standard gives each value that the base does not have itself: the paper, the date
  format, the limits of volt drop, the sizes of glands and the rest. The [checker](#10-the-checker) lists each one that is missing by its key, no
  file is made of a standard that lacks one, and one that is opened all the same can't be picked as a standard, nor can one that stands on it.
  Its symbols and parts can still be picked.
- **ISO is then a library beside the standard.** Its symbols are offered once a person turns them on, and a symbol that the standard does not have
  is named, not drawn from ISO. One that was turned on and placed has its own tag letter, as a symbol of any library.
- **One question gives the symbol for a key** (`ecad_electrical::symbols::drawn`): the project's own copy, else its standard's, else the one of the layer
  below, else none, which is said by name. What the program places by itself asks it too: terminals, PLC slots and channels, connector halves and pins,
  reference arrows, cable marks, and the contacts of a device. Guard G17 of `cargo xtask layers` refuses a way round it.
- **A standard's symbol that was not placed yet is read from the library on this computer,** and is copied into the project in the step that places it.
- **Terminal types are the program's** with any standard, drawn with the standard's symbols. So are the signs in a contact table
  and the mark over a cable with more than two cores, which are in no library.
- **It costs nothing to read.** The layers are joined once, when a project opens or its standard changes.

## 9. What a project stores, and updates

| Stored | Today | With libraries |
| --- | --- | --- |
| The libraries it uses | ID, name, short name, version when last taken; what each stands on, which one is the standard, and which groups of each are off. A new project has ISO and its base | The same, and those it only picks from |
| Symbols it uses | A copy with its origin | The same |
| Terminal types it uses, and the ready-made reports it changed | Copies with an origin: library, key, and hash as taken. **Edited in the project** is worked out from the hash, never stored | The same |
| The other types and the title blocks it uses | Copies without an origin, as no library ships one yet | Copies with one |
| Parts it uses | Typed on each device | One copy of each. What is typed on the device stays, over it (SYM-10, SYM-35) |
| Default values | A copy of those of its layers, once: 16 kB of the file (about 7 in the first step and 9 in the first snapshot), 48 kB as JSON. The drawing is read by it | The same |

**A drawing is read by the copy,** the nearest layer first, and a group that is off is passed over. The program's own value is used for a key that no
copy has: one that came later, or one whose group is off in every layer that says it. Where the standard does not stand on ISO that is the base's value
alone. One that the base does not have either stays as the standard says it, also with its group off, as nothing below could answer. [Defaults](defaults.md) says how the code asks.

**A terminal type** is copied when a strip first names it, in the same step, and its copy goes with the last strip that does, unless it was edited in
the project. Its ID is made from the library's and the type's key, so two branches that take one type have one copy. What a strip does with a type
(its levels, bridges, symbol, ratings and wire sizes) is read from that copy, so a type of another library or of the project's own works as one of
ISO does. The list of types to pick from is the types of the program and those the project has.

**What is read, and what is only offered.** The project has a copy of what its drawing is read by. Nothing else of a library goes in.

| Thing | Once it is picked | In the project's copy |
| --- | --- | --- |
| Terminal types | Read: levels, bridges, symbol | Yes, each one that is used |
| Connector families | Read: pin names, the earth pin, the widest count, the coding | Not yet: they are read from the program (TER-52) |
| Supplies | Only offered: its voltages are written on the supply | No |
| Wire sizes | Only offered: the size is written on the wire | No |

**The copy is only read.** A change is made for this project, on top of it, or put in the library with **Save to library**. Values are not
saved by it: a house style is changed in the project, in the company's layer. The values change by
**Update** alone, so a new version of the program changes no old drawing. A project never needs a library to open, print or be edited.

When a project is open, the hash of each copy is held against the libraries on this computer, in the background. Nothing is fetched from the internet.

| What is found | What Libraries says |
| --- | --- |
| Other content, higher version | `1.3 is there, this project has 1.2. 4 things differ` |
| Other content, same version | `Changed since this project took it. 1 thing differs` |
| Other content, lower version | `This computer has an older one.` Nothing is offered |

**Look at the update** lists each symbol before and after, each value old and new, what is new and what is gone, and the devices reached, by tag and page.
**Update** takes all of it in one step of undo (SYM-31).

| An update may change | It never changes |
| --- | --- |
| A symbol's drawing, and the places of its texts that nobody moved | Tags, wires, wire numbers, cables, terminal numbers, where things stand |
| Figures of a part, types, title blocks, reports, values | What was typed in the project, things of its own, copies edited in it, what was issued |

- **A clash** is a copy whose update would lose a connection that is used. It keeps its older version, is listed first with its wire, and the rest
  goes in.
- **A thing the library no longer has** stays in the project, and is listed.
- **Placing something the project has already** uses the project's copy, so one drawing never shows a symbol in two ways.
- **Two branches** that changed one library differently: the merge asks once for it, names both versions and says what differs, with nothing picked.

**Save to library** puts a project's symbol, title block, type or part into a library of the person or the company.

- The thing goes in, and everything else of the file stays word by word. A file with something in it that can't be read is not written to.
- It shows what stands there now when the key is there already, and replaces it only when told to. One that is replaced keeps its number, which is what
  projects know it by.
- Only a library that somebody said is theirs is written to, and one made here is. This computer keeps that, not the file. The base, ISO and installed
  ones never are.
- Each save gives the library its next version, or a higher one that is typed: a file is never changed under the same version from here.

## 10. The checker

One checker, for Build, for opening a file, for an agent and for the other libraries' repository. It works on the contents, so it doesn't know whether they
came from text or from a file. It names the file and row, or the thing, what is wrong and what to write. For a library file these are the places in its text, as **Write out** gives it.

| It refuses the library | It leaves one thing out, and says so | It gives a note |
| --- | --- | --- |
| No header, or one that can't be read | A file that is not TOML or CSV | A blank licence or source |
| A higher `format` | A thing with no key, or a key used twice | A word it does not know, but for a symbol: that is left out, as it could be drawn wrong |
| An `id` that another open library has | A value of the wrong kind or out of range | A link to something that is not there |
| A layer that stands on itself, or on more than eight | A column whose unit is not known | A `replaces` that lacks a point |
| A name that leads out of the folder, and any link | A picture that can't be read | The content changed and the version did not (needs the earlier copy, so not built yet) |
| A file that can't be opened, or a library too large | A thing in a damaged file, named by its key. One file of a folder over its limit, or not UTF-8 | Values of a library that is no layer. A terminal type with other levels than its symbol draws |
| | A row with more cells than the head | A unit, a symbol or a figure not given, **only when asked for** |

- **A standard that stands on the base and lacks a value** is a fault of its own kind, one for each key: it can be opened and picked from, but it can't be
  a standard, and **Build** makes no file of it.
- **Blank is not wrong.** A part with a number alone is a good part.
- **A bad library never stops the others,** and never a project: that has its copies.
- **What a value may be,** its kind and range, stays in the program. No library can widen it.

## 11. How it stays quick

| Library | Size as text | How it was reached |
| --- | --- | --- |
| ISO: 267 symbols | 309 kB | Measured |
| The base: 253 values, the styles and five lists | 19 kB | Measured |
| A company's | Under 0.2 MB, without pictures | Estimate: it holds what differs |
| A maker's with 2,000 parts | 1 to 3 MB, without pictures | Estimate: 300 bytes a part, 40 a terminal, 20 terminals each |

Any other library is read as ISO is ([chapter 6](#6-iso-in-the-program)): its header when the program starts, `list` when a list or a search is first
opened, a thing's own rows when it is placed or picked. Opening a project reads no library; the hashes are looked up in the background.

- **Limits** guard against harm and are no targets: 256 kB for a TOML file, 32 MB and 200,000 rows for a CSV, 10,000 files in a folder, 256 MB for a
  folder or a file.
- **A guard counts work, not time:** twice the parts may cost twice the reads, and an edit on a page reads no library.

## 12. What still has to leave the code

A list to look things up in: each kind of thing the program has built in, or will have, and the roadmap row that
moves it. **Code** is Rust. What is in a library file has left.

| What | How many | Where now | Row |
| --- | --- | --- | --- |
| **Symbols** | | | |
| Symbols with their points, texts and how they work | 267 | the library file of `ecad-iso`, from `library/iso/symbols/` | SYM-37 |
| The list of their keys | 267 | code: `StarterKey`, `ecad-electrical/src/symbols/mod.rs` | SYM-37 |
| Grid of the symbol builder | 1 value | the library file of the base: `library/base/defaults.toml` | SYM-37, SYM-8 |
| Symbols told their number of ways | 31 | the library file of `ecad-iso` | SYM-67 |
| Fronts, variants | 0 | not there yet | SYM-27, SYM-60 |
| **Tags and numbering** | | | |
| Tag letters of symbols | 255 values | the library file of `ecad-iso`: the word `letter` of a symbol | SYM-37 |
| Tag letters of cables and busbars | 2 values | the library file of ISO: `library/iso/defaults.toml` | SYM-37 |
| Tags, wire numbers, page numbers, how a reference is written | 8 values | the library files: the base, and ISO for the dash, the codes of colours, the sheet and the references | SYM-37 |
| **Electrical rules** | | | |
| Usual supplies, and those offered for a simulation | 9 and 3, in 10 rows | the library file of ISO: `library/iso/supplies.csv` | SYM-37 |
| The potentials of a new project, and the names read as a phase, a neutral or an earth | 8 and 8, in 10 rows | ISO: `library/iso/potentials.csv`, one list for both, read from the text by `ecad-model` | SYM-37 |
| Volt drop limits, temperatures, how a wire is rated, fields shown for each kind of device | 22 values | the library files: the base, and ISO for the limits and the installation method | SYM-37 |
| Current and factor tables | 0 | not there yet. Brought in by a person: `styles/ratingtable.rs` | WIR-107, SYM-34 |
| Checks on or off, for each standard | 213 checks, all on | code: `check_kinds!`, `ecad-model/src/objects/checks.rs`. What a check does stays | SYM-37 |
| **Wires and cables** | | | |
| How wires, labels and cables are drawn and numbered, and the type a wire takes | 30 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Wire types | 1, and the fields of all | the library file of the base: `[fields.wire]` of `library/base/defaults.toml`. The name of the one type, which says nothing of its own, is in code, as those of the styles are | SYM-37, WIR-107 |
| Wire sizes offered | 12 mm², 16 AWG | the library file of the base: `library/base/wire_sizes.csv` | SYM-37, SYM-39 |
| Conductor colours: names, codes and what they are drawn in | 14 | the base: `library/base/conductor_colours.csv`, read from the text by `ecad-model` | SYM-37 |
| The colours offered first | 9, in 1 value | the library file of ISO: `library/iso/defaults.toml` | SYM-37 |
| Core colour schemes | 4 | the library file of the base: `library/base/core_schemes.csv` | SYM-37 |
| Cable types | 0, and the fields of all | the library files: the base, and ISO for the temperature and the class of a conductor | SYM-37, SYM-43 |
| Glands | 18 | the library file of ISO: `library/iso/defaults.toml` | SYM-37 |
| **Terminals and connectors** | | | |
| Terminal types | 11 | the library file of ISO: `library/iso/terminal_types.csv` | SYM-37, TER-14 |
| Their levels and descriptions, and when an end plate is added | 23 values | the library files: 18 in the row of their type, 5 in the base | SYM-37 |
| Length of a jumper bar, when none is given | 1 value | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Connector families | 41 | the library file of the base: `library/base/connector_families.csv` | SYM-37 |
| Halves, pins and the start of the connector builder | 15 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| **PLC** | | | |
| Channels, colours, addresses, captions, safe states | 42 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Points of each slot wiring | 7 | the library file of the base: `library/base/channel_points.csv` | SYM-37 |
| Cards | 0 | not there yet | SYM-12 |
| **Pages** | | | |
| Sheets with their grids, and the papers to print on | 22 and 11, in 11 rows | the library file of the base: `library/base/papers.csv`, one list for both, read from the text by `ecad-model` | SYM-37, DRW-58 |
| Margins | 1 value | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Borders | 4 | the library files: the base, and ISO for the sheets A2, A3 and A4 | SYM-37 |
| Page types | 7 | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| The title block | 1 | the library file of the base: `library/base/title_blocks/house.toml`, read from the text by `ecad-model` ([below](#the-title-block)) | SET-20, SYM-37 |
| The arrangement of the cover | 1, in 2 values | the library file of the base: `library/base/defaults.toml`, read by `defaults/cover.rs` ([below](#the-cover)) | SET-20 |
| Cover, title block, report rows, revisions, print, references and strip pages | 68 values | the library files: the base, and ISO for how a date and a reference are written | SYM-37 |
| Sizes inside computed drawings that a company would want other | 30 in 25 values | the library file of the base: `library/base/defaults.toml`, [listed below](#the-sizes-inside-computed-drawings) | SET-20 |
| **Text and lines** | | | |
| Text styles | 28 | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| The style of a location box | 1 | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Which style and which texts are shown, distances | 61 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Line types: dashed, dash-dot, busbar | 3 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| Text sizes and line thicknesses offered | 5 and 9, in 2 values | the library file of ISO: `library/iso/defaults.toml` | SYM-37 |
| **Panel** | | | |
| Enclosure and trunking sizes, margin, snap | 5 values | the library files: the base, and ISO for the sizes | SYM-37 |
| Scales of a drawing under a page | 11, in 1 value | the library file of ISO: `library/iso/defaults.toml` | SYM-37 |
| Heat transfer of enclosures | 0, and its 2 fields | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| **Reports** | | | |
| Ready-made reports, and which a release writes | 12 and 8 | the library file of the base: `library/base/reports/`, read from the text by `ecad-model` | SYM-37, REP-31 |
| Who signs the test sheet | 3, in 1 value | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| How the BOM counts | 5 values | the library file of the base: `library/base/defaults.toml` | SYM-37 |
| **Parts** | | | |
| Parts, PLC parts, pictures, data sheets | 0 | not there yet | SYM-10, SYM-35, SYM-20 |
| **Saved circuits** | | | |
| Snippets | 0 | not there yet | SYM-13 |
| **Company** | | | |
| Logo, required fields, names of fields | 0 | not there yet in a library file. A project has them, and its copy of a company's layer: `LayerCopy`, `ProjectSettings` | SYM-5, SYM-40 |

**The count: 50 kinds of thing.** 42 are in the library files already, 2 are in code, none in TOML files inside the program any more, and 6 are not
there yet. So **2 still have to leave the program:** the list of the symbols' keys and the checks for each standard. The
484 default values have: 285 are in the base and 17 in ISO, and 182 are said by a thing of ISO (164 tag letters by their symbols, 18 names of levels and
descriptions by their terminal types). Paths with no crate are in `ecad-electrical`. It was made by reading every list of constants in the crates; a single constant or a size
inside a function can be missing from it.

### The title block

`house` is a file of the base, and a project's title block says the same things in the same words ([file format](../reference/file-format.md)):

- **It follows the frame.** Each of its columns has its width as drawn, from Settings, or takes what the others leave. The table of revisions takes the rest, and below 55 mm it is left
  out. Below 250 mm `house` has another arrangement,
  66 mm high, for portrait A4, Letter and Legal.
- **Its texts name a text style,** so a change of a style changes them. A text that names none has its height in millimetres.
- **Its columns, its two upper rows and the rows of its table are default values,** which a project can set.

Every frame with no title block of its own takes that of the frame `sheet`, from the project, its standard, or the nearest layer that has one. `TitleBlockLayout::fitted` is the one rule
that lays a block out.

### The cover

Two default values, for a standard or a project: `front.cover.blocks` and `front.cover.logo_side` (`left` or `right`).

- **The order is one text,** as a change of one place changes the others: `notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1`. Lines are
  apart by `;`, the blocks of a line by `,`, and each has its share of the line, 1 to 9. A text in which a block is missing, unknown or there twice is refused, and
  one in a file counts as absent.
- **The symbol legend has a line to itself** and no share: it gives way where the page is full, which it can't beside another block.
- **Whether a block is shown is a value of its own** (`front.cover.notes`…). One that is off keeps its place empty beside its neighbours, so turning one off moves
  nothing sideways. A line with none on takes no height.
- **What a share is wide:** equal shares are equally wide, and a block with more than an even share takes some of the gap too.
- Left out: places by hand, and blocks of one's own. A person can draw on the cover.

### The sizes inside computed drawings

There are about 125 in 14 files, and more in the report of a simulation. Each is one of two kinds.

**A company would want other: 25 default values,** each with its range, in the base and on the pages of Settings.

| Values | Built in | Keys |
| --- | --- | --- |
| Line weights: fine, thin, medium, thick, heavy | 0.13, 0.25, 0.35, 0.5, 0.7 mm | `page.line.*` |
| Terminal strip: room for the text below a lead and above it, height of an end device's box | 26, 45, 8 mm | `strippage.target_below`, `strippage.target_above`, `strippage.end_box_height` |
| Panel layout: room between views, room round a rail by itself (of the panel), distance between hatch lines | 20, 15, 10 mm | `panel.view_gap`, `panel.rail_margin`, `panel.hatch_gap` |
| Height of the watermark, as a share of the frame's shorter side | 0.22 | `print.draft_height` |
| Network page: box, room between two and between rows | 50 x 22, 34, 8 mm | `page.network.*` |
| PLC tile, room between two and between rows | 40 x 46, 2, 6 mm | `plc.tile.*` |
| Contact table: least height of a row, room between power and auxiliary contacts | 4, 2 mm | `print.contact_table_row_height`, `print.contact_table_group_gap` |
| Arcs of a revision cloud, for the next clouds drawn | 5 mm | `revisions.cloud_arc` |
| Test sheet: a line to sign on and the least row, in rows of text | 2, 1.4 | `plc.test_sheet.*` |

The five weights stand for ten sizes that were in five files. What each is used for is said at `Stroke` (`defaults/lines.rs`), and a page reads them once (`LineWeights`).

The lines of symbols have a value of their own, `page.line.symbol` (0.25 mm), set on each shape of a symbol's block. Wires whose type gives none, clouds, arrows to other pages
and lines drawn by hand are drawn in the weight of the layer `0`.

**The others only hold a drawing together and stay:** how far a text stands off its line, the length of a stub, a tick or a dash, the room for a caption, the smallest width before a text is
made narrower, the shares of a table's columns. Each was chosen for the others and for the text height, so one changed alone makes texts touch. The same goes for the stripes of a PE terminal (0.35 mm, as wide as
they are apart), the faint marks in a graph (0.05 mm), the room for a target on a short sheet (16 mm) and how far the watermark runs (0.6 of the diagonal). So do the 2 mm dashes of a
wire of two colours: they are a mark of the colours, not a line type.

**What stays in the program**

| What | Why |
| --- | --- |
| Words that a rule is written for: kinds of device, kinds in the simulation, trip curves, fuse classes, installation methods, slot types, shield words | A library picks from them. A new one needs code that knows what it does |
| What stands between terminals (`GapItem`, 6) and what a strip buys (`StripPart`, 9) | End plates, partitions and jumper bars are placed and counted by rules, one for each. A piece of one's own is `custom:` and its name, with no rule |
| At how many times its rating a device trips at once (7, `ecad-simulation/src/read/devices.rs`) | A curve letter means its multiple (B, C and D in IEC 60898-1), and a library that gave B another would name another thing. Those of a fuse and a motor breaker are what the simulation assumes, as their letters say none |
| What a load, a PLC input and a test pulse are taken as when nothing is said (7, `ecad-simulation/src/solve.rs`) | Stand-ins, so that a circuit can be solved at all. What comes of them is shown as not known, so no library could make them right |
| The kind, range and levels of each default value, and what each check does | No library may widen them |
| Tolerances, limits, the tuning of routes and labels, constants of nature | Nobody would want them different in a library |
| Colours of the two sheets on screen, markers, selection | They are the app's look and don't print |
| Rail profiles (3, `RailProfile`) | A project stores the word, and the word names the profile of EN 60715 with its sizes. Another size would be another profile |
| Types of trunking (3, `TrunkingType`) and of part (10, `PartType`) | Words a project stores, some with a rule (a cover and a plug are counted by one). One of one's own is `custom:` and its name, or stands in the project's list |
| Scales of a layout (7, `SCALES`, `ecad-app/src/panels/mod.rs`) | A layout stores one of these words. Another needs a word that every ECADCraft reads |
| Revision fields (10, `releases/columns.rs`) | Each is a field a revision has. Which are shown, and under what heading, is a value; more are added in the project |
| The files of a release (12, `releases/release.rs`) | Each is made by its own code, and other programs look for its name. Which reports are among them, the report says |
| Columns of the terminal plan (11) and the test sheet (14) | Each column is drawn or filled by its own code. The lists that a person puts together are reports |
| The fonts of the sheet, the languages | A font brings a licence and its own drawing; ECADCraft's own words are translated with the app |

## 13. The order of building

ISO goes the real way from step 3 on, before there is a screen for libraries.

| # | Step | What works then | Rows |
| --- | --- | --- | --- |
| 1 | The header, the reader of a source folder, units, the checker, a made-up library (built) | A folder can be checked, by a command | SYM-4 |
| 2 | The file: tables, Build, Write out as text, both round trips, the inspector (built) | The made-up library is a file and text again | SYM-4 |
| 3 | `ecad-iso`: the symbols of ISO in a file inside the program, read by the code of step 2 (built) | Every symbol placed comes out of a real library file | SYM-37, TOOL-69 |
| 4 | The rest of [chapter 12](#12-what-still-has-to-leave-the-code), group by group: first values, styles, glands and terminal types, then connectors, colours, supplies and wires, then pages, panel, reports and lines (built). Checks for each standard come with step 5 | The app looks the same, to the last line, and each group is out of the code when it is done | SYM-37, SET-20 |
| 5 | What a project stores: libraries, layers, groups off, its values, and reading the values from the copy; an origin on the copy of a terminal type and of a report, and what the project has of each library told by `libraries` (built). Record version 21, once | A project says where each thing came from, and keeps its look | SYM-4, TER-14, TER-42, FIL-8 |
| 6 | **Library ▸ Libraries:** open one, its groups, **Offered** on and off, place from it. The shared drive tried between two computers | Someone else's library can be used (built for the symbols of devices and parts; the other groups are shown and not offered yet, and the shared drive is not yet tried between two computers) | SYM-31, in part |
| 7 | Layers, with **In this project** for each group. Tested with a made-up second standard (built for values, styles, lists and symbols; types, title blocks and reports that replace one below are not read yet) | A house style works from a file | SYM-5 |
| 8 | The update: told, shown, taken | A correction reaches a project | SYM-31, in part |
| 9 | **New from this**, **Save to library**, **Send out…** | A person's own things serve every project | SYM-31 |
| 10 | Saved circuits, and reports of one's own | The rest of what a project starts from | SYM-13, REP-31 |

Steps 1 to 3 store nothing in a project. After these come parts and their terminals (0.5.1), the US and company libraries (0.5.2) and the makers'
(0.6.0). Each fills groups that are read by then.

## 14. Who decides what a library offers

**Settled by the owner: each computer (A).** The question was whether each person decides, or the project. Turning a group off so that it leaves the lists to pick from changes no drawing, so
it can be kept in either place. (What does change a drawing is always the project's: see [chapter 2](#2-on-and-off).)

| Option | Cost |
| --- | --- |
| **A. Each computer** (chosen) | Set once, for every project. Two people on one project can be offered different parts |
| B. The project | All who work on it pick from the same list. It has to be set in every project, and a newly opened library turned on in each |
| C. Each computer, and a project can narrow it further | Both wishes met. Two places to look when something is missing from a list; can be added to A later |
