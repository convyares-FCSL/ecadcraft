Historical record (2026-12-31). Not current; see [user/simulation.md](../../../user/simulation.md).

# How finely the circuit is worked out, as a setting

Roadmap rows: SIM-29.

The owner asked for a setting of the simulation's step, for a slow computer. Keep it small: the simulation is a workspace, not a suite.

1. **Settings (the app's own, for this computer, not the project's): "Calculation step"**: 5 ms (default), 10 ms, 20 ms, 50 ms, a pick of four. It stands where the other settings of the simulation are in Settings; if there is no such place, on the page nearest to it, by the rules for settings pages (named tabs, each thing once). Under it one line: "A longer step is lighter on a slow computer, and shows less of what happens between: relays that race or chatter, short pulses." Findable by "simulation speed", "slow". Not to be mixed up with **Speed** (x0.1 to x10) and **Step** (20 ms a press), which stay.
2. **Only the trial on screen follows it.** Tests (`script`, `batch`), an agent's `simulate` and anything that gives a verdict stay at 5 ms, so a test says the same on every computer. The step is handed to `Run` by the caller; `Run`'s own default stays 5. No figure is read from settings inside `ecad-simulation`.
3. A trial at another step than 5 says so where the speed is said beside its time ("steps of 20 ms"), so nobody takes it for the full detail. A change counts from the next step on; nothing begins anew.
4. At 50 ms nothing may come out wrong, only coarser: a coil pulls in at the first step at or after its time; a start button held as briefly as a click holds it (`PRESS_MS` 60) still works its relay; a timer is late by less than one step. Test these at each of the four steps, on the demo's motor starter with its hold contact.
5. Beside `STEP_MS` in `ecad-simulation/src/run.rs` say why 5: half of the shortest time that a device here has (a relay lets go in 10 ms) and half of a PLC's usual cycle.
6. Guide (`docs/user/simulation.md`, "When the computer can't keep up"), What's new, en/de/fr, the settings file's round trip.
