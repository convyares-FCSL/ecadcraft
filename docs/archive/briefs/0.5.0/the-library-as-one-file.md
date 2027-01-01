Historical record (2026-12-31). Not current; see [design/library-file.md](../../../design/library-file.md), [reference/file-format.md](../../../reference/file-format.md).

# The library as one file

Roadmap rows: SYM-4.

Build:

1. The file of chapter 3, in `ecad-library`, on `ecad-store`'s database and `ecad-file`'s compact form, hashes and assets. No history chain, branches or journal. What a project file and a library file both do is one function, in the crate where it belongs: no copy of it. A project is refused as a library and a library as a project, each with a sentence that says what it is.
2. **Build** (contents to file) and **Write out** (file to a source folder), as commands beside `--check-library`. The checker runs on what is read from the file, as it does on a folder.
3. Both round trips, with tests: text to file to text gives the same text, comments and order apart as the page says; file to text to file the same hashes. On the made-up library and on the whole of `library/iso`.
4. One thing read alone: one symbol or part costs its own rows. A guard that counts reads.
5. Opened from bytes in memory, read-only. Then measure, changing nothing in how the program works yet: the size of ISO as a file; opening it from bytes; listing all symbols; reading one symbol; each against the compiled table (`ISO`, `Symbol::definition`). At least 20 readings each, median and worst.
6. The inspector shows a library file: tables, Raw and Readable. If that reaches further than a small change, say what it needs and leave it.
7. A damaged, cut short or foreign file never panics: it is refused with words, or what can be read is read and the rest named.
What a library has no agreed fields for yet is kept as it was read and comes back out the same; nothing is dropped in silence.
