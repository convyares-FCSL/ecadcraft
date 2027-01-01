Historical record (2026-12-30). Not current; see [reference/benchmarks.md](../../../reference/benchmarks.md).

# What a frame of a trial costs on a big project

Nothing measures the simulation's speed. Add it to `ecad-bench` the way its other measurements are made (its tiers, its limits, its output), as one new subject:

1. On the large tier's project: the time to start a trial (reading the circuit), one 5 ms step at rest, one step after a button is pressed, and `Trial::advance` for one frame of 16 ms, each as median and worst.
2. The same with a relay that chatters (its own closed contact in its coil's circuit) on one page, and with twenty of them.
3. The same on the medium tier, so that growth can be seen.
If the tiers' projects have no working circuit (supply, breakers, relays with contacts), add what is needed in the bench's own maker, not in the examples; say how many devices, wires and nets the trial has.

- No limit is set and nothing in the simulation is changed: you only measure. If a profile shows plainly what the time goes to, say it in one line with file and line.
- Tests: the bench's own. fmt, clippy of `ecad-bench`, layers.
