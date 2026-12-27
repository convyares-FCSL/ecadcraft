# Fields

Every field ECAD stores, by object type: whether it is **typed** (ECAD reads it: sums it, groups by it, checks it,
prints it in a fixed column) or a **user field** (one of five whose name you choose, shown and exported, never read), and
whether a complete object needs it by default.

Nothing but an object's identity is required to store: any other field may be blank while the design is being built.
Whether an object is complete is a Check, set per field in **Required fields** (Settings ▸ Checks, typed
`fieldrule`; see [Checks](../user/checks.md#required-fields)). Each field may also take a **display name** there (a
company may call Supplier Part No "Article No"); the stored field keeps its own. The name is used in the Checks
list's words, `fieldrules`, report and generated page headings, the CSV, the Wires and PLC tabs' columns and the
device, cable and panel part editors' labels
([Checks](../user/checks.md#required-fields) lists which columns).

Each field's rule (Required, display name, either or both) is kept at two levels: the company's, in the project's
standard (`Standard.fields`), and the project's own over it, in its settings (`ProjectSettings.fields`); a level with
no rule for a field takes the one below, down to the built-in below. **Apply company defaults** (`applyfielddefaults`)
removes the project's rules in one step. Fields are named by a fixed word (`part.supplier_part_no`; `fieldrules` lists
them).

## Shown names

**This list is the one source for the words a person sees.** Every panel, table, printed page, CSV heading, Checks row
and guide uses the shown name, and a new field is named here first. The stored and typed words are the
same names in snake case (`manufacturer`, `supplier_part_no`, `pack_size`; `part.supplier_part_no` in a rule): ids, never
shown as they are. In the code the names are
`FieldId::label` (`ecad-model`), an English key the locale files translate; a test fails when a message in any
language has a second word for a part's field.

| Shown name | What it is | Never shown as |
| --- | --- | --- |
| Tag | What names a device, cable, strip, loose BOM item or other tagged object, `-K01`; and a location or a function, `+CP1`, `=PUMP`. One inside another has the tag of its own level, and its **full designation** is the tags from the top down, `+SITE+CP1`. Nothing else is a tag | Name, Reference; Code |
| Description | What it is, in words: a location's is `Main room` | |
| Manufacturer | Who makes the part | Maker |
| Manufacturer Part No | The manufacturer's number for it | Part number, on its own |
| Supplier | Who it is bought from | |
| Supplier Part No | The supplier's number for it | Article number, Order code |
| Datasheet | The web address of the manufacturer's page or document about a part: only the address is kept | Data sheet, URL |
| Link | The web address of the company's own place for a part, such as SharePoint | Web link, URL |
| Qty | How many, or what length | Quantity |
| Order qty | What to order for a row's Qty: whole packs of one size (`3 packs of 5`, `2 × 100 m`), or an order typed (`14`, `1 x 25 m reel`) | Quantity to order |
| Contacts | The contacts one of a part has: `3P+1NO+1NC`, `53/54 NO` | |
| Unit | What Qty counts: `each`, `m`, `length of 2 m` | Style; pcs |
| Kit | The name of the parts bought together as one kit | |
| For | The fuses or terminals a part line is for, `1-3, 5`: its Qty is then per each | |
| Pack size | The sizes a part is sold in: `1, 5, 10`, or a reel's metres | Pack |
| Include in BOM | Whether the BOM lists it | Exclude from BOM |
| Supplied | Whether a cable is bought premade or cut from a reel | |
| Consumable | Whether the BOM lists it with what is cut or used up | |
| Stock length | The length one piece is sold in, for a part cut to length | Bar length |
| Cut lengths | The lengths to cut from the pieces bought | |
| Gland size | A gland's thread size: `M20`, `PG16` | Gland, on its own, for the size |
| Cable diameter from, Cable diameter to | The thinnest and thickest cable a gland takes, in mm | Clamping range |
| For shielded cable, For armoured cable | What a gland type is made to connect | EMC, SWA |
| Armoured | A cable type with armour | |
| Shield connected inside | A cable end whose shield is joined to earth inside the enclosure, not in the gland | |
| Size | A conductor's cross-section (a wire's, a core's, a cable type's), as a heading or a field; a sentence may say cross-section | Cross-section |
| Function | What an object is for, the IEC 81346 `=` aspect; nothing else is a function | |
| Location | Where it is, the IEC 81346 `+` aspect | |
| Custom | The choice, on a list of types, for values typed on that one cable, gland or wire; **Save as type** puts them on the list | Other, Manual, Own |
| Part type | What a part line is on its device: **Main part**, or what an accessory is ([Part type](#part-type)) | Type, on its own; Accessory type |
| Device type, Cable type, Gland type, Wire type, PLC type | Always in full; PLC type is what a PLC slot is (`CPU`, `DI`, `AI` …) | Type, on its own; Category, Wire style (for a wire type); Card type, Slot type, Card function |
| Node | A collection of PLC slots ([PLC](../design/plc.md)) | Rack, Station |
| Network connection | One place a device joins a network: its network, name, address and ports ([Devices](../user/devices.md#network-connections)) | Protocol, Fieldbus, for the field |
| Slot | One collection of terminals in a node: a "16x DI" | Card, Module |
| PLC variable | The name a channel has in the PLC program | PLC tag, Tag |
| User field 1 to User field 5 | A field of your own on a device, cable, enclosure, loose item or page, in Settings; everywhere else it is shown by the name you give it, and not shown while it has none ([User fields](../design/object-model.md#user-fields)) | Custom field, Attribute |

A part is described the same way whatever it belongs to: a terminal, a PE terminal, an accessory, a cable, an
enclosure and a connector all show **Manufacturer** and **Manufacturer Part No**, under a heading that says which item
it is, never "PE maker" or "Terminal part number".

**Style** is how something looks (a wire label's, an arrow's), never a property of a part.

A sentence may write them out ("the manufacturer part number is blank"). A project's display name replaces the shown
name wherever the field appears.

"Required" below is the built-in: **yes** (listed in Checks when blank), **no** (offered, off), or
**identity** (always required, not a Check). A user field is **never** required.

## Device

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Description | typed (none at placement; lists and the BOM show the symbol's name meanwhile) | yes |
| Location, function | typed (entries of the project's lists) | yes |
| Device type and its rating fields (current, voltage, curve …) | typed, per device group; a device has only the ones its kind takes | yes (the group's rating) |
| Has polarity (it works one way round only) | typed (as its symbol unless set) | no |
| Part of (sub-part's device and name) | typed | no |
| Datasheet values: size, mounting, cut-out, pitch | typed | no (yes for devices in a panel) |
| Images | typed (links to the project's images) | no |
| User field 1 to 5 | user | never |

### Device main part and accessories

One shape for both (an accessory also has a kit, the sub-items it is counted per, a connector half and a part type).

| Field | Kind | Required |
| --- | --- | --- |
| Manufacturer | typed | yes |
| Manufacturer Part No | typed | yes |
| Supplier | typed | no |
| Supplier Part No | typed | no |
| Description | typed (a main part may use the device's) | no (yes for an accessory) |
| Qty | typed | yes |
| Unit (each, m) | typed | yes |
| Pack size (one or several) | typed | no |
| Include in BOM | typed (blank: it is) | no |
| Consumable | typed (blank: a rail, trunking run and busbar are, anything else is not) | no |
| Stock length (for a part in metres) | typed | no |
| Datasheet, Link (`http://` or `https://`) | typed | no |
| Kit, For (the sub-items) (accessory) | typed | no |
| Connector half (accessory of a connector) | chosen: the socket half or the plug half (blank: the first drawn) | no |
| Part type (accessory) | chosen: a built-in kind or one of the project's list; or typed: a name of one's own | no |

#### Part type

A device has one main part; every other line is an accessory. Which line is the main part is where it is stored, so its
part type reads **Main part** and is no choice. An accessory may say what it is:

| Part type | Word | For example |
| --- | --- | --- |
| Contact block | `contact_block` | An auxiliary contact block on a contactor |
| Suppressor | `suppressor` | A coil's diode, varistor or RC unit |
| Operator or handle | `operator` | A push button's head, a switch's door handle |
| Fuse | `fuse` | Fuse inserts |
| Memory card | `memory_card` | A PLC's card |
| Plug or connector | `plug` | A mating plug, a crimp contact |
| Marker or label | `marker` | A tag plate |
| Cover or barrier | `cover` | A terminal cover, a phase barrier |
| Mounting | `mounting` | A rail adapter, a bracket |
| Spare | `spare` | One more of a part, kept on the shelf |
| Custom | `custom:` and the name | Any name typed; **Save as type** puts it on the project's list of part types |

- Blank shows as **Accessory**. Nothing asks for a part type: no check, no `?`.
- It is chosen, never worked out from a description.
- It changes no quantity, neither **Consumable** nor **Include in BOM**, and not what is ordered: one part with two part
  types is one BOM row, whose cell lists both.
- An accessory of a saved part type is linked to it, so a rename on the list shows on every accessory that has it. Deleting
  the type leaves them its name as one of their own. A name that is put on the list links the accessories that have it.
- A terminal strip's end plates, end stops and markers are placed on its rail and have kinds of their own
  ([Terminal strips](../user/terminal-strips.md#accessories)); on the BOM their part type is Accessory.

### Device connection point

| Field | Kind | Required |
| --- | --- | --- |
| Takes (how many wires) | typed (two unless its symbol or the device says otherwise) | no |
| Polarity (+ or - of a DC device) | read from its symbol (blank: it has none) | no |
| Side (supply side or output) | typed, a power supply's, transformer's or protective device's only | no |

## Loose BOM item

| Field | Kind | Required |
| --- | --- | --- |
| Item id | identity | identity |
| Part (as above: description, manufacturer, manufacturer part number, supplier, supplier part number, quantity, unit, pack sizes, include in BOM, consumable, stock length, datasheet, link) | typed | description, manufacturer, manufacturer part number, quantity, unit: yes |
| Tag, location, function | typed | no |
| User field 1 to 5 | user | never |

## Enclosure, rail and trunking run

| Field | Kind | Required |
| --- | --- | --- |
| Enclosure: its location entry; run: its id | identity | identity |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description, include in BOM, consumable, datasheet, link; an enclosure: pack sizes; a run: stock length) | typed | no |
| Enclosure: user field 1 to 5 | user | never |

The BOM row's words come from the size or profile unless the part has its own description.

## Wire

| Field | Kind | Required |
| --- | --- | --- |
| Its ends (the net) | identity | identity |
| Wire number | typed | yes |
| Wire type | typed | no |
| Size | typed | yes |
| Colours | typed | yes |
| Potential | typed | no |
| Rating inputs, load, protected by | typed | no |

## Cable

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Description | typed | no |
| Cable type | typed | yes |
| Cores offered, cores | typed | yes |
| Shield | typed | no |
| Run length (metres) | typed | yes |
| Part (manufacturer, manufacturer part number, supplier, supplier part number; quantity is the length ordered) | typed | manufacturer and manufacturer part number: yes (each blank field from the cable type; with a manufacturer part number of its own, the type's supplier, supplier part number and description only when it is the type's) |
| Ends: planned location, function, gland (a gland type, none, or chosen by rule), shield connected inside | typed | location: yes; gland: no |
| Rating inputs, load, protected by | typed | no |
| User field 1 to 5 | user | never |

## Cable type

| Field | Kind | Required |
| --- | --- | --- |
| Name | identity | identity |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description) | typed | manufacturer and manufacturer part number: yes |
| Size, cores offered, core colours or scheme | typed | yes |
| Shield, armoured, outer diameter | typed | no |
| Rated voltage (`300/500 V`), sheath, approval | typed | no |
| Rating (material, temperature, conductor class, current, rated at) | typed | no |

## Wire type

| Field | Kind | Required |
| --- | --- | --- |
| Name | identity | identity |
| Potential, size, colours, insulation | typed | no |
| Part (manufacturer, manufacturer part number, description, pack size, include in BOM), allowance | typed | no |
| Ferrule (manufacturer, manufacturer part number, supplier, supplier part number, description, pack size) | typed | no; blank, no ferrule is bought |
| Rating (material, temperature, conductor class, current, rated at) | typed | no |

## Gland type

| Field | Kind | Required |
| --- | --- | --- |
| Name | identity | identity |
| Gland size | typed | no |
| Cable diameter from, to (mm) | typed | no |
| For shielded cable, for armoured cable | typed | no |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description, include in BOM, consumable) | typed | no; a gland used with no manufacturer part number is listed with the parts that have none |

## Part type

| Field | Kind | Required |
| --- | --- | --- |
| Name | identity | identity |

## Terminal strip and terminal

| Field | Kind | Required |
| --- | --- | --- |
| Strip tag | typed (identity) | identity |
| Offer (positions and types) | typed | no |
| Terminal part per type, PE part (manufacturer, manufacturer part number, supplier, supplier part number) | typed | manufacturer and manufacturer part number: yes |
| Accessories (end plates, markers, jumper bars) and their parts | typed | accessory part number (`strip.accessory_part_number`): yes; others no |
| Terminal: position label, level | typed | identity |
| Terminal: label per level | typed | no |

## Connector

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Halves, pins and their names | typed | identity |
| Pin description (what the pin carries) | typed | no |
| Family, size, location per half | typed | no |
| Part per half | typed (as Device, in pieces) | no |
| Main part, accessories | typed (as Device) | as Device |
| Saved type: its name | typed; its pins, descriptions, parts and layout are taken from a connector | yes |

## PLC node, slot and channel

What each one is: [PLC](../design/plc.md).

| Field | Kind | Required |
| --- | --- | --- |
| Node: its CPU, address style, slots, first slot | typed | no |
| Slot: node, number | typed | yes |
| Slot: PLC type, attributes, address, start, size, supply, power, backplane capacity, backplane current drawn | typed | PLC type: yes; others no |
| Channel: number | typed (identity) | identity |
| Channel: signal (its kind and exact name) | typed | no: it has its slot's |
| Channel: text, address, PLC variable, safe state, not used | typed | text: yes; others no |

## Project

What the title block and the cover print of the project. Each has one box, in **Settings ▸ Project info**, and one place
in the built-in title block. A blank one that is required is a Checks row, `The project has no Site`.

| Field | Kind | Required |
| --- | --- | --- |
| Project title | typed | no |
| Project number | typed | no |
| Drawing number | typed | no |
| Customer | typed | no |
| Site: where it is built for or stands | typed | no |
| Company: who makes the drawing | typed | no |
| Status | typed | no |

## Page

| Field | Kind | Required |
| --- | --- | --- |
| Number | typed (identity in the book) | identity |
| Title | typed | yes |
| Page kind: where its content comes from (Drawn, Panel layout, or what is generated) | set when the page is made | identity |
| Page type: its sheet, frame, title block, zones and rules (Schematic, Single-line, Plain…) | typed | no |
| Folder, sheet, title block | typed | no |
| Location, function | typed | no |
| User field 1 to 5 | user | never |

## Revision

Each belongs to one revision, and an issued revision keeps its own. A title block or the revision table shows them.

| Field | Kind | Required |
| --- | --- | --- |
| Rev, Description | typed | yes, to issue |
| Date | typed (blank: the day it is issued) | no |
| Drawn, Checked, Approved | typed: the person's name | no |
| Drawn date, Checked date, Approved date | typed: a date | no |
| ECR | typed: the change request | no |

## Report

What a list on a page and in a release shows. ECAD comes with **Wire list** and **Wires between cabinets**; the project stores
one of them only once it is changed.

| Field | Kind | Required by default |
|---|---|---|
| Name | typed | yes |
| Where: the whole project, a location and all in it, or between cabinets | typed | yes |
| Columns, each with a heading of its own if wanted | typed | yes |
| Filter: lines of a field or any column, a test (is, is not, contains, is blank, is not blank) and a value | typed | no |
| Sort: up to three fields, each up or down | typed | no |
| Group: a field, and whether each heading starts a sheet | typed | no |
| Roll up: the level its locations are shown to | typed | no |

A wire list's columns: Wire number, From, From device, From location, To, To device, To location, Size, Colour, Potential,
Wire type, Length, Cable, Core, Ferrules, Page.

## Image

| Field | Kind | Required |
| --- | --- | --- |
| Name | typed | identity |
| Picture: kind (PNG or JPEG), pixels, size in the file | typed (read from the picture) | identity |
| Original: kind, pixels, size | typed (when it was made smaller) | no |
| On a page: page, position, width, height, turn, layer | typed | yes |

## Location and function

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Description (one per language ECAD draws in) | typed | yes, in one language |
