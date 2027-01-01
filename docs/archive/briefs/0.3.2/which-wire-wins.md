Historical record (2026-12-29). Not current; see [design/wires.md](../../../design/wires.md), [user/wires.md](../../../user/wires.md).

# Which wire wins, and PEN as a kind of its own

Roadmap rows: WIR-106.

Do these, each its own commit that builds and passes:

1. **A PEN is a kind of its own.** Today `is_pen` works it out from an earth that follows the incoming supply, so a tick on a PE makes it carry load current. We never infer what a thing is: add the kind PEN (shown "PEN (earth and neutral)"), chosen by the person, filled in from the name `PEN` when a potential is made as the others are. An earth given "follows the incoming supply" is refused with a reason, as before part a. The tests changed for that go back.
2. **Part b**: by hand, then potential, then blank; past a breaker, fuse or contact the potential that feeds it ("from L1, which feeds it"), two: blank; the look: potential's over the wire type's over the project's. Every reader moved: wire list, labels, BOM, amps, volt drop, checks. The old fields and the 12 built-in types go, no second way left, no code for older files. The demo and the start project look as they do today: compare printed pages before and after, picture by picture.
3. Answer 8: 24 V behind a safety relay (volts, no "fed by", something drawn leads to it) is no source, the same rule in the load list and in Checks, with a test.

- The record version stays 17.
- An edit costs what it reaches: a changed potential redraws and recounts its own wires only. A counting test on a small project.
- Speed of a wire edit must not get worse: no walk of the whole project per edit.
