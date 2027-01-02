Historical record (2026-12-27). Not current; see [user/terminal-strips.md](../../../user/terminal-strips.md), [user/cables.md](../../../user/cables.md), [design/nets.md](../../../design/nets.md).

# A wrong BOM and a wrong wiring list

Make each fault anew on the ecad-demo project or an empty one, with a failing test first.

1. **Wrong BOM.** `partfield` that sets a field on a terminal's part deletes the part lines the strip itself carries (an end plate, a bracket), and says nothing. The strip's
   lines read `[1]` before and `[]` after. Setting the field on the strip's own part keeps them. It is new since 0.2.7. Look for the same loss in every other place that writes a strip's
   or a device's parts (partset, partline, the Parts panel, import, 3D, copy, merge): what a command does not name stays as it was.
2. **Wrong wiring list.** Where several cables' screens join at the same shell or pin, the wire list pairs the ends in an order of its own, so a screen is listed to the wrong end: cable 1 is
   drawn A to B and cable 2 B to C, and the list gives cable 2's screen as C to a third place. The circuit is right; the list must give each screen, and each core, the two ends its own
   cable has, as drawn. Look at the cores and at the cable list, connector and terminal reports and the technician's sheets for the same thing: one place should say what a cable's core joins.
3. Small, only if quick: a slot's tag pattern takes a space (" Slot{slot_number:02}" loses it); `jumperbar`'s reply names the positions it left out as the strip hasn't got them.
Tests of the features touched only.
