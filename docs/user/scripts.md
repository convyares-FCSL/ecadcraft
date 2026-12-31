# Commands and scripts

Everything the buttons do can be typed as a command, by you, by a script or by an agent. You never need it to draw. This guide has the
commands of the features by subject.

- **What a command takes:** its name and parameters are read from the running program ([Command reference](../agents/commands.md)).
- **A file of commands, run without the window:** [Scripts](../agents/scripts.md).
- **An agent:** [Agent access](agent-access.md) for what it may do, and [ecad-mcp](../agents/mcp.md) for how it connects.

## The command window

**Ctrl+/** opens the Text panel over the panels on the right. Its **Commands** tab has the **ECAD command** field, **Run**, the reply
under it, and the read-only developer tools.

- A name alone (`wire`, `addconnectionpoint`) starts its prompts, as its tool does.
- `name {json}` runs it with no prompts: `wire {"points":[[0,0],[40,0]]}`.
- Drawing commands take plain values: `line 0,0 40,0`, `move`, `u`, `redo`.
- Some actions (Set property, Add to cable, Delete electrical object, Rename pin…) put a line here with the ID of what is selected.
  Replace each `<placeholder>`; a line that still holds one is refused.
- Nothing is asked: what the window would ask first is done, or refused with the ways forward.

## Naming a device or a pin in a command

| What | How it is named |
| --- | --- |
| A device | Its ID, or any tag ECAD prints for it: `-K01`, a sub-part's `-B07 X01`, a slot's `-N01S03`, or with its function and location in front, `=F1+CP1-K01` |
| A connector half | `-X10.P`, where a half has a value of its own (its location, its part, the pins you add); elsewhere it names the whole connector |
| A connection point | `-K01:A1`, a terminal `-X01:3`, a connector pin `-X10.P:3` or `-B07 X01.P:3` |
| A cable | Its tag, `"cable": "-W01"` |
| A wire | Its number, `"wire": "24V-05"` |

- Case and the leading `-` do not matter.
- The sides of a terminal share one name, which gives the first side. Give the ID for another.
- Wires joined to each other share a number. When more than one has it, the command is refused and lists each one's ends with the ID
  that names it alone.
- A name the project does not have, or one that two points share, is refused and nothing changes.

## Drawing and texts

- A table: `drawtable {"at": [20, 200], "columns": [30, 60], "rows": [8, 8], "cells": [["Rev", "Change"], ["A", "First issue"]]}`;
  `height` sets the height of its texts.
- The theme: `ui.theme auto|light|dark|full-dark`. `ui.theme default full-dark` makes one your light or dark theme, by its own kind;
  `ui.theme default full-dark light` says which. `ui.theme` alone says which are set.
- A place for a text: `textplace {"representation":"<id>","kind":"tag","anchor":"e"}`, with `at`, `rotation`, `shown` and `reset`.
  `kind` is also `rating`, `wire_label` and `cable_length`.
- Scoot: `scoot {"representations": ["<id>"], "by": 10}`, to the right or up; below 0 to the left or down.
- The keys you changed are in `keys.json` in the settings folder (`%APPDATA%\ECAD` on Windows). It lists only what differs from the
  default, and an empty list takes a key off: `{"format": "ecad-keys/1", "keys": {"search": ["Ctrl+Space", "F9"]}}`.

## Devices

**Place a device**

- `place {"symbol":"coil","at":[0,0]}` makes a new device. `"tag":"-K05"` names it, or adds the symbol to the device with that tag.
- `place {"symbol":"no","at":[40,0],"device":"-K01"}` adds a contact to a device.
- `place {"device":"-K05","at":[40,0]}`, with no symbol, draws what the device has still to draw, and names the choices when there are
  several. `"pin":"21/22"` draws that contact, `"pin":"4"` that terminal of a strip.
- `"rotation"` (degrees, any angle) and `"mirror"` turn it.
- `"join_in_line"`, a distance in mm, wires it to what stands in line; without it `place` joins nothing.
- The answer has `placed` (`symbol`, `continuation`, `level`, `channel`, `half`, `project_symbol` or `definition`), the device, its tag
  and its connection points in the symbol's order. `cut` has the wires it cut and `not_cut` why it cut none; `joined_in_line` the wires it
  made.

**Change a device**

- `setprop {"device":"-K01","key":"description","value":"Main contactor"}`.
- A tag another device has: `setprop {"device":"<id>","key":"tag","value":"-K02","conflict":"swap"}` (or `"merge"`, `"next"`). Without
  `conflict` it is refused and lists the ways forward.
- A sensor: `setprop {"device":"-B01","key":"rating.signal","value":"4..20 mA"}`; `rating.sensing`, `rating.output`, `rating.range` and
  `rating.safety` the same way.
- A channel of an electronic circuit protector: `setprop {"device": "-F01", "key": "rating.3", "value": "4 A"}`.
- Polarity: `setprop {"device": "-K01", "key": "has_polarity", "value": "yes"}` (`no`, or `as_symbol` to go back).
- Its part: `partset {"device": "-K01", "datasheet": "https://example.com/ct-9a.pdf"}` (`null` clears). No command opens an address.
- A sub-part: `subpart {"device": "-X03", "of": "-B07", "name": "X01"}`; `subpart {"device": "-B07 X01"}` makes it a device of its own.
- The main symbol: `mainsymbol {"representation": "<id>"}`. `refgoto {"source": "<id>"}` goes to a symbol's other places; give `target`
  for a main symbol with contacts.
- A mechanical link: `linksymbols {"symbols": ["<id>", "<id>"]}`, the first leading; `unlinksymbols {"representation": "<id>"}` with any
  symbol of it. Two devices are linked with `linkdevices` ([Device links](properties.md#device-links)).

**Network connections**

```
networkconnection {"device": "-T01", "network": "profinet", "name": "Line 1", "address": "192.168.0.20", "ports": ["X1 P1"]}
networkconnection {"device": "-T01", "connection": 1, "address": "192.168.0.21"}
networkconnection {"device": "-T01", "connection": 1, "remove": true}
networkcable {"from": {"device": "-N01S00", "port": "X1 P1"}, "to": {"device": "-T01", "port": "X1 P1"}, "length": 15}
networkcable {"cable": "-W12", "to": {"device": "-T02", "port": "X1 P1"}}
networkcable {"cable": "-W12", "to": null}
```

**Copy, delete and number**

- `ecadduplicate {"device":"-K01"}` (or `cable`; `devices` and `cables` take lists) makes the copies in one undo step.
- `devicedelete {"device":"-K01"}` answers what went. `ecaddelete` takes `wire`, `device` or `cable`, or lists of them; `how` in its
  answer is `deleted`, `kept_wires`, `released_slots` or `several`.
- `renumber {"kind":"devices","scope":"all","preview":true}` previews, and
  `renumber {"kind":"devices","scope":{"prefix":"-K"},"start":1,"digits":2}` applies. `kind` is also `cables`, `wires` and
  `terminal_blocks`; `"clear_fixed":true` with the wires takes the typed numbers off too. `how` is `preview` (its `change_count` goes back
  as `based_on`), `renumbered` or `unchanged`.
- `numbering {"provisional":true}`, then `finalise {}`.
- `tagsettings {"padding":3,"prefixes":{"coil":"KA"}}`; `null` goes back to the built-in prefix, and `tagsettings {}` lists them. A busbar
  and a cable are the keys `busbar` and `cable`. `tagsettings {"letter_words":{"K":"Contactors and relays"}}` sets what a letter stands for.

## Wires

**Draw**

- `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`; an end exactly on a connection point attaches to it. It takes `potential`,
  `wire_type`, `colour` and `size`. Points all in one place are refused. `through` and `not_through` in the reply have the symbols it
  runs through.
- `multiwire {"points":[[30,250],[230,250]],"kind":"DC","conductors":["+","0","-"]}`. `kind` is `3P` (L1, L2, L3 and PE unless `conductors`
  says otherwise), `1P` (L1, N and PE), `DC` (+ and 0) or `control` with `wires`. Where several potentials fit, it is refused with their
  names: give `potentials`, one for each wire (null: none). `add_potentials` (`[{"name":"-15V","kind":"dc_minus"}]`) adds them in the
  same step. `spacing` and `turn` (`lanes` or `first_stays`) say the rest.
- `connectpoints` draws the wire between two points and finds its way; `via` points set the run. It reaches a terminal at its top or
  bottom, whichever faces the other end.
- `potentialline {"potential": "24V", "from": [50, 260], "to": [250, 260]}`.
- `joinwires {"at":[50,0]}`. The reply's `kept_number` is the number a joined net keeps.
- `tidywires {"routes": ["<id>", "<id>"]}`, the lines on the active page.
- `busbar {"wires": ["<id>"]}` makes the wires a new busbar (`"tag"` names it); `"device": "<id>"` joins them to one there is;
  `"device": null` turns them back into wires.

**Reference arrows**

- `place {"symbol": "continuation", "at": [x, y], "tip": true}` puts the arrow's tip at `at`, not its tail. The symbol may be
  `continuation_open`, `continuation_filled`, `continuation_hexagon` or a project symbol's key.
- `setprop {"aids": ["<aid>"], "key": "symbol", "value": "continuation_filled"}` changes a placed one.
- A caption takes `\n` for a new line.

**Order and points**

- `showwireorder` shows the order, and `net {"wire": "<id>"}` reads it (`runs`).
- `wireorder` changes it: `{"connection_point": "<id>", "after": "<id>"}` (null: first), `{"line": "<id>", "end": "B"}` turns the T there,
  `{"wire": "<id>", "automatic": true}`.
- `pointwires {"device": "-X01", "point": "PE", "wires": 6}`, and `pointnotused {"device": "-K01", "point": "14"}` (`"not_used": false`
  takes the mark off).

**Values**

- `potential {"wire":"<id>","value":"24V"}` sets the whole net, `"wires"` several nets, `"line"` a line with a free end. `follow` in the
  answer has the wires you did not name.
- `setprop {"wires": ["<id>", "<id>"], "key": "colours", "value": "BU"}` (`size`, `length` in metres, `user.1`), and
  `wiretype {"wires": ["<id>"], "value": "Panel wire"}`. A null gives the value back to the potential.
- A command that gives a potential another wire answers with the wires that follow, as `rewired`.
- `wiresize {"wire_type": "Panel A", "size": "1.5", "amps": 15, "colours": [{"colour": "BK"}]}`.

**Numbers and labels**

- `wirenumber {"number":"24V-04","value":"24V-10"}`; `nets {"number":"24V-04"}` only reads.
- `renumberwires {"scope":"unnumbered"}` or `"all"`, with `"clear_fixed":true` for the typed ones too. `"wires"` or `"page"` numbers only
  those, and `"take_off":true` takes numbers off.
- `fixwirenumbers {"wires":["<id>"],"fixed":true}` (`false` frees them).
- `wirelabelform {"wires":["<id>"],"form":"inline"}` (`above`, or `setting`).
- `textplace {"wire":"<id>","kind":"wire_label","at":[x,y]}` places a label. `route` names the line instead, `"another":true` adds a copy,
  `"place":1` names the first copy (0 is the number itself), and `"reset":true` gives it back to the program or takes a copy away.

**Potentials**

- `renamepotential {"from": "24V", "to": "24VDC"}`; `"merge": true` lets it take the name of another.
- `wiresettings {}` shows the wire settings and the table. `wiresettings {"potentials": [...]}` writes the whole table. Each row has
  `name`, `prefix`, and if wanted `numbered`, `supply`, `follows_incoming`, `checked`, `name_at_ends`, `kind`, `fed_by` (a tag),
  `protected_at`, `wire_type`, `colour`, `smallest_size`, `look`, `test_pulse` and `description`.
  - `kind` is `phase`, `neutral`, `dc_plus`, `dc_minus`, `dc_0v`, `earth`, `pen`, `control`, `signal`, `safety` or `custom`.
  - `look` is `{"line_colour", "line_type", "line_weight", "label_rule", "label_form"}`, each if wanted.
  - `test_pulse` is `{"name": "T1", "from": "-K3"}`, on a safety potential only.
- `wiresettings` also takes `scheme` (`potential`: `24V-07`; `page`: `24V-105.03`; `page-column`: one sequence per page and column),
  `digits`, `colour_style` (`code2`, `code3`, `name`), `label_height`, `label_rule` (`net`, `each`), `label_min_length` and `number_by`
  (`net`, `conductor`).
- `testpulse {"device":"-K3","point":"S11","use":"gives","name":"T1"}`,
  `testpulse {"device":"-N01S02","channel":3,"use":"expects","name":"T1","from":"-K3"}` (`"channels":[3,4]` for several). Without `use` it
  takes off what was said.

## Cables

- `cableslash {"from":[28,-3],"to":[32,18]}`; `"tag"` names the new cable, `"cable":"-W01"` takes one there is. A new one also takes
  `"cable_type":"H07RN-F 4G1.5"`, `"length":12.5`, `"cores":["1","2","GNYE"]` in the order the slash crosses the wires, and
  `"core_colours":{"1":"BN","2":"WH/BU/RD"}`.
- `cablenew {"cores":"4G","to":{"location":"+FIELD","gland":"M20"}}`,
  `cableedit {"cable":"-W01","set":{"length":12,"shield":"overall"}}` (`null` clears), `cableedit {"cable":"-W01","swap_ends":true}`,
  `cableremove {"cable":"-W01"}`. `inherited` in the answer has the fields that come from the cable type.
- `"cores"` is a count (`7`, `7G`, `5X`), a count with a size (`7G1.5`, `4x2x0.25`, `4G2.5+2x1.5`) or names (`BN, BK, GY`). One core named
  `2` is `{"listed": ["2"]}`.
- `cableadd {"wires":["<id>"]}`, with `"cable"` for one there is and `"cores":["3"]` for the core of each wire.
  `cabletakeoff {"wires":["<id>"]}`.
- One core: `cablecore {"wire":"<id>","core":"1"}` (`null` clears). All: `cablecore {"cable":"-W01","cores":["1","2",null]}`. `cablecores`
  reads them.
- `coreedit {"cable":"-W01","cores":["4","5"],"size":"1.5"}` (null: as the cable type), or `"group":"pair"` (`group`, `none`).
- `setprop {"cable":"-W01","key":"colour.<core>","value":"WH/BU/RD"}`; `group.<core>` has the number of its pair and `drain.<core>` `yes` or `no`.
- Where the shield is earthed: `cableedit {"cable":"-W01","set":{"from":{"shield_earthed":"overall"},"to":{"shield_earthed":"none"}}}`
  (`none`, `overall`, `pairs`, `overall+pairs`; null: not said).
- `cablemark {"cable": "-W01", "symbol": "twist", "at": [x, y]}` (or `screen`), with `degrees` and `all`.
- `cableview {"cable":"-W01","view":"fan"}` (`traditional`, `text`); `cableview {}` lists them. Fan and traditional are not changes to the
  project. `cablefan {"cable":"-W01","end":"A","at":0.25}` moves a join: a point, a share of the way along, or null for the middle.
- The length of a cable drawn as text: `showtext {"kind": "cable_length", "show": "no", "cable": "<id>"}` and
  `textplace {"kind":"cable_length","cable":"<id>","at":[x,y]}`. The text on one leg of a core:
  `textplace {"representation":"<line>","kind":"wire_label","leg":2,"at":[x,y]}`; legs count from 0.
- A gland: `setstyle {"catalogue":"gland","new":true,"name":"Stock M20","fields":{"size":"M20","diameter_from":7,"diameter_to":13,"for_shielded":true}}`,
  then `cableedit {"cable":"-W01","set":{"to":{"gland":"Stock M20","shield_inside":true}}}`; `"gland":"none"` is no gland, `null` has it chosen.
- Custom values: `cableedit {"cable":"-W01","set":{"cable_type":"custom"}}`,
  `customtype {"cable":"-W01","fields":{"size":"1.5","outer_diameter":9.5}}` (`"end":"to"` for the gland there),
  `customtype {"cable":"-W01","save_as":"Site 4G1.5"}`.
- `cablelist {"include_not_drawn": false}`.

Which cables you see as a fan is kept for you in `cable-views.json`: in `%APPDATA%\ECAD\` on Windows, in `$XDG_CONFIG_HOME/ecad/` or
`~/.config/ecad/` on Linux, or in the folder `ECAD_SETTINGS_DIR` names. It holds 1 MiB and 25 000 cables of a project at most.

## Terminal strips

```
terminalblocks {"from": [x, y], "to": [x, y]}
terminalblocks {"strip": "<id>", "type": "lnpe", "level": "N", "from": [x, y], "to": [x, y]}
terminalblocks {"strip": "<id>", "pe": true, "from": [x, y], "to": [x, y]}
bridge {"from": "<connection point id>", "to": "<connection point id>"}
strip {"strip": "<id>", "offer": "12+2PE", "bar_length": 4, "marker_card": 10}
stripnew {"offer": "12+2PE"}
strippaste {"strip": "<id>", "text": "1\tPE\n2\tFUSE"}
setprop {"device": "<strip id>", "key": "rating.<position>", "value": "2A"}
setprop {"device": "<strip id>", "key": "numbering.3", "value": "new_number"}
terminalblocklabel {"connection_point": "<id>", "text": "2N"}
terminalblocklabel {"strip": "<id>", "at": ["4", "5", "6"], "position": "20"}
toposition {"device": "<fuse terminal id>"}
todevice {"strip": "<id>", "position": "4"}
stripposition {"strip": "<id>", "edit": "insert", "at": "4"}
stripposition {"strip": "<id>", "edit": "move", "at": ["2", "3"], "to": "8"}
stripposition {"strip": "<id>", "edit": "promote", "at": "4", "level": 2}
stripposition {"strip": "<id>", "edit": "type", "at": ["4", "5"], "type": "fuse"}
stripposition {"strip": "<id>", "edit": "fields", "at": ["4", "5"], "user": {"1": "Shop"}}
placebyrule {"strips": ["<id>"]}
stripends {"strips": ["<id>"], "end_stop_start": true, "end_stop_end": true, "end_plate": true}
accessory {"strip": "<id>", "at": "start", "items": ["end_stop"]}
accessory {"strip": "<id>", "at": "all", "on": true, "items": ["marker"]}
accessory {"strip": "<id>", "at": "4", "add": ["shield_clamp", "custom:Cable foot"]}
accessory {"strip": "<id>", "at": "2", "remove": ["partition"]}
jumperbar {"connection_points": ["<id>", "<id>"]}
jumperbar {"strip": "<id>", "positions": "7, 9, 11", "skip": true}
jumperbar {"jumper_bar": {"strip": "<id>", "n": 1}, "add": "5"}
jumperbar {"jumper_bar": {"strip": "<id>", "n": 1}, "shown": false}
strippart {"strip": "<id>", "item": "PE", "manufacturer_part_no": "PE-4", "manufacturer": "Acme"}
strippart {"strip": "<id>", "at": "5", "manufacturer_part_no": "WDU 4"}
strippart {"strip": "<id>", "jumper_bar": 1, "manufacturer_part_no": "JB-10"}
strippart {"project": true, "item": "partition", "manufacturer_part_no": "TP-1"}
stripplan {}
newpage {"generated": "terminal_blocks", "style": "graphic", "strip": "<id>"}
renumber {"kind": "terminal_blocks", "preview": true}
```

- `terminalblocks` takes at most 200 crossings.
- `stripposition` also has the edits `insert_before`, `delete`, `up`, `swap`, `demote`, `new_sheet` and `same_sheet`.
- `jumperbar` also takes `remove`, `split_at` and `delete`.
- `newpage` with `"style": "table"` makes the terminal plan; without `strip` it has every strip.
- `stripplan` only reads. Each of its rows has a `kind`, `terminal_block` or `accessory`.

## Lists

`importlist {"path": "C:/lists/motors.csv", "dry_run": true}` shows what a list would change; without `dry_run` it goes in. `kind` is
`cables`, `wires` or `wire_types` (with `"wire_type": "Panel A"`) for those lists. An agent gives the list as `text` (CSV), never a path.
What each row and column becomes is in [Importing a list](../design/lists.md).

## Settings

`setdefault {"key": "wiring.label_box", "value": "yes"}` sets one for the project; `"level":"standard"` for the company's standard, and
`"level": "page"` with `page` for one page.

| Key | In Settings | Values |
| --- | --- | --- |
| `wire.set_spacing` | Spacing of several wires | mm |
| `wire.cable_text.leg_min` | Shortest wire with a cable text of its own | mm |
| `wiring.tee_form` | A T is drawn as | `dot`, `angle` |
| `wiring.incoming_supply` | Incoming supply | `480/277 V 3~ 60 Hz`, `none` |
| `wiring.incoming_protected_at` | Incoming supply protected at | `32 A` |
| `wiring.number_auto` | Number wires as they are drawn | `yes`, `no` |
| `wiring.number_cores` | A core has a wire number | `yes`, `no` |
| `wiring.number_order` | Numbers run | `columns`, `rows` |
| `wiring.number_pattern` | Your own wire number | `{potential}.{page}-{n}` |
| `wiring.label_form` | Label stands | `above`, `inline` |
| `wiring.label_box` | Box round an inline number | `yes`, `no` |
| `wiring.label_potential`, `wiring.label_size`, `wiring.label_colour` | What a wire label shows | `yes`, `no` |
| `wiring.label_copy_colour` | Colour of a repeated number | a colour code, `#rrggbb`, `none` |
| `wiring.label_row` | Labels in one row at a PLC slot | `yes`, `no` |
| `wiring.label_ends` | Destination at each wire end | `yes`, `no` |
| `wiring.cable_line` | Cable line | `dashed`, `continuous` |
| `wiring.cable_form` | Cables drawn as | `slash`, `text` |
| `wiring.cable_type` | Cable type at the slash | `yes`, `no` |
| `wiring.cable_length` | Cable length at the slash | `show`, `hide` |
| `wiring.cable_core_size` | Core size in a cable's text | `yes`, `no` |
| `wiring.cable_drain_label` | Name of a screen or drain core | `SLD` |
| `continuation.symbol` | The symbol of new reference arrows | `continuation` |
| `tags.sub.separator` | Between a device and its part | `space`, or 1 to 3 marks |
| `terminal_block.level.separator` | Between a terminal and its level | `.` |
| `terminal_block.terminal_block_sensor2.levels` | The level names of a two-deck sensor terminal | `S,+,-` |
| `terminal_block.rule.end_stops` | Place by rule, end stops | `yes`, `no` |
| `strippage.cable_box`, `strippage.core_colours`, `strippage.end_devices` | What a strip page shows | `yes`, `no` |
| `print.current_clouds` | Only this revision's clouds | `yes`, `no` |

## Make a device from a drawing, typed

A way to try the basics by typing. Type each line in the command window and press Enter or **Run**.

1. **Draw a rectangle:** `line 0,0 40,0 40,20 0,20 c`.
2. **Make it a device:** select the four lines with a box round them, then type `convertcomponent`. The reply is `Device <id> created from
   4 objects.` Note the ID.
3. **Give it a connection point:** `addconnectionpoint {"handle":"<handle of the right-hand line>","at":[40,10]}`. Or type
   `addconnectionpoint` alone, then `40,10`, Enter, and Enter again to finish.
4. **Place a coil:** `place {"at":[100,0],"rotation":90}`. Its connection points land at 95,0 and 105,0.
5. **Wire them:** `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`.
6. **Move it:** select the rectangle with its connection point, then `move` and two points, 5 mm down. The wire's end follows to 40,5.
7. **Undo and redo:** `u` three times, then `redo` three times. The drawing steps back and forward exactly, with the same IDs.
   `undo {"mode":"mark"}` is refused as not supported.
8. **A second page:** `newpage {"title":"2"}`, then `wire {"points":[[0,0],[30,0]]}`. Its ends are free, so it is a line with no wire yet.
   Page 2 still holds it after you go to page 1 and back.
9. **Close and reopen:** the drawing, the connections and the undo history are as they were.
10. **The ID is the same:** `setprop {"device":"<the ID you noted>","key":"tag","value":"-K1"}` is accepted.
