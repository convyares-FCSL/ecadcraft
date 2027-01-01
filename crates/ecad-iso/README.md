# ecad-iso

Layer: Core

## Purpose
The libraries inside the program: ISO and the base it stands on, each one library file, made of [`library/iso` and `library/base`](../../library/README.md)
while the program is built, and opened and read as any `.ecadlib` is.

## What it is not
- It is not a reader, a checker or a maker of libraries: that is `ecad-library`, which this crate only calls.
- It does not say what a symbol is in a project, and does not keep one that was read: that is `ecad-electrical`.
- It does not say what a default value may be: that is in the entries of `ecad-electrical` and `ecad-drawing-style`, so a test of `ecad-drawing-style` checks the values.
- It writes nothing. The file is part of the program.

## How it works together
```text
library/iso, library/base --build.rs: read, check, build of ecad-library--> iso.ecadlib, base.ecadlib, in the program
iso.ecadlib --LibraryFile--> symbols(), the list, kept --> ecad-electrical: the catalogue and the tag letters
                         \--> symbol(key), one symbol   --> ecad-electrical: its definition, hashed and kept
                         \--> terminal_types(), kept    --> ecad-electrical: the terminal types, their levels and descriptions
both         --LibraryFile--> connector_families(), supplies() and the other lists, kept --> ecad-electrical
both         --LibraryFile--> values(), as text, kept   --> the registry of ecad-electrical and ecad-drawing-style
```
1. Whatever the checker finds in the folders stops the build, a note too, and is printed with its file and line.
2. The files are opened when something of one is first wanted: a symbol, a list or a value.
3. ISO stands first in every list of the two, so the nearest layer gives a value.
4. A file that does not read gives an error or an empty list, never a panic. The tests read all of it.

## Contents
- `build.rs`: makes the library files.
- `src/lib.rs`: `libraries`, `library`, `symbols`, `symbol`, `values`, and the lists: `terminal_types`, `connector_families`, `supplies`, `core_schemes`,
  `wire_sizes` and `channel_points`. `ecad-model` reads the conductor colours, the potentials, the papers and the ready-made reports itself, from the text, as it stands below this crate; a test
  here holds them to the files.
- `tests/all/`: the files held to the text they were made of.

## Must not depend on
Core rules. Never on `ecad-electrical`, which uses it; of ours only `ecad-library`.

## Key types
`ecad_library::file::LibraryFile`, `ecad_library::contents::{About, Symbol, TerminalType}`, `ecad_library::lists`.

## How to test
```bash
cargo test -p ecad-iso
```
