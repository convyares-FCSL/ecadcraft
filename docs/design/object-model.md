# Object model: what is stored, and how things relate

This note says how ECAD's document holds its objects and why: what each kind of object is, where
its kind-specific data lives, and how objects refer to each other. The crate map and the document's
place in it are in [../developer/architecture.md](../developer/architecture.md); the words are the
glossary's ([../reference/glossary.md](../reference/glossary.md)).

## The principles

1. **Data, not inference.** What something is, and how it relates to other things, is stored in
   its type. No rule walks to a symbol, matches a name or keeps a guess to find out what a device
   is or which device a symbol belongs to.
2. **One struct per object type**, with its own fields. Kind-specific data lives in enum variants,
   so a wrong combination cannot be built.
3. **Shared behaviour is traits** implemented by the types. Each type owns its calculations as
   methods; checks, reports and power summaries call them and never recalculate.
4. **Relationships are stored explicitly**, as IDs, at the level they belong.
5. **Strict words.** An unknown word, field or invalid text in a file is a read error: the project
   opens read-only with a message naming it, and the file is never changed
   (`ecad-model/src/document/strict.rs`, the words check in ecad-electrical).
6. **No free text as a raw `String`.** Every text a person types is a validated `Text<N>` (one
   line) or `LongText<N>`: trimmed, 1 to N characters, with no control, hidden or bidi character
   (`ecad-model/src/naming/text.rs`). A file value not already in that form is a read error.
7. **No compatibility code.** A file of another record version is refused. Fixtures and test files are regenerated;
   there are no shims for other shapes.
8. **No property bags** except display choices and per-object default values. A key that became a
   struct field is reserved: a bag holding it is a read error (`RESERVED` in
   `ecad-model/src/naming/keys.rs`).

Why: when the compiler knows every kind, field and unit, adding one is a compile error at every
place that must handle it. A rule that inferred meaning from a symbol name or a property word
would silently do the wrong thing for the new kind.

## Where the types live

Stored structs and enums are in **ecad-model**. Calculations that need the electrical rules or
tables are traits defined and implemented in **ecad-electrical** on the model's types
(`ecad-electrical/src/devices/traits.rs`: `Supply`, `Load`, `Protects`, `Senses`, `Signals`,
`Contacts`; `circuits/mod.rs`: `Circuit`; `plc/address.rs`: `Addressed`). So a power supply's
available power reads as its own method while Core stays layered. `Bom` (what goes on the bill of
materials) is answered from stored data, so it is in ecad-model.

## The objects

| Object | Stored as | Relates to |
| --- | --- | --- |
| Device | `Device`, with a `DeviceType` | its symbols (representations), its connection points, device links |
| PLC node, slot | `DeviceType::PlcNode`, `PlcSlot` | a slot names its node; channels live inside the slot |
| Wire (conductor) | `Wire` | its two connection points, its place in its net's order, its wire type |
| Route | `Route` | its page and what each end lands on: a connection point, another route, or nothing |
| Net | derived, never stored | from routes, jumper bars, device bridges and continuations |
| Cable | `Cable` | its cores, each naming the wire it carries; its cable type |
| Page | `Page`, with a `PageKind` | its folder, page type, sheet; its location and function |
| Folder | `Folder` | its parent; the number its pages start from |
| Project | `Project` | the location and function lists, revisions, the revision scheme |
| Drawing aid | `Aid`: a continuation or a location box | drawn by a representation; a continuation has a connection point |
| Loose part | `LoosePart` | its location and function; on the BOM, not drawn |
| Enclosure | `Enclosure` | one location entry; its outer size, plate and door, from which the walls follow; its panel layout pages (`PageKind::PanelLayout`); its heat conditions and other loads (`EnclosureHeat`) |
| Panel item | `PanelItem`: a rail, trunking run, cut-out, fitted plate or dimension | its enclosure and face; a footprint may sit on a rail; a rail, run, cut-out or footprint may stand on a fitted plate |
| Datasheet values | `Datasheet` on the device | size, mounting, door cut-out, a strip's pitch; a footprint's outline comes from them; its power values (`PowerValues`): heat loss, currents, derating, cooler or heater (`Climate`), diversity group |
| Potential | `PotentialDef` in the project settings | its prefix, numbering, supply, kind and the device that feeds it |
| Diversity group | `DiversityGroup` in the project settings | its name and how many members are on at once; members name it in their power values |
| Connection point | `ConnectionPoint` | its owner (a device or an aid), its key in the symbol, its role (supply or output side) |
| Representation | a subject, a page, items, a `Role` | what draws a device, wire, cable or aid on one page; a device's footprint (`Form::Footprint`) is one on its enclosure's panel layout page |
| Symbol | `Definition` | declares the device type and the part a placed symbol plays |
| Style records | one struct per catalogue | text style, wire type, cable type, page type, frame, location box, rating table |

