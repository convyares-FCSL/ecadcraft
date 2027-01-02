Historical record (2026-12-31). Not current; see [design/library-file.md](../../../design/library-file.md).

# The library file, as a design

Roadmap rows: SYM-4, SYM-5, SYM-31.

Write docs/design/library-file.md, and list it in docs/README.md. Aim: a page the owner reads in ten minutes, tables over prose, plain UK English.

## Settled already, not to be argued again
- `.ecadlib` is a folder of readable text: TOML for symbols, defaults and the header; CSV for parts, terminals, cables and wire.
- ISO stays in the main repository as the default, in its own crate and top-level folder. US, UK/EU, the company pattern and makers' libraries have a repository of their own (SYM-66).
- The app is complete with ISO and made-up test data; other libraries are more of the same and bring no function.
- A project keeps its own copy of what it uses. Libraries are versioned by content. Layers: base, ISO or US, company; each holds only what differs.
- How ONE SYMBOL is written is settled on its own (SYM-69, SYM-67, SYM-68).
- Record version 21 is for all of 0.5.0.
- A kind is said in the data, never inferred; no silent guess. No checks that hinder: blank data means no result there.

## The page answers
1. What is in the folder: each file, what it holds, an example of a few lines each (made-up data, never a real maker's), and which roadmap row fills it.
2. The header: name, maker of the library, version, licence and source of the data, what it stands on.
3. How things are named so that a symbol, a part and a terminal type point at each other, inside a library and across libraries; what happens when the other is not there.
4. Layers: how one value or symbol replaces another, how a person sees where a value came from, what an update may change in a project and what it may not.
5. What a project stores of a library, and how "a newer version is there" is told and taken (SYM-31): the whole update, what it changes, which devices it reaches.
6. Writing back from the app: what happens to comments and order in a TOML file that the app saves. Options with costs, one recommended.
7. Sending one: a folder is awkward to send. One packed file or not. Options with costs, one recommended.
8. Units in the head of a CSV column (mm, in, A, V), and how a wrong or missing one is told.
9. The checker: what makes a file refused, what only gets a note.
10. How it stays quick: size and number of files to expect, what is read at start and what when needed. Cost grows with size, never faster. Mark every figure that was not measured as an estimate.
11. The order of building, in steps that each work by themselves, with the roadmap row of each.
12. Questions for the owner: at most five, numbered, each with background, options, cost and a recommendation.
