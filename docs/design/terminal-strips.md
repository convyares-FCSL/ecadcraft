# Terminal strips: why the model is shaped this way

A terminal strip (`-X01`) is a tagged run of terminal blocks on a rail, with its accessories and jumper
bars. This note says what is stored, what is derived, and why. How to place and edit strips is in
[`../user/terminal-strips.md`](../user/terminal-strips.md); the words are in
[`../reference/glossary.md`](../reference/glossary.md).

## A strip is one device, its blocks are connection points

There is no strip object. A strip is a **device** whose definition is a terminal block starter, and
each drawn level of a terminal block is one **connection point** of that device, drawn by its own
symbol. The strip's tag is the device's tag.

Why: a strip is bought, listed and numbered like any device, and its blocks are drawn wherever their
circuits are, on many pages. The device model already gives one tag, many symbols on many pages, and
references between them. A separate object would have needed its own copies of all of that.

The strip's typed data (`TerminalStrip` in `ecad-model`) is what is on its rail, in order, and the jumper bars over it.

## What is on the rail: one list of items

`TerminalStrip.items` is one ordered list. **Its order is the order on the rail.** Each **item** is one thing a technician
clips onto the rail, with an id of its own that never changes, and it says what it is (`StripItemKind`):

| Item | What it holds |
|---|---|
| **Terminal block** (`TerminalBlock`) | its position label; its type (the library entry); its function: feed-through, PE, disconnect, or fuse with the fuse's rating; whether it carries a marker; whether a terminal plan starts a new sheet at it; its own part, when it is not bought as its type is; its own numbering, when it differs from the strip's; its levels' own labels |
| **Accessory** (`Accessory`) | which: end stop, end plate, partition, strip label, test plug, shield clamp, or a name typed for any other part (`GapItem::Custom`); whether it closes the strip (it stays last when terminal blocks are added); whether the strip's rule placed it |

- An accessory is where it is in the list. "After 4" is what a person says for "the next thing on the rail after 4"; it is
  read from the order and stored nowhere. Erasing terminal block 4 leaves the partition on the rail, now after 3.
- A **marker** is a mark on its terminal block, not an item: it clips onto the block and takes no place on the rail.
- **So many per strip** stays a part line, not an item: marker cards (`marker_card`), the length bars are cut from
  (`bar_length`), and what each kind of accessory and each terminal type is bought as (`parts`, `terminal_parts`). Nobody
  puts those at a place on the rail.
- What a terminal block does to its wires is stated in its function, never worked out from the strip's main part or from a
  label.

**Drawn, spare, named.** A terminal block is in the list when it is drawn, when the strip offers it and nothing draws it yet
(a **spare**), or when a jumper bar joins it. The offer says how many of each type there are; a spare's own item says which
number or name and type it has, so spares of several types stand in any order and with gaps between. A new spare takes the lowest free number. Placing the symbol of a spare position takes the item that is there, with what it holds.

**Connection points stay the strip's**, and each says which terminal block (its label) and which level and clamp (its key)
it is. The item does not list them again: the same fact in two places would have to be kept equal by every edit, undo and merge.

**Kept in step.** Every edit and every merge ends with one pass (`terminal_strips/items.rs`) that makes the list agree with
the drawing in the same transaction: a relabelled block keeps its item, a new one is put at its place in label order, and an
erased one leaves the list. So one undo undoes both.

**Merging two branches** goes item by item, by id. Changes to different items, or to different fields of one, both stay; items
added on both branches are both kept. Two terminal blocks that end up with one label become one item, and the Checks list
shows the level drawn twice. Two new jumper bars with one number are both kept, the other branch's with the next number.

## Positions and levels

- A **position** is one terminal block on the rail: the strip's connection points that share one
  position label (`3`).
