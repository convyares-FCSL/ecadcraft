Historical record (2026-12-31). Not current; see [design/library-file.md](../../../design/library-file.md).

# The library file as one file: the page written again

The owner has decided, not to be argued again:

1. An `.ecadlib` is ONE FILE (`us.ecadlib`) on the same redb container as a project file. In git a library is a SOURCE FOLDER of text (TOML, CSV; a file for each symbol) that the file is built from; the app can write a library out as that text again. No ZIP. `toml_edit` is not needed; comments live in the source folder, `note` fields in the file.
2. ISO is laid out in the app as if it were any `.ecadlib`: the source folder `library/iso` is built into a real library file, that file is inside the program, and it is opened by the same code, with the same checker, screens and update as one from outside. No path of its own. It is the test and the reference that others are built against: what ISO can't say in a library, no library can.
3. A library holds things and values, never program code. How something is worked out stays in the program.
4. The neutral base holds values only; every symbol is whole in ISO and again in US.
5. A project keeps its own copy of the default values; they change on Update alone. That copy is only read in the project: a change is made for the project, or saved back to the library.
6. What a library holds, in groups: symbols (with fronts, variants, how they work); tags and numbering; electrical rules (supplies, voltages, potentials' colours, current tables, volt drop limits, diversity, checks on or off); wires and cables; terminals and connectors; PLC; pages (sizes, grids, borders, title blocks, cover, page types); text and lines (print styles too); panel; reports; parts (pictures, data sheets); templates (saved circuits; whole starter projects: asked, recommended yes); company (logo, required fields, field names, revision style).
Rewrite the page so that it reads as one page written with this in mind, no history of the older design in it. Ten minutes to read. New in it:

- The one file: its tables, what is shared with `ecad-store` and `ecad-file` and what is not (does a library need the history chain, branches, the recovery journal? options with costs, one recommended), how one symbol or one part is read alone, how it is seen as text (`.ecad` is never a black box: inspector Raw and Readable), what happens when two people edit one on a shared drive.
- How ISO goes into the program as a file: built when, by what, what the start of the program then reads, and how that stays as quick as the compiled table there is now (`crates/ecad-library/build.rs`; first symbol 23 ms, start reads none). What of that crate stays, what goes.
- Text to file to text gives the same text, comments apart; file to text to file the same hashes. How a test holds it.
- For each group of 6: every kind of thing the program or a project has now (all the TOML files in `crates/*/defaults`, `StyleBody`, `Standard`, terminal types, paper sizes in `document/sheet.rs`, title blocks, reports, what else is hardcoded: look for it), where it is, and which roadmap row moves it. This table is the list of what still has to leave the code; make it complete, and count.
- The order of building, with ISO going through the real path as early as can be.
