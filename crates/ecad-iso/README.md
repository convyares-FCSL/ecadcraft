# ecad-iso

Layer: Core

## Purpose
The ISO library inside the program: one library file, made of [`library/iso`](../../library/README.md) while the program is built, and opened and read as
any `.ecadlib` is.

## What it is not
- It is not a reader, a checker or a maker of libraries: that is `ecad-library`, which this crate only calls.
- It does not say what a symbol is in a project, and does not keep one that was read: that is `ecad-electrical`.
- It writes nothing. The file is part of the program.

## How it works together
```text
library/iso/**.toml --build.rs: read, check, build of ecad-library--> iso.ecadlib, in the program
iso.ecadlib --LibraryFile--> symbols(), the list, kept --> ecad-electrical: the catalogue and the tag letters
                         \--> symbol(key), one symbol   --> ecad-electrical: its definition, hashed and kept
```
1. Whatever the checker finds in the folder stops the build, a note too, and is printed with its file and line.
2. A start opens nothing. The file is opened when a symbol, the list or a tag letter is first wanted.
3. A file that does not read gives an error or an empty list, never a panic. The tests read all of it.

## Contents
- `build.rs`: makes the library file.
- `src/lib.rs`: `library`, `symbols` and `symbol`.
- `tests/all/`: the file held to the text it was made of.

## Must not depend on
Core rules. Never on `ecad-electrical`, which uses it; of ours only `ecad-library`.

## Key types
`ecad_library::file::LibraryFile`, `ecad_library::contents::{About, Symbol}`.

## How to test
```bash
cargo test -p ecad-iso
```