- A **level** is one deck of a position. Each level has **clamps**, the places a conductor lands, and each
  clamp is a connection point keyed `.n.c` (level n, clamp c). Clamps are numbered 1… in the order of the
  symbol's points, and every built-in level has two: clamp 1 on the top or left of its symbol, clamp 2 on the
  bottom or right. A level that does not break the net joins its clamps inside the block (its definition
  bridges them). A symbol may have more: plans and the strip page have two sides, clamp 1's and the rest's, and a conductor from
  clamp 3 on says its clamp with its wire number, at the terminal (`SideCell::number_said`), so none is left out and none
  reads as a clamp of the far end. A key that does not start with `.` is level 1, clamp 1. A level drawn with fewer than two
  clamps is a Checks error (`level-one-clamp`): where its conductors land cannot be told apart, so nothing is
  guessed.
- A feed-through or PE terminal block has four points on its circle, keyed `.edge.n`, `.edge.e`, `.edge.s`,
  `.edge.w` (level 1), with its one position label. Its definition bridges the four, so they are one net, and the
  terminal plan reads them as one row. Why: a wire ends on the side it comes from and never crosses the circle. The
  key says the clamp as data: N and W are clamp 1, S and E clamp 2 (`Compass::clamp_number`).
- A terminal block has **no inside or outside**. The terminal plan, its reports and the drawn strip list each
  conductor under the clamp it lands on, read from its connection point's key; nothing is guessed from
  locations, cables or the direction of a wire. A new-number block gives the new number to the wires on clamp 2.
- **Swapped**, a terminal block's symbols are turned over where they are, and each connection point keeps its wire and its
  place on the page and takes the other clamp's key. Why not move the wires to the other points: a wire would then be
  another wire, and its number, type and cable core would have to be found again.
- **Made a level** of the terminal block before it, or a terminal block again, and **made a device**, it is the same: its
  symbol becomes the one of its new type where it is, and its connection points keep their identity, with a new key, label or
  owner. A pass-through block has four points and a level two, so the sides no wire is on go, or come. Which pairs make a
  type is a table of the catalogue's types (`levels_apart::JOINED`), and no other pair is allowed.

Why the position label on every level, and not `1.L` as the label: renumbering, accessories, jumper
bars, spare positions and the BOM all work by position. Keeping the position label shared makes them
work per position unchanged; the label a person sees is derived. Why the dot in the key: it lets
`ecad-model` tell a level from a plain point without knowing the catalogue.

The **shown label** of a level is the terminal block's own label for it (`TerminalBlock.levels`) when set, else
the position for a one-level type, else position + separator + level name (`1.L`). The separator and
level names are registry defaults, resolved strip → project → built-in, so a house style can rename
levels without touching any jumper bar (levels are stored as numbers).

## Terminal block types are catalogue code, not defaults

A terminal block's type is stored on its item: the one its symbols draw, and for a spare position the one it
was inserted or pasted as, else the one the strip's offer gives it. The catalogue (`terminal_strips/terminal_blocks.rs`) holds what a part **is**: its
starter, offer code, levels, internal bridges, whether it breaks the net, and where the PE mark goes.
These are facts about a physical part, so they are code, not registry entries; only names, BOM
descriptions and the separator are defaults.

The types are: feed-through, PE, two-level, two-level bridged, three-level, L/N/PE, sensor,
disconnect and fuse. When the levels of one position are drawn with symbols of different types, the
first drawn level decides and the Checks list says so. Adding a type is a catalogue row and its
starters, with no change to the file.

**Disconnect and fuse levels break the net**: their clamp 1 and clamp 2 are two connection points, two
nets and two wire numbers, and nothing joins them. A jumper bar or internal bridge never crosses from
one clamp to the other; a jumper bar item names clamp 2 as `3.1/2`. This is the physical truth of the part: opening the disconnect separates the circuits.

## Three ways blocks are joined, kept apart

1. **Internal bridges** belong to the type (the bridged two-level block joins its decks inside). They
   are stored as the bridges of the level symbol's definition and join only the levels of the same
   position. Two positions of a bridged type stay two nets.
