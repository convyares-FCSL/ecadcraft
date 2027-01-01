Historical record (2026-12-31). Not current; see [user/simulation.md](../../../user/simulation.md).

# 0.4.0 brought together with 0.3.4, and a selector with a spring

Roadmap rows: SIM-25.

**Part 1, the join.** Merge the local branch `release/0.3.4`.

1. Conflicts seen: ecad-app `plc/list.rs`, `shell/help.rs`, `shell/home.rs`, `shell/pick.rs`, `shell/whats_new.rs`, ecad-widgets `control.rs`, `docs/roadmap.md`, `docs/user/plc.md`. Read what each side meant (`git log -p` of the file on each side) before settling; keep both meanings. For the roadmap take 0.3.4's text and carry over 0.4.0's marks and "Today" cells for the SIM, PLC, TOOL-64, PAN rows that its branch built (mark `W` on each that is built).
2. What git can't see: 0.3.4 is record version 19; own fields go through one table (`objects/user_table.rs`, guard G15); `ecad-electrical` files need a layer in `tools/xtask/src/electrical_layers.rs` PLACES and may not use a later layer (its list of allowed pairs only gets shorter, except for pairs 0.4.0 brings: report those); numbered pagers, not long scrolls; nothing that can only be typed (guides hold no typed commands: they go in `docs/user/scripts.md`, and `TYPED` in `shell/help/links.rs` should end empty: plc, panel-3d and simulation are the last three); What's new lines in loose files. Then `cargo xtask demo samples/demo.ecadproj --force` if the demo differs.

**Part 2, SIM-25, a selector with a spring** (its roadmap row says what). How a position's spring is stored, shown, set and simulated is written down and read by the overseer before anything is built. It is record version 20, which is kept for it; no older file needs to open.
