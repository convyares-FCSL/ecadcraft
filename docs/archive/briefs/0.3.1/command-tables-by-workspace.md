Historical record (2026-12-29). Not current; see [developer/commands.md](../../../developer/commands.md), [developer/features.md](../../../developer/features.md).

# The command and ribbon tables, one file for each workspace

Roadmap rows: TOOL-36.

The one job: split the tables that list every command and every ribbon button into one file for each workspace. Nothing changes for the person using it.

- `ecad-app/src/commands/actions.rs` (2,058 lines, one `ACTIONS` table) and `ribbon.rs` (1,534): `commands/actions/<subject>.rs` and `commands/ribbon/<workspace>.rs`, with the types and helpers in `mod.rs`. Look at `run.rs`, `tools.rs` and `reach.rs` too, and split what almost every change touches.
- The tables stay plain data that the compiler checks. One list joins the parts; a test holds that no id stands twice and that ids, order, keys and labels are exactly what they were: write that test on the old code first, as a snapshot, and drop the snapshot itself at the end if a lasting rule says the same.
- A new workspace must need one new file and one line in each list. The simulation will be the first to do it.
- Move first, then build. No renames, no clean-up beyond the split. `docs/developer/commands.md` and `features.md` say where a new command goes.
