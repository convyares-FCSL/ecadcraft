Historical record (2026-12-31). Not current; see [user/simulation.md](../../../user/simulation.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# What a press costs on a large project

Roadmap rows: SIM-22.

**Measured with nothing else running, medians in ms.** Before SIM-22 / with it:
| | medium: 1,960 devices, 7,017 wires | large: 9,640 devices, 34,777 wires |
| --- | --- | --- |
| a button pressed, the act | 2.1 / 1.8 | 22.7 / 20.0 |
| one relay chattering, a frame of 16 ms | 2.7 / 2.4 | 23.0 / 20.2 (65 % of real time) |
| twenty chattering, a frame | 5.6 / 4.9 | 22.1 / 19.0 (31 %) |
| start | 133 / 130 | 982 / 971 |
| at rest, a step | 0.27 / 0.27 | 1.8 / 1.8 |
SIM-22 says a move works out only the part of the circuit it changes, yet one press costs 11 times more for 5 times the size, and SIM-22 took only 12 % off. The owner: cost that grows with the size is accepted, faster than that never; an act should cost what it touches.

1. **Find where the time goes** before changing anything: time the parts of an act and of a step (solve, wrongs/tell, feed_supplies, what the trial does after a step). Is the made-up project itself the reason (everything on a few rails, so that one part is nearly all of it)?
2. **Then mend what is not needed for the change:** work over the whole project for one relay, lists made anew, searches in a list per item. The results stay the same to the last figure: `Run::whole` and the random trials hold them; add one that covers what you change. No answer kept that can go stale, no approximation, no thread.
3. If a large gain needs a different way of solving, it is proposed with what it gives and what it risks, and not built.
4. **The screen gives way when the circuit falls behind** (the owner's thought: 10 pictures a second is enough). Today a picture comes every 33 ms while something moves (`MOVING` in `ecad-app/src/simulation/mod.rs`), every 100 ms when only the clock does, and the circuit gets at most `SLICE` (10 ms) of each. Only while it can't keep up (`lag.rs` knows): 10 pictures a second and a larger slice, so that the circuit gets most of the time; back to normal when it keeps up, without flapping between the two. A press still shows within a tenth of a second. The circuit's own step stays 5 ms: contacts that race, chatter and test pulses need it. Measure what it gives on the large project; if it gives little, leave it out and say so.
Run: clippy, fmt, layers, tests of simulation whole, engine and app `test(simulation)`.
