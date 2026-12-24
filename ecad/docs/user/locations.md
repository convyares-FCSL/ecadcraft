# Locations and functions

A device's **location** (`+CP1`, `+FIELD`) says where it physically is; its **function** (`=F1`,
`=PUMPS`) says what it is for. These are the IEC 81346 `+` and `=` aspects. Both are stored on the device
and set by you. Boxes, pages and the project only **propose** a value; they never change a device by
themselves.

Words used here are in the [glossary](../reference/glossary.md).

## Set a device's location and function

Select a device. In the inspector's Device tab, type in **Location** (`+CP1`) or **Function** (`=F1`).
A new code is added to the project's list in the same step (`New location +CP1 added to the project's
list.`); one undo removes both. The chevron at the box's right opens the project's list: type in its search to narrow it, and click a code to set it. The same list is on a page's and a box's Location and Function. A device with none shows `?`. When the selected symbol sits inside a box,
or on a page with a location, the empty row offers **Use +CP1**.

Parts of a device may have their own location:

- a connector: **Location (socket)** and **Location (plug)**, so each half's BOM row is at its own
  location;
- a device with terminal symbols that are not a strip: **Terminals in**.

An unset part shows the device's value faint, `+CP1 (device)`.

## How a tag shows it

A symbol shows the device's function and location in front of its tag where they differ from the place
the symbol is drawn: a contact of `-K01` (`=F1+CP1`) drawn on a page whose function is `=F2` and location
`+CP2` reads `=F1+CP1-K01`. Where they match, the tag alone shows.

## The project's list

**Devices ▸ Structure** shows the two lists side by side, **Locations** and **Functions**: each entry's
code, description, how many devices have it, how many pages are in it, and what uses it; a location also
shows its enclosure and its layout page. A page is counted in the entry it names, else in the one it takes:
a panel layout page its enclosure's location, any other page the project's default; a page that shows a device with the
entry is counted in it too (once). `Default` marks the project's default, which is set in Settings ▸ Project info.
The ribbon acts on the list you last clicked in.

- **Location** and **Function** (ribbon ▸ Add) open a line over that list: type the code and press Enter.
- Click a code and type a new one (`+CP1` → `+CP10`): every tag, box label and BOM row follows at once.
  A description is typed the same way.
- **Merge into** opens a line to type the code of the entry to merge the picked one into (it moves every
  user, then removes the entry).
- What uses an entry is counted beside it: devices, boxes, pages and items of the BOM (parts bought with no device).
- **Remove** removes the picked entry, only when nothing uses it; **Remove unused** removes every entry
  of that list nothing uses, in one step.
- A location with an enclosure (see [Panel layout](panel-layout.md)) is in use: it is not removed, and it is not
  merged into another location (merge the other way, or delete the enclosure first).
- **Properties** shows the picked entry: its code and description, a location's enclosure, and the devices
  that have it.
- Each list has its own search (**Find a location**, **Find a function**): it keeps the entries whose code or
  description holds what you type.
- Right-click an entry for **Make default** (the project's default), **Merge into…**, **Show devices** (Devices,
  searched for that code: a whole `+CP1` or `=F1` in the Devices search finds the devices that have it) and
  **Remove** (greyed, with why, while it is used).

The lists are flat: a location inside another is not kept.

## Location boxes and function boxes

A location box is an outline labelled `+…` on a page, and a function box one labelled `=…`; a box may carry both.
Both are drawn in the box's location style: by default a fine dash-dot (a 1.2 mm dash, then a dot, 2 mm in all), which
reads as dash-dot even round a small assembly box on the printed page. The style's line type can be dashdot, dashed (a
fine 2 mm dash) or continuous (Settings ▸ Standards ▸ Location boxes, or `setstyle {"catalogue": "location", "id": "box",
"fields": {"line_type": "dashed"}}`); wire types draw the same patterns. Boxes are drawing aids, not devices. Where boxes
nest, the innermost wins.

A box's label gives each code with its list entry's description after it (`+CP1 - Control panel`), inside the
box's top-left corner. It can sit inside any side or corner of the box instead, and be turned to read upwards: an
assembly box's label usually runs up its right edge. Typed:
`textplace {"representation":"<box>","kind":"box_label","anchor":"e","rotation":90}`; `"reset":true` puts it back in
the corner (with `"rotation":0`, upright).

Draw one from the **Location** group in the tool strip: **Location box** or **Function box**. Type the
code (Enter takes the one shown), then click one corner and click the other: the box is drawn by two clicks,
not by dragging. A code not in the list yet joins it. At the first prompt, `P` switches to a polyline outline (click the points,
then `C` to close) and `S` takes an existing closed polyline. A box smaller than 10 × 10 mm is refused
and the prompt stays open.

Selecting a box's outline or label shows its section in the inspector: **Function**, **Location**,
**Panel temperature (°C)** (used by the [rating checks](circuits.md)), **Style**, **Vertices** and
**Devices inside**. An unset panel temperature or style shows the project's, faint. Box styles are in
Settings ▸ Standards ▸ **Location boxes**.

## Proposals and the conflict list

A box, a page or the project proposes its location (or function) where you place or move a symbol:

- A device with no value takes the proposal at once. Undo removes the symbol and the value together.
- A device that already has another value is never changed silently. It is listed under the intent line
  (`-K05  +CP2 → +CP1`) with **Move all**, **Leave all** and a **Move** per row; its symbols are ringed.
  For a connector half the row also offers **Half**, which sets only that half. Leave is the default:
  Esc, or any other edit, leaves them.
- Drawing a box round existing devices, or typing a new code in a box's Location row, proposes the same
  way.
- A page's own location or function (its page properties) proposes itself for the unset devices on that
  page outside every box.

A value you type is **fixed**; a value taken from a proposal is not. When a box's value changes later,
only devices that took it from a proposal are offered the new one.

## Checks

| Check | Means |
| --- | --- |
| Location used by none of its symbols | `-K01 is +CP2, but none of its symbols is in +CP2`; offers **Use it** when they share one. A footprint on +CP2's panel layout page is in +CP2 |
| Function used by none of its symbols | The same for a function |
| Symbol tied to multiple locations (or functions) | Error: one symbol sits where two values apply |
| Function or location no longer in the list | A device, a box, a page, a cable's end, an enclosure, a loose part or the project names an entry the list no longer has |
| Devices without a location / without a function | Counts |
| Location box outline crosses itself | The outline is not a simple shape |
| Location boxes overlap without nesting | Two boxes overlap partly |

## Command window

```
setlocation {"device": "<device id>", "value": "+CP1"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
setfunction {"device": "<device id>", "value": "=F1"}
locationbox {"location": "+JB2", "corners": [[110, 60], [150, 90]]}
functionbox {"function": "=F1", "points": [[x, y], ...]}
setprop {"aids": ["<aid>"], "key": "location", "value": "+CP2"}
setprop {"aids": ["<aid>"], "key": "panel_temperature", "value": "45"}
pageprops {"location": "+FIELD"}
conflicts {}
conflicts {"answer": "move"}
designations {}
designationedit {"aspect": "location", "code": "+CP1", "to": "+CP10"}
```

`locationbox` and `functionbox` also take `item` (a closed polyline to take the outline from), `page` and
`proposal` (`propose`, the default, `move` or `keep`). `place`, `pageprops` and `projectprops` take
`location` and `function` too. JSON calls never prompt: `conflicts {}` lists what waits.

## Limits

- **Function and location box** and **Device or PLC outline** are greyed in the Location group: not
  available yet.
- **Show devices** in a list entry's menu is not available yet.
