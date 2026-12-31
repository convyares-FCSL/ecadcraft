# ecad-library

Layer: Core

## Purpose
The libraries the program comes with. A library is a folder of text files under [`library/`](../../library/README.md); this crate checks the files
while it is built, keeps a table of what each says, and reads a drawing when it is asked for.

## What it is not
- It does not say what is valid, how a symbol is placed, copied or edited, or what the symbol builder offers: those rules are
  `ecad-electrical`'s.
- It does not give a symbol its identity in a project. `ecad-electrical` does, with the content hash that `ecad-file` works out.
- It opens no file while the program runs: the text of every file is inside the program. It reads no library a person brings.

## How it works together
```text
library/iso/**.toml --build.rs--> ISO, a table in the program --Symbol::definition--> ecad_model::Definition
                              \--> LETTERS, for the defaults registry
```
1. `build.rs` goes through the files. A word that is not known, a key or number used twice, or a file not named after its key stops the
   build and names the file.
2. `ecad-electrical` turns the table into its catalogue while it is compiled, a row for each key it knows. A key with no file, or a file with
   no key, stops the build.
3. The first time a symbol is wanted its file is read into a definition, gets its hash, and is kept. Starting the program reads none.

It stands between `ecad-file` and `ecad-electrical` and uses `ecad-model` only.

## Contents
- `build.rs`: the check of the files, and the table made from them.
- `src/lib.rs`: `Library`, `Symbol` and what a symbol says of itself (`Joins`, `Unwired`); `ISO` and `LETTERS`.
- `src/read.rs`: one file read into a definition, with an error that names the file and the place.
- `tests/all/`: every file reads, says what the table says, and stands in the folder of its group.

## Must not depend on
Core rules. Never on `ecad-electrical`, which uses it; of ours at most `ecad-model`, `ecad-store` and `ecad-file`.

## Key types
`Library`, `Symbol`, `Joins`, `Unwired`, `ReadError`.

## How to test
```bash
cargo test -p ecad-library
cargo test -p ecad-electrical iso
```
The second holds every symbol to what is recorded of it, whole.
