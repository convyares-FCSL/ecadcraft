# How `ecad-electrical` is divided

What stands on what inside `ecad-electrical`, why, and what keeps it so. The crates and their layers are in
[Architecture](../developer/architecture.md), the folders in [Source layout](layout.md).

## The ten parts

Each file belongs to one part, and uses only its own part and those before it. `cargo xtask layers` refuses anything else.

| # | Part | Responsible for | May never know |
| --- | --- | --- | --- |
| 1 | **Words** | Sentences, languages, errors, how input is read | Any electrical object |
| 2 | **Library** | Symbols, types, defaults: what a project draws with | Who uses it |
| 3 | **Equipment** | Devices, places, strips, connectors, wires, cables, PLC slots and channels, enclosures: what is there, what it is called, what belongs to what | A page's look, a text's width |
| 4 | **Circuits** | What conducts to what, what feeds a wire, load, protection, volt drop, heat | Where anything is drawn |
| 5 | **On the sheet** | Lines, symbol texts, wire labels, a cable's look, cross references, PLC frames | Lists, checks |
| 6 | **Lists** | Parts, wires, cables, terminals, inputs and outputs, the plan of a strip, tag tables | How a page prints them |
| 7 | **Panel** | Layout, holes, the exchange with 3D | Checks |
| 8 | **Book** | Pages, frames, title blocks, revisions, printed lists | Checks |
| 9 | **Checks** | What is wrong, and where | The command that puts it right |
| 10 | **Commands** | What a person or an agent does | |

**A folder is a feature, a part is a kind of knowledge.** `cables/` has files in several parts: what a cable is, how it looks on the sheet, its commands.

**Why Circuits stand before the sheet.** The size of a wire depends on what feeds it, and no circuit rule uses a label, a line or a reference.

**Lists and the pages made from them.** The rows of every list (`reports/kept`) know nothing of a page. The Book keeps the sheets laid out from them beside
the rows (`pages/laid_out.rs`), and the two are always of one state of the project.

**What still uses itself in a circle.** Inside a part, files may use each other both ways. By the check's own reader the largest such circle is 43 of the
511 files: the list of defaults, in Library, which names every default and catalogue, each of which reads its value from the list. It is one table and its rows, and does
no harm. Then come 40 files in Equipment, 36 commands that run each other, and 30 files in Circuits, which are one calculation.

## What becomes a crate

**One: `ecad-library`, Words and Library together,** between `ecad-file` and `ecad-electrical` in the order of Core (TOOL-69 in the
[roadmap](../roadmap.md)). The built-in symbols are in a crate of that name already. The reader of library files goes there, and what is built in goes out of it bit by bit.

- **For the libraries.** A library file has to be read, checked and shown without knowing what a wire or a report is. Behind Cargo's border
  it can't come to need them; inside one crate only our own check says so.
- **What a change can reach.** The library is built and tested by itself.
- **Build time gains little.** Of 198 commits that changed `ecad-electrical` before the division, 136 left these parts alone and would have spared their 9 % of
  the code. A change in the library still builds everything above it, as now.

The rest stays one crate, because a border there gains nothing that the check does not give. Counted before the division, with a first plan of six layers, in
which Drawing was Equipment, Circuits and On the sheet, and Sheets was Lists, Panel and Book:

| Border | Commits that would have stayed above it | Code not built again | Names used across it, of those not public today |
| --- | --- | --- | --- |
| Above Library | 136 of 198 | 9 % | 550, 171 |
| Above Drawing | 61 of 198 | 42 % | 1,419, 527 |
| Above Sheets | 23 of 198 | 62 % | 1,529, 532 |
| Above Checks | 12 of 198 | 70 % | 1,272, 403 |

A commit is put in the lowest layer it touches, and a file in the layer most of its lines belong to; one that is gone since, in the layer its folder suggests. With one of its files touched,
a build of the app takes 39 s of processor time for all crates, and `ecad-electrical` is the longest of them (274 s of 6 minutes by the clock, on a
machine busy with other work). What a border would save on a quiet machine was not timed, so the shares above are of lines, not of seconds.

## The check that keeps it so

A rule in `cargo xtask layers`, in a file of its own beside the crate table (`tools/xtask/src/electrical_layers.rs`; [what it can't see](../developer/guards.md#the-parts-of-ecad-electrical)):

- **A table** gives each folder its part, and a file its own where it differs. A file with no part fails.
- **It reads** each `use` and path of `ecad-electrical/src` and follows `pub use` to where the thing is defined. A use of a later part fails, with its line and
  both parts. A `pub use` alone is a door and no use, so a name can keep its path when its thing moves to a later part.
- **There are no exceptions.** What a file needs of a later part moves down to a part both may use, or the code that needs it moves up.

## What not to do

- **A crate for each feature.** Cables, wires, strips and references are one subject: a core is a wire that lands on a terminal block. They would
  need a crate of shared types between them, and most changes would touch several.
- **A crate for the commands.** 12 of 198 commits touched nothing else, and 403 names would become public for it.
- **Drawing without circuits.** 26 arrows go from the drawing to the circuits and 90 back: the size of a wire depends on what feeds it.
- **Taking the list of defaults apart.** Its circle is one table and its rows. In one layer it does no harm.
- **Traits put between two modules only to turn an arrow round.** Moving the thing is shorter and easier to read.
- **Tidying on the way.** A step that moves code changes nothing else in it, so anyone who reads it can see that it only moved.

## How it came to be

Before the division, 29 of the crate's 33 modules reached each other, and one circle held 316 of its 461 files. It was mostly a matter of where things stood: small
facts everyone needs beside commands that need everything. A first plan had six layers. A fresh look (TOOL-68) found that two of them were three subjects
each, which gave the ten parts. The names that stood in a file of another subject moved first, then commands went apart from rules, then each part apart from
the later ones. The check held a list of the uses still to go, which could only get shorter: 188 pairs of files at the start of the ten parts, none now.

## What the owner has agreed

1. **The crate `ecad-library`,** in Core between `ecad-file` and `ecad-electrical`: for the libraries, not for the build time.
2. **Its folders carry the names of the features they come from,** so a feature such as `plc` has a folder in both crates. The source layout
   gives a feature one folder in `ecad-electrical`; that rule gets this one exception.
