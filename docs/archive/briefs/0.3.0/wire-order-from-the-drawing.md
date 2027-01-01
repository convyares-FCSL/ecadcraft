Historical record (2026-12-26). Not current; see [design/wires.md](../../../design/wires.md), [design/nets.md](../../../design/nets.md), [user/wires.md](../../../user/wires.md).

# The same lines give the same wires

Roadmap rows: WIR-73, WIR-75, WIR-76.

WIR-73, now: the same lines give the same wires, whatever order they are drawn in. Core: ecad-model/src/connectivity/wire_order.rs (its module text says today's rule: each new point joins from where its route
 lands, the nearer end, then the far end, and a full point takes it anyway).
 Shown by: coils -K1 to -K4 at [100,140] [130,140] [160,140] [190,140]; potentialline 24V [60,200] to [160,200]; wires [[100,200],[100,145]]; [[160,200],[160,145]]; [[190,145],[190,180],[160,180]];
 [[130,200],[130,145]]. K2's wire drawn last: K1>K3, K2>K3, K3>K4 and "-K03:A1 takes 2 conductors; 3 are connected". Drawn second: K1>K3, K1>K2, K3>K4 and no error.
 - The order follows from the drawing as it stands: along the lines, as an electrician would daisy-chain it, no point over what it takes where another way round exists.
 - n log n or better for a net; nothing with the square. Only nets whose points or lines changed are worked out again.
 - A net already wired keeps wire identities (number, length, type, a person's fields) wherever a wire still joins the same two points.
 - Moving a symbol without changing what is joined must not rewire the panel by itself unless the lines' own order changed.
 - Leave room for WIR-75: a net whose order a person chose keeps it. Don't build that.
 - The over-count message names the wires on the terminal.
 Test: the lines above in every order of drawing give one result; the same with a potential line and with a plain line and T's.
WIR-75 and WIR-76 (the owner: dots, as a project setting, with ribbon buttons to turn a T, to change dot and angle, and to show or hide the wire order):
 - Three ribbon buttons beside the wire tools: **Wire order** (show or hide, on the pages, a view setting, never printed unless on), **Turn** (click a T: the next of its possible ways), **Dot / Angle**.
 - Properties of a net lists the run; drag or the arrow keys reorder; **Automatic** clears the choice. The chosen order is stored on the net, merges, undoes in one step, and an agent can read and set it.
 - Dot: the dot alone. Angle: the line itself turns at the T with a slant and no dot. Print and DXF as on screen. New projects: dots. It replaces `wiring.tee_direction`.

## After the order itself was built
1. WIR-73 follow-up: the walk starts at the net's source where it has one: a power supply's or transformer's output, the load side of a protective device or a contact's fed side, the incoming terminal of the project's supply. Use what
   finds a source today (circuits/trace, wires/incoming): no second way, and no reading of the whole project per edit. None, or several: the rule as it is. So a run reads from the source outwards, and a T near one end no longer
   turns it round. The net reads and the WIR-72 count test stay as they are.
2. WIR-75, 3. WIR-76 as above. `order_fixed` / `chosen_order` exist and are untested: test them here.
If 1 can't be had without a slower edit, it is left out.
