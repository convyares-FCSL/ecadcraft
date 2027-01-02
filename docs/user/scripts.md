# Commands and scripts

Everything the buttons do can be typed as a command, by you, by a script or by an agent. You never need it to draw. This guide has the commands of the
features by subject.

- **What a command takes:** its name and parameters are read from the running program ([Command reference](../agents/commands.md)).
- **A file of commands, run without the window:** [Scripts](../agents/scripts.md).
- **An agent:** [Agent access](agent-access.md) for what it may do, and [ecad-mcp](../agents/mcp.md) for how it connects.

## The command window

**Ctrl+/** opens the Text panel over the panels on the right. Its **Commands** tab has the **ECAD command** field, **Run**, the reply under it, and
the read-only developer tools.

- A name alone (`wire`, `addconnectionpoint`) starts its prompts, as its tool does.
- `name {json}` runs it with no prompts: `wire {"points":[[0,0],[40,0]]}`.
- Drawing commands take plain values: `line 0,0 40,0`, `move`, `u`, `redo`.
- Some actions (Set property, Add to cable, Delete electrical object, Rename pin…) put a line here with the ID of what is selected. Replace each
  `<placeholder>`; a line that still holds one is refused.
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
- Wires joined to each other share a number. When more than one has it, the command is refused and lists each one's ends with the ID that names it
  alone.
- A name the project does not have, or one that two points share, is refused and nothing changes.

## Projects and settings

- `ecad-desktop <project.ecadproj>` opens a project as the program starts; `ecad-desktop` alone starts on Home.
- `saveas {"path": "C:/Projects/Panel B.ecadproj"}` saves only into a folder that is there.
- `ui.longlists pages|scroll`, `ui.language auto|en|fr|de` and `ui.autocollapse on|off` set these for this computer.
- `ui.pin device_properties on` (`off`) pins a panel: also `page_browser`, `device_browser`, `symbol_library`, `history`, `page_properties`,
  `symbol_properties`, `check`, `agent`, and of Simulation `operate`, `watch`, `script` and `simulation_check`.
- `defaults {}` lists every default, its value and where it comes from; `defaults {"group": "Text"}` one group. `setdefault` changes one
  ([Settings](#settings)); `{"key": "tags.padding", "reset": true}` takes the project's value off.
- `restoredefaults {"keys": ["tags.padding"], "settings": ["checks"]}` takes the project's own values off many at once, and answers each value as it was
  and as it is.
- `standard {}` reads the project's standard. `standard {"new": "House"}` makes one, `standard {"from": "<other .ecadproj>"}` copies one (not for an
  agent), and `standard {"remove": true}` goes back to the picked one.

## Drawing and texts

- A table: `drawtable {"at": [20, 200], "columns": [30, 60], "rows": [8, 8], "cells": [["Rev", "Change"], ["A", "First issue"]]}`; `height` sets the
  height of its texts.
- The theme: `ui.theme auto|light|dark|full-dark`. `ui.theme default full-dark` makes one your light or dark theme, by its own kind;
  `ui.theme default full-dark light` says which. `ui.theme` alone says which are set.
- A place for a text: `textplace {"representation":"<id>","kind":"tag","anchor":"e"}`, with `at`, `rotation`, `shown` and `reset`. `kind` is also
  `rating`, `wire_label` and `cable_length`.
- Scoot: `scoot {"representations": ["<id>"], "by": 10}`, to the right or up; below 0 to the left or down.
- The keys you changed are in `keys.json` in the settings folder (`%APPDATA%\ECAD` on Windows). It lists only what differs from the default, and an
  empty list takes a key off: `{"format": "ecad-keys/1", "keys": {"search": ["Ctrl+Space", "F9"]}}`.

## Pages

```
newpage {"title": "Motor control"}
newpage {"type": "network", "after": "<page id>"}
newpage {"generated": "contents"}
newpage {"generated": "plcrack", "folder": "<id>", "number": "800"}
newpage {"generated": "plcrack", "new_folder": {"name": "PLC", "start": "800"}}
openpage {"page": "<page id>", "sheet": 2}
renamepage {"page": "<page id>", "title": "Supply"}
pageprops {"number": "105", "title": "Supply", "sheet": "A4 portrait"}
projectprops {"title": "Pump station", "drawing_number": "D-100", "sheet": "A3", "page_number_step": 1}
projectprops {"props": {"cover.notes": "..."}}
newfolder {"name": "Schematic"}
folderprops {"folder": "<folder id>", "start": "100"}
renumberpages {}
movepage {"pages": ["<page id>"], "folder": "<folder id>"}
deletepage {"pages": ["<page id>"]}
duplicatepage {"page": "<page id>"}
titleblocks {}
titleblock {"id": "sheet"}
showtext {"kind": "manufacturer", "show": "no", "page": "<id>"}
setstyle {"catalogue": "page", "id": "panel", "fields": {"scale": "1:5"}}
```

- `openpage` records nothing and works with writes off.
- `titleblock` with an `id` gives that title block with its `body`. With a `body` too it changes the block. Copy a built-in one
  first: `titleblock {"new": {"from": "sheet", "sheet": "A3"}}`.
- `deletepage` does not take a panel layout page: that goes with its enclosure, `deleteenclosure {"location": "+CP1"}`.
- `showtext` with a `page` is for that page only. `setstyle` with the catalogue `page` changes a page type: here the scale of a new panel layout page.

## Styles and texts

- `styles {"catalogue": "text"}` lists a table of styles. The catalogues are `text`, `wire`, `cable`, `gland`, `location`, `page`, `frame`,
  `connector`, `parttype`, `ratingtable` and `heattransfer`.
- `setstyle {"catalogue": "text", "id": "tag", "fields": {"colour": "RD", "height": 3}}` changes one;
  `setstyle {"catalogue": "text", "new": true, "name": "Tag large", "copy_of": "tag", "fields": {"height": 5}}` makes one.
- `deletestyle {"catalogue": "text", "name": "Tag large", "replace_with": "tag"}`, `promote {"catalogue": "text", "name": "Tag large"}`.
- `textstyle {}` has the font, what draws it and every kind. `textstyle {"kind": "tag", "height": 3, "weight": "regular"}`,
  `textstyle {"font": "Arial"}`, `textstyle {"kind": "wire_label", "height": null}` (back to not chosen). A tag on a panel layout or a PLC sheet is the
  kind `panel_tag`.
- `projectprops`, `pageprops` and `setprop` refuse keys that start with `text.`: text goes through `textstyle`, `showtext` and `setdefault`.
- `projectprops {"tag_dash": false}`, `projectprops {"tag_case": "typed"}`.

**Show and hide**

- `showtext {"kind": "tag", "show": "no"}` is for the project; `page`, `device`, `representation` or `wire` with an ID is narrower. `"show": "first"` is
  once for each run (tags only), `"show": null` inherits.
- The kinds beside a symbol are `tag`, `description`, `reference`, `manufacturer`, `manufacturer_part_no`, `device_location`, `function`, `user_1` to
  `user_5` and `point_label`. The location and the function also take `"show": "differs"`. `channel_number` is a PLC channel's.
- At one symbol: `setdefault {"key": "text.tag.form", "level": "object", "representation": "<id>", "value": "full"}`, and `"key": "text.offset"`.
- `hiddentext {}` turns the dimmed view on and off. `pagetexts {}` lists every text ECAD writes on the page, hidden ones too, and marks a placed one
  `moved`.

**Place a text**

- `textplace {"representation": "<id>", "kind": "tag", "anchor": "ne"}`. The anchors are `n`, `ne`, `e`, `se`, `s`, `sw`, `w` and `nw`, of the symbol as
  it was drawn.
- `textplace {"representation": "<id>", "at": [130, 170], "justify": "lt"}` puts it at a point of the page; `"rotation": 90` has it read upwards;
  `"reset": true` puts it back.
- `textplace {"representation": "<id>", "kind": "point_label", "connection_point": "<id>", "shown": false}` hides a label, and `"kind": "rating"` a rating.
- `aligntags {"first": {"representation": "<id>"}, "others": [{"representation": "<id>"}], "way": "height"}`, with the line's drawing for a wire's number
  and the symbol for a tag.

**Wire types**

- `styles {"catalogue": "wire"}`, `setstyle {"catalogue": "wire", "id": "panel", "fields": {"insulation": "pvc"}}`. `insulation` is `pvc`, `xlpe`, `epr`,
  `rubber`, `silicone`, `ptfe` or `lszh`; a cable type's core colours are `harmonised`, `numbered`, `din47100` or `icea_k2`.
- A size, with its ferrule:
  `wiresize {"wire_type": "Panel wire", "size": "0.5", "amps": 5, "ferrule": {"manufacturer_part_no": "FE-05", "wire_sizes": "0.5"}}`. What is left out stays, `null` clears
  it, and `"remove": true` takes the size out.
- `wiretype {"wire": "<id>", "value": "Signal"}`, `wiretype {"net": "<id of a wire on the net>", "value": null}`.
- A wire on no list: `wiretype {"wire": "<id>", "value": "custom"}`, `customtype {"wire": "<id>", "fields": {"size": "2.5", "colours": "BU"}}`,
  `customtype {"wire": "<id>", "save_as": "Control 2.5"}`.

## Devices

**Place a device**

- `place {"symbol":"coil","at":[0,0]}` makes a new device. `"tag":"-K05"` names it, or adds the symbol to the device with that tag.
- `place {"symbol":"no","at":[40,0],"device":"-K01"}` adds a contact to a device.
- `place {"device":"-K05","at":[40,0]}`, with no symbol, draws what the device has still to draw, and names the choices when there are several.
  `"pin":"21/22"` draws that contact, `"pin":"4"` that terminal of a strip.
- `"rotation"` (degrees, any angle) and `"mirror"` turn it. `"rotation":180,"mirror":true` turns an emergency stop over, to stand on its safety relay.
- `"join_in_line"`, a distance in mm, wires it to what stands in line; without it `place` joins nothing.
- The answer has `placed` (`symbol`, `continuation`, `level`, `channel`, `half`, `project_symbol` or `definition`), the device, its tag and its
  connection points in the symbol's order. `cut` has the wires it cut and `not_cut` why it cut none; `joined_in_line` the wires it made.

**Change a device**

- `setprop {"device":"-K01","key":"description","value":"Main contactor"}`.
- A tag another device has: `setprop {"device":"<id>","key":"tag","value":"-K02","conflict":"swap"}` (or `"merge"`, `"next"`). Without `conflict` it
  is refused and lists the ways forward.
- A sensor: `setprop {"device":"-B01","key":"rating.signal","value":"4..20 mA"}`; `rating.sensing`, `rating.output`, `rating.range` and
  `rating.safety` the same way.
- A channel of an electronic circuit protector: `setprop {"device": "-F01", "key": "rating.3", "value": "4 A"}`.
- Polarity: `setprop {"device": "-K01", "key": "has_polarity", "value": "yes"}` (`no`, or `as_symbol` to go back).
- Its part: `partset {"device": "-K01", "datasheet": "https://example.com/ct-9a.pdf"}` (`null` clears). No command opens an address.
- A sub-part: `subpart {"device": "-X03", "of": "-B07", "name": "X01"}`; `subpart {"device": "-B07 X01"}` makes it a device of its own.
- The main symbol: `mainsymbol {"representation": "<id>"}`. `refgoto {"source": "<id>"}` goes to a symbol's other places; give `target` for a main
  symbol with contacts.
- A mechanical link: `linksymbols {"symbols": ["<id>", "<id>"]}`, the first leading; `unlinksymbols {"representation": "<id>"}` with any symbol of it.
  Two devices are linked with `linkdevices` ([Device links](properties.md#device-links)).

**Network connections**

```
networkconnection {"device": "-T01", "network": "profinet", "name": "Line 1", "address": "192.168.0.20", "ports": ["X1 P1"], "connected_by": "rj45"}
networkconnection {"device": "-T01", "connection": 1, "address": "192.168.0.21"}
networkconnection {"device": "-T01", "connection": 1, "remove": true}
networkcable {"from": {"device": "-N01S00", "port": "X1 P1"}, "to": {"device": "-T01", "port": "X1 P1"}, "length": 15}
networkcable {"cable": "-W12", "to": {"device": "-T02", "port": "X1 P1"}}
networkcable {"cable": "-W12", "to": null}
```

**Copy, delete and number**

- `ecadduplicate {"device":"-K01"}` (or `cable`; `devices` and `cables` take lists) makes the copies in one undo step.
- `devicedelete {"device":"-K01"}` answers what went. `ecaddelete` takes `wire`, `device` or `cable`, or lists of them; `how` in its answer is
  `deleted`, `kept_wires`, `released_slots` or `several`.
- `renumber {"kind":"devices","scope":"all","preview":true}` previews, and `renumber {"kind":"devices","scope":{"prefix":"-K"},"start":1,"digits":2}`
  applies. `kind` is also `cables`, `wires` and `terminal_blocks`; `"clear_fixed":true` with the wires takes the typed numbers off too. `how` is
  `preview` (its `change_count` goes back as `based_on`), `renumbered` or `unchanged`.
- `numbering {"provisional":true}`, then `finalise {}`.
- `tagsettings {"padding":3,"prefixes":{"coil":"KA"}}`; `null` goes back to the built-in prefix, and `tagsettings {}` lists them. A busbar and a cable
  are the keys `busbar` and `cable`. `tagsettings {"letter_words":{"K":"Contactors and relays"}}` sets what a letter stands for.

## Properties

- `setprop {"device": "<id>", "key": "description", "value": "Pump contactor"}`; `"devices": [...]` changes several at once, each value checked as on one.
- `pageprops {"page": "<id>"}` and `projectprops {}` read; add fields to set them.
- On the panel: the keys `size` (`45x90x75`, width x height x depth in mm, or `45x90` with no depth), `mounting`, `rail_at` (mm, on a device for a rail), `cut_out` (`22.5` for a round hole,
  `92x92` for a rectangle), `behind` (mm) and, on a terminal strip, `pitch`. An empty value clears one. The rest is under
  [Panel layout](#panel-layout).
- Power: `heat_loss` (W), `current_drawn`, `inrush` and `boost` (A), `derating` (`40C 2.5%/K`), `diversity_group` (a group's name), and `climate` (`fan`,
  `filter_fan`, `heater`, `air_conditioner`, `heat_exchanger` or `custom`) with the figures of that kind: `airflow` (m³/h), `heater_power` and
  `cooling_power` (W), `cooling_inside` and `cooling_ambient` (°C), `cooling_per_kelvin` (W/K) and `climate_name`.

**User fields**

- `fieldrule {"field": "device.user_1", "name": "Panel row"}` names a device's first field; `"level": "standard"` is for the company's name, `""` for
  none. The other types are `connector`, `plc`, `terminal_block`, `wire`, `cable`, `enclosure`, `item`, `page` and `location`.
- `"kind": "number"`, `"kind": "list", "choices": ["Shop", "Site"]` and `"prints": "yes"` say the rest; `inherit` gives either back.
- `fieldrules {"object": "device"}` lists them, with how many objects have a value in each.
- A value goes by the field's number or name: `setprop {"device": "<id>", "key": "user.Panel row", "value": "3"}` (or `cable`, `wires`), and
  `"user": {"1": "3"}` in `pageprops`, `enclosure`, `bomitem`, `designationedit` and `stripposition` with `"edit": "fields"`.

**Device links:** `linkdevices {"devices": ["-Q01", "-M01"]}` answers the link's ID; `kind` can be `mechanical_interlock` (a reversing pair) or
`auxiliary_block`. `unlinkdevices {"link": "<id>"}` removes it.

## Wires

**Draw**

- `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`; an end exactly on a connection point attaches to it. It takes `potential`, `wire_type`, `colour`
  and `size`. Points all in one place are refused. `through` and `not_through` in the reply have the symbols it runs through.
- `multiwire {"points":[[30,250],[230,250]],"kind":"DC","conductors":["+","0","-"]}`. `kind` is `3P` (L1, L2, L3 and PE unless `conductors` says
  otherwise), `1P` (L1, N and PE), `DC` (+ and 0) or `control` with `wires`. Where several potentials fit, it is refused with their names: give
  `potentials`, one for each wire (null: none). `add_potentials` (`[{"name":"-15V","kind":"dc_minus"}]`) adds them in the same step. `spacing` and
  `turn` (`lanes` or `first_stays`) say the rest.
- `connectpoints` draws the wire between two points and finds its way; `via` points set the run. It reaches a terminal at its top or bottom, whichever
  faces the other end.
- `potentialline {"potential": "24V", "from": [50, 260], "to": [250, 260]}`.
- `joinwires {"at":[50,0]}`. The reply's `kept_number` is the number a joined net keeps.
- `tidywires {"routes": ["<id>", "<id>"]}`, the lines on the active page.
- `busbar {"wires": ["<id>"]}` makes the wires a new busbar (`"tag"` names it); `"device": "<id>"` joins them to one there is; `"device": null` turns
  them back into wires.

**Reference arrows**

- `place {"symbol": "continuation", "at": [x, y], "tip": true}` puts the arrow's tip at `at`, not its tail. The symbol may be `continuation_open`,
  `continuation_filled`, `continuation_hexagon` or a project symbol's key.
- `setprop {"aids": ["<aid>"], "key": "symbol", "value": "continuation_filled"}` changes a placed one.
- A caption takes `\n` for a new line.

**Order and points**

- `showwireorder` shows the order, and `net {"wire": "<id>"}` reads it (`runs`).
- `wireorder` changes it: `{"connection_point": "<id>", "after": "<id>"}` (null: first), `{"line": "<id>", "end": "B"}` turns the T there,
  `{"wire": "<id>", "automatic": true}`.
- `pointwires {"device": "-X01", "point": "PE", "wires": 6}`, and `pointnotused {"device": "-K01", "point": "14"}` (`"not_used": false` takes the mark
  off).

**Values**

- `potential {"wire":"<id>","value":"24V"}` sets the whole net, `"wires"` several nets, `"line"` a line with a free end. `follow` in the answer has
  the wires you did not name.
- `setprop {"wires": ["<id>", "<id>"], "key": "colours", "value": "BU"}` (`size`, `length` in metres, `user.1`), and
  `wiretype {"wires": ["<id>"], "value": "Panel wire"}`. A null gives the value back to the potential.
- A command that gives a potential another wire answers with the wires that follow, as `rewired`.
- `wiresize {"wire_type": "Panel A", "size": "1.5", "amps": 15, "colours": [{"colour": "BK"}]}`.

**Numbers and labels**

- `wirenumber {"number":"24V-04","value":"24V-10"}`; `nets {"number":"24V-04"}` only reads.
- `renumberwires {"scope":"unnumbered"}` or `"all"`, with `"clear_fixed":true` for the typed ones too. `"wires"` or `"page"` numbers only those, and
  `"take_off":true` takes numbers off.
- `fixwirenumbers {"wires":["<id>"],"fixed":true}` (`false` frees them).
- `wirelabelform {"wires":["<id>"],"form":"inline"}` (`above`, or `setting`).
- `textplace {"wire":"<id>","kind":"wire_label","at":[x,y]}` places a label. `route` names the line instead, `"another":true` adds a copy, `"place":1`
  names the first copy (0 is the number itself), and `"reset":true` gives it back to the program or takes a copy away.

**Potentials**

- `renamepotential {"from": "24V", "to": "24VDC"}`; `"merge": true` lets it take the name of another.
- `wiresettings {}` shows the wire settings and the table. `wiresettings {"potentials": [...]}` writes the whole table. Each row has `name`, `prefix`,
  and if wanted `numbered`, `supply`, `follows_incoming`, `checked`, `name_at_ends`, `kind`, `fed_by` (a tag), `protected_at`, `wire_type`, `colour`,
  `smallest_size`, `look`, `test_pulse` and `description`.
  - `kind` is `phase`, `neutral`, `dc_plus`, `dc_minus`, `dc_0v`, `earth`, `pen`, `control`, `signal`, `safety` or `custom`.
  - `look` is `{"line_colour", "line_type", "line_weight", "label_rule", "label_form"}`, each if wanted.
  - `test_pulse` is `{"name": "T1", "from": "-K3"}`, on a safety potential only.
- `wiresettings` also takes `scheme` (`potential`: `24V-07`; `page`: `24V-105.03`; `page-column`: one sequence per page and column), `digits`,
  `colour_style` (`code2`, `code3`, `name`), `label_height`, `label_rule` (`net`, `each`), `label_min_length` and `number_by` (`net`, `conductor`).
- `testpulse {"device":"-K3","point":"S11","use":"gives","name":"T1"}`,
  `testpulse {"device":"-N01S02","channel":3,"use":"expects","name":"T1","from":"-K3"}` (`"channels":[3,4]` for several). Without `use` it takes off
  what was said.

## Cables

- `cableslash {"from":[28,-3],"to":[32,18]}`; `"tag"` names the new cable, `"cable":"-W01"` takes one there is. A new one also takes
  `"cable_type":"H07RN-F 4G1.5"`, `"length":12.5`, `"cores":["1","2","GNYE"]` in the order the slash crosses the wires, and
  `"core_colours":{"1":"BN","2":"WH/BU/RD"}`.
- `cablenew {"cores":"4G","to":{"location":"+FIELD","gland":"M20"}}`, `cableedit {"cable":"-W01","set":{"length":12,"shield":"overall"}}` (`null`
  clears), `cableedit {"cable":"-W01","swap_ends":true}`, `cableremove {"cable":"-W01"}`. `inherited` in the answer has the fields that come from the
  cable type.
- `"cores"` is a count (`7`, `7G`, `5X`), a count with a size (`7G1.5`, `4x2x0.25`, `4G2.5+2x1.5`) or names (`BN, BK, GY`). One core named `2` is
  `{"listed": ["2"]}`.
- `cableadd {"wires":["<id>"]}`, with `"cable"` for one there is and `"cores":["3"]` for the core of each wire. `cabletakeoff {"wires":["<id>"]}`.
- One core: `cablecore {"wire":"<id>","core":"1"}` (`null` clears). All: `cablecore {"cable":"-W01","cores":["1","2",null]}`. `cablecores` reads them.
- `coreedit {"cable":"-W01","cores":["4","5"],"size":"1.5"}` (null: as the cable type), or `"group":"pair"` (`group`, `none`).
- `setprop {"cable":"-W01","key":"colour.<core>","value":"WH/BU/RD"}`; `group.<core>` has the number of its pair and `drain.<core>` `yes` or `no`.
- Where the shield is earthed: `cableedit {"cable":"-W01","set":{"from":{"shield_earthed":"overall"},"to":{"shield_earthed":"none"}}}` (`none`,
  `overall`, `pairs`, `overall+pairs`; null: not said).
- `cablemark {"cable": "-W01", "symbol": "twist", "at": [x, y]}` (or `screen`, or a piece of a long screen: `screenstart`, `screenmiddle`, `screenend`, `screenearth`),
  with `degrees` and `all`.
- `cableview {"cable":"-W01","view":"fan"}` (`traditional`, `text`); `cableview {}` lists them. Fan and traditional are not changes to the project.
  `cablefan {"cable":"-W01","end":"A","at":0.25}` moves a join: a point, a share of the way along, or null for the middle.
- The length of a cable drawn as text: `showtext {"kind": "cable_length", "show": "no", "cable": "<id>"}` and
  `textplace {"kind":"cable_length","cable":"<id>","at":[x,y]}`. The text on one leg of a core:
  `textplace {"representation":"<line>","kind":"wire_label","leg":2,"at":[x,y]}`; legs count from 0.
- A gland:
  `setstyle {"catalogue":"gland","new":true,"name":"Stock M20","fields":{"size":"M20","diameter_from":7,"diameter_to":13,"for_shielded":true}}`, then
  `cableedit {"cable":"-W01","set":{"to":{"gland":"Stock M20","shield_inside":true}}}`; `"gland":"none"` is no gland, `null` has it chosen.
- Custom values: `cableedit {"cable":"-W01","set":{"cable_type":"custom"}}`,
  `customtype {"cable":"-W01","fields":{"size":"1.5","outer_diameter":9.5}}` (`"end":"to"` for the gland there),
  `customtype {"cable":"-W01","save_as":"Site 4G1.5"}`.
- `cablelist {"include_not_drawn": false}`.

Which cables you see as a fan is kept for you in `cable-views.json`: in `%APPDATA%\ECAD\` on Windows, in `$XDG_CONFIG_HOME/ecad/` or `~/.config/ecad/`
on Linux, or in the folder `ECAD_SETTINGS_DIR` names. It holds 1 MiB and 25 000 cables of a project at most.

## Connectors

```
connector {"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins", "line": [[x, y], [x, y]]}
connector {"device": "-X10", "halves": "plug", "layout": "row", "at": [x, y]}
connector {"device": "-X10", "layout": "pins", "line": [[x, y], [x, y]], "pin": "7", "names": ["7", "5", "2", "12"]}
connector {"family": "m12a", "pins": 5, "layout": "row", "at": [x, y], "descriptions": {"4": "CAN H"}, "parts": {"socket": ["dust_cap"], "plug": ["hood"]}}
connector {"family": "Level sensor", "halves": "plug", "at": [x, y]}
connectortype {"name": "Level sensor", "family": "m12a", "pins": 4, "descriptions": {"4": "Level signal"}, "parts": {"plug": ["hood"]}}
connectortype {"name": "Level sensor", "device": "-X10", "replace": true}
setstyle {"catalogue": "connector", "name": "Level sensor", "rename": "Tank sensor"}
deletestyle {"catalogue": "connector", "name": "Tank sensor"}
place {"symbol": "pinpair", "device": "<connector id>", "pin": "3", "at": [x, y]}
pinlabel {"device": "<connector id>", "pin": "3", "to": "PE"}
setprop {"device": "<connector id>", "key": "pins", "value": "9"}
setprop {"device": "<connector id>", "key": "pin.3.description", "value": "CAN H"}
setprop {"device": "<connector id>", "key": "rating.current", "value": "16 A"}
setprop {"device": "-X11", "key": "tag", "value": "-X10", "conflict": "merge"}
partline {"device": "-X10", "line": 1, "set": {"half": "p"}}
partset {"device": "-X10.S", "manufacturer": "Example Ltd", "manufacturer_part_no": "EX-9S"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
```

- `family` is `plain`, `m8`, `m8b`, `m8d`, `m12`, `m12a`, `m12b`, `m12d`, `m12x`, `m12s`, `m12t`, `m12k`, `m12l`, `seven_eighths`, `m16`, `m23`,
  `m23_power`, `push_pull`, `heavy_duty`, `heavy_duty_modular`, `automotive`, `terminal_plug`, `rail_bus`, `iec_60309`, `iec_c13`, `iec_c19`,
  `domestic`, `dsub`, `dsub_hd`, `rj45`, `rj45_mated`, `usba`, `usbb`, `usbc`, `coaxial`, `bnc`, `sma`, `fibre_lc`, `fibre_sc`, `fibre_st`,
  `fibre_mpo`, `custom:Hopper plug`, or the name of a saved type.
- With a saved type, `descriptions` stand in place of the type's, `parts` are added to its own, and `leave_out` (`[1]`) leaves out its pieces by number.
- `connector` also takes `rotation` (0, 90, 180 or 270; on wires 0 or 180), `swap` (the halves swapped), `wire` (the one wire a pin lands on) and `page`.
- The symbols of single pins are `pinpair`, `pins`, `pinp`, `socket4`, `plug4` and others.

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
terminaltype {"type": "x2", "new": "Motor terminal", "code": "MOT", "levels": ["U", "V"], "rated_current": 32}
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
- `terminaltype` edits a terminal type for every terminal of it in the project: `name`, `short_name`, `code`, `levels`, `bridged`, `pe_level`,
  `symbol`, `rated_current`, `rated_voltage` and `wire_sizes`. With `new` it makes one of the project's own, and with `"delete": true` it takes out one
  that nothing uses. A count takes its code: `strip {"strip": "<id>", "offer": "12+2MOT"}`.
- `jumperbar` also takes `remove`, `split_at` and `delete`.
- `newpage` with `"style": "table"` makes the terminal plan; without `strip` it has every strip.
- `stripplan` only reads. Each of its rows has a `kind`, `terminal_block` or `accessory`.

## PLC

A slot is named by its tag (`-N01S04`) or its ID, a node by its tag (`-N01`).

**Nodes and slots**

- `plcadd {"plc_type": "CPU"}` starts a node. `plcadd {"plc_type": "DQ", "node": "-N01", "slot_number": 2, "channels": 8}` adds a slot to one;
  `channels` is also how many of each kind, `"4 DI, 2 DQ, 2 AI"` with the type `MIXED`. A type of your own is `"custom: Weighing"`. `signal` is what its
  channels carry: `plcadd {"plc_type": "AI", "signal": "Thermocouple K", "channels": 8}` is drawn with `chtc` cells.
- `plcslot {"slot": "<id>", "node": "-N01", "slot_number": 5}` moves a slot, and `plctype {"slot": "<id>", "plc_type": "dq"}` (`"safety logic"`) changes
  its type.
- `setprop {"device": "-N01S04", "key": "plc.channels", "value": "8"}` sets how many channels it has, or how many of each kind.
- `setprop {"device": "-N02", "key": "plc.cpu", "value": "-N01"}` says which CPU a node belongs to; `none` leaves it blank.
- `setprop {"device": "-N01S04", "key": "plc.safety_rated", "value": "yes"}`.
- `networkconnection {"device": "-N01S00", "network": "profinet", "address": "192.168.0.10", "ports": ["X1 P1", "X1 P2"]}`, and
  `networkcable {"from": {"device": "-N01S00", "port": "X1 P2"}, "to": {"device": "-T01", "port": "X1 P1"}, "length": 15}`.

**Channels**

- `plcchannel {"slot": "-N01S01", "channel": 3, "text": "Pump 1 run", "plc_variable": "Pump_1_run", "safe": "off"}`; `"channels": [4, 5, 6]` for several.
  It takes `kind` and `signal` (`"kind": "AI", "signal": "Pt100"`), `range` (`"0..10 bar"`) or `min`, `max` and `unit` apart (a unit of your own is
  `custom: pulses`, null clears it), `safety` (`safety`, `standard` or `slot`), `not_used` and `pins`.
- `setprop {"device": "-N01S04", "key": "plc.signal", "value": "0..10 V"}` sets every channel of a slot at once, where they are all of one kind.
- `setprop {"device": "-N01S01", "key": "plc.groups", "value": "by_place"}` (`separate`) is **Channel addresses**, and
  `setprop {"device": "-N01S01", "key": "plc.pins", "value": "channel"}` the pin layout of one slot.
- `plcmakevariables {"slot": "<id>"}`.

**Drawing them**

- `plcplace {"slot": "-N01S01", "at": [40, 200]}`, with `"from": 0, "to": 15` for some of its channels and `"terminals": "bottom"`.
- `plcchannels {"slot": "-N01S01", "from": [x0, y], "to": [x1, y]}` puts the next channels on the wires crossed, on the point named with `point`; a new
  slot takes `plc_type` and `signal`. `plcchannels {"slot": "-N01S01", "rest": true, "pitch": 50}` draws those left, `pitch` at least a cell's width.
- `place {"symbol": "chtc", "at": [40, 95], "channels": 8}` makes a slot by its first cell, with that many channels.
- `plcoverview {"node": "-N01", "at": [30, 260]}` draws a node's overview, and `plcflip {"slot": "-N01S01"}` turns a slot over.
- `plcpage {"slot": "-N01S01", "with": ["-N01S02", "-N01S04"], "folder": "<id>"}` makes the pages of slots; with a node's tag, of its slots.
- `newpage {"generated": "network"}`, `newpage {"generated": "iotest"}` and `newpage {"generated": "iolist"}` make those pages.
- `showtext {"kind": "channel_number", "show": "no", "device": "<slot id>"}` hides the channel numbers.

**Terminals**

- `plcterminals {"slot": "-N01S04", "rows": "1;signal;0\n2;supply out;0", "for_part": true}`. `rows` null takes them away, and the slot alone answers
  what they are and which are not drawn.
- `plcterminals {"slot": "-N01S04", "draw": ["9"], "at": [200, 180]}` draws terminals; an empty `draw` takes every one that is left.
  `place {"symbol": "chterm", "at": [200, 180], "device": "-N01S04", "pin": "9"}` draws one. With no slot named it asks for one while a slot has terminals
  left to draw; when none has, it starts a new slot, as a channel symbol does.

**Addresses**

- `plcaddress {"node": "-N01", "style": "iec"}`; `plcaddress {"slot": "-N01S04", "style": "slot"}` for one slot (null follows the node's again).
- `plcaddress {"node": "-N01", "input_start": 4, "dry_run": true}` says what would change (`slots`, `typed`, `twice`) and writes nothing. `output_start`
  is the other start, and with `slot` both are the slot's. `"fix": true` keeps a node's addresses where they are, and `clear_typed` takes the typed ones off.

**Values of a node or a slot of its own**

`setprop` on the device, under the keys the project's defaults have: `plc.slots` (`{"device": "-N01", "key": "plc.slots", "value": "12"}`),
`plc.slot.first`, `plc.address.start.input` and `plc.address.start.output` on a node; `plc.addr.start.input`, `plc.addr.start.output`,
`plc.channel.first`, `plc.pins`, `plc.address.analog.bytes` (channels that are not IO-Link ports) and `plc.address.iol.bytes` (an IO-Link master) on a
slot. An empty value goes back to the project's. `setdefault` at object level refuses them and names `setprop`.

The project's own, with `setdefault`: `plc.slot.first.show` (`no`: the first slot is printed as its node), `plc.slot.tag` (`own`), `plc.points.outputs`
and `plc.points.inputs` (`top`, `bottom`), `plc.test.spares` (`no`) and a colour for each type (`plc.di.colour`, `blue`).

**Lists and files**

- `plcnodes {}` lists the nodes. Each entry of a node's `slots` says what it is in `entry`: `free` (an empty slot), `slot` (a slot in its place) or
  `outside` (a slot of the node outside its slots), and `checks` counts the slot's open rows in Checks. `iolist {"state": "spare"}` lists channels.
- `plcexport {"cpu": "-N01", "path": "C:/tmp/tags.csv"}` says where the table went in `to`: `file` (with `path`) or `text` (without it, the table is in
  `text`). `plcimport {"path": "C:/tmp/tags.csv", "dry_run": true}` also takes `text` instead of `path`, and `what` (`both`, `plc_variables` or
  `descriptions`). `cpu` is the CPU's node, or any other node of it.
- `importlist {"path": "C:/lists/io.xlsx", "kind": "io", "dry_run": true}` reads an I/O list.
- `plcnodes`, `iolist`, `plcexport`, and `plcaddress` and `plcimport` with `dry_run`, only read.

## References

```
projectprops {"reference_style": "page-column-row"}
projectprops {"sheet": "A3 letters numbers", "reference_style": "page-column-row"}
refgoto {"source": "<id>"}
textplace {"representation": "<contact>", "kind": "reference", "anchor": "e"}
textplace {"representation": "<arrow>", "shown": false}
addreference {"cable": "<id>", "direction": "to", "at": [x, y]}
addreference {"cable": "<id>", "direction": "from", "link": "<reference id>", "at": [x, y], "toward": [x, y]}
addreference {"direction": "to", "at": [x, y], "description": "TO PSU"}
addreference {"direction": "from", "at": [x, y], "link": "<reference id>"}
addreference {"direction": "to", "at": [x, y], "other": {"page": "<page id>", "at": [x, y], "description": "FROM PLC"}}
addreference {"name": "24V", "direction": "to", "at": [x, y]}
addreference {"direction": "to", "at": [x, y], "symbol": "continuation_hexagon"}
setprop {"reference": "<id>", "key": "direction", "value": "from"}
setprop {"reference": "<id>", "key": "link", "value": "none"}
setprop {"aids": ["<aid>"], "key": "link", "value": "<reference id>"}
setprop {"aids": ["<aid>"], "key": "name", "value": "0V"}
contcaption {"continuations": ["<aid>", "<aid>"], "caption": "TO CONTROL SUPPLY"}
cablegoto {"reference": "<id>"}
cablereferences {}
references {"aid": "<aid>"}
```

- `reference_style` is `page-zone`, `page-column-row` or `page-column`.
- `textplace` also takes `at`, `reset` and, for an arrow, `rotation`. `refgoto` from a contact block goes to its first block.
- `addreference` with no `cable` is a wire's. `symbol` is `continuation_open`, `continuation_filled`, `continuation_hexagon` or a project symbol's
  key; without it the project's arrow. `other` makes both ends in one step; its `page` is the active page when left out. A cable's `link` can be
  `auto`, the end that waits, and is refused when none does. `members` continues only some wires. Joining two potentials is said in `messages`, not
  refused.
- `setprop` with `aids` takes `direction` and `description` too.
- `cablereferences` lists every reference with its text, direction, partner and whether it is an orphan; it only reads.

**Contacts and contact tables**

```
place {"symbol": "pbnc", "contacts": "1/2 NC, 1/2 NC"}
place {"symbol": "ssrout", "device": "-K01"}
partset {"device": "-K01", "contacts": "3P+1NO"}
partline {"device": "-K01", "add": {"manufacturer_part_no": "AB-11", "contacts": "1NO+1NC"}}
setprop {"device": "-K01", "key": "contacts", "value": "3P+1NO+1NC"}
setprop {"device": "-K01", "key": "mirror", "value": "below"}
setprop {"device": "-K01", "key": "contact_rows", "value": "used"}
setprop {"device": "-K01", "key": "contact_descriptions", "value": "shown"}
showtext {"representation": "<head>", "kind": "table_header", "show": "no"}
mirrormove {"device": "-K01", "at": [x, y]}
projectprops {"contact_mirror": "off"}
contacts {"device": "-K01"}
references {"device": "-K01"}
```

- `mirror` is `below`, `right`, `off` or `at dx,dy` (millimetres from the head), `contact_rows` `used` or `all`, `contact_descriptions` `shown` or
  `hidden`; null follows the project.
- `contacts` and `references` only read. `contacts` has every contact in `rows` whatever is printed, and says whose choice holds in
  `contact_rows_from` and `placement_from` (`device` or `project`). A row of `references` has its `kind`: `cable`, `contact`, `mirror`, `half`, `pin`
  or `continuation`.

## Locations and functions

```
setlocation {"device": "-K01", "value": "+CP1"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
setfunction {"device": "-K01", "value": "=F1"}
pageprops {"location": "+FIELD"}
conflicts {}
conflicts {"answer": "move"}
locationbox {"location": "+JB2", "corners": [[110, 60], [150, 90]]}
locationbox {"location": "+CP3", "description": "Pump yard", "label": {"anchor": "ne", "outside": true, "rotation": 90}, "corners": [[20, 40], [90, 90]]}
locationbox {"function": "=F1", "points": [[20, 40], [90, 40], [90, 90]]}
setprop {"aids": ["<aid>"], "key": "location", "value": "+CP2"}
textplace {"representation": "<box>", "kind": "box_label", "anchor": "e", "rotation": 90}
deviceoutline {"tag": "-A01", "corners": [[60, 40], [180, 160]]}
designations {"aspect": "location", "under": "+SITE", "search": "CP"}
designationadd {"aspect": "location", "tag": "+CP2", "parent": "+SITE+ROOM"}
designationedit {"aspect": "location", "tag": "+CP1", "to": "+CP10"}
designationedit {"aspect": "location", "tag": "+CP1", "description": "Pumpenrahmen", "language": "german"}
designationedit {"aspect": "location", "tag": "+CP1", "user": {"1": "Room 3"}}
designationmove {"aspect": "location", "from": "+SITE+ROOM+CP2", "parent": "+HALL"}
designationmerge {"aspect": "location", "from": "+R1", "into": "+R2"}
designationremove {"aspect": "location", "tag": "+R1", "children": true}
```

- Nothing is asked: `conflicts {}` lists the devices a proposal left, and `answer` moves or leaves them.
- `locationbox` takes a `location`, a `function`, both or neither; one with neither is labelled `?`. `label` says where the name goes: `anchor` (`nw`,
  `ne`, `sw`, `se`, or `n`, `e`, `s`, `w` for the middle of a side, which the window does not offer), `outside` and `rotation` (0 or 90). It also
  takes `item` (a closed polyline), `page` and `proposal` (`propose`, `move` or `keep`).
- `textplace` for a box takes `outside`, and `"reset": true` puts the name back inside the top-left corner.
- `setprop` on a box also has the keys `shows` (`tag`, `description`), `name_corner` (`bottom right`), `name_side` (`outside`), `name_direction`
  (`vertical`) and `panel_temperature`; on an outline, `device`.
- `deviceoutline` takes the device by `tag` or `device`, and `corners`, `points` or `item`.
- `designationmove` with a null `parent` goes to the top level.
- The line of the boxes: `setstyle {"catalogue": "location", "id": "box", "fields": {"line_type": "dashed"}}`.

## Panel layout

Positions are millimetres from the bottom-left corner of the side, `[x, y]`. `face` names the side, `plate` when it is left out: `plate`,
`door-outside`, `door-inside`, `left-outside`, `left-inside`, `right-outside`, `right-inside`, `top-outside`, `top-inside`, `bottom-outside`,
`bottom-inside` or `back-outside`; a page's views also have `depth-left` and `depth-right`. The door's are refused while the enclosure has none. A new
item names its enclosure by `location`; a change names the `item` and sets only the fields it gives. A name alone (`rail`, `cutout`, `panelmove`…)
starts drawing by clicks.

**The enclosure and what is drawn on it**

- `enclosure {"location":"+CP1","size":"600x800x250"}` makes or changes one. It takes `plate`, `door` (`none` takes it away), `room` (plate to door),
  `ip_rating` and the fields of its part (`manufacturer_part_no`, `manufacturer`, `supplier`, `supplier_part_no`, `description`, `pack_size`). Its
  heat is under [Power and heat](#power-and-heat). `deleteenclosure {"location":"+CP1"}` deletes it with its pages.
- `rail {"location":"+CP1","from":[20,600],"length":500}`, with `axis` (`horizontal`, `vertical`) and `profile` (`ts35x7.5`, `ts35x15`, `ts15`).
  `rail {"item":"<id>","from":[20,560]}` moves it with everything mounted on it.
- `trunking {"location":"+CP1","from":[20,500],"length":400,"size":"60x80"}`, with `type` (`slotted`, `closed`, `tray`, or `custom:Halogen-free`). A
  rail and a run take the fields of a part. With no `size` a run has the first of the standard's.
- `cutout {"location":"+CP1","face":"door-outside","at":[100,700],"size":"22.5","note":"Lamp"}`, by its centre: a diameter, or width x height.
- `fittedplate {"location":"+CP1","face":"bottom-outside","at":[150,100],"size":"200x100","use":"gland"}` (`connector`, `mounting`). A new `at` with
  `item` carries what is on it.
- `"plate":"<id>"` on `rail`, `trunking`, `cutout` and `placefootprint` puts the thing on that fitted plate; null on the first three takes it off.
  `panelmove {"item":"<id>","by":[0,0],"plate":"<id>"}` does it for what is there already.
- `modifyshapes {"panel_items":["<id>"],"fill":"lines","colour":"grey","spacing":2.5}` (`usual`, `none`, `solid`, `lines`, `dots`), with `order`
  (`front`, `back`) and `page`.
- `dimension {"location":"+CP1","a":…,"b":…,"offset":15}` measures between two points of one side: `{"face":{"face":"plate","point":"bottom-left"}}`,
  `{"item":{"item":"<id>","point":"end"}}` or `{"footprint":{"rep":"<id>","point":"centre"}}`. Points are `start`, `end`, `centre`, `left`, `right`,
  `bottom`, `top` and the corners. With `item` it changes one: `a`, `b`, `axis`, `offset` or `text`.
- `panelbusbar {"device":"-WB1","rail":"<id>"}` lays a comb busbar with Auto ends, `{"device":"-WB1","from":"-Q1","to":"-Q3"}` between two devices.
  Without `device` it makes a new one, tagged `tag` or the next free. `edge` is `top` or `bottom` (right or left on an upright rail).
  `{"item":"<id>","from":null,"to":null}` is Auto again.
- `panelnote {"item":"<id>","note":"Motor starters"}`, empty to clear. `not_shown` in the answer has the notes a page has no room for.
- `deletepanelitem {"item":"<id>"}`.

**Devices**

- `placefootprint {"device":"-K01","at":[100,610]}` by its centre, with `face`, `turn` (`0`, `90`, `180`, `270`), `rail` and `page`. A device on the
  panel already, or mounted `elsewhere`, is refused. `removefootprint {"device":"-K01"}` takes it off; its location stays.
- `panelmove {"device":"-K01","by":[10,0]}` or `{"item":"<id>","by":[0,-100]}`; `face` moves it to that side, which only this command does. `devices`
  and `items` beside either move those as far.
- `panelrotate {"device":"-K01"}` or `{"item":"<id>"}`; `closeup {"item":"<rail id>"}`.
- `panelcopy {"item":"<id>","by":[0,-150]}`, or `{"device":"-K04","by":[45,0]}` for a new device like it.
- `panelarray {"item":"<id>","rows":2,"columns":4,"spacing":[60,-80]}`.
- `setprop` with the key `size` (`45x90x75`), `mounting` (`rail`, `plate`, `door`, `wall`, `elsewhere`), `rail_at`, `cut_out`, `behind` or `pitch`.
- `setprop {"device":"<id>","key":"shape","value":"stepped"}` (`box`, `round`, `custom`), then `nose` (the height of the raised middle) and `shoulder`
  (the depth at the terminals), or `blocks` (`"45x90 at 0,0 depth 44; 45x45 at 0,22.5 depth 68"`).
- `setprop {"device":"<id>","key":"terminals_top","value":"1/L1 3/L2 5/L3 | A1 - A2"}`, and `terminals_bottom`, `terminals_left` and
  `terminals_right`; empty is Auto.

**Pages and labels**

- `newpage {"location":"+CP1"}` makes or opens the enclosure's page. `"rail":"<id>"` makes a page of one rail, `"rails":["<id>","<id>"]` of several,
  `"area":{"lo":{"x":0,"y":100},"hi":{"x":530,"y":400}}` of a rectangle of the plate, `"views":["left-outside","right-outside"]` of those sides, and
  `"plate":"<id>"` a fitted plate's drilling drawing.
- `pageprops {"page":"<id>","show":["right-outside"]}` adds views, `hide` takes them off, `views` gives the whole set; `scale` is `"1:5"`.
- `pageprops {"page":"<id>","views":["door-outside"],"holes_from":"bottom-left","scale":"1:2"}` makes a drilling drawing; `"holes_from":null` ends it.
- `pageprops {"page":"<id>","cable_entry":"shown"}` (`hidden`) lists the cable entries or not.
- `panellabel {"page":"<id>","shows":"bom-ref","look":"balloon"}`: `shows` is `tag` or `bom-ref`, `look` `inline`, `leader`, `balloon` or `none`.
  `devices`, `items` or `"enclosure":true` make it theirs alone; then `"place":{"by_hand":{"x":12,"y":20}}` puts the label that far, on paper, from
  the middle of its thing, and `"place":"auto"` lets it go.
- `panelautoplace {"page":"<id>","labels":"both"}` (`tags`, `bom-refs`).

## Panel layout in 3D

- `panelexport {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.panel.json"}` writes enclosure `+CP1` to the file and records nothing. Exporting again
  with nothing changed writes the same bytes, with the same `fingerprint`. An agent with no files passes its `exchange` to the plugin's `import-text`; to
  export the panel back, it has to be imported from a file in the folder.
- `panelfrom3dinfo {"location":"+CP1"}` says what an update would do and what it would ask (`+CP1: 0 changes, 14 new pictures, 0 questions`), and
  changes nothing.
- `panelfrom3d {"location":"+CP1"}` updates the panel, in one undo step. When something needs an answer it changes nothing and returns the questions.
  Answer with the `drawing` and each `question` as they came: `ecad` keeps ECAD's value and `in3d` takes 3D's:
  `panelfrom3d {"location":"+CP1","drawing":"<as returned>","answers":[{"question":{"of":{"device":"<id>"},"what":"size"},"answer":"in3d"}]}`.
- `paneldetach {"location":"+CP1"}` leaves the panel as it is and refuses updates; `panelfollow {"location":"+CP1"}` takes them again.
- `pageprops {"page":"<id>","device_detail":"off"}` (`on`, `automatic`).

## Power and heat

- `power {}` lists every source with its `capacity`, `current_drawn`, `inrush`, `load` (%) and check, and the loads no source reaches under
  `unreached`, each with its `why`. `capacity_at_most` is true where the source may give less. `power {"source": "-G01"}` adds its loads, its branches
  and its diversity groups. `"diversity": false` counts every group all on, `"inrush": false` leaves the inrush out.
- `powergroup {"name": "Valves", "on_at_once": 4}` (or `"factor": 70`), `powergroup {"devices": ["-Y01", "-Y02"], "group": "Valves"}` (null takes them
  out), `powergroup {"rename": "Valves", "to": "Solenoids"}`, `powergroup {"remove": "Valves"}`.
- `pointrole {"device": "-G01", "point": "L1", "role": "supply"}` (`output`; without `role` it is cleared).
- `setprop` with the keys `heat_loss` and `climate` and its figures ([Properties](properties.md)).
- `enclosure {"location": "+CAB1", "installation": "wall", "left": "against", "ambient": 35, "inside_limit": 40, "transfer": "11.9 W/K"}`:
  `installation` is `wall` or `free_standing`, each side `free` or `against`, `transfer` also an entry's name or ID.
  `"heater": {"min_ambient": -10, "min_inside": 5}` when it is heated. `"other_loads": [{"what": "Modem", "heat_loss": 40}]` replaces the whole list.
  Null clears a value.
- An entry of the heat-transfer table:
  `setstyle {"catalogue": "heattransfer", "id": "steel", "fields": {"name": "Test steel (made up)", "k": "5.5", "source": "made up"}}`.
- `heat {}` lists every enclosure with its `heat_loss`, `capacity`, `load` (%), inside temperature and check, and `at_least` when a load's current is
  not known. `heat {"enclosure": "+CAB1"}` adds its heat sources, the faces counted, its other loads, and as `climate` each cooler and heater with
  what of it is counted (`per_kelvin`, `cooling`, `heating`) or why it is not (`not_counted`). `inside_or_below` says that it may be cooler than
  `inside`.

## Ratings

```
rating {"wire": "24V-05", "basis": "datasheet", "bundling": "0.8"}
rating {"cable": "-W01", "basis": "table", "method": "E", "ambient": 35, "grouped": 3, "current_drawn": 0.5}
rating {"cable": "-W01", "vd_limit": 7}
rating {"location": "+CAB1", "temperature": 40}
ratingtable {"name": "My table", "source": "<where the values come from>", "csv": "capacity,E,pvc,3,1.5,20"}
ratingtable {"import": "C:/tmp/table.csv"}
ratings {"cable": "-W01"}
setstyle {"catalogue": "wire", "id": "l", "fields": {"rated_current": "27", "rated_at": "30"}}
```

- `rating` also takes `manual`, `protected_by`, `voltage`, `system`, `cable_type` and `many` (up to 500 at once); null clears a value. It answers with
  the wires and cables it set, and has no prompts of its own.
- `ratings` only reads. `beside` is the current that can come in parallel, `from_supply` the volt drop from the supply; `power` with `source` gives
  that for each load.
- `ratingtable` with `import` or `export` works at the command window only; an agent gives `csv`.

## History and branches

```
history {"limit": 400}
steps {"limit": 10}
checkpoint {"name": "Before change", "description": "before the cable rework"}
pointinfo {"checkpoint": "Before change"}
showpoint {"checkpoint": "Before change"}
closepoint {}
restore {"checkpoint": "Before change", "preview": true}
restore {"opened": true}
restore {"seq": 1}
branch {"name": "Option B", "from": {"checkpoint": "Before change"}}
branches {}
switchbranch {"branch": "main"}
renamebranch {"branch": "Option B", "name": "Option C"}
archivebranch {"branch": "Option C"}
reopenbranch {"branch": "Option C", "name": "Option C (2)"}
merge {"from": "Option B", "preview": true}
merge {"from": "Option C", "choices": {"<id>": "branch"}, "close": false}
undomerge {}
```

- `restore` with `preview` only asks; `opened` is the start of this session, and `seq` 1 the project as created.
- `reopenbranch` needs a `name` when another open branch took the old one.
- `merge` goes into the branch's parent and switches there first, saving. On a branch, `"from": "main"` updates it. It is refused with each conflict's
  ID while one has no choice: `main`, `branch`, `loose`, `bringback`, `renumber_branch`, `renumber_main`, `one` or `{"value": "text"}`.
  `"close": false` keeps the branch open. A `preview` records nothing and works with an agent's writes off.
- The file keeps its times in UTC; the window shows them in local time.

## Revisions and release

```
revision {"description": "First issue", "drawn": "CV", "fields": {"ecr": "ECR-114"}}
revision {"next_stage": true}
issuerevision {"description": "First issue"}
issuerevision {"reissue": true}
undoissue {}
openrevision {"rev": "A"}
closerevision {}
comparerevisions {"from": "A", "to": "B"}
closecompare {}
cloudchanges {"from": "A"}
prerelease {}
release {"accept": "errors", "provisional": "finalise"}
release {"folder": "C:/tmp/out/Rev B", "reports": ["bom", "wires"], "colour": "mono"}
release {"rev": "A", "existing": "keep-both"}
report {"report": "Purchase list", "release": true}
projectprops {"revision_pending": "draft"}
projectprops {"revision_columns": "rev, date, ecr:ECR, description, drawn"}
projectprops {"revision_page_columns": "rev, date, description, verified:Verified"}
projectprops {"rev_scheme": {"stages": [{"kind": "letters", "dash_first": true, "skip": ""}]}}
projectprops {"rev_scheme": {"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}, {"kind": "letters"}]}}
```

- `revision` sets the pending revision's fields; `drawn_date`, `checked_date`, `approved_date` and your own go in `fields`. `issuerevision` takes the
  same and issues; with `reissue` it takes no other.
- `comparerevisions` without `to` is against the drawing as it stands.
- `prerelease` only reads: the check's groups, the files `release` would write and what it would refuse. `provisional` is `finalise` or `issue`,
  `existing` `keep-both`, `add-missing` or `replace`. `reports` writes those lists, whatever is ticked. `release` answers each file with its size and
  SHA-256.

## Print, PDF and DXF

- `printbook {"path": "C:/tmp/demo.pdf"}` prints every page, `"scope": {"pages": "1, 100-110"}` those (a report's sheet by its own number, `401`),
  `"scope": {"folder": "<id>"}` a folder. It takes `colour` (`mono`, `colour`), `lineweights`, `text_weight` (`semibold`, `regular`) and `date`. A
  page that does not exist is named in the notes. Without a `path` the PDF comes back as data.
- `exportdxf {"folder": "C:/tmp/dxf"}` takes `scope`, `colour`, `text_weight`, `version` (`2000` to `2018`) and `explode`. An agent cannot give a
  `folder`: each file comes back as data.
- `outputset {"name": "Customer", "watermark": true, "left_out": [{"page": "<id>"}]}` makes an output set; `"set": "Customer"` changes one, `copy`
  starts from another's. `left_out` is the whole list (`sheets` for some sheets of a report, from 0). It also takes `format`, `dxf_version`,
  `explode`, `colour`, `lineweights`, `regular_text`, `print_date`, `without` (`wire_labels`, `location_boxes`, `link_lines`, `panel_labels`) and
  `release`. `outputsetremove {"set": "Customer"}` removes it.
- `printbook {"set": "Customer"}` and `exportdxf {"set": "Customer"}` write its pages with its settings; what you give beside `set` wins.
- `print {}` says what printing would send and where, and prints nothing; `"send": true` sends it. It takes `set`, `scope` (also
  `{"page": "<id>", "sheet": 0}`), `colour`, `lineweights`, `text_weight`, `printer`, `paper` (`A4`), `scale` (`true`, `fit` or a percentage),
  `copies` and `both_sides`. An agent sends only while it may change the project.
- A file that is there is written over; `"replace": false` refuses instead. An agent's or a script's `path` lies in the folder it may write to, and is
  not written over without `"replace": true` ([The gate](../agents/mcp.md#the-gate)).
- `labels` reads the rows of the label files; it writes no file.

## Lists

`importlist {"path": "C:/lists/motors.csv", "dry_run": true}` shows what a list would change; without `dry_run` it goes in. `kind` is `cables`,
`wires` or `wire_types` (with `"wire_type": "Panel A"`) for those lists. An agent gives the list as `text` (CSV), never a path. What each row and
column becomes is in [Importing a list](../design/lists.md).

## Reports

**Pages and lists**

- `newpage {"report": "Wire list"}` adds a page of a report: also `Parts list`, `Purchase list`, `Device list`, `Terminal list`, `I/O list`,
  `Connector plan`, `Cable schedule`, `Cable types`, `Wires between cabinets`, `Wire types` and `Fuses`. `newpage {"new_report": {…}}` makes one with a
  report of its own, with the choices of `report`.
- `openpage {"page": "<id>", "sheet": 2}`: 1 is the first sheet. The reply has `sheet` and `sheets`.
- `bom {}`, `bom {"group": "part"}`, `bom {"columns": ["supplier_part_no", "part_type", "rating.current"]}`, `bom {"path": "C:/tmp/bom.csv"}` (`.xlsx` for
  Excel), `wirelist {}`, `wiretypes {}` and `cablelist {}` read only. In `bom {}` the `entries` of a row name the `enclosure` or `panel_item` it comes
  from. `reports {}` shows the parts list.

**What a report lists:** `report {"report": "Wire list", …}`, or `"page"` in place of `report` for one page alone:

- `"where": {"location": "+CP1"}`, `"project"` or `"between_cabinets"`.
- `"filter": [{"field": "cross_section", "test": {"is": "0.75"}}]`. The tests are `is`, `is_not`, `contains`, `is_blank` and `is_not_blank`. A line with
  no `field` is of any column: `[{"test": {"contains": "W01"}}]`.
- `"sort": [{"field": "wire_number"}]`, up to three; `"descending": true` turns one round.
- `"group": {"field": "from_device"}`; `"new_sheet": true` starts each on a sheet of its own, and `"no_group": true` takes the headings off.
- `"columns": [{"field": "wire_number"}, {"field": "from", "heading": "Connect"}]`.
- `"roll_up": "2"`, `"form": "ruled"` or `"list"`, and `"release": true` to have a release write it.
- `"join": true` makes one line of the rows that say the same, with a `qty`; `false` gives each its row again.
- Without `report` it makes a new one: `{"name": "Loom 1", "copy": "Wire list"}`. `reportremove {"report": "Loom 1"}` removes it; one that comes with
  ECAD is then as it came. `wirelist {"report": "Loom 1"}` gives its rows, and with a `path` writes them.

The columns of each:

- **Parts list**, **Purchase list:** `item`, `tags`, `tag_runs` (`-X01…-X05`), `description`, `part_type`, `manufacturer`, `manufacturer_part_no`,
  `supplier`, `supplier_part_no`, `qty`, `order_qty`, `unit`, `pack_size`, `location`, `function`, `device_type`, `item_group`, `datasheet`, `link`,
  `consumable`, `stock_length`, `cut_lengths`, each rating (`rating_current`), and named user fields (`device.user_1`).
- **Cable schedule:** `tag`, `type`, `description`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `cores`, `used`, `spare`,
  `from`, `to`, `from_location`, `to_location`, `length`, `glands`, `shield`, `planned_from`, `planned_to`, `drawn` and `cable.user_1` to
  `cable.user_5`.
- **Cable types:** `type`, `description`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `used_length` and `cables`.
- **Connector plan:** `connector`, `pin`, `pin_description`, `potential`, `page`, and `socket_…` and `plug_…` with `location`, `cable`, `core`, `size`,
  `colour` and `wire_number`; `socket_from` and `plug_to`.
- **Device list:** `tag`, `description`, `device_type`, `function`, `location`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`,
  `parts`, `rating`, `heat_loss`, `size`, `mounting`, `in_parts_list`, `symbol`, `page`, `datasheet`, `link` and `device.user_1` to `device.user_5`, with
  the same for `connector` and `plc`.
- **Terminal list:** `strip`, `location`, `clamp1_…` and `clamp2_…` with `target`, `cable`, `core` and `wire`, `terminal`, `jumper_bars`, `bridges`,
  `potential`, `terminal_type`, `state`, `rating`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `page` and
  `terminal_block.user_1` to `terminal_block.user_5`.
- **I/O list:** `node`, `location`, `network`, `network_address`, `slot`, `slot_tag`, `plc_type`, `manufacturer`, `manufacturer_part_no`, `channel`,
  `address`, `output_address`, `plc_variable`, `description`, `signal`, `range`, `safe_state`, `safety`, `terminal`, `wire`, `goes_to`, `page`,
  `state`, `typed`, `drawn`, `channel_type`, `not_used` and `terminals_from`.
- **Wire types:** `wire_type`, `description`, `manufacturer`, `manufacturer_part_no`, `size`, `colour`, `wires`, `run_length` and `estimate`.
- **Fuses:** `item`, `fuse`, `description`, `device_type`, `rating`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no` and
  `location`.

**Parts**

- `partset {"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "supplier": "Example Supplies"}` changes only the fields given;
  `"qty": "2"` and `"unit": "m"` say how many, and `"remove": true` clears the part. `setprop` with the key `manufacturer` (and the others) sets one.
- `partline {"device": "<id>", "add": {"manufacturer_part_no": "AB-1NO", "description": "Aux block 1NO"}}`; `"set"` or `"remove"` with the line's number
  changes or removes one. Line `n` is the `n`th accessory, and line 0 the main part: removing one closes the gap.
- `"type"` in `add` or `set` is the part type (`contact_block`, `"custom:Brake"`, a saved one's name, null).
  `customtype {"device": "-K01", "line": 1, "save_as": "Brake"}` saves one.
- `partline {"device": "<id>", "line": 1, "main": true}` makes line 1 the main part. `{"line": 0, "repeats": "merge"}` makes the lines that repeat one
  part one line with their quantities added; `"remove"` keeps the first line's own.
- `partfield {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "field": "supplier_part_no", "value": "A-0110"}` sets a field wherever the
  part is used.
- `bomitem {"description": "Cable ties", "qty": 2, "supplier": "Example Supplies", "pack_size": 100}`; `bomitem {"item": "<id>", "delete": true}`.
- `"stock_length": 2` on `rail`, `trunking`, `partset`, `partline` and `bomitem`; null clears it. A part counted in pieces is refused one.
- `"on_bom"` on `partset`, `partline`, `bomitem`, `enclosure` and `rail`: `listed`, `consumables`, `left_out`, or null for what the thing is.

**What is bought**

- `bomsetup {"cables": "all", "wires": "in"}`, with `"level": "standard"` for the company's defaults; null clears one.
- `bought {"row": …, "by": "pack", "pack_size": "1, 5, 10"}` (`each`, `m`), and `bomorder {"row": …, "order": "packs of 5"}` (`packs of 1` is singly, `14`
  or `1 x 25 m reel` an order of your own, null as worked out). `row` is as `bom` gives it, or for `bought` a list.
- `bomgroup {"name": "DC"}`, then `bomplace {"row": …, "group": "DC"}` or `{"row": …, "item": 3}`; `"group": null` makes it wait again.
  `bomgroup {"group": "DC", "to": 1}` makes a group the first, `"name"` renames it and `"delete": true` takes it away.

**Fuses:** `setprop {"device": "-F01", "key": "serves", "value": "Panel lights"}` says what a fuse supplies; `serves.1` is the first output of a bank, and
`mark.1` its own designation (`F01`).

## Checks

- `checks {}` returns the rows, 200 at a time (`"limit"` up to 2000; `"after"` with the `next` of the last call);
  `checks {"kinds": ["open-end", "loose-wire"]}` only those. Its first page has `ignored` (with each reason) and `off` (the checks that are off). It works
  with an agent's writes off. The names are in [Every check](checks.md#every-check).
- Each row has a `finding`: `ignorecheck {"finding": <it>, "reason": "adapter fitted"}` ignores the row, `"back": true` puts it back.
- `checkrule {"check": "open-end", "on": "no"}` turns a check off for the project (`"yes"`, `"inherit"`; `"level": "standard"` for the company's).
  `checkrules {}` lists every check with its group, severity and which level decided; `"group": "Cables"` only that group's.
- `showonpage {"what": "potential", "potential": "24V"}`, `{"what": "open_ends"}`, `{"what": "symbols", "device": "-K01"}`, `{"what": "nothing"}`.
- `wiresettings {"neutral_earth_bond": "-X1:4"}` marks where neutral and earth are joined, and `""` clears it.

**Required fields**

- `fieldrule {"field": "part.supplier_part_no", "required": "yes", "name": "Article No"}` is the project's; `"level": "standard"` the company's.
  `"required": "inherit"` or `"name": ""` takes the level below's, and `"reset": true` removes the level's rule.
- `fieldrules {}` lists every field and which level said so. `applyfielddefaults {}` removes every rule of the project, `requirenofields {}` requires none.

## Simulation

- `simulate` runs a test without the window: its text is that of the **JSON** tab ([Its devices, its text and its file](simulation.md#its-devices-its-text-and-its-file)).
  What it takes is in the [command reference](../agents/commands.md).
- A test can say what comes in, and the page is then fed with that: `"setup": { "supply": "230 V 1~ 50 Hz" }`.

## Library

| Command | Does |
| --- | --- |
| `symbols {"query": "-Q"}` | Lists the symbols and devices a search finds |
| `symbolnew {name, key, graphics, points, slots?, defaults?}` | Saves version 1 of a project symbol. `from` copies a built-in one |
| `symboledit {definition, …, update: all \| selected \| none \| new, copies?}` | A new version, and the chosen placed copies updated |
| `symbolimpact {definition, …}` | Read only: every placed copy, what changes and whether it clashes |
| `symbolupdate {copies \| lineage, to?}` | Brings copies to the newest (or `to`) version; refused while one clashes |
| `symboldraws {copy, count?, contacts?, closed_in?}` | Changes what one placed symbol draws: how many, which contacts (`[1, 3]`), and for its device the positions contacts are closed in (`{"1": [0, 2]}`, counted from 0); refused while a wire is on a point that would go |
| `symboldelete {lineage}` | Deletes a project symbol with all its versions; refused, naming what uses it, while it is used |
| `libraryfiles {wait?}` | Read only: the library files of this computer, what each holds and offers, what is left out and what the project took |
| `libraryopen {file, wait?}` | Opens a library file (not for an agent); `wait` is how many seconds to wait until it is read |
| `libraryoffer {library, group, on}` | Offers a group of a library to pick from, or stops |
| `libraryremove {library}` | Takes a library off the list; its file stays |
| `librarystandard {library, preview?}` | Picks the project's standard from the libraries of this computer, in one step; with `preview` it only says what would change |
| `librarygroup {library, group, on, preview?}` | Lets a group of a layer of the standard count in the project, or not; `preview` as above |
| `partfind {query?, kind?, manufacturer?, device?, limit?}` | Read only: finds parts in the libraries, the best first; with `device`, those it can have. `kind` is a kind of device, `cable` or `wire` |
| `partshow {part, manufacturer?, library?}` | Read only: all that a library says of a part, or of a type of cable or wire: fields, symbol, terminals, what it comes with and what fits it |
| `partpick {devices \| cables \| wires, part, manufacturer?, library?, accessories?}` | Gives devices a part and the accessories named, or cables or wires a type of a library, in one step. What was typed on them stays. A cable that uses more cores than the type has is refused. The reply says what was not taken and which contacts are still to draw |
| `starterupdate {preview?, keys?}` | Lists the built-in symbols older than the library's and, without `preview`, updates them in one step |
| `makesymbol {handles? \| component, name, key, …, replace?}` | A symbol from plain lines, arcs and texts, or from a drawn device |

- Each of `points` is `{key, label?, at, wires?, polarity?, role?, earth?}`: `wires` is two when left out, `polarity` is `plus` or `minus`, `role` is `supply` or
  `output`, `earth` is whether it is protective earth (left out, a point with the key `PE` or `PE2` is).
- `defaults` are `prefix`, `description`, `rating`, `join` (`device` or `part`), `aliases`, `has_polarity` (`yes` or `no`) and `family`: `contacts`,
  `actuators`, `protection`, `supplies`, `sensors`, `signals`, `terminals`, `connectors`, `references`, `plc` or `other`. A copy of a built-in one takes
  its family unless it is given one.
- `place` with a project symbol's key places its newest version.
- `libraries {group?}` only reads: each library the project uses, with its version, its `layer` (1 is the project's standard, 2 what that stands on), how
  many things it `says` of each group and the groups that are `off`. With `group`, `values` has each thing that counts of it and the library it is `from`;
  without `from` the project says it itself. And under `things` each symbol, part, type of terminal, cable or wire, and changed ready-made report that came from one, with its `library`, its `key`
  there and whether it was `edited` in the project.

## Images and background drawings

- `images {}`, `addimage {"path": "logo.png"}`, `renameimage`, `replaceimage`, `removeimage`, `cleanupimages`.
- `placeimage {"image": "Logo", "at": [60, 40], "width": 40}` puts one on a page; `modifyplacedimage` and `deleteplacedimage` change and remove it.
  `deviceimages` links images to a device.
- `projectlogo {"image": "Logo"}` sets the project's logo, and `projectlogo {}` takes it away. `black` names the one for a print in Black, and
  `"layer": "standard"` sets the company's.
- `underlay {"path": "C:/Drawings/Machine.dxf"}` puts a background drawing on the page shown. `page` names another; `at` (where its bottom-left corner
  goes, in mm) and `scale` (`0.1` is 1:10) place it. An agent gives the DXF's text as `dxf`.
- `modifyunderlay {"page": "<id>", "at": [30, 60], "scale": 0.5}` moves it or draws it at another scale, `deleteunderlay {"page": "<id>"}` takes it off,
  and `underlayinfo {"page": "<id>"}` only reads.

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
| `text.tag.form` | Tag at a symbol | `tag`, `full` |
| `text.tag.show`, `text.description.show`, `text.reference.show`, `text.manufacturer_part_no.show`, `text.manufacturer.show` | Shown: the tag, the description, the place of the coil, the Manufacturer Part No, the manufacturer | `yes`, `no` |
| `text.user_1.show` to `text.user_5.show` | Shown: the user fields of the device, connector or PLC slot | `yes`, `no` |
| `text.place.side` | Place of the coil | `under` the description, or `across`, on the other side |
| `text.offset` | How far the texts stand off a symbol | a length, 0 to 50 mm |
| `text.line_pitch` | From one line to the next | in heights of the text |
| `symbol.coil.prefix` | The letter of a kind of device, here a coil | `Q` |
| `text.device_location.show`, `text.function.show` | Shown at a symbol: location, function | `differs`, `yes`, `no` |
| `tags.box_shows` | Location boxes show | `tag` |
| `bom.cables`, `bom.wires` | BOM setup | `premade`, `all`, `none`; `in`, `out` |
| `bom.saw_cut` | Lost at each saw cut | mm |
| `print.contact_table_rows` | Contacts listed | `used` |
| `print.contact_table_gap` | Contact table below its coil | mm |
| `print.contact_table_descriptions` | Descriptions in the contact table | `shown`, `hidden` |
| `print.language` | Drawing language | `english`, `german`, `french` |
| `print.date_format` | Dates print as | `iso`, `dmy`, `mdy` |
| `revisions.page.order` | Revisions page lists first | `newest`, `oldest` |
| `front.cover.structure_tags` | The cover shows: structure tags | `yes`, `no` |
| `front.cover.logo_side` | The logo on the cover | `left`, `right` |
| `front.cover.blocks` | The order of the cover's blocks: lines apart by `;`, blocks of one line by `,`, each with its share (1 to 9). Every block stands in it once, also one that is off | `notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1` |
| `print.draft`, `print.draft_text`, `print.date` | Watermark, its words, Print date | `yes`, `no`; a text |
| `print.sheets_per_file` | Sheets in one PDF | a number |
| `print.current_clouds` | Only this revision's clouds | `yes`, `no` |

## Make a device from a drawing, typed

A way to try the basics by typing. Type each line in the command window and press Enter or **Run**.

1. **Draw a rectangle:** `line 0,0 40,0 40,20 0,20 c`.
2. **Make it a device:** select the four lines with a box round them, then type `convertcomponent`. The reply is `Device <id> created from 4 objects.`
   Note the ID.
3. **Give it a connection point:** `addconnectionpoint {"handle":"<handle of the right-hand line>","at":[40,10]}`. Or type `addconnectionpoint` alone,
   then `40,10`, Enter, and Enter again to finish.
4. **Place a coil:** `place {"at":[100,0],"rotation":90}`. Its connection points land at 95,0 and 105,0.
5. **Wire them:** `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`.
6. **Move it:** select the rectangle with its connection point, then `move` and two points, 5 mm down. The wire's end follows to 40,5.
7. **Undo and redo:** `u` three times, then `redo` three times. The drawing steps back and forward exactly, with the same IDs. `undo {"mode":"mark"}`
   is refused as not supported.
8. **A second page:** `newpage {"title":"2"}`, then `wire {"points":[[0,0],[30,0]]}`. Its ends are free, so it is a line with no wire yet. Page 2
   still holds it after you go to page 1 and back.
9. **Close and reopen:** the drawing, the connections and the undo history are as they were. The first `u` asks, as the change is from before you opened the
   project; `u` again undoes it. `redo` then brings it back without asking.
10. **The ID is the same:** `setprop {"device":"<the ID you noted>","key":"tag","value":"-K1"}` is accepted.

## Single-line drawings

`singlelinesymbol`, `singlelinesupply`, `singlelineway`, `singlelinefeed` and `singlelinebusbar` draw on a [Single-line page](single-line.md).

```text
newpage {"title": "Single-line", "type": "singleline"}
singlelinebusbar {"from": [40, 220], "to": [300, 220], "name": "Main busbar", "supply": "400/230 V 3~ 50 Hz", "rated_current": "400 A"}
singlelinesupply {"at": [60, 250], "name": "Site supply"}
singlelinesymbol {"symbol": "slmcb", "at": [100, 180]}
singlelinesymbol {"symbol": "slmotor", "at": [100, 100], "device": "-M01"}
singlelinefeed {"from": [100, 220], "to": [100, 190], "conductors": "3+PE"}
singlelinefeed {"from": [100, 170], "to": [100, 110], "new_cable": {"cable_type": "H07RN-F 4G1.5", "length": 12}}
singlelineway {"at": [160, 170], "name": "Workshop", "power": "15 kW", "current": "32 A"}
singlelineway {"at": [220, 170], "spare": true}
setprop {"aids": ["<id>"], "key": "cable", "value": "-W01"}
refgoto {"source": "<representation id>"}
```

A symbol is a single-line one when `symbolnew` is given `"drawn_for": "single_line"`; it has a connection point wherever a feed
ends. `singlelinesymbol` answers with the places its feeds end on. `setprop` takes `cable` and `conductors` of a feed, `name`, `supply`
and `rated_current` of a busbar, `name` of a supply, and `name`, `power`, `rated_current` and `spare` of a way.
