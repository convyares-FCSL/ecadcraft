Historical record (2026-12-31). Not current; see [design/library-file.md](../../../design/library-file.md).

# A library folder can be read and checked

Roadmap rows: SYM-4.

Build, in `ecad-library` and in no other crate but where a command has to hang:

1. The header `library.toml`, read and written down as types. `library/iso/library.toml` is brought to it.
2. The reader of a folder: TOML and CSV, by file name and folder as chapter 1 says. The symbols keep the reader they have: one way to read a symbol, for the built-in ones and for a folder. The build's check and the checker share their rules; no second list of words.
3. Units in the head of a CSV column, by one shared table (chapter 8). See what `lists/wire_types.rs` has.
4. The checker (chapter 9): refuse, leave out, note; each finding with file, row or line, what is wrong and what to write. Limits of chapter 10. Safe with paths out of the folder and links.
5. A command that checks a folder and prints the findings. Where it hangs follows what is there (`cargo xtask` or the app's command line).
6. A made-up library to test with, with parts, terminals and one symbol, in the crate's tests. Never a real maker's name or number.
Cost: twice the parts, twice the reads: a guard that counts. No program start may read more than now.
Nothing on screen, nothing stored in a project, no change in `crates/ecad-electrical/src`, none in `.github/`.
