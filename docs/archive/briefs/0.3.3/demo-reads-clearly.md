Historical record (2026-12-30). Not current; see [user/quick-start.md](../../../user/quick-start.md).

# The demo reads clearly, and its pictures

Roadmap rows: TOOL-56.

The demo is what a new person opens first, and its pictures are the front page.

1. **TOOL-56** as its row says, on every page of `examples/demo/commands.jsonl`, looked at one by one, drawn and printed: no text over a symbol, a wire or another text; no contact table across a wire; the texts of two reference arrows apart. Known: page 3, the description of a contact of -K01 over -S02, and a wire through the tag of -S11; page 2, two contact tables across the motor's wires; pages 1 and 2, the texts of arrows 5 mm apart. The texts of a symbol stay in their fixed places: move symbols and wires, never a text by hand, and change no drawing code. Use the paper: pages 2 and 3 fill the left half of an A3 and leave the right empty; spread them as a good drafter would, wiring the same. What Checks says of texts over things should be nothing on the demo; say what is left.
   Generic parts and made-up tags only.
2. **Tests that name a place on the demo** follow it: they find a symbol by its tag, not by a coordinate, where that is little work. Never a check loosened. The simulation's tests in `examples/` and `tests/` pass as before.
3. **Two faults found on the way:** (a) `every_workspace_and_tab_in_german_and_french_leaves_no_english_words` finds "Consumables, +CP1" in German: the heading stands untranslated somewhere, though `printed.consumables_at` exists (`ecad-electrical/src/reports/parts_list.rs`). (b) the picture test `simulation::pictures::child_takes_the_pictures_of_the_graph` stops after its second picture: the test or the app, find which.

4. **README pictures:** taken again, with the simulation running on the control page as one more, and one sentence on what is built with the link to its guide.
