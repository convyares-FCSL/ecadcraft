# Checking a library

A library is written as a folder of text files, its **source folder**, kept in git. `ecad-mcp` checks one and says what is wrong, where, and what
to write. It changes nothing and needs no project.

```bash
ecad-mcp --check-library path/to/library
ecad-mcp --check-library library/iso path/to/library --missing
```

- **Give every library that belongs together.** Each is checked with the others: what one names in another is looked for there. The ISO library
  in the program always counts as open.
- `--missing` also counts what the parts do not give (a symbol, a kind of device, ratings, width and height). Blank is never wrong.
- From the repository: `cargo run -p ecad-mcp --bin ecad-mcp -- --check-library library/iso`.

```text
Example Works 1.2 (path/to/library)
  Left out: 1
    parts/breakers.csv, column 8: rated_current has no unit. Write rated_current (A).
  It has: symbols 1, terminal types 3, parts 5, terminals of parts 4. Read: files 8, kB 3
```

| Heading | What it means |
| --- | --- |
| **The library is refused** | None of it can be used: its header does not read, its ID is another's, something leads out of the folder, or it is too large |
| **Left out** | That one thing is not used: a file, a column, a row, a value, a symbol. The rest is |
| **Notes** | It is used. A word that is not known, or a link to something that is not there |

Rows are numbered as a spreadsheet does it, with the head as row 1. The first 1000 findings are printed, and the rest are counted.

| Exit code | When |
| --- | --- |
| 0 | Nothing is wrong, or there are only notes |
| 1 | A folder can't be opened |
| 2 | The command line is wrong |
| 3 | A library is refused, or something in it is left out |

What stands in each file is in [Libraries](../../library/README.md). Of cables, wire types and sizes, glands, connector families, core colours, title
blocks, reports and snippets only the form is checked, and a note says so: the program does not use them from a library yet. A file for supplies,
potentials, papers, line weights, rails or trunking is not read yet, and a note says that.
