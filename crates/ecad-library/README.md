# ecad-library

Layer: Core

## Purpose
Libraries, from the text people write. The one the program comes with stands under [`library/`](../../library/README.md): this crate checks its
files while it is built, keeps a table of what each says, and reads a drawing when it is asked for. Any other library's source folder it reads and
checks when somebody asks, and says what is wrong and what to write. And it is the library file, `.ecadlib`: made of a source folder, opened, read one
thing at a time, and written out as text again.

## What it is not
- It does not say what is valid, how a symbol is placed, copied or edited, or what the symbol builder offers: those rules are
  `ecad-electrical`'s.
- It does not give a symbol its identity in a project. `ecad-electrical` does, with the content hash that `ecad-file` works out.
- It reads no folder by itself: the text of the built-in library is inside the program, and another library's folder is handed in by whoever asks
  (`Folder`). Library files it opens and writes, through `ecad-store`.
- It keeps no history: a library file holds things as they are now. Nothing of one reaches a project yet, and the program still draws from the table.
- It is not the container: `meta`, `assets`, the compact form and the hashes are `ecad-file`'s.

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

A library's source folder, on request:
```text
Folder --source::read--> Opened { contents, findings, tally } --check--> what must not be used is taken out, and findings are added
```
1. `read` lists the folder, refuses links, ways out and what is too large, and only then reads each file once.
2. `check` works on the contents of one or more libraries and knows no files: keys used twice, layers, links, terminals, default values. So
   contents that come from somewhere else are checked by the same rules.
3. A finding refuses the library, leaves one thing out, or is a note.

A library file:
```text
Opened, checked --file::build--> example.ecadlib --LibraryFile::read--> Opened, for the same check
                                                 --write_out--> a source folder, in the program's own order
                                                 --symbols, symbol, part--> a list, or one thing alone
```
1. `build` puts each thing in one row of `list`, which starts with its hash, and what a list does not need in one row of `things`. The file gets its name
   when it is whole and has been read back.
2. One thing costs its own rows, however large the library is. A thing that does not match its hash is damaged, and is never handed on.
3. What the file says is turned into the text of its source folder (`text.rs`) and read by the reader of folders. So there is one reader, one checker and
   one order, and a file that a stranger made is held to the same rules.

The build and the reader share one list of words and one reader of a symbol (`rules.rs`, `read.rs`), so the built-in library is held to the same.

It stands between `ecad-file` and `ecad-electrical` and uses `ecad-model`, `ecad-store` and `ecad-file`.

## Contents
- `build.rs`: the check of the files, and the table made from them.
- `src/lib.rs`: `Library`, `Symbol` and what a symbol says of itself (`Unwired`); `ISO` and `LETTERS`.
- `src/rules.rs`: the words of a header and of a symbol's file, for the build and the reader alike; `Joins`.
- `src/read.rs`: one symbol's file read into a definition, with an error that names the file and the line.
- `src/source.rs`: a source folder read: which file holds what, the limits, and `Folder`, which reaches the files.
- `src/table.rs`, `src/records.rs`: a CSV read into rows, and what its columns mean.
- `src/text.rs`: what a library says as text, in the program's own order.
- `src/file/mod.rs`: the library file opened, and one thing or a list read. `src/file/build.rs` makes one, `src/file/out.rs` turns one into its
  source folder, and `src/file/show.rs` shows its rows to whoever looks into one.
- `src/units.rs`: every unit there is, and what it is in another.
- `src/contents.rs`, `src/findings.rs`: what a library holds, and what is wrong in it.
- `src/check.rs`: how the things of a library, and libraries, fit together.
- `tests/all/`: the built-in library, tables of faults, both ways between text and file, damaged files, and guards on what reading costs. `tests/example/`: a made-up library's source folder.

## Must not depend on
Core rules. Never on `ecad-electrical`, which uses it; of ours at most `ecad-model`, `ecad-store` and `ecad-file`.

## Key types
`file::{LibraryFile, build}`; `Library`, `Symbol`, `Joins`, `Unwired`, `ReadError`; `source::{Folder, Opened}`, `contents::Contents`, `findings::Finding`, `With`.

## How to test
```bash
cargo test -p ecad-library
cargo test -p ecad-electrical iso
```
The second holds every symbol to what is recorded of it, whole.
