# Checking, building and writing out a library

A library is written as a folder of text files, its **source folder**, kept in git. It is passed on as one file, `example.ecadlib`. `ecad-mcp` checks
either, makes the file of the folder, and writes the file out as a folder again. None of it needs a project.

| To | Run |
| --- | --- |
| Check a folder or a file | `ecad-mcp --check-library path/to/library` |
| Make one file of a folder | `ecad-mcp --build-library path/to/library example.ecadlib` |
| Write a file out as text | `ecad-mcp --write-library example.ecadlib path/to/new/folder` |

The symbols the program draws are in such a file inside it, made of `library/iso`. Other files are opened
in Library ▸ Libraries, or by the commands [below](#the-libraries-of-this-computer).

## Checking a library

It says what is wrong, where, and what to write, and changes nothing.

```bash
ecad-mcp --check-library library/iso path/to/library --missing
```

- **Give every library that belongs together.** Each is checked with the others: what one names in another is looked for there. The ISO library
  in the program always counts as open.
- `--missing` also counts what the parts do not give (a symbol, a kind of device, ratings, width and height). Blank is never wrong.
- From the repository: `cargo run -p ecad-mcp --bin ecad-mcp -- --check-library library/iso`.

```text
Example Works 1.2 (path/to/library)
  Left out: 1
    parts/protection_mcb.csv, column 7: rated_current has no unit. Write rated_current (A).
  It has: symbols 1, terminal types 3, parts 5, terminals of parts 4, default values 2. Read: files 10, kB 3
```

| Heading | What it means |
| --- | --- |
| **The library is refused** | None of it can be used: its header does not read, its ID is another's, something leads out of the folder, or it is too large |
| **It can't be a standard** | It stands on the base, and a value that the base does not have is missing: each is named by its key. Things can still be picked from it |
| **Left out** | That one thing is not used: a file, a column, a row, a value, a symbol. The rest is |
| **Notes** | It is used. A word that is not known, or a link to something that is not there |

For a library file the places are those in its text, as writing it out gives it. What is damaged in it is named by its key, such as `symbol/coil`.

Rows are numbered as a spreadsheet does it, with the head as row 1. The first 1000 findings are printed, and the rest are counted.

| Exit code | When |
| --- | --- |
| 0 | Nothing is wrong, or there are only notes |
| 1 | A folder or a file can't be opened, or can't be written |
| 2 | The command line is wrong |
| 3 | A library is refused or can't be a standard, or something in it is left out |

## A standard that stands on the base

A library whose `stands_on` is the base is a standard beside ISO. Nothing of ISO is read for it, so it has to give each value that the base does not have,
also where its value is the same as ISO's. `library/iso/defaults.toml` has all of them. One that stands on ISO, or on another standard, gives only what differs.

Give it a symbol for every key of `library/iso/symbols` too, with the same `joins` and the same keys of its points: the program places terminals, channels,
connector halves, arrows and contacts by key. A key that it lacks is refused by name wherever it is needed (`<standard> has no symbol …`).

## Making one file of it

`--build-library` checks the folder first and prints what it finds. Nothing is made of a library that is refused, or of one that can't be a standard. What is **left out** is not in the
file, and neither is a word that a note says is not known. The file is read back whole before it gets its name, so there is never half a file. A file
that is there already is replaced only when it is the same library, by its ID.

## Writing it out as text

`--write-library` writes to a folder that is new or empty, and never over anything. The files come in the program's own order: a symbol in the folder of
its group, parts in one file for each kind of device, by manufacturer and number. **Comments are not in a library file,** so the text has none: for a
library kept in git the folder leads, and the file is made from it.

## What is read

What stands in each file is in [Libraries](../../library/README.md). Of cables, wire types, glands, title blocks and snippets only the form is checked, and a note says
so: the program does not use them from a library yet. They go into the library file as they are, and come out the same. So does a report, once its words are checked. A file
for rails or trunking is not read yet, and a note says that.

## The libraries of this computer

These do what [Library ▸ Libraries](../user/library.md#libraries) does, and record nothing in the project. They need a project open.

| Command | What it does |
| --- | --- |
| `libraryfiles {wait?}` | Lists them: how each is, what it holds, what is offered, what is left out and what the project took |
| `libraryopen {file, wait?}` | Opens a library file. An agent may not choose a file: a person or a script does |
| `libraryoffer {library, group, on}` | Offers a group to pick from, or stops. ISO has one switch for projects that stand on it and one for those that do not: it is that of the open project |
| `libraryremove {library}` | Takes one off the list; its file stays |
| `partfind {query?, kind?, manufacturer?, device?, limit?}` | Finds parts in the libraries, the best first; with `device`, those it can have. `kind` is a kind of device, `cable` or `wire` |
| `partshow {part, manufacturer?, library?}` | All that a library says of a part, or of a type of cable or wire: fields, symbol, terminals, what it comes with and what fits it |

These change the open project, each in one step of undo, as [Settings ▸ Standard](../user/styles.md#pick-the-standard) and
[In this project](../user/library.md#in-this-project) do:

| Command | What it does |
| --- | --- |
| `librarystandard {library, preview?}` | Picks the standard. What it stands on comes with it |
| `librarygroup {library, group, on, preview?}` | Turns a group of a layer off or on in the project |
| `libraries {group?}` | Read only: the layers, and with `group` each value that counts and the library it is from |

With `preview` nothing is changed. The reply has the `layers`, each of the `changes` with its value `now` and `after`, how many stay the `same` and how many
are `kept` because the project sets them itself.

In the reply of `libraryfiles`, `installed` is true for a library that came with the program, which `libraryremove` refuses. `instead_of` names the file and
version of the same library from the other place, installed or opened, that is passed over because this one is newer or as new.

Files are read meanwhile: `wait` is how many seconds to wait for them, and `reading` in the reply says whether any is still being read. A symbol of
a library is placed as a project's own is, by `short:key`, such as `example:part_2`. The project then has its own copy.

## Parts out of a library

`partpick {devices, part, manufacturer?, library?, accessories?}` gives devices a [part of a library](../user/library.md#parts), in one step of undo, and
`place` takes `part` for a new device (`EX-K09`, or `EX-K09 by Example Works`). Find the number with `partfind` first: never make one up. Then read the reply:

- `not_taken` says what of the part the device did not get, and why. What a person typed on the device is never replaced.
- `to_draw` lists the contacts no page draws yet: `place` draws one, given `device` and `pin`.
- `accessories` lists what else fits. Add one only when the task asks for it.

With `cables` or `wires` in place of `devices` it gives them a [type of a library](../user/library.md#cables-and-wires): by its number, or by its name where no
manufacturer is named for it (`H07V-K`). `type_name` in the reply is what the project calls it. A cable with wires on more cores than the type has is refused, and
the refusal names the cores: take a type with enough of them.
