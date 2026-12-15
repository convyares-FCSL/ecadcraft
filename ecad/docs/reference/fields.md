# Fields

Every field ECAD stores, by object type: whether it is **typed** (ECAD reads it: sums it, groups by it, checks it,
prints it in a fixed column) or a **user field** (a name the project declares, shown and exported, never read), and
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
removes the project's rules in one step. Fields are named by a fixed word (`part.order_code`; `fieldrules` lists
them).

"Required" below is the built-in: **yes** (listed in Checks when blank), **no** (offered, off), or
**identity** (always required, not a Check).

## Device

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Description | typed (none at placement; lists and the BOM show the symbol's name meanwhile) | yes |
| Location, function | typed (entries of the project's lists) | yes |
| Device type and its rating fields (current, voltage, curve …) | typed, per device group | yes (the group's rating) |
| Type text | typed (a strip's type notation reads it) | no |
| Part of (sub-part's device and name) | typed | no |
| Datasheet: size, mounting, cut-out, pitch | typed | no (yes for devices in a panel) |
| User fields | user | no |

### Device main part and accessories

One shape for both (an accessory also has a kit, the sub-items it is counted per and a connector half).

| Field | Kind | Required |
| --- | --- | --- |
| Manufacturer | typed | yes |
| Manufacturer part number | typed | yes |
| Supplier | typed | no |
| Supplier part number (order code) | typed | no |
| Description | typed (a main part may use the device's) | no (yes for an accessory) |
| Quantity | typed | yes |
| Unit (pcs, m) | typed | yes |
| Pack size | typed | no |
| Kit, sub-items, half (accessory) | typed | no |

## Loose BOM item

| Field | Kind | Required |
| --- | --- | --- |
| Item id | identity | identity |
| Description | typed | yes |
| Part (as above: manufacturer, part number, supplier, order code, quantity, unit, pack) | typed | manufacturer, part number, quantity, unit: yes |
| Location, function | typed | no |

## Enclosure, rail and trunking run

| Field | Kind | Required |
| --- | --- | --- |
| Enclosure: its location entry; run: its id | identity | identity |
| Part (manufacturer, part number, supplier, order code, description, pack) | typed | no |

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
| Part (manufacturer, part number, supplier, order code; quantity is the length ordered) | typed | manufacturer and part number: yes (each blank field from the cable type; with a part number of its own, the type's supplier, order code and description only when it is the type's) |
| Ends: planned location, function, gland | typed | location: yes; gland: no |
| Rating inputs, load, protected by | typed | no |
| User fields | user | no |

## Cable type

| Field | Kind | Required |
| --- | --- | --- |
| Name | identity | identity |
| Part (manufacturer, part number, supplier, order code, description) | typed | manufacturer and part number: yes |
| Size, cores offered, core colours or scheme | typed | yes |
| Shield, gland, outer diameter | typed | no |
| Rating (material, temperature, conductor class, current, rated at) | typed | no |

## Terminal strip and terminal

| Field | Kind | Required |
| --- | --- | --- |
| Strip tag | typed (identity) | identity |
| Offer (positions and types) | typed | no |
| Terminal part per type, PE part (manufacturer, part number, supplier, order code) | typed | manufacturer and part number: yes |
| Accessories (end plates, markers, jumper bars) and their parts | typed | accessory part number (`strip.accessory_part_number`): yes; others no |
| Terminal: position label, level | typed | identity |
| Terminal: label per level | typed | no |

## Connector

| Field | Kind | Required |
| --- | --- | --- |
| Tag | typed (identity) | identity |
| Halves, pins and their names | typed | identity |
| Family, size, location per half | typed | no |
| Main part, accessories | typed (as Device) | as Device |

## PLC rack, card and channel

| Field | Kind | Required |
| --- | --- | --- |
| Rack: network, address, head, address style, supply, backplane budget, power | typed | no |
| Card: rack, slot | typed | yes |
| Card: function, attributes, address, start, size, supply, backplane current | typed | function: yes; others no |
| Channel: number | typed (identity) | identity |
| Channel: text, address, PLC tag, safe state | typed | text: yes; others no |

## Page

| Field | Kind | Required |
| --- | --- | --- |
| Number | typed (identity in the book) | identity |
| Title | typed | yes |
| Folder, kind, page type, sheet, title block | typed | no |
| Location, function | typed | no |

## Location and function

| Field | Kind | Required |
| --- | --- | --- |
| Code | typed (identity) | identity |
| Tag | typed | no |
| Descriptions (one per language) | typed | yes |
