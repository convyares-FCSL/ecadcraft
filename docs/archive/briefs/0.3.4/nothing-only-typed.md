Historical record (2026-12-31). Not current; see [user/reports.md](../../../user/reports.md), [user/workspace.md](../../../user/workspace.md).

# Nothing only typed, and the old Reports window

Roadmap rows: UI-80, REP-43.

1. **REP-43 first.** `crates/ecad-app/src/reports/panel.rs` is a window that only the typed command `reports {}` opens. List what it shows and does, and where the same is in the workspaces (docs/user/reports.md, "Where the lists are"). What only it has goes to that list's own place (known: **Include not-drawn cables**, to Wiring ▸ Cables). Then the window goes, with its state, words, tests of the window itself and the sentence in cables.md. Parts other screens use (`PrintBook`, `ScopeKind`, the check column's jump) stay or move to where they are used. No list loses a column, an action or a figure.
2. **UI-80.** Each by the simplest control, in the place an engineer looks, with the command that is there; store nothing new:
   - what a fuse supplies (`serves`, `serves.1` for the outputs of a bank): in the fuse's Properties, beside its rating;
   - the wire sizes a ferrule takes: in the wire type's table of sizes, where the ferrule's part is typed;
   - a device and its auxiliary block (`linkdevices`): on the device's Properties, or the menu of two chosen devices;
   - a panel page of chosen rails or areas (`newpage` with `rails`, `areas`): **New page** in Panel, with a tick for each.
3. Two leftovers: the first built-in frame is named "Schematic sheet" in Library ▸ Title blocks and the page's properties, but "A3, 8 × 6" in Settings ▸ Sheets: one name everywhere, from one place. The paper-size picker in `title_blocks/frame_popover.rs` stands a second time: use the one of `settings/sheet_edit.rs`.
A test through the screen for each. Guides and What's new with the code. Run: tests of reports, lists, inspector, wiring, panel, title blocks, settings sheets, languages, help; clippy, layers.
