Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md).

# What a project stores of its libraries

Roadmap rows: SYM-4, TER-14, TER-42, FIL-8.

Settled by the owner: a project keeps its own copy of what it uses, default values included, changed only by Update. A company style is not edited inside a project: a change is for that project only, or saved back to the library. Offered on or off is each computer's, not stored; what changes a drawing's look is the project's. Every symbol is whole in ISO and again in US. No compatibility with older files is owed before 0.6.0, but nothing is lost silently.

1. **First, before any code:** a plan of at most two pages: each new stored thing with its fields, its command, how undo, merge, restore and templates treat it, its size in the file (5 to 15 kB for each project was expected), and what of 0.5.0's later rows must be in version 21 as well because the version moves once (SYM-67 smart symbols, SYM-27 panel symbols, SYM-13 saved circuits, SYM-31). Name what you can't settle, with your proposal. The overseer reads it before anything is built.
