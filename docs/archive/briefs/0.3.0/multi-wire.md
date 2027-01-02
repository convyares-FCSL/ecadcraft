Historical record (2026-12-26). Not current; see [user/wires.md](../../../user/wires.md).

# Multi-wire

Roadmap rows: WIR-86.

The owner asked for a tool that lays parallel lines with a number and a spacing that are easy to pick, and a switch for 90 degree turns: for three phases, one phase with neutral and earth, a PLC, or anything with a common spacing.

**The strip while the tool runs** (the prompt strip the Wire tool has; never a box in the way):

- **Wires**: 3P · 3P+N · 3P+N+PE · 1P+N · 1P+N+PE · DC (+ and -) · **Other**, which opens a number box (2 to 64). The owner named it Other: it is for PLC channels and anything else with a common spacing, so the word PLC is not on it. The named ones set the number AND each wire's potential in order, from the project's potentials; a project that has several of a kind asks once with the potentials as buttons. A number leaves the potentials to what the wires meet, as Wire does.
- **Spacing**: in the PROJECT'S length unit (`ProjectSettings::length_unit`: mm, or inches in a US project), typed and shown in it, in steps of the snap; the default comes with the project's standard: **10 mm for ISO**, kept as a setting of the standard (`setdefault`), so that US brings its own in inches later. The owner said yes to 10 mm. In the strip the spacing has 5, 10 and 20 to pick beside the box to type in; the box's arrows step by 2.5 mm, as the grid and the snap are multiples of it, and any other number typed is taken without a word. No standard sets the spacing: it is how it looks, and a PLC card's own spacing wins when the set starts or ends on it. The incoming set across the top of a page is the first use to get right: 3P+N+PE from an empty place, then three wires teed off it down to a breaker land on ITS poles (5 mm) with no step. It is used in an empty place; on a device or on wires the set takes THEIR spacing. After a change the last spacing used is offered. It depends on the units, as there will be US projects. Use the one place that turns a length into words and back (DRW-40's typed lengths); if it only knows mm, teach it the project's unit there. A test draws a set in an inch project. Changed while drawing, the preview follows.
- **Turn**: the switch for corners, F while drawing. One way the wires turn like lanes round a bend and never cross (the outside one stays outside); the other keeps the first wire on the same side (left, or top) after the turn, so they cross in the corner. Each corner may have its own.
- The last choices are remembered for the next time.

**Start**

- On a connection point: takes that point and the next ones of the same device in order, as many as Wires says, at THEIR spacing (a breaker's poles, a PLC card's channels, a strip's terminals). Fewer points than wires: the rest start free beside them, and the strip says so.
- On a wire: a T on it and on the next parallel ones in order (three phases tapped off a run).
- In an empty place: at the spacing set.

**Run**: square, all legs parallel at the spacing, the same clicks as Wire. How a new wire runs round things holds for the set as a whole; if it cannot, it runs straight as clicked and the preview shows it. Snap on the grid.

**End**

- On a point of a device: each wire lands on its own point in order. Another spacing at the end than at the start: the last leg of each goes to its own point, square, without crossing where that can be.
- In an empty place: open ends, all level. Double-click, Enter and Esc as in Wire.

**What comes of it**: ordinary wires. No new kind of object, nothing in the file. One undo step for the set. Numbers as drawing them one by one would give, first wire first. Labels line up with one another where there is room. **Add to cable** on the selection as today.
The sum of the work is one change: 16 wires must feel like one (time it on the large project; no check in the command).
Agents: one command, `multiwire`, with points, number or potentials, spacing and turn.
Ribbon: beside Wire in Draw > Schematic, in its list if there is no room; nothing may fold sooner at 1920. In the search: "multiple wires", "bus", "three phase", "parallel". Docs in the same commits (docs/user/wires.md).

PLC cards go to ONE grid (PLC-43): every terminal 20 mm from the next. Read the spacing from the points; write 20 nowhere.
