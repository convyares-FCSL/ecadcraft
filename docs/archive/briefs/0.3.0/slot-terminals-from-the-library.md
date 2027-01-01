Historical record (2026-12-26). Not current; see [design/plc.md](../../../design/plc.md), [user/plc.md](../../../user/plc.md), [user/reports.md](../../../user/reports.md).

# A slot's terminals from its library entry, and the I/O test sheet

Roadmap rows: PLC-26, TOOL-2.

First, small, in PLC-26's commit: a node takes no part (`partset` and every other way in refuses it in words that say to set it on the slot).
PLC-26: a slot's terminals, commons and supply groups come from its library entry, not from the channel number.
 - The entry (a PLC type's row, by manufacturer part no) says for each channel its terminals with their printed names and roles (signal, supply out, common, shield), which common each channel is on, and each supply group with its
   terminals and channels. Data, typed; one checked reader; the part's data in the project once used, as other library data is (docs/design, "library"). It must fit what 0.4.0 imports from a makers' library: symbols and
   terminals are library data, never hardcoded.
 - No entry: a person can set the terminals on the slot (Properties, and paste a column); until then the counted pins of today stay and are shown as counted, not as the maker's. No nag.
 - Shown: on the slot as drawn, in the I/O list, on the PLC page and in the terminal's wiring, undrawn channels too. The volt drop return, supply and fuse checks that ask "which common" use it.
 - Ship no maker's data from memory: one made-up example in the tests (a safety input whose channels have two terminals each, as the row's example has, and two supply groups). Say so in the guide.
TOOL-2 (I/O test sheet): a report page kind: for each channel in address order its address, PLC variable, description, device, terminal, wire number, signal and safe state, with a box to tick and a place for initials and date; a signature block at the end;
 grouped by node and slot; spares left out by a choice. Prints and exports as other reports do. Analogue channels have room for 0 %, 50 % and 100 %.
