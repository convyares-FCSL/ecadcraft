## Panels

- What is selected is four panels on the right, open, top to bottom: Page (the open page), Device (true of every symbol of it), Symbol (this one drawing) and Checks; each has its own header, pin and fold, drags to either side, and says so in one line when nothing is selected for it.
- Each text's position is one box that names where it is now, also right after a drag, with a list of the places to put it.
- Connections are the symbol's: each connection point drawn on it, its wire and what else is on that wire; Device says how many are wired.
- The Checks panel lists the checks about what is selected, grouped Page, Device and Symbol, each once; the project's checks are Release ▸ Checks, opened from the bottom bar's counter, with grouping, severity chips, a kind filter and search.
- Auto-collapse (on by default, Settings ▸ Appearance): opening a panel folds the other panels in the same column, wherever you put them, and opening a section folds the other sections; a pin keeps one open.
- The panels follow a change of language at once.
- **View ▸ Panels** lists all eight panels with a tick each: untick one and it is gone from the screen, tick it and it is back as it was. A panel's "…" menu has **Turn off**.
- `]` folds the panels that stand on the right and `[` those on the left, whichever you have dragged there; pressed again, each opens the ones that were open.
- On a panel layout page a device, a rail, a trunking run or a cut-out is one thing: a click anywhere inside its outline takes all of it, and a second click on its tag takes the tag. **Delete** takes a tag off.
- **M** or Move in the ribbon moves a device. The distance is typed in millimetres of the panel (`3`, Tab, `0`, Enter). An edit that does nothing there says why.
- The outline shown during a move stands where the device will land: on its rail. The tip of a device names it, without its internal id.
- ECAD closed while minimised opens again at the size and place it had, and one closed while maximised on the screen it was on.
- **Symbol library** (left column): every symbol grouped by type with counts, a search, Built-in and Project chips (the project's own symbols, under their type or Other), and tiles two to a row; a click or Enter starts placing the symbol. The Place picker stays as it was.
- Nine panels, each with one name everywhere: Page browser, Device browser, Symbol library, History, Page properties, Device properties, Symbol properties, Check and Agent. **View ▸ Panels** ticks each and puts it **Left** or **Right**, and Agent no longer takes the place of the device's properties. **F8** opens the checks from any tab.

## Drawing as the pack does

- A tag can be turned to read upwards beside its symbol (`textplace` with `rotation: 90`), taking its description and part number with it; a symbol's text slot drawn at 90° now reads upwards on the page.
- A location box's label gives its location's description (`+CP1 - Control panel`) and can sit inside any side or corner of the box, turned to run up an edge.
- A jumper bar is drawn at its terminals: each draws a short dashed piece toward the positions the bar joins it to, so neighbours on a row join into one line through their centres, whatever level each is on and whether a bar joins them across positions or between the levels of one position, and a terminal whose neighbour is drawn elsewhere shows a stub; position labels on such a row sit below right. Location and assembly boxes are drawn in a fine dash-dot by default, as packs draw them, and dashed or dash-dot wire types print in the same fine patterns. A jumper bar can be hidden (Hide in the Jumper tool): it still joins its nets and is still bought. A terminal level shows no level ticks, and a PE level no earth mark, while its label names the level; they come back only where its labels are hidden. A contact table prints its device's tag above it as its title; a table can hide it.
- The Panels list's heat column reads **Heat load (%)**: the enclosure's heat loss against its capacity.
- **Comb busbar** (Layout ▸ Mount) lays a comb busbar across the breakers on a rail, by clicks: from end to end of its runs, or between two devices you
  pick. It is the same device as in the circuit, so it has one tag, one size and one part, and one row on the BOM.
- **Note** (Layout ▸ Annotate) puts a note on a rail, trunking run, cut-out, fitted plate or comb busbar: click it and type.
- An enclosure has an **IP rating**, on the BOM and in the Panels list, and its location's **Description** can be typed in its Properties.
- Checks says when one comb busbar joins devices on two rails, as the BOM counts the piece on its own rail only. See [Comb busbar on two rails, counted on one](../checks/panel.md#comb-busbar-on-two-rails-counted-on-one).
