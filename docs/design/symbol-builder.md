# The symbol builder and smart symbols

How a person draws a symbol, and how one symbol stands for many sizes of the same thing. The code is in `crates/ecad-app/src/library`.

## Three sides

A symbol has three sides, picked at the top of the builder: **Symbol**, **Panel** and **How it works**. A plain symbol needs the first only,
and nothing of the other two is asked of it.

| Side | What it holds | Where it is kept |
| --- | --- | --- |
| Symbol | The drawing, its connection points and texts, and the smart options | The symbol |
| Panel | How it mounts, its real size, and, once turned on, which terminal is where on its front | The symbol |
| How it works | What it is in a circuit, its positions, and where each contact closes | The symbol, as its [behaviour](behaviour.md) |

## Where its buttons are

They stand on the ribbon, in Library's Symbols tab, in place of New, Edit and Place for as long as a symbol is open. So no bar stands beside the drawing, and no
button for the symbols in the browser is live over one that is being drawn. Which groups are there follows the side:

| Side | Groups |
| --- | --- |
| Symbol | Symbol, Draw, Add (connection point, text slot, origin, contacts, repeat), Modify |
| How it works | Symbol, Pick, Its positions |
| Panel | Symbol: its front is set in the panel at the right |

- **Symbol holds Save to project, Save as new and Close, and never folds,** so saving is in reach at any width and on every side. A grey Save says what is missing.
- **A draft is never lost by leaving it.** Another tab shows what it says while the symbol waits, and Close keeps what was changed among the drafts. Only
  Discard, in the list of drafts, throws one away.
- **Undo and Redo are the draft's while it is on the screen,** by their keys and by their buttons.

## Smart options

They stand on the ribbon and at the right of Symbol, each a button until it is added. A symbol with none is drawn as it always was.

**Contacts** are ready drawn. Each is open or closed at rest, and its numbers follow from that and from its place: `13 14`, `23 24`, or `11 12`, `21 22`.
Contacts are a list: one is added at the end and taken away from the end, never from the middle. The link between them draws itself.

**Repeat** draws a part of the person's own drawing many times. What a line, a text or a connection point does is one of these:

| It | When there are more |
| --- | --- |
| is drawn once | It stays as it is. This is what every part does until something else is picked |
| Repeats | Drawn again for each, one spacing further on |
| Between | Drawn from each to the next; not at all when there is only one |
| Stretches | Its far side moves out: a box or a busbar that grows |
| Goes to the end | Moves out by as much as was added |

With it go the direction (across or down), the spacing, how many there may be (`1-12`, or only `9, 15, 25`), how many it starts with, and how its
terminals are numbered: counting on, by tens (`13`, `23`), with a number behind (`L1`, `L2`), or all alike. What joins one to the next, and a box round
them, are found by the program when Repeat is added, and a person changes what is wrong.

**A terminal is known by its place, never by its printed number.** Its key is made of the key it was drawn with and which one of the repeats it is in, so a wire stays on
its terminal when more are added, and when a contact is changed from open to closed.

## Positions

Positions are part of How it works. They are said once, for the drawing and for the simulation. A person picks a position and clicks a contact, which closes or opens there;
no table is filled in. One position is at rest: pages and prints draw the symbol in that one. A contact clicked there becomes one that is closed at rest.

- A switch of two positions that springs back is a push button, and one that stays is a switch. One of three or more is a selector.
- A breaker has off, on and tripped; a coil and a sensor have at rest and worked. Their positions are fixed.
- The position at rest is stored as position 0, and the others follow in the order they stand in.

## What is stored, and where

