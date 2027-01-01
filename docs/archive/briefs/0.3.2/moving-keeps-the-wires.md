Historical record (2026-12-29). Not current; see [design/wires.md](../../../design/wires.md), [user/wires.md](../../../user/wires.md).

# Moving something never changes the wires

The guide promises it (`docs/user/wires.md`): Scoot changes "no connection, wire number or wire order", and "Moving a symbol keeps the order while its lines meet the others in the same places in the same order". Two cases break it, each on a new, empty project:

1. **A reference arrow slid along its wire.** Coils K91 [60,200], K92 [100,200], K93 [140,200]; three `continuation` "24V", rotation 180, at [60,250], [100,250], [140,250]; a wire straight down from each to its coil, [x,250]-[x,205]. `scoot {"representations": ["<first arrow>"], "by": -5}`. The wires were K91:A1-K92:A1 and K92:A1-K93:A1; they become K92-K93 and K93-K91.
2. **A symbol moved 5 mm.** `pbnc` S91 [45,225], `nc` S92 [95,215], `no` S93 [125,215]; wires [45,220]-[95,220], [95,220]-[125,220]. S91 grabbed 5 mm down: the same two wires, but the run now starts at S93.

**The likely cause, to be proved by tests:** `ecad-model/src/connectivity/wire_order.rs` and `wire_walk.rs` settle every tie by where things stand on the page (`place`, `point_order`, `joins_at`, `Walk::start`), highest first. A move that changes no meeting place still changes who wins the tie.

**What must hold:** an edit after which a net has the same points, and its lines meet in the same places in the same order (arrows of one name count as one meeting place), leaves its wires, their order, numbers and values as they were. That is true for every way of moving: scoot, grab, move, align, tidy, turning and mirroring a symbol, a page renumbered or put elsewhere in the book.

- Mend the rule in the one place that has it, not in each mover. A net really changed (a point, a line or a T added, removed or passed over) is worked out as now, and a tie there goes by position as now.
- Prefer keeping what is stored over a new tie rule that depends on history: say in the module's text and the guide exactly when the order is kept and when it is worked out again. **Automatic** still gives what the lines give.
- Cost: in proportion to the net touched, as now; `nets_walked` tests stay green with their numbers.
- Failing tests first, both cases, in ecad-engine or ecad-model through the commands, plus: the same net moved there and back gives the same wires; a random test of moves on a page of nets with ties (arrows, level ends, no source), a few seconds long.
