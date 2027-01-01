Historical record (2026-12-26). Not current; see [user/workspace.md](../../../user/workspace.md), [design/ui.md](../../../design/ui.md).

# The side panels on and off

Roadmap rows: UI-24.

UI-24, the owner's: View ▸ **Panels** is one button that opens a list of all eight side panels with a tick each, in the order they stand on screen, left ones first; under a line, **Show all**. It stays open while ticking. It takes the place of the View buttons Browser, Devices, Symbol library,
 History and Properties. Off = the panel is gone from the screen, header too, and its room with it; on = back in the place, side and state it had. A panel's own "..." menu has **Turn off**, with where to turn it on again said in its tooltip.
 - All on to start with. Kept with the other panel state, for each person, not in the project.
 - Something that needs a panel that is off turns it on: a click that asks for it by name (the checks counter, "Properties" on a symbol, a search result that opens History). Selecting something on a page never does.
 - `]` and `[`, the owner's: `]` takes the panels that STAND on the right, `[` those on the left, whichever have been dragged there and in any order. Today `]` is hardcoded to Page, Device, Symbol and Checks (`toggle_selection_cards`, `Card::SELECTION`, inspector/mod.rs): mend that.
   Pressed while any on that side is open: all of that side fold. Pressed again: the ones that were open come back, not all of them. A panel floating over the page belongs to neither side; one that is off stays off. Pins and auto-collapse as before.

Controls that will not be built were taken out in the same work, with their words.
