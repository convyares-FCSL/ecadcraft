Historical record (2026-12-30). Not current; see [user/simulation.md](../../../user/simulation.md).

# The simulation joined with 0.3.3

1. The simulation, with its speed measurement, is joined with the release. Where both sides changed a thing, both stay: 0.3.3's lists, colours of up to three, ribbon, PLC menus and test pulses; the simulation's workspace, cards and potential kinds. Read each side's reason (`git log -p` of the file) before you settle a conflict. Never settle one by taking a whole file.
2. Then what no conflict shows: each place where 0.3.3 changed how something is done and the simulation's code still does it the old way (the shared table without `egui_extras`, its `Holds` order and right-click; the Checks column's one source; the colour picker; words in three languages; the guards in `tools/xtask`). Its lists look and behave as the others.
4. Demo: only what the merge needs. Its tidying is TOOL-56, not yours.
- Nothing new stored; the record version stays.