## Device and its type

A device holds its tag (a `TagSlot`: none, automatic, fixed or provisional, the state holding the
tag), its location and function (each a `Place`: unset, manual or proposed, the state holding the
entry), its description and part data, its rating note, its values of its [user fields](#user-fields),
and its `DeviceType`.

`DeviceType` has twelve groups, starting from IEC 81346-2's top-level classes: power supply,
protection, switching, sensor, motor, load, indicator, terminal strip, connector, PLC node, PLC
slot, and general. Each group exists because it has fields and methods no other group has; a
group is added only when a symbol needs fields or a calculation no group has. Catalogue products
(one sensor model against another) are part data, never new variants.

**Where a type comes from.** The symbol declares it. Placing a symbol as a new device copies that
type, and only values are filled in afterwards. Adding a symbol to an existing device never changes
the type; changing it is one `ModifyDevice` edit. It is never worked out again from the symbol, the
tag or a property word.

**Ratings are typed fields.** Each group with a rating holds it as typed fields (a breaker's rated
current and curve, a fuse bank's rating per output, a motor's rated power). Text typed as a rating
is read once, at the edge, by the model's one reader (`ecad-model/src/objects/devices/reading.rs`),
which takes each value to a field by the field's type, the same words a field set on its own takes;
`ecad-electrical/src/devices/ratings/` stores what was read for the app, MCP and the symbol
defaults alike, and draws the rating line. Ambiguous input is refused naming what is missing;
text that is no rating at all goes to the device's rating note with the fields left empty. Checks
read only the typed fields.

## User fields

A company has things to say about its devices that ECAD has no field for: a panel row, an asset number, who owns it. Each
type of thing a person fills in has **five user fields**: a device, a connector, PLC (a node or a slot), a terminal block, a
wire, a cable, an enclosure, a loose item, a page and a location.

- **A value belongs to a number, never to a name.** An object holds `user: {"1": "Row 3"}`: a map from the field's number
  (`UserFieldNo`, 1 to 5) to text of at most 256 characters. A blank field is not in the map, and an empty map is not in the
  file. So a rename changes no object, and clearing a name loses nothing.
- **A thing has one map, where the thing itself is stored.** A connector, a PLC node and a slot are devices, so their values
  are in the device's map, and what the device is says whose fields they are (`object_of`): a connector has no device's fields
  beside its own. A terminal block's map is on its block in the strip, a location's on its entry of the tree. A function has
  none.
- **PLC's fields are a node's and a slot's**, one set of names for both. A channel has none: it is part of its slot, and what is
  said of it (description, variable, range) has fields of its own.
- **How many there are, and of which types, is one table** (`ecad-model/src/objects/user_table.rs`): a field more is a number
  more, a type more a row more. Every word, column, default and text of them is made from it, and `cargo xtask layers` refuses
  code that writes a numbered one out.
- **What a field is stands in one rule.** The five of each type are `FieldId`s (`device.user_1`, `wire.user_5`), and their rules
  are with those of every other field (`FieldRules`): the company's in the standard, the project's own over it, each part of a
  rule on its own. A user field's rule holds up to three parts, each left out while it is not said: `name`, `kind` and
  `prints`. It is never `required`.
- **The kind** is text (said by no level: text), a number, or a list with its values. It decides what the entry offers and
  what is told, and changes no value: one that does not fit is kept as typed, and is a row in Checks (`field-misfit`); its
  panel and what a command answers say it too. A unit goes in the name (`Torque, Nm`).
- **Whether it prints** is said once. A device's is the default `text.user_1.show`, which was there before, so its rule never
  holds `prints`; `fieldrule` writes that default. A page's prints where a title block has it, so it has no choice either. The
  other eight hold it in the rule:

  | Of | Where it prints |
  | --- | --- |
  | A connector | Beside its symbol, as a device's. A page or a symbol can say otherwise with `text.user_1.show` |
  | A PLC slot | In the name block of its frame, after its part number; beside its symbol where the frame is not drawn. A page or the slot can say otherwise, as above |
  | A wire, a cable, a terminal block | A column of its ready-made list, while the project has not changed that list's columns |
  | An enclosure, a loose item | The same, of the parts list |
  | A location | After the name on its box |

- **No name, not shown.** A field with no name is on no panel, list or report, and Settings says how many objects still
  have a value in it.
- **No value is read by ECAD.** One that it must sum or check is a field of its own type, not a user field.
- **Commands** name a field by its number or its name: `setprop` with the key `user.1` or `user.Panel row` on a device, a cable
  or a wire, and `user: {"1": …}` in `pageprops`, `enclosure`, `bomitem`, `designationedit` and `stripposition`. A list or report
  column keeps the field's word (`device.user_1`), so a rename keeps the columns that were chosen. So does a title block's field
  (`page:user_1`).
- **A list of several types** (the device list, the parts list) has one column for a name: each object shows its own type's
  field of that name. The column is the field of the first type that has the name, in the order the list has its types, so a name
  only a connector or a slot has is a column too. A column chosen on a report stays that field while others take its name.
- **A merge** of two branches takes each number on its own. Two devices, cables, terminals or locations made one keep the values
  of the one that stays and take the other's where it has none.

## One device, many representations

A device is one thing however many symbols draw it: a contactor's coil on one page and its contacts
on two others are three representations of one device. Each representation's role records the part
it plays (`PartRole`: the head, a contact, and so on), set when the symbol is placed and stored. A
symbol representation without connection points shows its device's own definition; one with
connection points may show any embedded definition, and its connection points place the device's
connection points in that definition's frame, so they follow the symbol when it moves or rotates
(invariant I14 in `ecad-model/src/document/invariant.rs`). A device may have any number of
representations, of any definitions. Schematic and panel views of one device are two
representations, not two devices.

## Wires, routes and nets

What a person draws is a **route**: lines on a page that join connection points and each other.
Routes decide which connection points are on one net, nothing more. The physical **wires** run
between two connection points of the net, never to a T or a dot, in a stored order that ECAD
proposes and the person may reorder. Junction dots are drawn from the routes, never stored. How the
order is proposed and kept is in [nets.md](nets.md).

## Relationships at the right level

- Parent to child: a device to its symbols; a terminal strip to its terminal blocks; a PLC node
  to its slots (the slot names its node); a slot to its channels.
- Typed links between siblings sit at project level: `Document.device_links`, each with a kind
  (belong together, mechanical interlock, auxiliary block) and two devices. A link tells the person that the two belong
  together: both devices show it, a click goes to the other, and no rule reads it. A linked device cannot be deleted until
  its links are removed, so every delete removes them first.
- The project holds the location and function lists; devices, pages, boxes and cable ends refer to
  an entry by ID, so renaming a tag is one edit. No box ID is stored on a device: a box proposes
  its location to the devices inside it.

## Units and angles

Quantities have types (`Mm`, `Metres`, `Amps`, `Volts`, `Watts`, `Celsius`, `Percent` and more, and
a rated voltage that is AC or DC), so a value cannot be read in the wrong unit. Stored angles are
radians; commands take degrees and convert at the boundary.

## Ops change whole objects

Typed objects change through whole-object ops (`ModifyDevice`, `ModifyWire`, `ModifyCable`,
`ModifyPage`, `ModifyProject`, `ModifyAid`, `ModifyLoosePart`, `ModifyEnclosure`, `ModifyPanelItem`), each holding the object before
and after. The file records only the fields that differ ([Changed fields](../reference/file-format.md#changed-fields)):
one general comparison of the object's record does it for every kind, and reading a step back makes the op whole again from
the state it applies to. `SetProperty` remains only for display choices and per-object defaults. A new op is
added only when existing ops cannot express a change cleanly.
