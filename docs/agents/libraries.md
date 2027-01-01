# Checking, building and writing out a library

A library is written as a folder of text files, its **source folder**, kept in git. It is passed on as one file, `example.ecadlib`. `ecad-mcp` checks
either, makes the file of the folder, and writes the file out as a folder again. None of it needs a project.

| To | Run |
| --- | --- |
| Check a folder or a file | `ecad-mcp --check-library path/to/library` |
| Make one file of a folder | `ecad-mcp --build-library path/to/library example.ecadlib` |
| Write a file out as text | `ecad-mcp --write-library example.ecadlib path/to/new/folder` |

The symbols the program draws are in such a file inside it, made of `library/iso`. It opens no other yet, and a project stores nothing of one.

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
| **Left out** | That one thing is not used: a file, a column, a row, a value, a symbol. The rest is |
| **Notes** | It is used. A word that is not known, or a link to something that is not there |

For a library file the places are those in its text, as writing it out gives it. What is damaged in it is named by its key, such as `symbol/coil`.

Rows are numbered as a spreadsheet does it, with the head as row 1. The first 1000 findings are printed, and the rest are counted.

| Exit code | When |
| --- | --- |
| 0 | Nothing is wrong, or there are only notes |
| 1 | A folder or a file can't be opened, or can't be written |
| 2 | The command line is wrong |
| 3 | A library is refused, or something in it is left out |

## Making one file of it

`--build-library` checks the folder first and prints what it finds. Nothing is made of a library that is refused. What is **left out** is not in the
file, and neither is a word that a note says is not known. The file is read back whole before it gets its name, so there is never half a file. A file
that is there already is replaced only when it is the same library, by its ID.

## Writing it out as text

`--write-library` writes to a folder that is new or empty, and never over anything. The files come in the program's own order: a symbol in the folder of
its group, parts in one file for each kind of device, by manufacturer and number. **Comments are not in a library file,** so the text has none: for a
library kept in git the folder leads, and the file is made from it.

## What is read

What stands in each file is in [Libraries](../../library/README.md). Of cables, wire types and sizes, glands, connector families, core colours, title
blocks, reports and snippets only the form is checked, and a note says so: the program does not use them from a library yet. They go into the library file as they are, and come out the same. A file for supplies,
potentials, papers, line weights, rails or trunking is not read yet, and a note says that.
