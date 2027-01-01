# ecad-library

Layer: Core

## Purpose
Libraries, from the text people write. It reads and checks a library's source folder, and says what is wrong and what to write. And it is the library
file, `.ecadlib`: made of a source folder, opened, read one thing at a time, and written out as text again. The ISO library the program comes with goes
the same way: [`ecad-iso`](../ecad-iso/README.md) has it made by this crate.

## What it is not
- It does not say what is valid, how a symbol is placed, copied or edited, or what the symbol builder offers: those rules are
  `ecad-electrical`'s.
- It does not give a symbol its identity in a project. `ecad-electrical` does, with the content hash that `ecad-file` works out.
- It holds no library. The reader takes any `Folder`, and `Disk` is one on the disk; the checker is handed the library of the program that is open
  beside the others. Folders and files are reached through `ecad-store`.
- It keeps no history: a library file holds things as they are now.
- It is not the container: `meta`, `assets`, the compact form and the hashes are `ecad-file`'s.

## How it works together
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

It stands between `ecad-file` and `ecad-iso` and uses `ecad-model`, `ecad-store` and `ecad-file`.

## Contents
- `src/lib.rs`: what the crate offers, and `ISO`, the ID of that library.
- `src/rules.rs`: the words of a header and of a symbol's file; `Joins`.
- `src/read.rs`: one symbol's file read into a definition, with an error that names the file and the line.
- `src/source.rs`: a source folder read: which file holds what, the limits, and `Folder`, which reaches the files.
- `src/disk.rs`: `Disk`, a folder on the disk that nothing leads out of.
- `src/table.rs`, `src/records.rs`: a CSV read into rows, and what the columns of parts and terminals mean.
- `src/lists.rs`: the lists at the top of a library (terminal types, connector families, supplies and others), each read, checked, built and written out
  by the same code: a new one is a type of row and one line in each table there.
- `src/text.rs`: what a library says as text, in the program's own order.
- `src/file/mod.rs`: the library file opened, and one thing or a list read. `src/file/build.rs` makes one, `src/file/out.rs` turns one into its
  source folder, `src/file/show.rs` shows its rows to whoever looks into one,
  and `src/file/copy.rs` gives the lists a project copies.
- `src/units.rs`: every unit there is, and what it is in another.
- `src/contents.rs`, `src/findings.rs`: what a library holds, and what is wrong in it.
- `src/check.rs`: how the things of a library, and libraries, fit together.
- `tests/all/`: tables of faults, both ways between text and file, damaged files, and guards on what reading costs. `tests/example/`: a made-up library's source folder.

## Must not depend on
Core rules. Never on `ecad-electrical`, which uses it; of ours at most `ecad-model`, `ecad-store` and `ecad-file`.

## Key types
`file::{LibraryFile, build}`; `source::{Folder, Opened}`, `disk::Disk`, `contents::{Contents, About, Symbol}`, `Joins`, `findings::Finding`, `With`.

## How to test
```bash
cargo test -p ecad-library
```
What holds the symbols of ISO is in `ecad-iso` and in `ecad-electrical` (`iso`).
