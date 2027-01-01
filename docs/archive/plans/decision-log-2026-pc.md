Historical record (23 November to 29 December 2026). Not current; see [design/decisions.md](../../design/decisions.md).

# Decision log: 23 November to 29 December 2026

The rows that [decision-log-2026.md](decision-log-2026.md) lacks, in the same form: one line per decision, newest last. On 25 November
the decisions moved to one log by topic ([design/decisions.md](../../design/decisions.md)), and nobody kept the dated one after that.

- The rows are taken from the working notes kept in those weeks and from the commits. Each date is the one in the note or on the commit.
- "Owner" is an answer or a wish of the owner. "Overseer" is a call made by the session that led the work.
- Where a note gives no reason, the last column says only who decided.
- Later decisions have changed some of these rows. They stand as they were made.

| Date | Decision | Reason |
| --- | --- | --- |
| 2026-11-23 | Every text on the screen gets a key in a string table, in English first; help for commands is made from the commands' own descriptions | Owner; so that the program can be translated |
| 2026-11-24 | Every command is typed from end to end: what it takes and what it answers are types, and JSON stands only at the edge | Owner |
| 2026-11-24 | The next sync with CADCraft is not part of 0.2.3. It comes first in 0.2.4 and then weekly | Owner; CADCraft was 841 commits ahead, and half of the files we had changed in it had moved |
| 2026-11-25 | Decisions are kept in one log by topic in place of the dated log | Commit "One decision log by topic" |
| 2026-11-25 | 0.2.4 is for bringing CADCraft across, tidying and last improvements | Owner |
| 2026-11-26 | **Code reorganised, 0.2.4:** the work collects on one branch, `refactor/0.2.4`, with the sync as a part of it, and comes into `dev` as one pull request | Owner |
| 2026-11-26 | Documents, a review of our changes to CADCraft, and faults are worked on side by side from the first day | Owner |
| 2026-11-26 | CADCraft is merged at its state of 26 November | The sync decided on 24 November |
| 2026-11-27 | The I/O list keeps no update map of its own | Owner; 7 ms for each edit is not noticed |
| 2026-11-28 | The shape of typed commands is agreed, and two workers move the remaining areas over | Owner |
| 2026-11-28 | Symbols get fixed identities in 0.2.4, and not in 0.2.7 | Owner |
| 2026-11-28 | A word a symbol starts with may be 1 to 64 bytes without a colon, a space or a control character; the catalogue is the check | Overseer |
| 2026-11-28 | The file's record version goes from 4 to 5, and the stored tag rule goes | Overseer |
| 2026-11-30 | The stored word "conductor" becomes "wire", and "component" becomes "device" | Overseer; one word for one thing |
| 2026-11-30 | The code that reads a rating moves to the model crate | Overseer; one reader for every place that needs it |
| 2026-11-30 | Checking the code's documentation stays a command of its own, outside lint and CI | Owner |
| 2026-11-30 | Tests are named for what they test, and a guard refuses tests named for where they came from | Commit "Layers refuses tests filed or named for where they came from" |
| 2026-12-01 | 0.2.5 is approved with its list of features | Owner |
| 2026-12-01 | The design of the panel layout page is approved. Outer diameters of cables are given by the user and not built in | Owner; commit "Panel layout design approved" |
| 2026-12-01 | The recovery journal is a file beside the project, with commands to recover it or discard it | Overseer |
| 2026-12-02 | The design of the power and potentials editor is approved, all ten answers as recommended | Owner |
| 2026-12-02 | Which side of a device is supply and which is output is stored for each connection point, filled from the terminal's marking and editable | Owner; nothing is guessed while the program runs |
| 2026-12-03 | **Leaving CADCraft:** ECADCraft moves off it layer by layer: outputs first, then the drawing area, then only the commands that are needed. No rewrite, and no fork for ever | Owner; ECADCraft is not meant to be a copy of another CAD program, and most of its own code never touched CADCraft |
| 2026-12-03 | An agent panel with its status is added to 0.2.5; a chat inside the program comes later | Owner |
| 2026-12-03 | The design of the link to SolidCraft is approved | Owner; commit "SolidCraft link: design approved" |
| 2026-12-04 | The weekly sync with CADCraft goes ahead, to its state of 4 December | Owner |
| 2026-12-04 | Locations and functions are trees, in 0.2.6 and 0.2.7 | Owner; one level of names was clumsy to work with |
| 2026-12-04 | The design of the DXF export is approved, all six answers as recommended | Owner |
| 2026-12-05 | Tags are padded as designed: `-K1` is shown as `-K01` | Owner |
| 2026-12-05 | Checks of behaviour are automatic tests of the program without a window. A person checks only what needs a real window or judgement | Owner; a person's time goes on new features |
| 2026-12-05 | The plugin for SolidCraft lives in this repository, outside its workspace | Owner |
| 2026-12-05 | Code that a tool writes for the plugin may be `unsafe`, in one named file with a check | Owner |
| 2026-12-05 | Languages: texts have fixed identities in JSON files, with a check when the program is built. English, French and German; first translations are drafts | Owner |
| 2026-12-05 | The lock is deleted when a project is closed cleanly; the title always names the project; a click picks one thing and Shift adds another; a symbol put on the free end of a line connects | Owner, from a trial |
| 2026-12-05 | No page that the program makes is ever added by itself. Each is easy to add from its own area | Owner |
| 2026-12-05 | Sizes of texts and symbols are set for printed A4 and A3, not for the screen. Captions of a title block stay at 1.8 mm | Owner; drawings are judged on paper, and on the screen one can zoom |
| 2026-12-05 | The parts of the power editor's screens that are not built move to 0.2.6 | Owner |
| 2026-12-05 | ECADCraft is opened to contributors. Contributions are MIT or Apache-2.0, with no sign-off needed | Owner |
| 2026-12-05 | The remaining pieces of 0.2.5 come in as one pull request | Owner |
| 2026-12-05 | A piece of work that adds a crate, a folder or a decision changes the documents with it | Owner; documents must not fall behind |
| 2026-12-06 | **UI, first round (0.2.5):** the new shell is the last work of 0.2.5. The look is agreed first, one screen at a time, and tests of it come after | Owner; an hour had gone on tests of a layout that then changed twice |
| 2026-12-06 | A test never holds the place of a control on the screen | Owner; a test that breaks when a control moves has the design written into it |
| 2026-12-07 | The new UI is the final one for 0.2.5, closed with a test by hand | Owner |
| 2026-12-08 | On a layout page there is one form for an enclosure; the old form and the old 3D export go | Owner |
| 2026-12-09 | Taking a core out of a cable with a type marks it spare and keeps the type. A cable without a type loses the core | Owner |
| 2026-12-09 | A fault found by hand gets a failing test on the demo project before it is mended | Owner; fixes had passed tests on made-up data and failed by hand four times |
| 2026-12-09 | The version in 0.2.5 is set to 0.2.5 | Owner |
| 2026-12-10 | 0.2.6 is approved: good to draw with, good to print | Owner |
| 2026-12-10 | Each symbol and text height is measured against printed reference drawings at A3, with no one factor for all | Owner |
| 2026-12-10 | A wire's corner is always square, by the longer direction; there is no switch for slanted ones | Owner |
| 2026-12-10 | **UI, second round (0.2.6):** Home as shown; Open and Save use the system's own windows; F fits the whole sheet; the wheel shows each slot's name; Settings says what a project opens on | Owner |
| 2026-12-10 | A terminal has four connection points at its edges, and no wire goes through its circle | Owner |
| 2026-12-10 | A wire's label reads number, potential, size, colour. The kind of numbering is stored | Owner; it is not read off the number's first letters |
| 2026-12-11 | Each sheet of a report is a page of the book with its own number, and each report has its block of numbers | Owner; in a book of schematics every sheet has its number, contents line, revision and references |
| 2026-12-11 | The scheme of revision names is set by the user in Settings; the default is 1, 2, 3, 4 | Owner |
| 2026-12-11 | The drawing area smooths its lines, and falls back where a computer can't | Overseer; poor text on the screen came from having no smoothing, not from the font |
| 2026-12-11 | Jumper bars are drawn between the circles of the terminals | Owner |
| 2026-12-11 | Questions of design are judged first as an electrical engineer using the drawings, and then as a software architect | Owner |
| 2026-12-12 | A revision can be issued again for a small fix, and History says so | Owner |
| 2026-12-12 | A tag or a text is moved by dragging, in Properties or from the wheel | Owner |
| 2026-12-12 | The default text weight is SemiBold, and Publish offers Regular | Owner |
| 2026-12-12 | A terminal has no inside and no outside, and no setting for it under another name. Its rows follow the clamp a wire lands on | Owner; the old idea comes from terminals used only between a cable and a wire, and is wrong for the rest |
| 2026-12-12 | A release has one branch on which everything is finished, and the record version moves once | Owner; side branches that each raised it made one another conflict |
| 2026-12-12 | The working rules stand on one page, `HOW-WE-WORK.md` | Commit "How we work: one page of working rules" |
| 2026-12-12 | The order of releases: 0.2.7 draws everything a real set of drawings needs, 0.2.8 is the file format, 0.3.0 fixes it. Libraries, makers and US standards follow | Owner; fixing the file first would fix its gaps with it |
| 2026-12-12 | There is no Save button. Each change goes to a short buffer and from there into the file by itself; Save As stays | Owner; keeping work must not depend on the person |
| 2026-12-13 | **UI, third round (0.2.7):** what each panel is for is written down before it is built again: connections at Symbol, the Page card folds, and sections can be pinned | Owner; the same facts had stood in several panels |
| 2026-12-13 | At the right are four separate cards, Page, Device, Symbol and Checks, about what is selected | Owner |
| 2026-12-13 | Search is Ctrl+Space, and Ctrl+K stays. Every shortcut is shown in Settings and can be changed | Owner |
| 2026-12-13 | 0.2.7 is approved | Owner |
| 2026-12-13 | A device can be a part of another device, one level deep, and has no tag of its own | Overseer |
| 2026-12-13 | Symbols and terminals are library content that is brought in. From 0.4.0 the program itself has none, and ISO and US are libraries | Owner; people use other symbols, and how one looks is not the program's business |
| 2026-12-13 | The labels of a wire can stand above it or in it, for the project and for a wire type | Owner |
| 2026-12-13 | A second wire at a connection point that is in use joins the first wire with a dot | Owner |
| 2026-12-13 | The BOM's columns are tag, description, maker and its number, supplier and its number, quantity and unit, with groups to choose | Owner |
| 2026-12-13 | A panel layout page has several views, with details at 1:2 | Owner |
| 2026-12-13 | The measure of a drawing is whether a technician can build and find faults from it | Owner |
| 2026-12-14 | Long lists are shown in pages throughout the program, with scrolling as a setting | Owner |
| 2026-12-14 | A part's data is typed where the program uses it, in one shape everywhere. Free text goes only into fields the user has made | Owner; numbered keys had their meaning in how they were spelled |
| 2026-12-14 | Nothing but its identity has to be filled in. Checks say what is missing, by a list of required fields that the user sets | Owner; a drawing is unfinished while it is being made |
| 2026-12-14 | The contact table under a coil is one block that can be moved, drawn from a few small symbols | Owner |
| 2026-12-15 | A company's standard holds the required fields and the names of fields | Owner; this goes over the day before, when they were to be copied from the program's own settings |
| 2026-12-15 | The look of the contact table, the busbar and the page bar of lists is approved | Owner |
| 2026-12-15 | Old files are not read by guessing what a name meant; that code is removed | Overseer; there is no promise to read old files before the first public release |
| 2026-12-15 | **UI, third round, screens:** Settings by topic in groups that fold, a ? menu in the top bar, buttons on Home, and "Issue" is called "Release" | Owner |
| 2026-12-15 | The symbol library is grouped by kind whatever its source, with filters for built-in, imported and the project's own | Owner |
| 2026-12-16 | Wires are not numbered by themselves unless a setting says so. Numbering is a command that follows the settings | Owner |
| 2026-12-16 | The text at a cable's cores is another way to show the cable, in place of the slash and never with it | Owner |
| 2026-12-16 | Wires are numbered by potential first | Owner |
| 2026-12-16 | The link between symbols of one device is stored, and the first symbol keeps the tag | Owner |
| 2026-12-18 | The terminal plan follows the drawing, with nothing internal or external | Owner |
| 2026-12-18 | 0.2.7 is closed, and a full trial by hand follows | Owner |
| 2026-12-23 | ECADCraft is worked on from two computers. GitHub carries the code between them, and each branch belongs to one computer | Owner |
| 2026-12-23 | **Leaving CADCraft:** its own branch beside the other work, merged for 0.3.0. One canvas of our own comes first, as the one door to the drawing code | Owner; the releases go on meanwhile |
| 2026-12-23 | The outputs (PDF, DXF and pictures) go into `dev` as soon as they work, without waiting for the rest | Owner |
| 2026-12-23 | After that there are no more syncs with CADCraft. Shared libraries are updated on our own account | Owner; ECADCraft is a project of its own |
| 2026-12-23 | Before code is written or copied, the shared libraries are looked through first | Owner; most of the text code planned to be copied was already there |
| 2026-12-23 | Nothing has to read older files before the first public release. From that release on, every version opens older ones | Owner |
| 2026-12-23 | 0.3.0 is the program mostly complete, and not only the file format | Owner |
| 2026-12-23 | All open work stands in one place, the roadmap, each item with a number that stays | Owner; agreed work had been lost between several lists |
| 2026-12-23 | Releases are tagged on `dev` after the owner's trial. `main` is brought up only when the owner says so | Owner |
| 2026-12-23 | The copyright line names Carl von Ayres and the ECADCraft contributors. The name stays ECADCraft for now | Owner |
| 2026-12-23 | What a PLC node, a slot and a channel are is agreed | Owner |
| 2026-12-24 | After a command only the checks for what changed are run, and reports are worked out when they are read | Commit "A command is the edit and its record" (FIL-35) |
| 2026-12-24 | **Code reorganised:** the two halves of the work on our own canvas are joined, and CADCraft's programs, crates and documents leave the repository | Commits e1ae744a4 and ba7de57c5; the canvas no longer waited for 0.2.8 (a0c3dfeb1) |
| 2026-12-24 | Work goes into the project file by itself | Commit 2f44e337a; the decision of 12 December carried out |
| 2026-12-25 | The roadmap is reviewed: 193 open items become 138 | Owner |
| 2026-12-25 | **Code reorganised:** ECADCraft moves from its folder inside the old fork to the root of the repository, and `dev` becomes `tools` | Commit b9beeef4c; it holds moves only, so that the history can be followed |
| 2026-12-25 | In the 3D link the 3D program owns where things stand, and ECADCraft can detach a device from it | Owner |
| 2026-12-25 | 3D drawings are kept as one view for each kind of part with the places of the parts, and not as a full drawing at each sync | Owner; "bearable" is not the measure, and files must not grow with every sync |
| 2026-12-25 | A DXF placed by hand stays a plain background with no links to devices | Owner |
| 2026-12-26 | The slow tests run when the owner asks for them | Owner |
| 2026-12-26 | A release is drawn, checked and approved, each with a name and a date | Owner |
| 2026-12-26 | The design of a cabinet's side views is approved | Owner |
| 2026-12-26 | One folder on each computer carries panels between the two programs, and there is one way back: Send to ECADCraft | Owner |
| 2026-12-26 | New projects go into an ECADCraft folder in Documents, and a setting changes it | Commit 7a27e826b |
| 2026-12-27 | **UI, fourth round (for 0.3.0):** three themes from one table of colours, and the page follows the theme. High contrast and a warm theme come later | Owner |
| 2026-12-27 | What Home shows is agreed | Owner |
| 2026-12-27 | A slot of the wheel means the same on every object, and every list's ribbon has one order | Commits "The wheel: a slot means the same on every object" and UI-31 |
| 2026-12-27 | There is one top bar on Windows, without the system's own above it | Owner, after trying it |
| 2026-12-27 | Steps, snapshots and the journal are stored in a compact form of our own; file format 15 | Commit 8763255a0, after the forms were measured on the large project (FIL-5) |
| 2026-12-27 | The bar that joins breakers is called a comb busbar wherever a person reads it | Owner |
| 2026-12-27 | Cabinets bolted together come after 0.3.0 | Owner; the 3D link is enough for 0.3.0 as it is |
| 2026-12-28 | Small faults of pages and prints get a numbered line of their own beside the large features | Owner; they had been lost in notes |
| 2026-12-28 | Changes that come from a review are shown as pictures with the owner's words before they go on the roadmap | Owner; a written line can misread what was said |
| 2026-12-29 | **UI, fifth round (0.3.1 and 0.3.2):** the ribbon of Draw is in tabs, with a button for every command; one card, always in the same place, for every tool that asks something | Commits UI-51 and DRW-48, from the owner's review |
| 2026-12-29 | The lists are called Page browser and Device browser, and the cards Page, Device and Symbol properties | Owner |
| 2026-12-29 | The simulation is for finding faults of logic and of drawing, and is not exact physics. Its kinds of device and their figures are agreed | Owner |
| 2026-12-29 | A run of the simulation is never stored in the project. A test goes in only when a person adds it | Owner; the project's history is that of the drawing, not of trying it out |
| 2026-12-29 | A test in the simulation is a list of things to do and to expect, with many small tests in place of one long one | Owner |
| 2026-12-29 | The simulation can be joined to a PLC: first by ADS, then by OPC UA, both built in and not as plugins | Owner; ADS is quick and simple, and there are no plugins yet |
| 2026-12-29 | **Code reorganised:** the simulation gets a crate of its own, `ecad-simulation`, before 0.3.2 is joined | Owner |
