Historical record (2026-12-27). Not current; see [user/cables.md](../../../user/cables.md).

# A core's label on a line that goes on past a joint

Roadmap rows: WIR-92.

**The fault, seen on a drawn page:** cable 1's screen comes down to a shell pin; cable 2's screen leaves the same pin, and the lines meet at one joint above it (a T: down to the pin, left to
cable 1, right to cable 2). The wire list is right since your fix. The label on the LEFT line, however, says cable 2 as well: both sides of the joint print one and the same cable and core. The same at
the next device on: its incoming line says cable 3, not cable 2. Each side of a joint has to be named after the cable whose core runs THERE, on every page and beyond an arrow.

1. A failing test first, on a small project: three devices, three cables in a chain, their screens joined at each device's shell pin, one of the lines through a pair of arrows. Look at every label.
2. Find the one place that says which wire a run of a line belongs to at a label's place. Labels on screen, in print, in Properties for the picked line, hover, the cable's slash and views, "Go to", and the
   terminal and connector drawings use the same one. A run that several cores share (the short piece from the joint to the pin) has no one cable: say what it says now, and keep it from naming a wrong one.
3. Ordinary wires with a number are the same all over a net: nothing changes for them.
Format: nothing should change. The WIR-92 row and `docs/user/cables.md` in the same commit.