2. **Jumper bars** are parts on the strip (a plug-in or screw bridge). See below.
3. **Wire bridges** are real wires whose two ends are on two blocks of one strip (`bridge`, Draw
   Bridge). A bridge made of wire is a wire: it stays in the wire report, can be erased and undone,
   and nothing in the file says "bridge"; it is recognised from its two ends.

Keeping them apart matters for the BOM and for the person reading the plan: a jumper bar is bought,
a wire bridge is cut from wire, an internal bridge comes with the block.

## The jumper bar model: owned by the strip, never a conductor

A jumper bar joins positions of one strip electrically: one net and one wire number, with **no
wire**. It is the strip's data (`TerminalStrip.jumper_bars`, by number), typed:

- It lists every end it joins (`JumperBar.ends`): the item's id, a level and a clamp. Renumbering, relabelling and moving
  terminal blocks never touch it. It joins what it lists and nothing else: a terminal block drawn later between two joined ones
  is not joined until the bar is extended.
- People read and type it as text, worked out from the order on the rail: `1-4` is a run, `7, 9, 11` a skip bar, `1.2-8.2`
  a run on level 2, `1.1-1.3` a run of levels of one block (a cross-level bar). To join only some levels of a block, name each
  (`2.2, 2.5`: the + level of both decks of a two-deck sensor terminal block, not the levels between).
- Typing a position the strip does not have yet puts an undrawn terminal block in the list for the bar to join; the Checks list
  says the strip lacks it until it is drawn.
- A bar may have its own part (a red bar for 24 V, a blue one for 0 V); each field it leaves blank takes the
  strip's jumper part's, then the project's (`PartLine::over`).
- `<n>` is given when the bar is made (highest + 1 on the strip) and is never reused while the bar
  exists, so it names the bar in selection, MCP and merges.

`ecad-model`'s connectivity reads the bars (catalogue-free) and joins the connection points they
list. A bar that names an item the strip does not have, or lists one end twice, is refused
when the file is read and when an edit is committed. A jumper bar edit touches the nets
of every block in the bar before and after, so the wire numbering pass merges or splits wire numbers
in the same transaction, and one undo undoes the bar and its numbers.

Why owned by the strip and not drawn as a wire: the designer's reference drawings show jumper bars as
part of the strip, the BOM needs them as parts counted in bars, and a jumper bar joins blocks that are
often drawn on different pages. A wire would need a route on one page. Spare positions may be in a
jumper bar (the bar is bought for them); only drawn blocks join nets.

