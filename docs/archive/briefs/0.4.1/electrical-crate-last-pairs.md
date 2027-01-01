Historical record (2027-01-01). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md), [developer/guards.md](../../../developer/guards.md).

# The last 11 uses against the order

Roadmap rows: TOOL-67.

1. **Knot 3:** `reports/kept/{mod,report}.rs` -> `pages/generated.rs`, `terminal_strips/pages.rs`. The report models hold rows (Lists); the laid out sheets are kept by the Book, in a model of its own that is handed to the page functions beside the rows. No wrapper or trait that only passes through. First a test that holds what is kept and what is laid out again after an edit; then the change; same answers after. What makes an edit quick stays kept and is made anew for changed rows only.
2. **The 3D link, 7 pairs:** `panel/from_3d/step.rs` plans an edit, so most of it is Commands; what reads the 3D file and what compares stays Panel. `rows.rs`: its rows belong with the checks. `panel/mod.rs` -> `same_front`: down to the front's own file.
3. **`wires/label_places.rs` -> `pages/printed_texts.rs`** (`but_wire_labels`): taken apart; the wire's labels are On the sheet and know nothing of printing.
4. Small things left by the groups: `ReportModels::build_with` has a parameter for the look that nothing reads (about 50 callers): out. `definition_for` from `terminal_strips/definition.rs` to the symbols' Library files; `jumper_bars.rs` to On the sheet with `level_ticks`; `plural` from `numbering/words.rs` to `phrases.rs`. Each only if it makes no new pair.
5. At the end the list is empty: take `allowed.rs` and what reads it out of the check, so that a use of a later part is simply refused. In the crate's README the paragraph "What is still in the way" becomes one or two lines on how the check holds it. Bring `electrical-modules.md` to what is true now (the plan's steps become a short "How it came to be", or go) and tick TOOL-67.
Moves and the taking apart only: nothing else changed on the way, no test's expectation changed.