| Where | What | Left out |
| --- | --- | --- |
| The symbol | What was drawn once; the repeat with its direction, spacing, numbers allowed, number it starts with and how terminals are numbered | A plain symbol |
| Each graphic and connection point of it | What it does when there are more | It is drawn once |
| The symbol | Its ready contacts: where the first stands, their spacing, what works them | It has none |
| The symbol's behaviour | The positions each contact is closed in (`closed_in`, the one way to say it); the names of the positions, or how many there are, never both; which is at rest | At rest is 0 |
| The symbol | Its panel side: size, shape, mounting, rail position, door hole and depth behind, in the types of a device's datasheet, and a seat for each terminal on its front | Nobody said it |
| The symbol | Which drawing it is made for | A schematic |
| A placed symbol | The number of its repeats, and which contacts are drawn there, by contact number | As the symbol says |
| The device's behaviour | The positions a contact is closed in | As the symbol says |

- **Which contacts are drawn is the placed symbol's, as one relay can show three poles on one page and two contacts on another.** Where a contact closes is the
  device's, as it is the same contact wherever it is drawn.
- **A kept picture is found by its symbol, its number and its contacts** (`ecad-model/src/document/pictures.rs`). One placed symbol changed works out one; a wire works
  out none. A test counts them in a small project and one ten times the size.
- **Of the panel side the device's own values come first, then its symbol's** (`Document::sheet_of`, the one place a layout asks). A part says no size
  yet; it goes between the two once it does. Nothing is copied onto the device, so a new version of the symbol reaches every device that says nothing.
- **A front is a box with its tag until it is given terminals**, by its symbol or on the device. One with no place is not drawn and not guessed.
- **Where a device stands on its rail is worked out** from the rail and the rail position (`Document::middle_of`, the one place that does), so another
  value moves what is shown and no device has to be placed again.
- **A terminal strip takes nothing of it.** One terminal's size says nothing of a strip, which is as long as its positions.
- **Which drawing a symbol is made for is said by whoever draws it** (`drawn_for`: a schematic, left out; a single line; a panel), and never worked out
  from its group or its name. One for a single line goes on a [Single-line page](single-line.md) and
  nowhere else: in a schematic a line to it would count as a wire. One for a panel goes on no page yet.
- **Nothing is stored twice.** A symbol's picture is worked out from the above and kept, one for each symbol, number and set of contacts in use. Whoever
  asks what a placed symbol draws is given that one.

## The grid

One drawing of a symbol serves both grids, millimetres and inches.

- Every connection point is a whole number of steps from the symbol's origin.
- A step is 5 mm in a millimetre project, and 0.2 in (5.08 mm) in an inch project. The whole symbol is then drawn 1.6 % larger there, its texts too.
- So a symbol's file is written in millimetres with 5 mm for a step, and there is no second file for inches.

**Built:** the built-in symbols keep to the steps, which a test holds, and both kinds of project place them so: a placed symbol stores how large it
is drawn, 1 in a millimetre project and 0.04 in for each millimetre in an inch project. The page snaps to the same step, **Make symbol** reads a
drawing back by it, and a new wire lands, joins and runs by distances in the page's own unit. **Not built** in an inch project: the rows of a PLC slot,
the gaps of texts and labels, and what a wire keeps clear of as it is moved still go by millimetre numbers (SYM-8).

**What working out a picture may cost:**

- It reads that symbol, its number and its contacts, and never goes through pages, devices or other placed symbols.
- A kept picture is found directly by symbol, number and contacts.
- A change to one placed symbol works out one picture at most. An edit to a symbol redoes the pictures of that symbol that are in use. Where a device says
  otherwise in which positions a contact is closed, those of its own placed symbols are redone. Any other edit works out none.

What tests hold:

1. A key that place gives can't be typed by a person: `2-2` is refused where the repeat would make it.
2. The same symbol placed twice on one device has points of its own each time.
3. A lower number is refused while a wire is on a terminal that would go, and says which.
4. The pictures worked out are counted on a small project and on one ten times its size: the same edit gives the same count on both.
5. Every new field goes through the project file, the library file and its text folder, a merge, and the inspector's Raw and Readable views.
6. Saving a symbol with how it works is one step to undo.