**Drawn, never stored.** On every page that shows blocks of a jumper bar, a dashed line is drawn
between them in plan order (from circle to circle, edge to edge, never inside a terminal's circle), derived on each draw and never editable as geometry. Overlapping and skip
bars run in **lanes** (greedy by first position, then number; a bar starting where another ends meets it and shares
its lane), offset so they never cross. On a terminal that breaks the net the line is at the point of the clamp it joins,
wherever the symbol's turn puts it. Bars that are not joined never lie on one line where their ends meet, face each other or
overlap, whatever strips they are on: a bar that passes, or has a stub toward, a terminal it does not join is raised to a
line of its own, away from the terminals and from their break, with a dot on exactly the terminals it joins; one that
only ends beside another bar, has a stub that reaches a terminal it does not join, or would run through a PE terminal's earth mark, is raised the same way. Any other bar alone in
its row stays at the terminals, without dots. The plan's
jumper bar column and the strip page lane them the same way over their own rows, which list every level: two bars that
pass one row are on two lanes whatever levels they are on, so a bar's dots are its own. On a strip page, a bar past a
terminal that breaks the net runs along the edge of the clamp it joins, with the break and the number between the two
sides, and a wire bridge runs the same way, next inside the bars. Where a bar continues past the
blocks shown on a page, a short stub runs on, as the reference convention does. Erasing a line deletes
its jumper bar, saying so.

**Made where you draw.** The Jumper tool (`jumperbar`) feels like drawing a wire: each pick adds the
positions from the previous pick on its level (or only the pick, with Skip); a pick on another level adds only
that level, never the levels between, and a first pick on an existing bar
extends it. The same `jumperbar` command takes typed positions too, so scripts and agents make the same
bar. Making bars only from a table was considered and rejected: the designer could not make or
see a bar where they draw.

**Bought in bars.** Per jumper bar, bars = ceil(span / bar length), where span counts positions in
plan order (spare included, accessories not); the bar length comes from the strip, then the project,
then the built-in default.

## Accessories are placed, never inferred

End stops, end plates, partitions, strip labels and any other part on the rail are items of the strip; a marker is on its terminal block. Nothing is
placed until a person asks:
the designer decides, and the plan, the BOM and the strip pages read what they placed. Missing part
data and odd placements are Checks rows; nothing is refused because of a check.

**Ticks at the ends.** The strip list has a tick for an end stop at the start, one at the end and one for the end plate. A tick is read
off the items and stored nowhere: it is on while the accessory is there, whoever placed it, so the plan, the BOM and the tick cannot
differ. An end plate put on this way closes the strip (`Accessory.closes`), before its end stop, and the rule takes it as the plate of
the last terminal.

**By rule, when asked.** Four defaults (`terminal_block.rule.*`, company standard, project or strip, each off until ticked)
say what a strip gets: an end stop at each end, an end plate after each row of one type, a partition between two potentials or
two types. `placebyrule` places them on the strips named and marks each one (`Accessory.by_rule`), so asking again moves or
takes off only those; what a person placed stays, and where it is what the rule wants no second one is added. A partition is
never put where a jumper bar passes. The strip's model counts what it lacks against its rule, which is the check
`strip-rule-not-followed`; with no rule set there is nothing to lack. Why a mark and not a comparison: a partition a person put
where the rule once wanted one would otherwise be taken off with the rule's.

## Strip parts are typed, with one inheritance rule

What a strip buys besides its main part is typed data: `TerminalStrip.parts` (each accessory part, by
`StripPart`; one of a name of its own by that name, so that all of one name are one part), `terminal_parts` (each terminal type's part, by the type's library entry, `TerminalTypeRef`), and
the sizes `bar_length` and `marker_card`. The project's defaults for every strip are `ProjectSettings.strips`
(`StripDefaults`). A blank field of a strip's part takes the project's field (`PartLine::over`, the rule written
once in `objects/parts.rs`), and the Device panel shows the fields that came from the default as inherited. The
project's supplier, order code and description go with its part number: a strip part with no part number of its own
takes them, and one with its own part number takes them only when it is the project's (another part number is another
part).
Feed-through's part is the strip's main part. One terminal may have a part of its own (`TerminalBlock.part`), over its type's by the same
rule: the BOM counts it as that part and its type as one fewer. It goes when the terminal is drawn as another type.

A terminal type is named by its library entry (the same identity a symbol uses), not by a list of catalogue
types compiled in: from 0.5.0 the base ships no terminals and they are imported. The commands refuse an entry the
project's libraries do not have. The commands are `strippart` (a part, on a strip or the project) and `strip`
(the offer and sizes); the old free-text keys are refused by `setprop` with the command to use.

## The terminal plan is derived

The terminal plan (`stripplan`) and the strip pages are built from the drawing every time, never
stored. Each row is one level, grouped by position in plan order; a position whose type has more
levels than are drawn shows **free** levels; positions the strip offers (`12`, `12+2PE`, `12+2PE+4x3`)
with no drawn block are **spare**. Counts and BOM quantities are in positions.

Which side a wire is on is the clamp it lands on in the drawing: clamp 1's wires are on one side of the row,
clamp 2's on the other. What a wire is (a cable's core or a single wire) and where its far end is never decide a side.

The row is laid out **clamp 1 | strip | clamp 2**, mirrored, with the fields a person may edit (the
position, a level's own label, a fuse rating, jumper bars, accessories) kept visibly apart from the
derived ones. Strip pages draw the same rows, either as a table or as the strip graphic
(`terminal_block.plan.style`, resolved page → project → built-in).
