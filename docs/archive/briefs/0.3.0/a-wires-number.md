Historical record (2026-12-26). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md).

# A wire's number: move, scoot, above or inline, align

Roadmap rows: WIR-82, WIR-83, WIR-84, WIR-85, WIR-87.

Asked for by the owner after trying a build.

**WIR-82 Move.** The owner: "When you click wire tag and select move it does not allow you to select new position."

1. Reproduce it headless on the demo, both ways: right-click > Move text, and the number selected then M (or Modify > Move).
2. All three do the same thing: right-click > Move, select + M, and dragging the number. It follows the mouse along its wire (`Route::along`) and shows the number there while you move; a click or letting go sets it. The pointer need not be on the wire: the nearest place on it counts. Esc leaves it. One undo step. It stays on its own straight and stops at the corner: the owner said so.
3. A number shown on several legs or places: the one picked moves.
4. Right-click on a wire's number offers only what works on it. **Position** (the eight places round a symbol) is for a device's texts: gone from a wire's number, a cable's length and anything else it cannot place. Go through every slot of the wheel of a wire's number, one by one.

**WIR-83 Above or inline, for one.** "I also do not see swap inline."

- Right-click on a wire's number: **Inline** or **Above**, whichever it is not. Also on the ribbon in the Number group's list. Works on every selected number at once, one undo step.
- Stored on the line, empty when it follows the default. Order: its own, then its wire type's, then the project's setting. **As the setting** takes its own away. A new field in the file: allowed (no old files to keep). The inspector's Raw and Readable views show it, copy and merge keep it.
- The PDF, the DXF and the screen draw the same.

**WIR-84 Align.** "Select one and then align rest to it."

- Pick the number to line up with, then click the others or drag a box over them; each slides along its OWN wire until it stands level: the same height on wires that run up, the same distance across on wires that run across. With several selected already, it asks only for the one to line up with.
- A wire that does not reach that line stays as it was, and the message says how many. Wires running the other way are left out. Nothing moves onto another text: where it would, it still lines up (the owner asked for it), as the check for overlapping texts names it.
- One undo step. Places: the Draw ribbon's Wire order group or Number group's list (whichever has the wire tools; nothing on the ribbon may fold sooner), the right-click of a wire's number, and the search. It is the same tool as Align in a row or column in Modify where that can be: look there first.

Docs in the same commits (docs/user/wires.md, "Label form"). Rows marked `W` when built.

**WIR-85 Scoot, after WIR-82.** The owner: "scoot is move, it allows you to move a tag or device along existing wires. So you can move a device, wire number, etc up and down or left and right and it won't break any connection. Can't go around corners."

- One tool. Pick a thing that stands on wires, or start it from its right-click or with it selected; it follows the mouse along its wires only, on the grid; a click sets it, Esc leaves it. One undo step. It stays on for the next pick until Esc.
- What: a device's symbol, a terminal, a continuation arrow, a cable's mark, a wire's number (the same code as WIR-82's Move). A three-pole device slides along all its wires together. Its own tags and texts go with it.
- The wires on both sides lengthen and shorten; same connections, same nets, same wire numbers and wire order before and after: a test proves the nets and the connections are equal. No wire is broken, joined or bent.
- It stops before a corner of any of its wires, a junction, and the next symbol or connection point on them: never past, never on top. Show where it stops.
- Something with wires both ways (a device with wires leaving up AND sideways) cannot slide: say so in one sentence and name Grab.
- Several selected on the same wires slide together, and stop when the first one must.
- Numbers of the wires it slides between keep their place where the wire still reaches there, and otherwise go to the nearest place on it.
- `wires/grab.rs` has the following wires already: use it, do not write a second one.
- Ribbon: in Modify beside Move and Grab, nothing folding sooner; the right-click of a device, terminal, arrow, cable mark and wire number; the search ("scoot", "slide"); an agent's command too.

**WIR-87 Number wires on the ribbon** (after Multi-wire, before WIR-83). The owner: "Do we have an assign wire tag / update wire tag on the ribbon?" We do not.

- **Number wires**, a button on Draw > Schematic (Number group, before Copy number in what stays) and on Wiring > Wires. One press, no box: the picked wires if any are picked, else every wire of the project that has no number. The bottom bar says how many (`Numbered 14 wires. 3 fixed numbers kept.`). One undo step. Nothing to number: it says so.
- Its list: **This page only** · **Renumber all** (every automatic number again, in order; opens the box with the preview, as it changes numbers already on drawings) · **Edit number** (pick a wire, type; it becomes fixed) · **Fix** / **Free** (on the picked wires: keep the number as it is through a renumber, or let it go) · **Take numbers off** (picked, page or all; asks before it takes fixed ones).
- Right-click on a wire AND on its number: Edit number, Fix or Free (whichever it is not). Today "Fix number" is both; the words must say which.
- Draw's Renumber stays for devices and is named so (**Renumber devices**), in the list.
- `renumberwires` has the scopes: build on it. `numbering.wires.unnumbered` and `...clear` leave the search-only table, and the guard that let them stay there is closed.
- The word on screen stays **wire number** (docs/reference/glossary.md); the search also finds it by "wire tag", "assign", "update", "insert wire numbers".
- Nothing on the ribbon may fold sooner at 1920.

**Align (WIR-84), more from the owner, 26 December:** "Typically the align wire tag is important, as once you wire you then use align to align text." It is used AFTER wiring, on many at once: pick the tags (a window round them takes the tags of the wires it crosses, not the wires), Align, click the one the rest follow. Upright wires line up in height, level ones from left to right. A tag that cannot reach the line because its wire is too short stays, and the bottom bar says how many. The PLC card gives tags on a card's wires one row by a setting (PLC-43); a tag placed by Align counts as moved by hand and wins.
