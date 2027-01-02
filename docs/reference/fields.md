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
standard (`LayerCopy.fields` of its library), and the project's own over it, in its settings (`ProjectSettings.fields`); a level with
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
| Contacts | The contacts one of a part has: `3P+1NO+1NC`, `53/54 NO`, `17/18 NO delayed` | |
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
| Network connection | One place a device joins a network: its network, name, address, ports and how it is connected ([Devices](../user/devices.md#network-connections)) | Protocol, Fieldbus, for the field |
| Slot | One collection of terminals in a node: a "16x DI" | Card, Module |
| PLC variable | The name a channel has in the PLC program | PLC tag, Tag |
| User field 1 to User field 5 | A field of your own on a device, connector, PLC node or slot, terminal, wire, cable, enclosure, loose item, page or location, in Settings; everywhere else it is shown by the name you give it, and not shown while it has none ([User fields](../design/object-model.md#user-fields)) | Custom field, Attribute |

A part is described the same way whatever it belongs to: a terminal, a PE terminal, an accessory, a cable, an
enclosure and a connector all show **Manufacturer** and **Manufacturer Part No**, under a heading that says which item
it is, never "PE maker" or "Terminal part number".

**Style** is how something looks (a wire label's, an arrow's), never a property of a part.

A sentence may write them out ("the manufacturer part number is blank"). A project's display name replaces the shown
name wherever the field appears.

"Required" below is the built-in: **yes** (listed in Checks when blank), **no** (offered, off), or
**identity** (always required, not a Check). A user field is **never** required.

**Stored as** gives the word each field has in the project file, under the name of the object it is on ([File
format](file-format.md) says how each is written). A dash is a field that is not stored: it is the object's own id, or is
worked out from others. A field left blank is left out of the file.

## Device

Stored as `Device`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Tag | `tag` | typed (identity) | identity |
| Description | `description` | typed (none at placement; lists and the BOM show the symbol's name meanwhile) | yes |
| Location, function | `location`, `function` | typed (entries of the project's lists) | yes |
| Location of one of its parts (a connector's half, a contact), when it is not where the device is | `part_locations` | typed | no |
| Device type and its rating fields (current, voltage, curve …) | `device_type` | typed, per device group; a device has only the ones its kind takes ([Rating fields](#rating-fields-of-a-device-type)) | yes (the group's rating) |
| Rating note: a rating that did not read as its group's | `rating_note` | typed | no |
| Has polarity (it works one way round only) | `has_polarity` | typed (as its symbol unless set) | no |
| Part of (sub-part's device and name) | `part_of` | typed | no |
| Main part | `main` | typed ([below](#device-main-part-and-accessories)) | yes |
| Accessories | `accessories` | typed ([below](#device-main-part-and-accessories)) | no |
| Network connections | `network_connections` | typed ([below](#network-connection)) | no |
| Datasheet values | `datasheet` | typed ([below](#datasheet-values)) | no (yes for devices in a panel) |
| Images | `images` | typed (links to the project's images) | no |
| Symbol | `definition` | set when it is placed | no |
| Linked symbols: the symbols of it that move together, the leading one first | `symbol_links` | set by **Link symbols** | no |
| How its texts are shown, and its own values of the project's defaults | `properties` | typed | no |
| What it does in a circuit, over its part and its symbol | `behaviour` | typed ([behaviour](../design/behaviour.md)) | no |
| User field 1 to 5 | `user` | user | never |

### Device main part and accessories

One shape for both (an accessory also has a kit, the sub-items it is counted per, a connector half and a part type).

Stored as `PartLine`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Manufacturer | `manufacturer` | typed | yes |
| Manufacturer Part No | `manufacturer_part_no` | typed | yes |
| Supplier | `supplier` | typed | no |
| Supplier Part No | `supplier_part_no` | typed | no |
| Description | `description` | typed (a main part may use the device's) | no (yes for an accessory) |
| Qty | `qty` | typed | yes |
| Unit (each, m) | `unit` | typed | yes |
| Pack size (one or several) | `pack_size` | typed | no |
| Include in BOM; Consumable | `on_bom` | typed (blank: it is on the BOM, and a rail, trunking run and busbar are consumables, anything else is not) | no |
| Stock length (for a part in metres) | `stock_length` | typed | no |
| Datasheet, Link (`http://` or `https://`) | `datasheet`, `link` | typed | no |
| Contacts | `contacts` | typed | no |
| Wire sizes it takes (`0.14-4, 26-12 AWG`, `1/0 AWG-500 kcmil`): a terminal's, a ferrule's or a device's own terminals | `wire_sizes` | typed | no |
| What it does in a circuit, over the device's symbol | `behaviour` | typed ([behaviour](../design/behaviour.md)) | no |

Stored as `Accessory`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The part, as above | `line` | typed | as above |
| Kit, For (the sub-items) | `kit`, `applies_to` | typed | no |
| Connector half (accessory of a connector) | `half` | chosen: the socket half or the plug half (blank: the first drawn) | no |
| Part type | `type` | chosen: a built-in kind or one of the project's list; or typed: a name of one's own | no |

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

### Datasheet values

Stored as `Datasheet`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Size (width, height, depth) | `size` | typed | no |
| Shape within its size: round (as wide as the size), stepped, or custom from blocks | `shape` | chosen, its lengths typed (blank: a plain box) | no |
| Mounting | `mounting` | typed | no |
| Rail position, in mm: the middle of its rail above the lower edge of its front, as mounted (blank: the middle of the front) | `rail_at` | typed | no |
| Cut-out: the hole it needs in a door | `cut_out` | typed | no |
| Depth behind, in mm: how far it reaches behind a door or a wall | `behind` | typed | no |
| Pitch: a terminal strip's width per position | `pitch` | typed | no |
| Power and heat | `power` | typed, as below | no |

Stored as `PowerValues`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Heat loss at its rated load, in W | `heat_loss` | typed | no |
| Current drawn when running, for a device whose type has no current of its own | `current_drawn` | typed | no |
| Inrush: the current it takes for a short time at switch-on | `inrush` | typed | no |
| Boost: the current a source gives for a short time above its rating | `boost` | typed | no |
| Derating: how a source's capacity falls with temperature | `derating` | typed | no |
| What it does to the air of its enclosure: a fan, a heater, an air conditioner … | `climate` | typed | no |
| Diversity group | `diversity_group` | typed (one of the project's) | no |

### Network connection

Stored as `NetworkConnection`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Network | `network` | typed | no |
| Name: which one it is, where there are several | `name` | typed | no |
| Address | `address` | typed | no |
| Ports | `ports` | typed | no |
| Connected by: RJ45, M12, fibre, terminals or D-sub | `connected_by` | typed | no |

### Rating fields of a device type

Each is typed, and Required as **Rating** is for a device. A connector, a terminal strip and the PLC types have sections of
their own.

| Device type | Stored as | Its fields |
| --- | --- | --- |
| Motor | `Motor` | `kind`, `rated_power`, `rated_voltage`, `rated_current`, `rated_frequency`, `rated_speed`, `power_factor`, `efficiency`, `efficiency_class`, `connection` (star or delta), `duty`, `insulation_class`, `ip_rating`, `starting` |
| Heater or other load | `Load` | `rated_power`, `rated_voltage`, `rated_current`, `phases` |
| Contactor, relay, switch | `Switching` | `operator`, `ac3_current`, `ac3_power`, `operational_voltage`, `thermal_current`, `insulation_voltage`, `contacts`; its contact table: `contact_table` (where it goes), `contact_table_descriptions`, `contact_table_rows` |
| Its coil or other operator | `Control` | `voltage`, `power` |
| Circuit breaker | `Breaker` | `rated_current`, `curve`, `breaking` (breaking capacity), `poles`, `rated_voltage`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| Motor circuit breaker | `MotorBreaker` | `rated_current`, `current_range`, `trip_class`, `breaking`, `poles`, `rated_voltage`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| Overload relay | `Overload` | `current_range`, `trip_class`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| RCD | `Rcd` | `rated_current`, `residual` (residual current), `residual_type`, `poles`, `rated_voltage`, `conditional_short_circuit`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| RCBO | `Rcbo` | `rated_current`, `curve`, `breaking`, `residual`, `residual_type`, `poles`, `rated_voltage`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| Fuse, fuse terminal | `SingleFuse` | `rating`, `serves` (what it supplies) |
| A fuse's rating | `Fuse` | `rated_current`, `class`, `size`, `breaking`, `rated_voltage` |
| Fuse bank | `FuseBank` | `ways`, `outputs` (each output's fuse), `serves`, `marks` (each output's own designation) |
| Electronic protector | `ElectronicProtector` | `channels`, `settings` (each channel's current), `current_range`, `poles`, `rated_voltage`, `contacts`; its contact table: `contact_table`, `contact_table_descriptions`, `contact_table_rows` |
| Power supply | `Psu` | `input`, `output`, `output_current`, `output_power`, `rated_frequency`, `input_current`, `efficiency` |
| Transformer | `Transformer` | `input`, `output`, `rated_power`, `output_current`, `phases`, `impedance_voltage`, `vector_group`, `rated_frequency` |
| Sensor | `Sensor` | `sensing`, `output`, `signal`, `range`, `safety`, `supply`, `contacts`, `output_current`, `no_load_current`, `ratio` (a current transformer's), `ip_rating` |
| Indicator | `Indicator` | `signal`, `colour`, `rated_voltage`, `power`, `rated_current`, `ratio` (of the current transformer a meter reads through), `ip_rating` |
| Busbar | `Busbar` | `poles`, `rated_current` |

### Device connection point

Stored as `ConnectionPoint`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The device or cable it is on, and which point of its symbol it is | `owner`, `key` | set when it is made | identity |
| Label (`A1`) | `label` | typed (its symbol's unless changed) | no |
| Takes (how many wires) | `accepts` | typed (two unless its symbol or the device says otherwise) | no |
| Polarity (+ or - of a DC device) | `polarity` | read from its symbol (blank: it has none) | no |
| Side (supply side or output) | `role` | typed, a power supply's, transformer's or protective device's only | no |
| Protective earth | `protective_earth` | read from its symbol | no |
| Not used | `not_used` | typed | no |
| Heading over its group of points | `heading` | typed | no |
| Seat: its place on the device's front, as `edge`, `row` and `place` | `seat` | typed as the edge's line of labels (blank: Auto, by its symbol) | no |
| Test pulse: gives or expects, its name, the device it comes from | `test_pulse` | typed (blank: nothing said) | no |

## Link between devices

Stored as `DeviceLink`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Kind: belong together, mechanical interlock, auxiliary block | `kind` | set when it is made | identity |
| The two devices | `a`, `b` | set when it is made | identity |

## Loose BOM item

Stored as `LoosePart`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Item id | — | identity | identity |
| Part (as above: description, manufacturer, manufacturer part number, supplier, supplier part number, quantity, unit, pack sizes, include in BOM, consumable, stock length, datasheet, link) | `part` | typed | description, manufacturer, manufacturer part number, quantity, unit: yes |
| Tag, location, function | `tag`, `location`, `function` | typed | no |
| User field 1 to 5 | `user` | user | never |

## Order qty of a BOM row

What a person typed over the packs ECAD worked out. It is kept by the row it was typed on: `section`, `group` and `part` of
the row, not by a device.

Stored as `RowRef`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The row, and what was typed | `row`, `order` | set when it is typed | identity |

Stored as `TypedOrder`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Order qty | `amount` | typed | no |
| The row's Qty when it was typed | `typed_for` | read when it is typed | no |

## Enclosure

Stored as `Enclosure`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its location entry | `location` | identity | identity |
| Outer size, plate size, door size | `size`, `plate`, `door` | typed | size and plate: identity; door: no |
| Plate to door, in mm: from the front of the plate to the shut door | `room` | typed | no |
| IP rating | `ip_rating` | typed | no |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description, include in BOM, consumable, datasheet, link, pack sizes) | `part` | typed | no |
| Heat | `heat` | typed, as below | no |
| What 3D last said of it | `in_3d` | read from 3D | no |
| User field 1 to 5 | `user` | user | never |

The BOM row's words come from the size and IP rating, or the profile, unless the part has its own description. What an enclosure is for is its
location's Description, shown and typed in the enclosure's Properties too; nothing of it is stored on the enclosure.

Stored as `EnclosureHeat`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| How it stands, and what is on its left and right | `installation` | typed | no |
| Temperature around it, highest inside | `ambient`, `inside_limit` | typed | no |
| Heat transfer: an entry of the project's list, or typed | `transfer` | typed | no |
| Lowest temperatures around it and inside, for its heater | `heater` | typed | no |
| Other heat in it, that no device gives | `other_loads` | typed | no |

## Rail, trunking run, cut-out and other panel items

Stored as `PanelItem`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its enclosure, the face it is on | `enclosure`, `face` | set when it is drawn | identity |
| What it is, with its own fields | `kind` | set when it is drawn, as below | identity |
| Note | `note` | typed | no |
| The fitted plate it stands on | `plate` | set when it is placed | no |
| What 3D last said of it | `in_3d` | read from 3D | no |

A run's part has the fields of an enclosure's, with a stock length and no pack sizes.

| Panel item | Stored as | Its fields |
| --- | --- | --- |
| Rail | `PanelItemKind::rail` | `from` (where it starts), `axis`, `length`, `profile`, `part` |
| Trunking run | `PanelItemKind::trunking` | `from`, `axis`, `length`, `width`, `depth`, `type` (Slotted, Closed, Tray, or Custom with a name), `part` |
| Cut-out | `PanelItemKind::cut_out` | `at`, `shape` |
| Dimension | `PanelItemKind::dimension` | `a`, `b` (the two places it measures between), `axis`, `offset` |
| Comb busbar | `PanelItemKind::busbar` | `device` (its busbar), `rail`, `ends` (Auto, or between two devices), `edge` (Top or Bottom); its tag, size and part are the device's |
| Fitted plate | `PanelItemKind::fitted_plate` | `use`, `at`, `size`, `part` |

## Device in a panel

Where a device stands on a face.

Stored as `PanelPlacement`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Face, place on it, turn | `face`, `at`, `turn` | set when it is placed; on a rail with the rail position known, the part of `at` across the rail is worked out | identity |
| The rail or fitted plate it stands on | `rail`, `plate` | set when it is placed | no |
| What 3D last said of it | `in_3d` | read from 3D | no |

## Wire

Stored as `Wire`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its ends | `ends` | identity | identity |
| The net and the conductor it is part of, and its place in the wire order | `net`, `conductor`, `net_order`, `order_from` | set as it is wired; the order can be changed | identity |
| Wire number | `number` | typed | yes |
| Wire type | `wire_type` | typed | no |
| Size | `size` | typed | yes |
| Colours | `colours` | typed | yes |
| Potential | `potential` | typed | no |
| Run length (metres) | `length` | typed | no |
| Rating inputs, load, protected by | `rating`, `current_drawn`, `protected_by` | typed | no |
| The busbar it is a run of | `busbar` | set when it is made | no |
| How its texts are shown | `display` | typed | no |
| User field 1 to 5 | `user` | user | never |

## Line of a wire on a page

Stored as `Route`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Page, corners, what its two ends land on | `page`, `points`, `ends` | drawn | identity |
| Potential, while it has a free end | `potential` | typed | no |
| Where its wire labels sit | `label_at` | set by moving one (blank: automatic) | no |
| Wire label form: above the wire or inline | `label_form` | typed (blank: its wire type's) | no |
| Where its cable's length sits | `length_at` | set by moving it (blank: automatic) | no |

## Cable

Stored as `Cable`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Tag | `tag` | typed (identity) | identity |
| Description | `description` | typed | no |
| Cable type | `cable_type` | typed | yes |
| Cores offered, cores | `offer`, `cores` | typed | yes |
| Shield | `shield` | typed | no |
| Run length (metres) | `length` | typed | yes |
| Part (manufacturer, manufacturer part number, supplier, supplier part number; quantity is the length ordered) | `part` | typed | manufacturer and manufacturer part number: yes (each blank field from the cable type; with a manufacturer part number of its own, the type's supplier, supplier part number and description only when it is the type's) |
| Supplied | `supplied` | typed (blank: its cable type's) | no |
| The device at its From end | `from_end` | typed | no |
| Ends: planned location, function, gland (a gland type, none, or chosen by rule), shield connected inside | `ends` | typed | location: yes; gland: no |
| Rating inputs, load, protected by | `rating`, `current_drawn`, `protected_by` | typed | no |
| How it is drawn: with a slash or as text | `form` | typed (blank: the project's) | no |
| How its texts are shown | `properties` | typed | no |
| User field 1 to 5 | `user` | user | never |

### Core

Stored as `Core`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its id in the cable, its place among the cores | `id`, `position` | set when it is made | identity |
| Label, colours | `label`, `colours` | typed (blank: its cable type's) | no |
| Size, when it is not the cable's | `size` | typed | no |
| Its pair or group | `group` | typed | no |
| In use, spare or drain | `purpose` | typed | no |
| The line its wire runs along | `line` | drawn | no |
| The connection points it runs through on other pages | `through` | drawn | no |

## Cable type

Stored as `CableType`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | — | identity | identity |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description) | `part` | typed | manufacturer and manufacturer part number: yes |
| Size, cores offered, core colours or scheme | `size`, `cores`, `core_colours`, `core_scheme` | typed | yes |
| Shield, armoured, outer diameter | `shield`, `armoured`, `outer_diameter` | typed | no |
| Rated voltage (`300/500 V`), sheath, approval | `rated_voltage`, `sheath`, `approval` | typed | no |
| Supplied | `supplied` | typed | no |
| Rated current, and what it is rated for (material, temperature, conductor class, rated at) | `rated_current`, `rating` | typed | no |

## Wire type

Stored as `WireType`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | — | identity | identity |
| Insulation | `insulation` | typed | no |
| Part (manufacturer, supplier, description, pack size, include in BOM, datasheet, link), allowance | `manufacturer`, `supplier`, `description`, `pack_size`, `on_bom`, `datasheet`, `link`, `allowance` | typed | no |
| Rated voltage (`300/500 V`) | `rated_voltage` | typed | no |
| Amps are: continuous or peak | `amps_are` | typed (blank: not known; peak amps are shown and never used) | no |
| Sizes: each with its colours and their part numbers, its figures, its own datasheet and its ferrule | `sizes` | typed | no |
| How its line is drawn and labelled | `look` | typed (blank: the project's) | no |
| What its amps are for (material, temperature, conductor class, rated at) | `rating` | typed | no |

## Gland type

Stored as `GlandType`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | — | identity | identity |
| Gland size | `size` | typed | no |
| Cable diameter from, to (mm) | `diameter_from`, `diameter_to` | typed | no |
| For shielded cable, for armoured cable | `for_shielded`, `for_armoured` | typed | no |
| Part (manufacturer, manufacturer part number, supplier, supplier part number, description, include in BOM, consumable) | `part` | typed | no; a gland used with no manufacturer part number is listed with the parts that have none |

## Part type

It has a name and no other field.

Stored as `ListedPartType`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | — | identity | identity |

## Terminal strip and terminal

Stored as `TerminalStrip`, on its device.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Strip tag | — | typed (identity): its device's | identity |
| Terminals and accessories, in the order they stand on the rail | `items` | typed | no |
| Offer (positions and types) | `offer` | typed | no |
| Terminal part per type (manufacturer, manufacturer part number, supplier, supplier part number) | `terminal_parts` | typed | manufacturer and manufacturer part number: yes |
| Parts of its accessories (end plates, markers, jumper bars) | `parts` | typed | accessory part number (`strip.accessory_manufacturer_part_no`): yes; others no |
| Jumper bars | `jumper_bars` | typed | no |
| Positions a bought jumper bar has, markers on a card | `bar_length`, `marker_card` | typed (blank: the project's) | no |
| Whether a wire keeps its number through a terminal | `numbering` | typed | no |

Stored as `TerminalBlock`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Terminal: position label | `label` | typed | identity |
| Terminal: its type | `terminal_type` | typed | identity |
| Terminal: label per level | `levels` | typed | no |
| Terminal: what it does (feed-through, PE, disconnect, fuse) | `function` | typed | no |
| Terminal: a part of its own, over its type's | `part` | typed | no |
| Terminal: a numbering of its own, over the strip's | `numbering` | typed | no |
| Terminal: has a marker | `marker` | typed | no |
| Terminal: its plan starts a new sheet here | `new_sheet` | typed | no |
| Terminal: user field 1 to 5 | `user` | user | never |

## Connector

Stored as `Connector`, on its device.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Tag | — | typed (identity): its device's | identity |
| Whether it has two halves that mate | `mating` | typed | identity |
| Size: how many pins; their names | `pins`, `pin_names` | typed | size: no; names: identity |
| Pin description (what the pin carries) | `pin_descriptions` | typed | no |
| Family | `family` | typed | no |
| Location per half | — | typed: its device's location of a part | no |
| Part per half | `socket`, `plug` | typed (as Device, in pieces) | no |
| Rated current, rated voltage, IP rating, largest size of conductor | `rated_current`, `rated_voltage`, `ip_rating`, `cross_section_max` | typed | no |
| Main part, accessories | — | typed (as Device) | as Device |
| User field 1 to 5 | — | user: its device's `user`, with a connector's names | never |

## PLC node, slot and channel

What each one is: [PLC](../design/plc.md). A node and a slot have user field 1 to 5, with one set of names for both, in their
device's `user`; a channel has none.

Stored as `PlcNode`, on its device.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Node: its CPU, address style, slots, first slot, first bytes | `cpu`, `address_style`, `slots`, `first_slot`, `start` | typed | no |

Stored as `PlcSlot`, on its device.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Slot: node, number | `node`, `slot_number` | typed | yes |
| Slot: PLC type | `plc_type` | typed | yes |
| Slot: attributes (safety rated, intrinsically safe, calibration certificate) | `attributes` | typed | no |
| Slot: address (start and size), address style | `address`, `address_style` | typed (blank: worked out; its node's) | no |
| Slot: supply, power, backplane capacity, backplane current drawn | `supply`, `power`, `backplane_capacity`, `backplane_current_drawn` | typed | no |
| Slot: channels, in groups of one signal | `groups` | typed | no |
| Slot: first channel, pin labels, bytes of a channel | `first_channel`, `pins`, `channel_bytes` | typed (blank: the project's) | no |
| Slot: terminals of its own | `terminals` | typed (blank: its part's) | no |

Stored as `Channel`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Channel: number | — | its place in the slot (identity) | identity |
| Channel: signal (its kind and exact name) | `signal` | typed | no: it has its slot's |
| Channel: text | `text` | typed | yes |
| Channel: address, PLC variable, safe state, not used | `address`, `plc_variable`, `safe`, `not_used` | typed | no |
| Channel: range of its signal, safety | `range`, `safety` | typed | no |
| Channel: test pulse: gives or expects, its name, the device it comes from | `test_pulse` | typed (blank: nothing said) | no |

## Part taken from a library

What the library says of a part that a device has, kept in the project by its Manufacturer Part No. The device has the same values in its own
fields, where a typed one stands over the part's.

Stored as `KeptPart`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Manufacturer Part No | — | identity | identity |
| Manufacturer, and the rest of its line on the BOM, with its contacts | `line` | from the library | no |
| What it is, and its ratings | `device_type` | from the library | no |
| The symbol it is drawn by | `symbol` | from the library | no |
| Size, mounting, hole, heat and currents | `datasheet` | from the library | no |
| Parts bought with it each time | `comes_with` | from the library | no |
| Terminals, each with its point on the symbol and its place on the front | `points` | from the library | no |

Stored as `PartPoint`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| What is printed at it | `label` | from the library | yes |
| The point of the symbol that it is | `point` | from the library | no: a contact has none |
| Where it is on the front | `seat` | from the library | no |

## PLC part

The terminals of a slot's part, by its Manufacturer Part No, for every slot that has it.

Stored as `PlcPart`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Manufacturer Part No | — | identity | identity |
| Manufacturer | `manufacturer` | typed | no |
| Terminals and supply groups | `terminals` | typed | no |

## Project

What the title block and the cover print of the project. Each has one box, in **Settings ▸ Project**, and one place
in the built-in title block. A blank one that is required is a Checks row, `The project has no Site`.

Stored as `ProjectInfo`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Project title | `title` | typed | no |
| Project number | `project_number` | typed | no |
| Drawing number | `drawing_number` | typed | no |
| Customer | `customer` | typed | no |
| Site: where it is built for or stands | `site` | typed | no |
| Company: who makes the drawing | `company` | typed | no |
| Company notice: its small print, as whose property the drawing is. Blank prints no line | `notice` | typed | no |
| Status | `status` | typed | no |
| Notes on the cover | `notes` | typed | no |

Stored as `Project`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The fields above | `info` | typed | as above |
| Its locations and functions | `locations`, `functions` | typed ([Location and function](#location-and-function)) | no |
| Location and function of a page that has none | `location`, `function` | typed | no |
| Revisions, and how they are counted | `revisions`, `rev_scheme` | typed ([Revision](#revision)) | no |
| Highest number each tag prefix has had since a renumber | `numbering_high` | kept by ECAD | no |

### Project settings

Each is blank until the project chooses: the company's standard or the built-in value then holds.

Stored as `ProjectSettings`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Length unit | `length_unit` | typed | no |
| Tags: digits, prefix per symbol, cable prefix, busbar prefix | `tag_padding`, `tag_prefixes`, `cable_prefix`, `busbar_prefix` | typed | no |
| What a type letter stands for (`K`: Contactors and relays) | `letter_words` | typed | no |
| Wires: numbering, wire labels, potentials | `wiring` | typed, as below | no |
| Sheet size and grid | `sheet` | typed | no |
| Step from one page number to the next | `page_number_step` | typed | no |
| How a reference names a place | `reference_style` | typed | no |
| Where a device's contact table goes | `contact_mirror` | typed | no |
| Diversity groups | `power` | typed | no |
| What every terminal strip takes where its own is blank | `strips` | typed | no |
| Required fields and display names | `fields` | typed | no |
| Checks turned on or off | `checks` | typed | no |
| Logo. Blank shows the company's, when its standard has one | `logo` | typed (one of the project's images) | no |
| Logo in Black: in its place on a print in Black. Blank prints the logo in grey | `logo_black` | typed (one of the project's images) | no |

Stored as `WiringSettings`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Numbering: scheme, digits, one number for a net or for each wire | `scheme`, `digits`, `number_by` | typed | no |
| Prefix of a wire with no potential | `unclassified_prefix` | typed | no |
| Potentials | `potentials` | typed | no |
| The connection point where neutral and earth are joined on purpose | `neutral_earth_bond` | typed | no |
| Wire labels: how colours are written, height, which wires have one, the shortest wire that has | `colour_style`, `label_height`, `label_rule`, `label_min_length` | typed | no |

### Potential

Stored as `PotentialDef`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its id | `id` | set when it is made | identity |
| Name | `name` | typed | identity |
| Description | `description` | typed | no |
| Number prefix, and whether its wires are counted | `prefix`, `numbered` | typed | no |
| Supply, or that it follows the incoming one | `supply`, `follows_incoming` | typed | no |
| Kind: phase, neutral, DC +, DC −, DC 0 V, earth, control, signal or safety | `kind` | typed | no |
| The device that feeds it | `fed_by` | typed | no |
| What its own supply is protected at | `protected_at` | typed | no |
| Wire type, colour and smallest size of its wires | `wire_type`, `colours`, `smallest_size` | typed | no |
| How its lines are drawn and labelled, where that is not as their wire type says | `look` | typed | no |
| Test pulse of a safety potential, for a net whose output is not drawn | `test_pulse` | typed | no |
| Whether it is checked | `checked` | typed | no |
| Whether its name is drawn at the ends of its lines | `name_at_ends` | typed | no |

## Page

Stored as `Page`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Number | `number` | typed (identity in the book) | identity |
| Description: what the page is called, in the Page browser, lists and Contents (a title block prints it under its own words) | `title` | typed | yes |
| Page kind: where its content comes from (Drawn, Panel layout, or what is generated) | `kind` | set when the page is made | identity |
| Page type: its sheet, frame, title block, zones and rules (Schematic, Single-line, Plain…) | `page_type` | typed | no |
| Folder, sheet, title block | `folder`, `sheet`, `title_block` | typed | no |
| Location, function | `location`, `function` | typed | no |
| Panel layout page: its labels, and how its trunking runs and cut-outs look | `panel_labels`, `panel_looks` | typed | no |
| Other values its title block prints | `display` | typed | no |
| User field 1 to 5 | `user` | user | never |

## Folder

Stored as `Folder`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |
| The folder it is in | `parent` | typed (blank: the top level) | no |
| The number its pages start from | `start` | typed | no |

## Revision

Each belongs to one revision, and an issued revision keeps its own. A title block or the revision table shows them.

Stored as `Revision`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Rev, Description | `rev`, `description` | typed | yes, to issue |
| Date | `date` | typed (blank: the day it is issued) | no |
| Drawn, Checked, Approved | `drawn`, `checked`, `approved` | typed: the person's name | no |
| Drawn date, Checked date, Approved date | `drawn_date`, `checked_date`, `approved_date` | typed: a date | no |
| ECR | `ecr` | typed: the change request | no |
| The project's own columns | `custom` | typed | no |
| Issued | `issued` | set when it is issued | no |
| What the checks of its release left out, the folder it was released to | `left_out`, `released` | set when it is released | no |

## Report

What a list on a page and in a release shows. ECAD comes with **Wire list** and **Wires between cabinets**; the project stores
one of them only once it is changed.

Stored as `Report`.

| Field | Stored as | Kind | Required by default |
|---|---|---|---|
| Name | `name` | typed | yes |
| Where: the whole project, a location and all in it, or between cabinets | `place` | typed | yes |
| What it lists, with the choices below | `lists` | set when it is made | yes |
| Roll up: the level its locations are shown to | `roll_up` | typed | no |
| How its page draws it | `form` | typed | no |
| Whether a release writes it | `release` | typed | no |
| Whether rows that say the same are joined into one | `join` | typed | no |
| The library it came from, for a ready-made one | `origin` | set when it is first changed | no |

Stored as `Choices`.

| Field | Stored as | Kind | Required by default |
|---|---|---|---|
| Columns, each with a heading of its own if wanted | `columns` | typed | yes |
| Filter: lines of a field or any column, a test (is, is not, contains, is blank, is not blank) and a value | `filter` | typed | no |
| Sort: up to three fields, each up or down | `sort` | typed | no |
| Group: a field, and whether each heading starts a sheet | `group` | typed | no |

A wire list's columns: Wire number, From, From device, From location, To, To device, To location, Size, Colour, Potential,
Wire type, Length, Cable, Core, Ferrules, Page.

## Output set

What a print or an export writes, saved under a name.

Stored as `OutputSet`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its settings | `settings` | typed, as below | yes |
| The pages it leaves out | `left_out` | typed | no |

Stored as `OutputSettings`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |
| Format, DXF version, symbols as plain shapes in a DXF | `format`, `dxf_version`, `explode` | typed | no |
| In black, line weights, text in the regular face | `black`, `line_weights`, `regular_text` | typed | no |
| Watermark, print date | `watermark`, `print_date` | typed | no |
| What its pages are drawn without | `without` | typed | no |
| Whether a release writes it | `release` | typed | no |

## Image

Stored as `Image`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |
| Picture: kind (PNG or JPEG), pixels, size in the file | `hash`, `media`, `px`, `bytes` | typed (read from the picture) | identity |
| Original: kind, pixels, size | `before` | typed (when it was made smaller) | no |

Stored as `PlacedImage`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| On a page: page, position, width, height, turn, layer | `image`, `page`, `at`, `size`, `turn`, `layer` | typed | yes |

## Attachment

A file kept in the project that is no picture: a test of the simulation, or the setup its tests share.

Stored as `Attachment`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |
| Kind: test, simulation setup | `kind` | typed | identity |
| File: its size | `hash`, `bytes` | typed (made from the test) | identity |

## Background drawing

A DXF shown behind a page.

Stored as `Underlay`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Page | `page` | set when it is placed | identity |
| The file it was read from, and the drawing kept | `source`, `dxf` | read from the file | identity |
| Position, scale | `at`, `scale` | typed | yes |

## Location and function

Stored as `ListEntry`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its id, the entry it is inside | `id`, `parent` | set when it is made; it can be moved | identity |
| Tag | `tag` | typed (identity) | identity |
| Description (one per language ECAD draws in) | `descriptions` | typed | yes, in one language |
| User field 1 to 5 (a location's; a function has none) | `user` | user | never |

## Location box

Stored as `LocationBox`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Location, function | `location`, `function` | typed | no |
| Temperature inside the panel it marks | `panel_temperature` | typed | no |
| Its look: a location style | `style` | typed (blank: the project's) | no |
| Label: its corner or side, inside or outside, its turn, and whether it shows the tag, the description or both | `label`, `shows` | typed | no |

## Continuation arrow, device outline, node overview, single line and revision cloud

| Object | Stored as | Its fields |
| --- | --- | --- |
| Continuation arrow | `Aid::continuation` | `name`, `caption`, `direction`, `link` |
| Device outline | `DeviceOutline` | `device`, `label` |
| PLC node's overview | `NodeOverview` | `node` |
| Single-line symbol | `SingleLineSymbol` | `device` |
| Single-line feed | `SingleLineLine` | `ends`, `cable`, `conductors` |
| Conductors picked for a feed | `Conductors` | `lines`, `neutral`, `earth` |
| A feed's end on a symbol | `SingleLineEnd::symbol` | `symbol`, `point` |
| A feed's end on a busbar | `SingleLineEnd::busbar` | `busbar`, `along` |
| Single-line busbar | `SingleLineBusbar` | `name`, `supply`, `rated_current` |
| Single-line supply | `SingleLineSupply` | `name`, `fault_level` (a current or a power) |
| Single-line way | `SingleLineWay` | `name`, `power`, `current`, `spare` |

A revision cloud has one field, the row of the revision table it marks.

## Symbol in the project

What a symbol draws and what a device made from it starts with. The project keeps its own copy of each symbol it uses.

Stored as `Definition`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |
| The library it came from, the symbol it was changed from | `origin`, `derived_from` | set when it is made | no |
| Its lines, connection points and texts | `graphics`, `connection_points`, `texts` | drawn | no |
| Connection points joined inside it | `bridges` | typed | no |
| Device type, and which part of its device it is | `device_type`, `part_role` | typed | no |
| What a device made from it starts with | `defaults` | typed, as below | no |
| What the device it draws does in a circuit | `behaviour` | typed ([behaviour](../design/behaviour.md)), `Functions` below | no |
| What it can be drawn as while a circuit is tried | `states` | typed, `SymbolStates` below | no |
| How it draws itself for the number that is asked of it | `smart` | typed ([smart symbols](../design/symbol-builder.md)), `Smart` below | no |
| How its device stands on a panel, where the device says nothing itself | `panel` | typed, `PanelSide` below | no |
| Which drawing it is made for | `drawn_for` | typed (left out: a schematic) | no |

Stored as `Functions`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| What the device is itself; what else is in it (the lamp in a button), by a key | `main`, `further` | typed | no |

Stored as `Function`, and on a part and a device, which say a kind and figures alone, as `SaidFunction`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Kind | `kind` | typed (blank: nobody has said it) | no |
| What its points are for; a safety relay's channels; the points a passthrough joins | `points`, `channels`, `joins` | typed | no |
| Its contacts and poles | `ways` | typed | no |
| Its figures, but for those its device type has a field for | `figures` | typed | no |

Stored as `SymbolStates`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its states; what is drawn in some of them alone | `list`, `only_in` | typed | no |

Stored as `PanelSide`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its size, its shape, how it mounts, where its rail is, the hole it needs, how far it reaches behind | `size`, `shape`, `mounting`, `rail_at`, `cut_out`, `behind` | typed, as a device's | no |
| Where its terminals are printed on the front, by their keys | `seats` | typed | no |

A device takes each of these where it says nothing itself. On a device with a size of its own, the blocks of a `custom` shape get wider or narrower with
its width; where its height or depth is not the symbol's, or the symbol says no size, the device is a plain box. A `rail_at` that is not below the
device's upper edge says nothing.

Stored as `Smart`. In the file its pieces stand in `graphics` and `connection_points` of the symbol, and the finished picture is not written.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| What was drawn once | `graphics`, `points` | drawn, `Once` below | no |
| The part that repeats | `repeat` | typed, `Repeat` below | no |
| Ready contacts: which there are is said by its behaviour | `contacts` | typed, `Contacts` below | no |

Stored as `SymbolDefaults`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Key: the word that finds it; other words for it | `key`, `aliases` | typed | no |
| Tag prefix, description, rating | `prefix`, `description`, `rating` | typed | no |
| Whether it joins a device already there | `join` | typed | no |
| Family in the library | `family` | typed | no |
| Has polarity | `has_polarity` | typed | no |

Stored as `ConnectionPointDef`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Which point it is, its place in the symbol | `key`, `at` | drawn | identity |
| Label | `label` | typed | no |
| Takes (how many wires) | `accepts` | typed | no |
| Polarity, side | `polarity`, `role` | typed | no |
| Protective earth | `earth` | typed (left out: as its key says) | no |

## What is drawn on a page

Stored as `Representation`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| What it shows, its page, its form and its part in the device | `subject`, `page`, `form`, `role` | set when it is drawn | identity |
| Its lines, and where its connection points are | `items`, `connection_points` | drawn | identity |
| Description of what a drawn contact switches | `description` | typed | no |
| Where its tag, rating, reference and labels go | `texts` | set by moving one (blank: automatic) | no |
| Locked in place | `locked` | typed | no |
| How many a symbol that draws itself draws here, and which of its contacts | `draws` | typed (blank: as the symbol starts) | no |

Stored as `Item`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Page, what it is, its line | `page`, `kind`, `style` | drawn | identity |
| Fill | `fill` | typed | no |
| Its place from back to front | `order` | typed | no |

Stored as `Layer`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed | identity |

## Standard and styles

A library the project uses. ISO and its base are taken when the project is made, and a company's standard is one more that
stands on ISO.

Stored as `Library`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | taken with it, or typed for a standard made here | identity |
| The word its own files call it by, and its version | `short`, `version` | taken with it | no |
| The library it stands on | `stands_on` | taken with it | no |
| Its groups that are turned off here | `off` | set | no |
| What it says as a layer of the standard | `copy` | taken with it | a layer: yes |

What a layer of the standard says, as the project keeps it.

Stored as `LayerCopy`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Values of the settings | `values` | taken; typed in a company's | no |
| What a field of a style is when no style says it | `field_values` | taken | no |
| Styles and types | `styles` | taken; typed in a company's | no |
| Required fields and display names, checks turned on or off | `fields`, `checks` | taken; typed in a company's | no |
| Conductor colours, core schemes, points of a channel, potentials | `lists` | taken | no |
| The company's logo, and the one for a print in Black | `logo`, `logo_black` | typed (one of the project's images) | no |
| Its symbols that take the place of one of the library below, by that one's key | `replaces` | taken | no |

A symbol of a layer that takes the place of one below it.

Stored as `StandIn`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Its key in its library | `key` | taken | identity |
| What the project knows it by | `symbol` | taken | identity |

A style or a type on one of the project's or the standard's lists.

Stored as `StyleRecord`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Name | `name` | typed (blank: it changes a built-in one, or is Custom) | no |
| On a list, or Custom for one cable, gland or wire | `kind` | set when it is made | identity |
| The library it came from, for a terminal type | `origin` | taken with it | no |
| Its fields, by what it is a style of | `body` | typed: a cable, wire, gland or part type, a PLC part, or one of those below | identity |

| Style | Stored as | Its fields |
| --- | --- | --- |
| Text style | `TextStyle` | `font`, `height`, `weight`, `colour` |
| Location style | `LocationStyle` | `line_type`, `line_weight`, `line_colour`, `label_style`, `fill` (kept, not drawn) |
| Page type | `PageType` | `sheet`, `frame`, `title_block`, `zones`, `checks`, `holds` (what its pages are for), `scale` |
| Frame and title block | `FrameStyle` | `border_weight`, `inner_weight`, `line_colour`, `grid_labels`, `sheet`, `margins`, `centre_marks`, `block` (where the title block sits), `title_block` |
| Title block's layout | `TitleBlockLayout` | `size`, `items`, `columns`, `rows`, `narrow` |
| A column or a row of a title block | `Track` | `from`, `size`, `least` |
| A title block's arrangement for narrow sheets | `Narrow` | `below`, `block` |
| Something in a title block: a line, a text, a field, the revision table, a logo | `BlockItem` | `kind`; `a`, `b`, `weight`; `at`, `text`, `draw`; `bind` (the field it prints), `label`, `own_caption`, `if_empty`; `rows`, `header`, `newest`; `name`, `prims`, `image` |
| Connector type saved in the project | `SavedConnector` | `connector` (its family, pin names and pin descriptions), `part`, `accessories` (the pieces bought with it), `layout` (how it is drawn) |
| Terminal type the project uses, as its library says it | `TerminalType` | `short_name`, `code`, `symbol`, `levels`, `decks`, `bridged`, `breaks`, `pe_level`, `order`, `rated_current`, `rated_voltage`, `wire_sizes` |
| Rating table | `RatingTable` | `source`, `rows` |
| Heat transfer | `HeatTransferEntry` | `k` (W/m²K), `source` |

Where the copy of something in a library came from. That it was edited in the project is worked out from the hash.

Stored as `LibraryOrigin`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The library, and its key there | `library`, `key` | taken with it | identity |
| The hash of what was taken | `hash` | worked out when it is taken | identity |

## Checks a person ignored

Stored as `RowRef`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| The check, what it is about and what it found | `check`, `about`, `facts` | set when the row is ignored | identity |
| Reason | `reason` | typed | no |

## Words of the required-field rules

Every field a rule can name, by its word, with its shown name and whether it is required by default. A user field's word is its
object's and its number, `device.user_1`, and it is never required.

| Word | Shown name | Required |
| --- | --- | --- |
| `device.description` | Description | yes |
| `device.location` | Location | yes |
| `device.function` | Function | yes |
| `device.rating` | Rating | yes |
| `device.datasheet` | Datasheet | no |
| `part.manufacturer` | Manufacturer | yes |
| `part.manufacturer_part_no` | Manufacturer Part No | yes |
| `part.supplier` | Supplier | no |
| `part.supplier_part_no` | Supplier Part No | no |
| `part.description` | Description | no |
| `accessory.description` | Description | yes |
| `part.qty` | Qty | yes |
| `part.unit` | Unit | yes |
| `part.pack_size` | Pack size | no |
| `item.tag` | Tag | no |
| `item.description` | Description | yes |
| `item.manufacturer` | Manufacturer | yes |
| `item.manufacturer_part_no` | Manufacturer Part No | yes |
| `item.supplier` | Supplier | no |
| `item.supplier_part_no` | Supplier Part No | no |
| `item.qty` | Qty | yes |
| `item.unit` | Unit | yes |
| `item.pack_size` | Pack size | no |
| `item.location` | Location | no |
| `item.function` | Function | no |
| `panel.manufacturer` | Manufacturer | no |
| `panel.manufacturer_part_no` | Manufacturer Part No | no |
| `panel.supplier` | Supplier | no |
| `panel.supplier_part_no` | Supplier Part No | no |
| `panel.description` | Description | no |
| `panel.pack_size` | Pack size | no |
| `wire.number` | Wire number | yes |
| `wire.type` | Wire type | no |
| `wire.size` | Size | yes |
| `wire.colours` | Colours | yes |
| `wire.potential` | Potential | no |
| `cable.description` | Description | no |
| `cable.type` | Cable type | yes |
| `cable.cores` | Cores | yes |
| `cable.shield` | Shield | no |
| `cable.length` | Run length | yes |
| `cable.manufacturer` | Manufacturer | yes |
| `cable.manufacturer_part_no` | Manufacturer Part No | yes |
| `cable.supplier` | Supplier | no |
| `cable.supplier_part_no` | Supplier Part No | no |
| `cable.end_location` | End location | yes |
| `cable.gland` | Gland | no |
| `cable_type.manufacturer` | Manufacturer | yes |
| `cable_type.manufacturer_part_no` | Manufacturer Part No | yes |
| `cable_type.supplier` | Supplier | no |
| `cable_type.supplier_part_no` | Supplier Part No | no |
| `cable_type.description` | Description | no |
| `cable_type.size` | Size | yes |
| `cable_type.cores` | Cores offered | yes |
| `cable_type.colours` | Core colours | yes |
| `cable_type.shield` | Shield | no |
| `cable_type.outer_diameter` | Outer diameter | no |
| `strip.offer` | Offer | no |
| `strip.manufacturer` | Manufacturer | yes |
| `strip.manufacturer_part_no` | Manufacturer Part No | yes |
| `strip.supplier` | Supplier | no |
| `strip.supplier_part_no` | Supplier Part No | no |
| `strip.level_label` | Label per level | no |
| `strip.accessory_manufacturer_part_no` | Manufacturer Part No | yes |
| `connector.family` | Family | no |
| `connector.size` | Size | no |
| `connector.half_location` | Location per half | no |
| `plc.slot_number` | Node and slot number | yes |
| `plc.plc_type` | PLC type | yes |
| `plc.slot_address` | Slot address | no |
| `plc.channel_text` | Channel text | yes |
| `plc.channel_address` | Channel address | no |
| `plc.plc_variable` | PLC variable | no |
| `plc.channel_safe_state` | Safe state | no |
| `page.title` | Description | yes |
| `page.folder` | Folder | no |
| `page.page_type` | Page type | no |
| `page.location` | Location | no |
| `page.function` | Function | no |
| `designation.description` | Description | yes |
| `project.title` | Project title | no |
| `project.project_number` | Project number | no |
| `project.drawing_number` | Drawing number | no |
| `project.customer` | Customer | no |
| `project.site` | Site | no |
| `project.company` | Company | no |
| `project.notice` | Company notice | no |
| `project.status` | Status | no |

## The project as a whole

Stored as `Document`.

| Field | Stored as | Kind | Required |
| --- | --- | --- | --- |
| Every object of a kind above, by its id | `aids`, `attachments`, `cables`, `connection_points`, `definitions`, `device_links`, `devices`, `enclosures`, `folders`, `images`, `items`, `layers`, `loose_parts`, `output_sets`, `pages`, `panel_items`, `placed_images`, `reports`, `representations`, `routes`, `styles`, `underlays`, `wires` | — | — |
| The order of its pages and of its folders | `page_order`, `folder_order` | typed | — |
| Its details and settings | `project`, `settings` | typed | — |
| The libraries it uses, and the one that is its standard | `libraries`, `standard` | set when it is made | — |
| Order qty typed on rows of the BOM | `bom_orders` | typed | no |
| Groups of the parts list, each with its name and its place among them | `bom_groups` | typed | no |
| Where a part stands in the parts list, and its group | `bom_places` | typed or dragged | no |
| Checks a person ignored | `ignored` | typed | no |
| Named versions | `versions` | typed | no |
| Values of its settings by their word, such as `print.language` | `display` | typed | no |

## Values with fields of their own

What a field above holds, where that is more than one word or number.

| Value | Stored as | Its fields |
| --- | --- | --- |
| A place on a page or in a symbol | `Pt` | `x`, `y` |
| A place on a panel's face | `FacePt` | `x`, `y` |
| How far something is moved | `Offset` | `x`, `y` |
| A width and a height | `Size2` | `width`, `height` |
| An enclosure's size | `Size3` | `width`, `height`, `depth` |
| A device's size | `DeviceSize` | `width`, `height`, `depth` |
| A rectangular cut-out | `CutOutShape::rect` | `width`, `height` |
| A round cut-out | `CutOutShape::round` | `diameter` |
| The two devices a comb busbar on a panel lies between, when they were picked | `BusbarEnds::between` | `from`, `to` |
| A stepped device | `DeviceShape::stepped` | `nose` (the height of its raised middle), `shoulder` (the depth at its terminals) |
| A device of blocks | `DeviceShape::custom` | `blocks` |
| A block of a device's shape | `ShapeBlock` | `at` (from the device's bottom-left corner), `size`, `depth` |
| Where a terminal is on its device's front | `Seat` | `edge` (Top, Bottom, Left or Right), `row` (inwards from the edge), `place` (from the left, or from the top) |
| One function, as a part or a device says it | `SaidFunction` | `kind`, `figures`, `closed_in` (of a device alone: the contacts closed in other positions than its symbol says, by number) |
| What one placed symbol draws of a symbol that draws itself | `Draws` | `count` (how many of what repeats), `contacts` (those drawn here, by their numbers from 1) |
| A contact or pole of a function | `FunctionWay` | `pole`, `points`, `power` (a main pole), `moves` (when it moves), `closed_in` (the positions a switch that turns has it closed in) |
| The figures of a function | `Figures` | `voltage`, `gives`, `amps`, `watts`, `rated_amps`, `dial_amps` (what it is set to), `curve`, `positions` (how many, where they have no names), `position_names` (in the order they stand in), `rest` (the one it rests in), `springs` (from which it goes back by itself), `timing`, `time_ms`, `resets`, `signal`, `range`, `speed_percent`, `up_ms`, `down_ms` |
| A position that a selector goes back from by itself | `Spring` | `from`, `to` (one it stays in) |
| A state of a symbol | `SymbolState` | `key`, `name`, `when`, `function` (blank: what the device is itself) |
| A shape of a symbol that some states hide | `Graphic` | `graphic`, `hidden_in` |
| A line, a text or a connection point that was drawn once | `Once` | `piece`, `more` (what it does when there are more: repeats, between, stretches or end) |
| How a part of a symbol repeats | `Repeat` | `direction`, `spacing`, `allowed` (how many there may be), `count` (how many it starts with), `numbers` (how its terminals are numbered) |
| How many there may be, as a range | `Allowed` | `fewest`, `most` |
| The ready contacts of a symbol | `Contacts` | `at` (the first), `spacing`, `worked_by` |
| A shape that is drawn in some states alone | `OnlyIn` | `states`, `graphic` |
| Where a symbol stands | `Placement` | `origin`, `rotation`, `mirror`, `scale` |
| A drawn symbol | `SymbolInstance` | `definition`, `placement` |
| A line | `Primitive::Line` | `a`, `b` |
| A polyline | `Primitive::Polyline` | `vertices`, `closed`, `bulges` (which segments are arcs) |
| A circle | `Primitive::Circle` | `center`, `radius` |
| An arc | `Primitive::Arc` | `center`, `radius`, `start`, `end` |
| A point | `Primitive::Point` | `at` |
| A text a person drew | `Primitive::Text` | `at`, `value`, `height`, `rotation`, `width`, `halign`, `valign` |
| How a line is drawn | `Style` | `layer`, `color`, `linetype`, `lineweight` |
| A fill | `ShapeFill` | `pattern`, `color` |
| The lines of a fill | `FillPattern::Lines` | `spacing` |
| The dots of a fill | `FillPattern::Dots` | `spacing` |
| How a trunking run or a cut-out looks | `ItemLook` | `fill`, `order` |
| Where a symbol's texts go | `TextPlaces` | `tag`, `rating`, `reference`, `labels` |
| Where one text goes | `TextPlace` | `place`, `rotation`, `shown` |
| A text's place that is a point | `Place::at` | `at`, `justify` |
| A text a symbol prints | `TextSlot` | `text`, `at`, `h`, `v`, `rotation` |
| Where a box's label sits | `BoxLabel` | `anchor`, `rotation`, `outside` |
| A cable's slash | `Form::Slash` | `cores` |
| A cable's reference | `Form::CableEnd` | `direction`, `link` |
| A sheet | `SheetSpec` | `width`, `height`, `columns`, `rows`, `column_labels`, `row_labels` |
| A tag, and whether it is automatic, typed or a placeholder | `TagSlot` | `state` |
| A device's location or function, and whether a person set it | `Place` | `state` |
| What a device is a part of | `PartOf` | `device`, `name` |
| Linked symbols | `SymbolLink` | `symbols` |
| A network port a cable's end is at | `CablePort` | `device`, `port` |
| A contact | `ContactEntry` | `poles`, `kind`, `power` (a main contact), `delayed` (it moves after the time of its timer) |
| Where a contact table was moved to | `ContactTable::at` | `dx`, `dy` |
| A rated voltage | `RatedVoltage` | `volts`, `current` (AC or DC) |
| A range of current | `CurrentRange` | `low`, `high` |
| The ratio of a current transformer | `CurrentRatio` | `primary`, `secondary` |
| A range of frequency | `FrequencyRange` | `low`, `high` |
| What a signal's two ends stand for | `SignalRange` | `min`, `max`, `unit` |
| A potential's supply | `Supply` | `system`, `line_to_line`, `line_to_neutral`, `frequency`, `nominal` |
| Where a line ends on another line | `RouteEnd::On` | `route`, `at` |
| Where a core that is no wire yet is | `CorePosition::route` | `route`, `landed` |
| A wire's number | `WireNumber` | `text`, `kind` (typed, or from which sequence) |
| A wire's rating inputs | `WireInputs` | `basis`, `manual`, `bundling` |
| A cable's rating inputs | `CableInputs` | `basis`, `manual`, `method`, `ambient`, `grouped`, `voltage`, `system`, `vd_limit` |
| What protects a wire or a cable | `ProtectedBy` | `device`, `fuse` |
| A cable's two ends | `CableEnds` | `from`, `to` |
| What one end of a cable is planned to be | `EndPlan` | `gland`, `shield_inside`, `shield_earthed`, `location`, `function`, `port` |
| Cores offered by number | `CoreOffer::counted` | `n`, `earth`, `size` |
| Cores offered in pairs or groups | `CoreOffer::grouped` | `groups`, `per_group`, `size` |
| Cores offered by size, one part | `SizedCores` | `n`, `per_group`, `earth`, `size` |
| A cable's rated voltage | `CableVoltage` | `to_earth`, `between` |
| The rating of a cable type or a wire type | `ConductorRating` | `material`, `max_temperature`, `conductor_class`, `rated_at` |
| A size of a wire type | `SizeLine` | `size`, `colours`, `amps`, `resistance`, `outside_diameter`, `weight`, `copper`, `datasheet`, `ferrule` |
| A colour a size is sold in | `SizeColour` | `colours`, `manufacturer_part_no`, `supplier_part_no` |
| How a line is drawn and labelled | `LineLook` | `line_colour`, `line_type`, `line_weight`, `label_rule`, `label_form` |
| A test pulse, as a potential names it | `TestPulse` | `name`, `from` |
| A test pulse at a connection point or a channel | `PointPulse` | `use` (gives or expects), `name`, `from` |
| Something on a terminal strip | `StripItem` | `id`, `kind` |
| An accessory on a terminal strip | `Accessory` | `item`, `closes`, `by_rule` |
| A jumper bar | `JumperBar` | `ends`, `part`, `shown` |
| One end of a jumper bar | `BarEnd` | `item`, `level`, `clamp` |
| A terminal type's part | `TypePart` | `terminal_type`, `part` |
| How many terminals of a type are offered | `TypeCount` | `terminal_type`, `count` |
| What every strip takes | `StripDefaults` | `parts`, `terminal_parts`, `bar_length`, `marker_card` |
| A symbol, by its library | `SymbolId` | `library`, `definition` |
| A tag prefix of one symbol | `PrefixRow` | `library`, `definition`, `prefix` |
| Where a symbol came from | `Origin` | `library`, `definition`, `library_seq`, `content_hash` |
| A library the project uses | `Library` | `name`, `short`, `version`, `stands_on`, `off`, `copy` |
| What a layer of the standard says, as the project keeps it | `LayerCopy` | `values`, `field_values`, `styles`, `fields`, `checks`, `lists`, `logo`, `logo_black`, `replaces` |
| A symbol of a layer that takes the place of one below it | `StandIn` | `key`, `symbol` |
| A CPU | `Cpu` | `family` |
| A drive | `Drive` | `kind`, `axes` |
| A slot's attributes | `SlotAttributes` | `safety_rated`, `intrinsically_safe`, `calibration_certificate` |
| A slot's address | `AddressPin` | `start`, `size` |
| The first input and output byte | `IoStart` | `input`, `output` |
| A group of channels | `ChannelGroup` | `signal`, `count`, `channels` |
| A slot's terminals | `SlotTerminals` | `terminals`, `supply_groups` |
| One terminal of a slot | `SlotTerminal` | `name`, `role`, `channels`, `point` |
| A supply group of a slot | `SupplyGroup` | `name`, `terminals`, `channels` |
| Diversity groups | `PowerSettings` | `groups` |
| A diversity group | `DiversityGroup` | `name`, `on` (how many are on at once) |
| Derating | `Derating` | `from`, `slope` |
| A fan | `Climate::fan` | `airflow` |
| A filter fan | `Climate::filter_fan` | `airflow` |
| A heater | `Climate::heater` | `power` |
| An air conditioner | `Climate::air_conditioner` | `cooling` |
| A heat exchanger | `Climate::heat_exchanger` | `per_kelvin` |
| Another thing that heats or cools | `Climate::custom` | `name`, `per_kelvin`, `cooling` |
| Cooling power | `CoolingPower` | `power`, `inside`, `ambient` |
| How an enclosure stands | `Installation` | `stand`, `left`, `right` |
| The lowest temperatures a heater is for | `HeaterNeed` | `min_ambient`, `min_inside` |
| Other heat in an enclosure | `OtherLoad` | `what`, `heat_loss` |
| What 3D last said of an enclosure | `EnclosureIn3d` | `link`, `taken`, `size`, `room`, `plate`, `door`, `left_out` |
| A plate or a door in 3D | `SheetIn3d` | `size`, `view` |
| What was left out of an update from 3D | `LeftOut` | `name`, `why` |
| What 3D last said of a device | `DeviceIn3d` | `face`, `at`, `turn`, `part_no`, `shape` |
| What the part of a device is like in 3D | `ShapeIn3d` | `size`, `front`, `picture`, `from_left` |
| The picture of a part | `Picture` | `view`, `fits` |
| What 3D last said of a rail | `ItemIn3d::rail` | `face`, `from`, `axis`, `length`, `profile`, `part_no` |
| What 3D last said of a trunking run | `ItemIn3d::trunking` | `face`, `from`, `axis`, `length`, `width`, `depth`, `type`, `part_no` |
| What 3D last said of a cut-out | `ItemIn3d::cut_out` | `face`, `at`, `shape` |
| What 3D last said of a fitted plate | `ItemIn3d::fitted_plate` | `face`, `at`, `size`, `part_no` |
| What a dimension starts or ends at, a place on the face | `Anchor::face` | `face`, `point` |
| What a dimension starts or ends at, a panel item | `Anchor::item` | `item`, `point` |
| What a dimension starts or ends at, a device | `Anchor::footprint` | `rep`, `point` |
| A panel layout page | `PageKind::panel_layout` | `enclosure`, `scale`, `view` |
| A page of one terminal strip | `PageKind::terminal_strip` | `strip` |
| A page of a report | `PageKind::report` | `report` |
| What a panel layout page shows | `PanelView` | `shows`, `cable_entry`, `device_detail`, `holes_from` |
| Whole faces | `Shows::whole` | `views`, `overview` |
| A part of a face | `Shows::part` | `face`, `crop` |
| The part between two rails | `Crop::rails` | `first`, `last` |
| A part drawn as a rectangle | `Crop::rect` | `lo`, `hi` |
| A panel layout page's labels | `PanelLabels` | `tag`, `bom_ref`, `own` |
| A label that is not as the page's rule has it | `Record` | `of`, `shows`, `label` |
| How such a label looks and where it is | `OwnLabel::shown` | `look`, `place` |
| Where such a label was moved to | `PointAt` | `point`, `at` |
| A required-field rule | `FieldRule` | `required`, `name`, `kind`, `prints` |
| A report's column | `ReportColumn` | `field`, `heading` |
| A report's filter | `FilterLine` | `field`, `test` |
| A report's sort | `SortLine` | `field`, `descending` |
| A report's group | `GroupLine` | `field`, `new_sheet` |
| A row of the BOM | `BomRowId` | `section`, `group`, `part` |
| A row's part, by its number | `RowPart::number` | `manufacturer`, `manufacturer_part_no`, `description`, `counts` |
| A row's part, a wire | `RowPart::wire` | `manufacturer`, `manufacturer_part_no`, `size`, `colour` |
| A row's part, as it is drawn | `RowPart::drawn` | `manufacturer`, `description`, `counts` |
| A row's part, of one device or run | `RowPart::of` | `owner`, `description` |
| A group of the parts list | `ItemGroup` | `name`, `at` |
| Where a part stands in the parts list | `ItemPlace` | `group`, `at` |
| A part that has a place | `PlacedRef` | `part`, `place` |
| A rev | `Rev` | `stage`, `n` |
| How revisions are counted | `RevScheme` | `stages` |
| One stage of it | `StageWords` | `kind`, `prefix`, `width`, `start`, `dash_first`, `skip` |
| What the checks of a release left out | `ChecksLeftOut` | `ignored`, `off`, `potentials` |
| The highest number of a tag prefix | `HighMark` | `mark`, `was`, `generation` |
| The file an image was made from | `Before` | `media`, `px`, `bytes` |
| A place in a title block | `Rect` | `x`, `y`, `w`, `h` |
| How a title block's text is drawn | `TextDraw` | `size`, `bold`, `align`, `colour`, `style`, `lines` |
