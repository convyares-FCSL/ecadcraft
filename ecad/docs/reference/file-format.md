# The `.ecad` file format

What a project file holds and how ECAD reads and writes it, as built. The code is `ecad-file` (the tables,
records, canonical form, hash chain, snapshots, opening, saving and Verify) on top of `ecad-store` (the redb
database handle, the writer lock, the steps of an atomic replace). Where this page and the code differ, the code
is right and this page is wrong.

Words: a **project file** is one `.ecad` file. A **branch** is a line of history; the original one is `main`. A
**transaction** is one recorded step (an edit, an undo, a redo or a merge), made of **ops**. A **version** is a
name a person gives a point in history; a **revision** is an issued one (Rev A, B…). A **snapshot** is the
document's state at a point, stored as **chunks**, so opening does not replay the whole history.

## Versions of the format

A file records four numbers. Each is independent of the others and of the product version.

| What | Where | Value this build writes | Reading another value |
| --- | --- | --- | --- |
| Container version | `meta.container_version` | `2` (`ecad_file::schema::CONTAINER_VERSION`) | refused: the file does not open |
| Codec | `meta.codec` | `"json/1"` (`ecad_file::schema::CODEC`) | refused |
| Record version | `meta.schema_version` | `13` (`ecad_file::SCHEMA_VERSION`, in `ecad-file/src/record.rs`) | opens read-only, named "older format version (file 12, this build 13)" or "newer…", when it reads to its head; refused otherwise, saying how many transactions could be read ("only 4 of its 18 transactions could be read"), or, when its records do not read at all, "written by another format version (file 12, this build 13); this build cannot read it" (never "damaged": damage is only said of a file of this build's format) |
| Op version | `v` in every op | `1` (`ecad_file::records::OP_VERSION`) | the record is refused (`OpVersion`) |

The **record version** says what record contents mean. Every change to the format bumps it: a record's fields
or meaning, an op, a canonical form. The golden test (`ecad-file/tests/golden/`) pins it together with the hash
of the golden project's last transaction, so a changed format with the old number fails there. The versions so
far:

| Record version | Change |
| --- | --- |
| 1 | The first format. |
| 2 | Typed revisions, point names. |
| 3 | A terminal strip level's own label is the property `block_label.<p>.<n>`. |
| 4 | Device data: a potential's supply, a motor's rated voltage and the new rating fields. |
| 5 | A version row has no `tag_rule`: a snapshot's `model:meta` tag marks are always counted as this build counts them. Free text is bounded and strict: a folder, layer, linetype or definition name, a connection point's label, a potential's name and a transaction's label are trimmed, non-empty and within their length (folder 100, layer and linetype 255, definition 128, connection point 64, potential 24, transaction 200 characters), with no hidden character; a potential's `prefix` and the wiring `unclassified_prefix` (24 characters) are left out when empty; `label_rule` is `net` or `each`. Project settings name a symbol by identity, never by its word or key: `tag_prefixes` is a list of `{library, definition, prefix}` rows, one per symbol (a built-in starter is its fixed ID in the starter library, a project symbol its lineage in the project-symbol library), and a symbol named twice is a read error; a project's override of a symbol's description or rating is the project property `symbol.<library>/<definition>.description` (or `.rating`), each ID 32 lower-case hex digits. The terminal-block starters' words are named in full (`terminal_block2`, `terminal_block2_bridged`, `terminal_block3`, `terminal_block_lnpe`, `terminal_block_sensor`, their levels `.1`, `.2`, `.3`, and `terminal_block_disconnect`), and the fuse starters are `terminal_block_fuse` (a strip's fuse level, also its role word) and `fuse_terminal_block` (the fuse terminal device); words are names only and never stored. A terminal type is named by its starter's word in every key: `terminal_block.<word>.levels` and `.description`, a strip's `part_number.<word>`, `maker.<word>` and `article_number.<word>`, and the project's `strip_<word>_<field>`. A value that breaks the rule is a read error. Panel layout: enclosures (`CreateEnclosure`, `DeleteEnclosure`, `ModifyEnclosure`) and panel items (`CreatePanelItem`, `DeletePanelItem`, `ModifyPanelItem`), kept in `model:enclosure:` and `model:panel_item:` chunks; the page kind `panel_layout` with its enclosure and scale; the representation form `Footprint` (face, centre, quarter turn, rail) with the role `footprint`; a device's `datasheet` (size, mounting, cut-out, pitch, and `power`: dissipation, supply current, peak current, peak limit, derating, a fan's airflow or a heater's power, diversity group), left out while empty. Power: an enclosure's `heat` (installation, ambient, inside limit, heat transfer as a `heattransfer` style or typed W/K, heater minimums), left out until typed; the project settings' `power.groups` (each a name and `on`: a `count` or a `factor` in percent), left out while empty; a potential's `kind` (`line`, `return`, `earth`) and `fed_by` (a device ID), each left out when not typed. A PLC module has no `power_loss`: its loss is its datasheet's dissipation. A page type's `scale` (`1:4`), the scale its new panel layout pages take. A connection point's `role` (`supply`, `output`), left out when not known; the op `ModifyConnectionPoint` (`id`, `before`, `after`: only the role differs). Underlays (`CreateUnderlay`, `DeleteUnderlay`, `ModifyUnderlay`), kept in `model:underlay:` chunks: a drawing from 3D on a drawn page with its drawing map (each view's `scale`, sheet mm per real mm, left out when the map gives none), its DXF kept in `assets`. |
| 6 | A cable's `cabinet_end` (`a` or `b`, left out when `a`): which end of its core wires is its cabinet end. |
| 7 | A route's `potential` (24 characters, left out when none): the potential chosen for a line with a free end, kept until the wire it becomes takes it. A wire number's `kind` replaces its `fixed` flag: `fixed` (typed by a person), `{"auto_from": "24V"}` (written from that potential's sequence), or left out (written from the plain sequence). |
| 8 | Two protection kinds: `motor_breaker` (a current setting range `{low, high}` in amperes, a breaking capacity, auxiliary contacts) and `overload` (a current setting range, a trip class `class10`, `class20` or `class30`, auxiliary contacts). A terminal's connection point on one side of its circle: the point key `.edge.n`, `.edge.e`, `.edge.s` or `.edge.w`. |
| 9 | A cable's core offer is typed: the cable's `offer` and a cable type's `cores` are `{"counted": {n, earth, size}}` (`earth` is `with`, `without`, left out when unsaid; `size` left out when none), `{"grouped": {groups, per_group, size}}` or `{"listed": [labels]}`; a cable has no `cores` property. A core has its own `size` and its `group` (from 1), each left out when none. A terminal strip's `numbering` (`pass_through`, left out, or `new_number`), `numbering_at` (a position's own, by label, left out when empty). A new-number block gives the new number to the wires on its second clamp. |
| 10 | A device's datasheet `size` has `depth` only when it is known (`{"width", "height"}` from a front view, or with `"depth"`). The project's `rev_scheme` is `{"stages": [..]}` (one to four stages) and a rev is `{"stage", "n"}`; a revision point's key is `stage:n`. |
| 11 | A symbol representation's `texts`: where its tag and its connection point labels go and which are hidden, `{"tag": {"place": …, "shown": false}, "labels": {"<point key>": {…}}}`. A `place` is `{"anchor": "n"}` (one of `n`, `ne`, `e`, `se`, `s`, `sw`, `w`, `nw`: a side of the symbol, or of the point for a label, before the symbol is turned) or `{"at": {"x": …, "y": …}, "justify": "lt"}` (a point in the symbol's own frame; `lt`, `ct`, `rt`, `lm`, `cm`, `rm`, `lb`, `cb`, `rb`). A label is keyed by its point's key in the symbol definition (`A1`, `.edge.n`). `place` is left out for the default place, `shown` while true, and `texts` while empty; a place on a representation that is not a symbol, or at a point that is not finite, is refused. A terminal level's connection points are its clamps: the key `.n.c` is clamp c of level n (both from 1; a built-in level has two, a disconnect or fuse level's clamp 1 and clamp 2 are not joined). The keys `.n`, `.ni` and `.no` are gone. |
| 12 | A device's `part_of` (left out when none): `{"device": "<id>", "name": "X01"}`, the device a sub-part belongs to and its name there (1 to 16 characters with no space, `.` or `:`). A device with `part_of` has no tag of its own, and is never its own `part_of`; either is a read error. A wire type's `label_form` (`project`, `above` or `inline`, left out when not set): how its wire labels are drawn. A device's and an item's `supplier` (who it is ordered from, left out when none) and an item's `pack` (pieces per pack, 1 to 10000, left out when none; its `qty` then counts packs). A `panel_layout` page's `view` (left out for the overview, both faces whole): `{"faces": "plate"|"door"|"both", "crop": "whole"|{"rail": "<id>"}|{"rect": {"lo": {"x", "y"}, "hi": {"x", "y"}}}}`, each part left out at its default; a crop shows one face, a rectangle with its low corner below and left of its high one, or either is a read error. An enclosure has one overview page and any number of views. A panel item's `note` (one line, at most 80 characters, left out when none), which replaces a cut-out's own `note`. A representation's `role` may be `additional`: an additional main symbol, the device's main symbol drawn again elsewhere (its `connection_points` name the device's points it shows; a label the device has is the same point). A device symbol representation's `description` (one line, 1 to 40 characters, left out when none; on any other representation a read error): what that drawn contact switches, printed beside its rows in the contact table. Typed, each left out while empty: the project's `numbering_high` (`{"K": {"mark", "was", "generation"}}`, a renumber's tag high-water marks; never merged), replacing `numbering.high.<P>`; a device's `part_locations` (`{"socket"|"plug"|<part role>: <location id>}`), replacing `location.<role>`; a cable's `ends` (`{"from"|"to": {"gland", "location", "function"}}`, gland at most 40 characters) and `designation` (at most 100 characters), replacing `gland.*`, `end.*.location/function` and `designation`. A potentials-table row's `id`; a wire's, route's and wire type's `potential` is that id. A row without an `id`, or a `potential` that is not an id (32 hex digits), is a read error that names the field. A contact offer entry's `kind` may be `co` (a change-over contact), with `poles` a count or `{"changeover": ["11", "12", "14"]}` (common, NC side, NO side). A switching device's `contact_table_descriptions` (`shown` or `hidden`, left out for the project's default): whether its contact table prints the descriptions. A definition's text slot `text` may be `contact_label.1`, `.2` or `.3` (a contact table row's labels: a change-over's common, NC side and NO side) or `contact_place` (where that contact is drawn): the slots of a contact table's base symbols. A device type `busbar` (`{"busbar": {"poles": "3p", "rated_current": 63.0}}`, each field left out when not set): a bought bar joining terminals as one conductor; a wire's `busbar` (left out when none): the busbar device the wire is a run of (no wire number, not a wire to cut). The settings' `busbar_prefix` (left out for the built-in `WB`). A terminal strip's typed data, each left out while empty: `jumper_bars` (`{"<n>": {"positions": [{"one": <end>} \| {"range": {"from": <end>, "to": <end>}}], "part": <part line>}}`, an end `{"position", "level"?, "clamp"?}`, numbers 1 to 999, at most 999 items; a backwards range, a range of one end, or different levels at different positions is a read error), `accessories` (`{"start", "end": [<item>], "after": {"<label>": [<item>]}, "markers": ["<label>"]}`, an item `end_stop`, `end_plate`, `partition` or `strip_label`, at most 8 at a place), `parts` (`{"end_stop"\|"end_plate"\|"end_plate_pe"\|"partition"\|"marker"\|"strip_label"\|"jumper": <part line>}`), `terminal_parts` and `offer` (`[{"terminal_type": <library entry>, "part": <part line>}]`, `[{"terminal_type": <library entry>, "count": 1..}]`, a library entry `{"library": "<id>", "definition": "<id>"}` as a symbol names one, each type once, at most 999 positions offered), `bar_length` (2 to 50), `marker_card` (1 to 100) and `level_labels` (`{"<position>": {"<level>": "<label>"}}`, 1 to 24 characters, levels from 1). The project settings' `strips` holds the defaults every strip takes field by field: `parts`, `terminal_parts`, `bar_length`, `marker_card`. These replace the strip properties `jumper_bar.*`, `acc.*`, `block_label.*`, `terminal_blocks`, the accessory and terminal-type part keys and the project's `strip_*`; a record holding one of them is a read error. What a fuse supplies (`serves`, one line, 1 to 64 characters, left out when none): a fuse bank's `serves` by output number (`{"1": "PLC supply"}`), and a single fuse's or fuse terminal's protection is `{"rating": {…}, "serves": "…"}`, its rating left out while nothing is rated. A polyline item's `bulges` (left out while every segment is straight): `{"<n>": <bulge>}`, the arc of the segment starting at vertex n (the closing segment of a closed polyline starts at the last vertex), a bulge being the tangent of a quarter of the arc's sweep, positive anticlockwise; a bulge of 0, one that is not a finite number, or one on a segment the polyline does not have is a read error. A revision cloud is a closed polyline whose every segment bulges. A PLC channel point's role (in its key, `.3.U+`) may be `U+`, `U-` or `Uv`: a voltage input, its return and a sensor supply; or `C`, `RES`, `US` or `M`: an IO-Link port's communication point, reserved point, supply and ground. Required-field rules, each left out while empty: the standard's and the project settings' `fields` (`{"part.order_code": {"required": true, "name": "Article No"}}`, a field by its word, `required` and `name` each left out when not set, a name 1 to 40 characters with no control characters); an unknown field word, a longer name or another key is a read error. The op `SetFieldRule` (`{"at": "standard"|"project", "field", "before", "after"}`, a rule or `null`) sets one field's rule at one level; at `standard` the project must have a standard, and an empty rule is never stored. A PLC station's own `slots` (1 to 999), `first_slot` (`"0"` or `"1"`) and `start` (`{"input": 0, "output": 256}`, bytes 0 to 65535, each left out when not set), and a PLC module's own `first_channel` (`"0"` or `"1"`), `pins` (`role` or `channel`) and `channel_bytes` (1 to 32: the bytes one of its analogue channels or IO-Link ports takes, as its function says), each left out when it follows the project's default; they replace the object-level property keys `plc.slots`, `plc.slot.first`, `plc.address.start.*`, `plc.channel.first`, `plc.pins` and `plc.address.analog/iol.bytes`, which are no longer read on a device. A cable's `type_text` (its type as the person wrote it, one line, at most 64 characters, shown and never read for meaning) and `type_cores` (the core offer its notation names, `{"counted": {"n": 7, "earth": "with", "size": "1.5"}}`, written by the command that sets the type; the last source of the cable's offer, after its own and its cable type's), replacing the property `type`. A wire's `length` (its run length in metres, as a cable's `length`; left out when not given): what a volt drop uses. A symbol definition's `defaults.family` (left out when none): `basic`, `contacts`, `protection`, `sensors`, `actuators`, `connectors`, `plc` or `other`, the type it is grouped under; another word is a read error. A symbol representation's `texts.rating` (`{"place", "shown"}` as its `tag`, left out while at its default place and shown): where the rating that symbol prints sits and whether it is shown; a fuse terminal prints its strip position's rating (`6.3A T`, from the strip's typed `fuses`), other symbols draw none. A device's `symbol_links` (left out while empty): `[{"symbols": ["<representation id>", …]}]`, each a mechanical link joining 2 to 32 of the device's own symbols, the leading one first (it keeps the tag; the line and the hidden tags are drawn from the group, never stored). A symbol in two groups, a symbol of another device, a symbol named twice or a group of one is a read error. A symbol text place's `rotation` (in a representation's `texts`, left out when 0): `90` turns the text a quarter on the page to read upwards, whatever the symbol's turn; another number is a read error. A location box's `label` (left out for the default, inside the top-left corner and upright): `{"anchor": "e", "rotation": 90}`, the side or corner of the box the label sits inside and its turn. A jumper bar's `shown` (left out while true): `false` hides it, so nothing is drawn at its terminals; it still joins its positions' nets and is still bought. A representation's `role` may be `cable-mark`: a mark drawn on a cable's cores (a twist, a screen), a symbol representation of the cable whose definition has no connection points, so it never touches a net; the drawing that breaks the cores under a twist is worked out from its place and extent, never stored. A `cable-mark` on anything else, or showing a definition with connection points, is a read error. A PLC module's own `address_style` (`byte.bit`, `iec`, `percent`, `slot` or `none`, as a station's; left out when it follows its station's, else the project's): how that card's channels are addressed. A `panel_layout` page's `view` may hold `cable_entry` (`shown` or `hidden`, left out when shown): whether the page prints the list of cables entering its enclosure. A panel item may be a `busbar` (`{"busbar": {"rail": "<id>", "from": "<device id>", "to": "<device id>", "part": <part line>}}`, `part` left out while blank): a bar across the devices side by side on one rail, from one end device to the other; its length is read from their footprints, never stored, and an end device off the rail draws no bar. A `panel_layout` page's `view` `crop` may be `{"rails": {"first": "<id>", "last": "<id>"}}`: a band of the face across its whole width holding those two rails and what lies between them, from halfway to the next rail above to halfway to the next rail below (or the face's edge), worked out from the rails where they are, so a moved rail moves it; a band naming one rail twice is a read error. A cable's `cabinet_end` is renamed `from_end`: the device (an id, left out when none) at its From end. A fuse bank's `marks` (by output number, left out when none): each output's own designation. A part line's `description` and a loose item's `description` are one line of 1 to 255 characters (a part line's was 64, an item's 200). |
| 13 | Checks a person has decided on. The project's settings and the standard have `checks` (left out while empty), a map from a check's name to `true` or `false`, with the op `SetCheckSwitch`. `model:project` has `ignored` (left out while empty), a list of `{"check", "about", "facts", "reason"}`, with the op `SetIgnore`. A revision record has `left_out` (left out when nothing was): `{"ignored": <rows>, "off": [<checks>], "potentials": [<names>]}`. A connector's `ignored` is gone. A potential has `follows_incoming` (`true` when its supply is the project's incoming one; left out when it is its own) and `checked` (`false` when it is left out of the checks on supplies and joins; left out when it is checked), and `description`, what a person says of it (1 to 255 characters on one line; left out when not typed). A cable has no `designation`. A single-phase supply (`ac1`) may have `line_to_line`, the voltage between its two lines (left out when not typed). A style catalogue `gland` holds gland types: `size`, `diameter_from`, `diameter_to` (mm), `for_shielded`, `for_armoured` and `part`, each left out when not set; a built-in one has its `size` only. A style record has `kind`, `custom` for the values typed for one cable, wire or cable end (left out for a type on the lists): it has no name, is in the project's styles only, and is deleted when nothing uses it. A cable end's `gland` is `{"type": "<gland type id>"}` for one picked or `"none"` (left out when ECAD chooses it), with `shield_inside` (left out when false). A cable type has `armoured` and no `gland`. A part (a device's main part, an accessory, a loose item, a panel item's and any other `PartLine`) has `consumable` (`true` or `false`, left out when what the thing is says it) and `stock_length` (metres in thousandths, above 0; left out when none). A terminal strip has `items`, its rail in order: each `{"id", "kind"}`, the kind `{"terminal_block": {"label", "terminal_type", "function"?, "marker"?, "numbering"?, "levels"?}}` (`function` is `"protective_earth"`, `"disconnect"` or `{"fuse": {<rating>}}`, left out for feed-through; `levels` the levels' own labels by level) or `{"accessory": {"item", "closes"?}}` (`item` is `end_stop`, `end_plate`, `partition` or `strip_label`; `closes` when it stays last). A jumper bar has `ends`, each `{"item": "<item id>", "level"?, "clamp"?}` (left out when 1), in place of `positions`. A strip has no `accessories`, `fuses`, `numbering_at` or `level_labels`; two items with one id, two blocks with one label, or a jumper bar end that is no block of the strip is a read error. What the BOM buys: a part line has `packs` (left out while empty), the sizes it is sold in, ascending (`[1, 5, 10]`; 1 is sold singly), in place of `pack`, and `on_bom` (`listed`, `consumables` or `left_out`; left out when nobody has said), in place of `consumable`. A cable and a cable type have `supplied` (`reel` or `premade`); a wire type has `packs` and `on_bom` (`true` or `false`). `model:project` has `bom_orders` (left out while empty), a list of `{"row", "order", "typed_for"}`, with the op `SetBomOrder`. A PLC slot (`plc_module`) has `plc_type`, one value: a word (`digital_in`, `digital_out`, `analog_in`, `analog_out`, `mixed`, `io_link`, `position`, `measurement`, `safety_logic`) or one with data (`{"drive": …}`, `{"communication": …}`, `{"system": "power_feed"}`, `{"custom": "<name>"}`), and `groups` (left out when it has no channels), each `{"signal", "count", "channels"}`. A `signal` says which kind of channel it is and exactly what it carries: `{"digital_in": "dc24v"}`, `{"analog_in": "pt100"}`, `{"analog_in": {"custom": "0..50 mV"}}`, `"io_link"`. A channel has its own `signal` when it is not its group's, `not_used` when it is stated so (left out when not), a `range` `{"min", "max", "unit"}` (each part, and the whole, left out when not said; a `unit` is a word, `"bar"`, or `{"custom": "<name>"}`), and `safety`, `"safety"` or `"standard"` (left out when it is its slot's). A `backplane_current` of 0 is a slot that draws nothing. A connection point and a symbol definition's connection point have `polarity` (`plus` or `minus`, left out when it has none or it is not known): the + or the - of a DC device. A point's is copied from its symbol when it is made and when the symbol is updated. A symbol definition's `defaults` have `has_polarity` (`true` when a device of it works one way round only; left out when not), and a device has its own `has_polarity` (`true` or `false`, over its symbol's; left out when it is as its symbol says). |

There are no upcasts and no converters: a build reads the record version it writes, and opens other versions
read-only when it can read them to their head. A file of another version that this build cannot read to its head
is refused rather than shown in part: the part would look like the whole project, and a copy of it would keep only
that part. Damage in a file of another version is reported with its version, never hidden by it, and such a file
gets no Save As advice.

## The container

A project file is one **redb** database: pure Rust, crash-safe, one file, nothing to install and no server.
redb's physical file format is redb's; ECAD owns the tables, keys and values below. The redb version is pinned
exactly in the workspace manifest (`redb = "=4.5.0"`): changing it is a deliberate change with its own review and
tests, never a routine update.

### Tables

| Table | Key | Value |
| --- | --- | --- |
| `meta` | name (string) | JSON: container facts only |
| `branches` | branch ID (16 bytes) | JSON: the branch's name, status, parent, fork point and head |
| `transactions` | branch ID ‖ `seq` (24 bytes) | `flag` (1 byte) ‖ chain value (32 bytes) ‖ body |
| `versions` | branch ID ‖ kind byte ‖ name (UTF-8) | JSON: a point, the hashes of its chunks, its undo and redo stacks |
| `chunks` | chunk hash (32 bytes) | `flag` ‖ body |
| `assets` | SHA-256 of the bytes (32 bytes) | media type length (u16, big-endian) ‖ media type ‖ bytes |

- Integers in keys are big-endian, so key order is numeric order.
- `meta`, `branches` and `versions` values are JSON, small enough to read by eye.
- One `transactions` table holds every branch, so the schema stays fixed as branches come and go.
- **Append-only is enforced by ECAD's API**, not by redb. The only write paths (`ecad_file::store::Writer`)
  are: `append_tx` (a `transactions` row directly after the branch's last one; any other `seq` is refused, with
  checked arithmetic, so nothing follows a row at 2^64 − 1), `put_chunk` and `put_asset` (insert only if absent;
  a chunk's hash must match its body), `put_branch`, `put_version` and removing a version row, `set_meta` (only
  the names below) and `copy_all` (every row into an empty file, for Save As). No code path updates or deletes a
  `transactions` row.

### `meta`

| Name | Value |
| --- | --- |
| `format` | `"ecad-project"` |
| `container_version` | `2` |
| `schema_version` | the record version (above) |
| `codec` | `"json/1"`: each transaction row is its canonical JSON record (`bin/1` is reserved for a later codec) |
| `file_id` | the project ID |
| `writer` | the build that last committed |
| `created_ms` | when the file was created, milliseconds since 1970 (informational) |
| `cache` | `{"every": n, "latest": {<branch ID hex>: {"kind", "name", "seq"}}}`: the automatic snapshot interval and, per branch, the snapshot opening uses |
| `active` | the ID (32 hex digits) of the branch the project was last shown on; absent, unknown or not open means `main` |

`meta` never holds project data (title, customer, settings): those are transactions. A `meta` name this build
does not know is an unknown word: the project opens read-only, the reason names it ("unknown meta name
`future_name`"), and nothing writes to the file. Unknown fields inside a `meta` value are refused.

The automatic snapshot interval defaults to 2,000 transactions. It is about the file, not the design, so it is not
a project setting (`Project::set_snapshot_every`).

### `branches`

| Field | Meaning |
| --- | --- |
| `name` | the person's name for it; unique among open branches; `main` for the original branch |
| `status` | `open`, `merged` or `archived` |
| `parent` | absent for `main`; else the parent branch's ID (32 hex digits) |
| `fork_point` | absent for `main`; else `{seq, chain}`: the parent transaction it starts after (`seq` 0 is the parent's own start) |
| `head` | `{seq, chain}`: the branch's last transaction |
| `release_line` | whether revisions may be issued on it; `true` for `main` only |
| `merged` | optional, `{into, seq}`: the target branch and the merge's `seq` there, for a merged branch |
| `created_ms`, `created_by` | optional, for display |

- `main`'s ID is the first 16 bytes of `SHA-256("ecad-branch/main\0" ‖ project ID as 16 big-endian bytes)`, so
  every file of a project names it alike. Every other branch has a random 128-bit ID.
- A new branch's row is written at once, in a write transaction of its own, with `head` `{0,
  C(0)}` (see [Hashes](#hashes)). Creating a branch writes no snapshot. Rename, archive and reopen rewrite the
  row the same way; `main` cannot be renamed or archived.
- `head` must equal the branch's last `transactions` row. A reader checks it when it opens the branch; a
  difference is damage.
- Unknown fields are refused.

### `transactions` and the history model

1. **Each branch owns its own append-only log.** Its `seq` starts at 1 and has no gaps.
2. **Only `main` starts from the project root.** Transaction 1's `prev` is the project's chain seed.
3. **Every other branch starts from a fixed reference to a transaction of its parent** (`parent` and
   `fork_point`). Its chain starts at the branch seed.
4. Branches may fork from other branches, to any depth.
5. **Ancestral history is referenced, never copied.** A branch's state at its `seq` *k* is the parent's state at
   `fork_point` (defined the same way, up to the root), followed by the branch's transactions 1 … *k*.
   Example: `main` M1→M2→M3→M4; branch Alt forks at M3 and records A1→A2; Alt's state is M1…M3 then A1, A2,
   and M4 does not affect it.
6. **Branches are never snapshot-only.** A snapshot speeds up opening; the branch is always defined by its
   ancestry and its own log.
7. A row's body is the transaction's [record](#transaction-records), in [canonical JSON](#canonical-json),
   with its `prev`, compressed when that is smaller. The row also stores its own chain value `C(seq)`; a
   reader checks it against the decompressed record and the record's `prev` against the row before. A row
   decodes alone, and its chain value is its content address.

### `versions`

The key is the branch ID, a **kind byte** and a name, so a version `B`, the revision `B` and an automatic
snapshot never collide.

| Kind byte | `kind` in the row | Name (the key) | What it is |
| --- | --- | --- | --- |
| 1 | `{"point": "version"}` | the version's text | a version a person named |
| 2 | `{"point": "revision"}` | `<stage>:<n>` (`0:3`) | an issued revision |
| 3 | `"auto"` | its `seq` as 20 decimal digits | an automatic snapshot: a cache, never shown as a version |
| 4 | `"merge"` | its step's `seq` as 20 decimal digits | the merge index: one row per live merge into the branch, no chunks |

| Field | Meaning |
| --- | --- |
| `kind`, `name` | as above |
| `point` | `{seq, chain}` on the branch |
| `chunks` | chunk key → chunk hash (64 hex digits) of the state at `point` |
| `release` | a revision only: `revision`, the typed revision record as issued, and `assets`, the hashes of frozen outputs (none are stored yet) |
| `undo`, `redo` | the top of the undo and redo stacks at `point`, as `[seq, transaction ID]`, oldest first |
| `undo_hidden`, `redo_hidden` | how many entries lie below each |
| `stack_cap` | the cap the row was written with (1,024 by this build) |
| `description` | optional: the version's description |
| `merge` | kind `merge` only: `{source, source_head, ancestor}`, copied from the merge transaction |

- Versions and revisions are transactions too (`NameVersion`, `UnnameVersion`); `versions` indexes them and
  must agree with them. A rev is unique across the project, and revisions are issued only on a release line.
- Versions are branch-local: a branch's rows are its own; the names it inherits are its ancestry's rows at or
  before the fork.
- **Undo stacks are bounded.** Recording the whole undo stack would grow each row with the history and the
  file quadratically, so a row keeps only the top `stack_cap` entries of each stack. A reader takes the cap from
  the row's own `stack_cap`, never from its build. When undo or redo empties what is held, the next entries are
  found by walking the history backwards only as far as needed, and kept for the session.
- Unknown fields are refused.

### `chunks`

A chunk is a content-addressed piece of a snapshot. Chunks are shared by every version and branch with the same
content.

| Key | Holds |
| --- | --- |
| `page:<PageId>` | the page, the items on it and the representations on it |
| `model:project` | page order, settings, named versions, the display values, folders and folder order; the standard, the project's style records, the device links, the ignored findings and the orders typed on the BOM (each left out while empty) |
| `model:<kind>:<b>` | the objects of one kind whose ID falls in bucket `b`; the kinds are `layer`, `device`, `connection_point`, `wire`, `cable`, `definition`, `aid`, `loose_part`, `enclosure`, `panel_item` and `underlay` |
| `model:meta` | `{"tag_high": {<prefix>: <highest number>}}`: the highest number each tag prefix has had up to the snapshot's point, deleted and undone tags included |

- **Buckets.** A kind with *n* objects has *B* buckets, the smallest power of two with *B* × 1,024 ≥ *n* (at least
  1), and at most 2^20. An object is in bucket `mix(id) mod B`. An edit therefore rewrites one chunk; all of a
  kind's chunks are rewritten only when its count crosses a power of two. (Object IDs come from per-session
  counters with random starts, so cutting by ID order would shift every later chunk on one insert.)
- **`mix(id)`**, fixed by the format and independent of any crate version: XOR the 128-bit ID's two 64-bit
  halves, then apply the SplitMix64 finaliser, all arithmetic wrapping on 64 bits:
  `z += 0x9E3779B97F4A7C15; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9; z = (z ^ (z >> 27)) * 0x94D049BB133111EB;
  z ^= z >> 31`.
- **`model:meta` is a cache.** Verify checks it against the history, and a snapshot without it is rebuilt by
  scanning the rows before it. On open, its value plus the tail gives the tag counter, so a tag deleted before
  the snapshot is never given again.
- **Body.** A chunk's body is serde's JSON of the model types (struct fields in declaration order, maps in key
  order): deterministic for a build, so equal content dedupes, but not RFC 8785. Its hash is
  `SHA-256("ecad-chunk/1\0" ‖ uncompressed body)`.
- Snapshots are built incrementally: only the keys the transactions since the previous snapshot touched are
  rebuilt; the rest keep their hashes.
- A chunk that no version or cache entry names is garbage; Save As leaves it out.

### `assets`

Images, PDFs and other binary files, keyed by SHA-256 of their bytes, stored as they are (not recompressed), with
a media type of at most 255 bytes. They are referenced by hash, never embedded in transactions. An underlay's
DXF is the one asset stored today (media type `image/vnd.dxf`): its ops name the hash, and a save writes the bytes
with the transaction that first names them. Open keeps in memory the assets that the document's underlays and the
loaded transactions name, so a copy made from the open project carries them. A file that lacks an underlay's DXF
opens read-only, naming the page and the hash. Assets are stored uncompressed, since no other row has a flag for
them; compressing large assets (a DXF of many megabytes) is planned for 0.2.8.

### Compression

Transaction bodies and chunk bodies are compressed with **Zstandard** (the `zstd` crate, libzstd, pinned
`=0.13.4`, level 1, no dictionary) when the body is at least 64 bytes and the result is smaller. The flag byte
says which: `0` raw, `1` a Zstandard frame. They are standard frames, so the file does not depend on which encoder
wrote them. Decoding is capped at 64 MiB. Hashes and chain values are always over the uncompressed bytes. Assets
are stored as they are.

## Transaction records

Each transaction is one JSON object. Every field is required and unknown fields are refused.

| Field | JSON | Meaning |
| --- | --- | --- |
| `type` | string | `"tx"` |
| `seq` | integer | position in the branch's history, from 1; at most 2^53 − 1 |
| `id` | string, 32 hex | the transaction's ID |
| `kind` | see below | edit, undo, redo or merge |
| `author` | see below | who made it |
| `time_ms` | integer or `null` | wall-clock milliseconds since 1970 UTC; informational, never used by replay; at most 2^53 − 1 |
| `label` | string | the short description the History tab shows (for undo and redo, the label of the step undone or redone) |
| `prev` | string, 64 hex | the chain link: the previous row's chain value, or the seed for `seq` 1 |
| `ops` | array | the ops, applied in order |

**`kind`:**

| Value | Meaning |
| --- | --- |
| `"edit"` | an ordinary change |
| `{"undo": "<tx id>"}` | inverts that transaction, which must be on top of the undo stack |
| `{"redo": "<tx id>"}` | inverts that undo, which must be on top of the redo stack |
| `{"merge": {"source": <branch ID>, "source_head": {"seq", "chain"}, "ancestor": {"branch", "seq", "chain"}}}` | a merge into this branch |

**`author`:** `"user"` for a person, or `{"agent": "<client name>"}` for an agent, such as an MCP client.

An undo or redo holds **concrete ops**: the inverses of the target's ops, in reverse order. Replay never computes
them; it applies what is recorded.

A **merge** transaction's ops are ordinary ops with `before` values from the target's state, so the target
replays without reading the source's log. On the undo stack it is an edit; its undo and redo are ordinary
records. A build that does not know the kind refuses the record.

A record type `checkpoint` is reserved and refused.

## Ops

Each element of `ops` is a flat object:

```
{"op": "<Name>", "v": 1, …the op's fields…}
```

- `op` is one of the names below. An unknown name is refused (`UnknownOp`).
- `v` is the op's version. Every op is at version 1; any other version is refused (`OpVersion`). There are no
  upcasts.
- The other fields are exactly the op's fields; unknown fields are refused.
- Integer fields (`index`, `at`, a definition origin's `library_seq`) must be at most 2^53 − 1.

| Area | Ops |
| --- | --- |
| Pages and folders | `AddPage`, `RemovePage`, `ModifyPage`, `AddFolder`, `RemoveFolder`, `ModifyFolder` |
| Layers and items | `AddLayer`, `RemoveLayer`, `AddItem`, `ModifyItem`, `RemoveItem` |
| Devices | `CreateDevice`, `DeleteDevice`, `ModifyDevice`, `SetDeviceDefinition`, `AddDeviceLink`, `RemoveDeviceLink` |
| Connection points | `AddConnectionPoint`, `RemoveConnectionPoint` |
| Representations | `LinkRepresentation`, `ModifyRepresentation`, `UnlinkRepresentation` |
| Wires and routes | `CreateWire`, `DeleteWire`, `ModifyWire`, `AddRoute`, `RemoveRoute`, `ModifyRoute` |
| Cables | `CreateCable`, `DeleteCable`, `ModifyCable` |
| Drawing aids and loose parts | `CreateAid`, `DeleteAid`, `ModifyAid`, `CreateLoosePart`, `DeleteLoosePart`, `ModifyLoosePart` |
| Panel layout | `CreateEnclosure`, `DeleteEnclosure`, `ModifyEnclosure`, `CreatePanelItem`, `DeletePanelItem`, `ModifyPanelItem` |
| Underlays | `CreateUnderlay`, `DeleteUnderlay`, `ModifyUnderlay` |
| Properties | `SetProperty` |
| Definitions | `EmbedDefinition`, `RemoveDefinition` |
| Project, styles and standard | `SetProjectSettings`, `ModifyProject`, `SetStyle`, `SetStandard` |
| Checks | `SetCheckSwitch`, `SetIgnore` |
| The BOM's orders | `SetBomOrder` |
| Versions and revisions | `NameVersion`, `UnnameVersion` |

The list in code is `OP_NAMES` in `ecad-file/src/record.rs`; the fields of each are the `Op` enum in
`ecad-file/src/records.rs`.

### Recorded values and inverses

Every op carries the value it adds, removes or replaces, so it is its own record of intent and its inverse can be
computed from the op alone:

- **Add and remove pairs** (`Add…` ⇄ `Remove…`, `Create…` ⇄ `Delete…`, `Link…` ⇄ `Unlink…`, `EmbedDefinition` ⇄
  `RemoveDefinition`, `NameVersion` ⇄ `UnnameVersion`) carry the whole value. Removing must name the value that
  is there.
- **Modify and set ops** carry `before` and `after`; the inverse swaps them.
- Replay checks every recorded `before` against the document. Replay never snaps, searches, infers or allocates
  IDs.

### Versions and revisions as data

- A **point name** is `{"version": "<text>"}` or `{"revision": <rev>}`. A version and a revision are told apart
  by the variant, never by a spelling such as `Rev `.
- The project's **revision scheme** (`rev_scheme`, left out when it is the default: one stage of numbers from 1) is
  `{"stages": [..]}`, one to four stages in order. A stage is `{"kind": "numbers", "prefix"?, "width", "start"}`
  (at least `width` digits, from `start`) or `{"kind": "letters", "prefix"?, "dash_first"?, "skip"}` (`A`, `B` …,
  `–` first when `dash_first`, the capital letters in `skip` never used, written together: `"IO"`). Letters run on
  past `Z` as `AA`, `AB` …, every letter from the stage's run. Two stages that could spell the same text make the
  project not well formed.
- A **rev** is `{"stage": s, "n": n}`: stage `s` of the scheme (from 0) and the place in it, the number itself or
  the letter's place in the run (1 is the first letter, 0 the `–`). The scheme says how revs are written and what
  comes next; a rev outside the scheme, or a row whose rev does not come after the row before (by stage, then
  place), make the project not well formed. A revision moves to the next stage only when its issue asks for it.
  The scheme cannot change once a revision is issued.
- A **revision record** has `rev`, `date` (`YYYY-MM-DD`), `description`, `drawn`, `checked`, `approved`, `ecr`,
  `custom` (the project's own columns), `issued`, `released` and `left_out` (what its release's check list left
  out: rows ignored, checks off, potentials not checked); every field is left out while unset.
- `NameVersion` carries the point name, `at` (the `seq` it names, below this transaction's own) and an optional
  `description`.
- Issuing a revision is one transaction: the Finalise ops (when asked), the `ModifyProject` that marks the row
  issued, and `NameVersion` with the revision's point name and `at` the head before the transaction.

### Checks turned off and rows ignored

- `SetCheckSwitch` has `at` (the project or the standard), `check` (its name), and `before` and `after`: `true`, `false`
  or `null` (this level says nothing).
- `SetIgnore` has `finding`, and `before` and `after`: `{"reason": "<text>"}`, `{}` for no reason, or `null` (not
  ignored). A **finding** is `{"check": "<name>", "about": [{"<kind>": "<id>"}], "facts": ["<text>"]}`: at most 256
  objects, each once in order, and 256 facts of at most 255 characters. A reason is at most 255 characters. What
  makes two findings the same is in [../design/checks.md](../design/checks.md).
- A transaction that deletes an object a held finding names removes that finding too, with its own `SetIgnore`.

### Orders typed on the BOM

`SetBomOrder` has `row`, and `before` and `after`: `{"order", "typed_for"}` or `null` (no order typed).

- A **row** is `{"section", "group", "part"}`: `section` is `parts`, `wires_and_cables` or `consumables`; `group` is
  `"project"`, or `{"location": "<key>"}`, `{"function": "<key>"}` or `{"device_type": "<group>"}` (`null` for none); `part` is what the row is of: a manufacturer part number with
  its manufacturer, its words and what its Qty counts, a wire's number, size and colour, or, with no number, the object that has it.
- An **order** is `{"packs": {"packs": [{"count", "size"}], "single"}}`, a quantity, or a text of at most 255
  characters. `typed_for` is the row's Qty when it was typed (left out when it had none).

## Values

The record types are `ecad-file`'s own (`records.rs`): they mirror `ecad-model` deliberately, so the model may
change shape freely while the records change only with a record version. The exceptions are stored as the model
writes them: a device's type (`DeviceType`, with its ratings), its tag (`TagSlot`), its location and function
(`Place`) and user values (`UserValue`), whose words and fields are strict already. The golden fixture holds one
device of each type with every field written out, so a field added to a device type does not compile until the
fixture names it, and a changed word or field changes the pinned hash.

| Value | JSON |
| --- | --- |
| any ID (page, layer, item, device, connection point, representation, wire, route, cable, definition, folder, library, transaction, project) | a string of 32 lower-case hex digits |
| content hash, chain value | a string of 64 lower-case hex digits |
| point | `[x, y]`, two finite numbers, in the project's length unit |
| angle | radians, counter-clockwise |
| properties | a string-to-string map; an absent key means unset |
| enums | snake-case words (`"by_layer"`, `{"index": 7}`); an unknown word is a read error |

- **Strict reading:** unknown record types, unknown fields in any record or value, unknown ops, unknown op
  versions and unknown words are refused, never ignored.
- **Optional fields:** most are left out while unset; a few are written as `null`. Which is which is part of the
  record types and pinned by the golden fixture.
- Numbers must be finite: NaN and ±∞ have no canonical form.

## Canonical JSON

The canonical form is RFC 8785, the JSON Canonicalization Scheme (`ecad-file/src/canonical.rs`). It is the bytes
stored in a transaction row and the input to the chain and definition hashes.

1. **Objects:** keys sorted by their UTF-16 code units; no whitespace anywhere.
2. **Strings:** `"` → `\"`, `\` → `\\`, U+0008 → `\b`, U+0009 → `\t`, U+000A → `\n`, U+000C → `\f`, U+000D →
   `\r`, other characters below U+0020 → `\u00xx` (lower-case hex); everything else as literal UTF-8. `/` is not
   escaped.
3. **Numbers:** every number is an IEEE 754 double, written as ECMAScript `Number.prototype.toString` writes
   it: the shortest digits that round-trip; plain notation for 10⁻⁶ ≤ |x| < 10²¹, exponent notation otherwise
   (`1e-7`, `1e+21`); `-0` as `0`; integers without a fraction (`25`, not `25.0`).
4. NaN and ±∞ have no canonical form. Neither has an integer a double cannot hold exactly (above 2^53 − 1).
5. `true`, `false` and `null` as literals. Arrays keep their order.

Examples: `0.1` → `0.1`, `1e-7` → `1e-7`, `1e21` → `1e+21`, `-0.0` → `0`, `100.0` → `100`, `12.5` → `12.5`.

## Hashes

All hashes are SHA-256 with a domain-separation prefix (`ecad-file/src/chain.rs`, `schema.rs`).

| Hash | Formula |
| --- | --- |
| Project chain seed | `SHA-256("ecad-chain/1\0" ‖ "project" ‖ "\0" ‖ project ID as 16 big-endian bytes)` |
| Branch seed `C(0)` (a branch other than `main`) | `SHA-256("ecad-chain/2 branch " ‖ project ID ‖ branch ID ‖ C_parent(fork_point))`, the IDs as big-endian bytes |
| Transaction `C(seq)` | `SHA-256("ecad-tx/1\0" ‖ canonical(transaction record))` |
| Definition content hash | `SHA-256("ecad-definition/1\0" ‖ canonical(definition record with origin cleared))` |
| Chunk | `SHA-256("ecad-chunk/1\0" ‖ uncompressed body)` |
| Asset | `SHA-256(bytes)` |
| `main`'s branch ID | first 16 bytes of `SHA-256("ecad-branch/main\0" ‖ project ID as 16 big-endian bytes)` |

### The chain

```
prev(1)    = hex(seed)            (main: the project seed; another branch: its branch seed)
prev(k+1)  = hex(C(k))
C(k)       = SHA-256("ecad-tx/1\0" ‖ canonical(record k))
```

- `canonical(record)` is the canonical form of the **whole record as stored**, including its own `prev`.
- The seed depends only on the project ID (and, for a branch, its ID and its fork point): not on the codec, the
  writer or the time.
- **What the chain detects:** a changed, missing, duplicated or reordered transaction within the history; a record
  from another project; two copies whose histories diverge after a shared prefix.
- **What it does not do:** it is unkeyed, so it does not resist deliberate rewriting; and it cannot detect
  truncation at a record boundary, because a valid prefix of a history is itself a valid history. The branch
  head check covers the latter inside a file.

### Definition content hash

An embedded symbol definition from a library records the hash of its content in its `origin`. The hash is over the
definition record with `origin` cleared, because the origin records the hash itself. A content hash is computed,
never trusted: on reading, `EmbedDefinition` and `RemoveDefinition` with an origin are refused when the recorded
hash does not match the content (`ContentHash`).

## Limits

A reader refuses these before allocating or looping for them.

| Value | Limit |
| --- | --- |
| A string in a record | 1 MiB (`MAX_STRING`) |
| Elements in one array (ops per transaction, vertices per polyline…) | 1,000,000 (`MAX_ARRAY`) |
| Entries in one object (properties per object…) | 100,000 (`MAX_OBJECT`) |
| Nesting of arrays and objects | 32 deep (`MAX_DEPTH`) |
| `seq`, `time_ms` and integer op fields | at most 2^53 − 1 |
| A decompressed body | 64 MiB |
| `meta.cache.every` | 16 to 1,000,000 transactions (a writer refuses others too) |
| A version name | 4,096 bytes |
| An asset's media type | 255 bytes |
| Buckets per model kind | 2^20 |
| A snapshot's recorded stacks | at most `stack_cap` entries each; entries below only with a cap; no more entries in all than transactions up to the snapshot |
| A sequence number | arithmetic on it is checked: nothing follows a row at 2^64 − 1 |

## Opening

Open reads only what it needs:

1. `meta`, checked: `format` must be `ecad-project`, `container_version` 2, `codec` `json/1`, and a
   `schema_version` must be present. A failure here refuses the file. A record version other than this build's
   opens read-only, or is refused when replay does not reach the head.
2. The active branch's `branches` row and its head transaction (it must be the last row, with the head's chain
   value).
3. The branch's latest snapshot at or before its head: the whole chunk set, each chunk checked against its hash.
4. The transactions after the snapshot, each checked against its chain value and replayed with every check.

It never reads other branches (beyond the ancestry it needs), older versions, transactions before the snapshot,
or assets other than the DXFs of the underlays shown and of the loaded transactions. Older transactions are read on demand: when undo or redo reaches past the snapshot (the tops of both
stacks are read at once, so labels never wait), or when an earlier state is asked for (the nearest snapshot, then
the rows after it). Open time therefore follows the active branch's tail, not the file's size, the number of
branches or the history's length.

- **A branch with no snapshot of its own** opens from its parent's state at the fork point (the nearest snapshot
  at or before it, plus the rows after, up the ancestry), with empty undo and redo stacks: undo is per branch. A
  branch's first write makes an automatic snapshot.
- **Switching branch** writes the shown branch first, loads the other branch as opening does, and writes
  `meta.active`. A read-only file switches and writes nothing; with changes the file does not have it does not switch.
- **The invariant check of a loaded snapshot** runs in debug builds and after a crash repair, not on every release
  open. Chunk hashes are checked on every open.
- **After a crash**, redb's quick-repair is on for every write transaction, so reopening is fast.

## Saving

The file is written by the program itself, shortly after a change ([Saving](../design/saving.md)). A write puts in,
in **one redb write transaction**, committed before it counts as saved:

- the pending transactions of the active branch, and the assets they name that the file does not hold yet (a write
  whose asset was never kept is refused);
- for each `NameVersion` in them, a `versions` row with its snapshot (the row's kind is the kind of the point the
  op names; a revision's row carries the revision record as `release`), built at the version's point by undoing
  the later transactions on the live document;
- the removal of any version an `UnnameVersion` names;
- the merge index row of a merge (and its removal with the write of its undo);
- an automatic snapshot when the head is at least `cache.every` transactions past the latest snapshot;
- the branch head, `meta.writer`, and `meta.cache` when it changed.

After a crash, all of it is in the file or none. A write adds only new rows, chunks and assets not already
stored; it never rewrites stored rows or chunks, never reads the history back to check it, and never compacts.
Its cost follows what is written, not the file's size.

Before writing, the disk binding checks that the file at the path is still the one opened (its identity: device
and inode on Unix, volume serial number and file index on Windows). On Windows it reads the identity through a
handle opened for attributes only, so the malware scanner does not re-read the whole file on every write.

**Save As** (and a new project's file) writes a temporary file beside the target: a copy of the current file's
rows, then the pending transactions. It compacts it (`Database::compact()`, which returns free pages and leaves out
garbage chunks), renames it over the target and flushes the folder; the previous file's lock is released only
after that. Nothing compacts on a write or on close.

### Merges

- A merge into a branch is a merge transaction on the target (above) plus one `versions` row of kind `merge`.
  The History graph and the merge's common ancestor are read from these rows, never from the log.
- A merge written with **Close branch** sets the source's `status` to `merged` and `merged` to `{into, seq}` in the
  same write transaction; the write of its undo sets it back to `open`. A merge with nothing to merge may close the
  source at once, in a write of its own, as other branch actions do.

## Locking

One writer at a time. Open takes the writer lock, `<file>.lock` beside the project file, and redb's own lock.
If another session holds the lock, the file opens read-only and reads the last committed state; where the system
allows (not on Windows), the holder is named. A lock left by a session that crashed is reclaimed and reported.
The redb handle runs in single-writer mode.

## Damage and Verify

redb's crash safety does not replace ECAD's checks: every transaction is checked against its chain value on
replay, every chunk against its hash on load, every head against its log.

**Damage found while opening** (a failed hash, chain or replay check, a head that is not the last row, a missing
chunk) opens the project **read-only at the last state that verifies**, with a report; it is not refused. The file
is kept as it is. **Save As** rescues what verifies: the copy leaves out rows after the verified head and points
the cache at the snapshot that loaded.

**Damage below the records** (a damaged redb page) can make redb panic on an ordinary read; redb does not promise
to survive damaged input. Every call into redb runs under a guard (`ecad_store::guard`) that catches the panic,
reports it as `StoreError::Halted` ("the file is damaged and cannot be read: the storage engine stopped at a damaged
page (redb: …, at …)") and halts that handle: nothing more is read or written through it. While opening, this
**refuses the file**: nothing more can be read to open it at an earlier state. Opened read-only, the file is kept
exactly as it is; a writable open may let redb update its own header, as it does for every file. After open (an
earlier state, undo past the snapshot, a branch switch, Verify), the read fails with that error and the session goes
on: what is shown stays, edits work in memory, and nothing more is read from or written to that file, so writing it
fails and Save As cannot copy it either.

**Verify** checks a whole file, on request only (never as part of open):

1. **Chain:** every row of every branch decoded and checked against the one before, each head against its last
   row, each version's and merge row's chain value, and every chunk a version names present and matching its
   hash.
2. **Replay** of each branch, parents before children, from the root or from the parent's state at the fork,
   with the commit-time check per transaction, so a broken invariant names the transaction that broke it.
3. **Full check** at each stored snapshot point and at each branch's end, comparing the replayed state with the
   stored snapshot, its tag numbers and its undo stacks.

## Tests that guard the format

- **Golden file** (`ecad-file/tests/golden/`): the record version and the hash of the golden project's last
  transaction are pinned together.
- **Crash tests**, in the slow set: power loss (a storage backend, `ecad_store::dev::power`, built with `fault-injection`, that lands any subset of
  unsynced writes in any order, each possibly torn), torn writes, a process killed during saves, versions and
  assets, and a kill during Save As and first saves. Every acknowledged save must reopen as saved.
  `ECAD_CRASH_ROUNDS` sets the number of rounds.
- **Hostile input:** limits and damage at rest (stored values corrupted in the file image) open read-only or are
  refused, never crash.
- **Damaged pages** (`ecad-file/tests/all/container/damaged_pages.rs`): a corpus of damaged copies of the golden
  file, one per redb panic site seen (`ecad-file/tests/damaged/redb-panics.txt`, kept as byte patches to
  `tests/damaged/base.ecad`, a copy of the golden file at this build's format version that a format change
  replaces, finding the patches again), is refused
  in words; a panic in a read after open leaves the session going. In the slow set, seeded damage (flipped bits,
  random blocks, zeroed 4 KiB, truncation) to the golden file is opened, read back and verified without a panic
  escaping; `ECAD_DAMAGE_ROUNDS` sets the rounds.

## Not in the format

- Library files (`ecad-library` and library chain seeds exist in code; no library file is written).
- Checkpoint records (the type is reserved and refused).
- Another codec (`bin/1` is reserved in `meta.codec`).
- History compaction (dropping history) does not exist; engine compaction on Save As drops none.
- Reading a file from bytes in memory (`Store::from_bytes`) exists for tests; ECAD is desktop-only.
