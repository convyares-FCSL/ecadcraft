Historical record (2026-12-29). Not current; see [user/properties.md](../../../user/properties.md), [user/drawing.md](../../../user/drawing.md).

# Symbol properties

Roadmap rows: SYM-30.

The look was agreed with the owner first. DEV-88's Device properties (`docs/user/devices.md`, `crates/ecad-app/src/inspector/`) is the model for how a card is laid out; reuse its parts, make no second kind of row, fold or table.

1. **One offset:** how far the texts stand off the symbol, typed, in the project's unit. A value for the project in Settings beside the other texts, and one symbol may have its own; the card shows where its value comes from, as the ticks do. It moves the whole block, in the direction the block stands (left, right, above, below); nothing else moves or drops.
2. **The texts, each with its tick:** tag, description, manufacturer, manufacturer part no, location, function, **the reference** (the red place), and **user fields 1 to 5** of the device (`docs/reference/fields.md` has their names; use the name the project gave a field). User fields are off from the start, in the smallest size, last in the block. An empty one prints nothing. The same ticks in Page properties and Settings, and in `showtext`.
3. **One table of the connection points, at the bottom, that folds:** each point once: its pin label with its tick and place, the wire, and what it goes to. A point with several neighbours is one row that names them all and none twice; a click on one goes there. The "Label A1 / A2" rows above and the old list of points go.
4. **Gone:** the symbol's own Description (it is the device's) with its field, command parameter and stored value, and the section **Line and colour**. No second way is left. If something reads the symbol's own description today (a plan, a list, a print) , give it the device's.
5. **Settings ▸ Text styles** shows raw values in its drop-downs ("yes", "tag", "differs"): give them words a person reads ("Shown", "Tag", "Only where it differs from the page"), in all three languages, by the way other settings name their choices.
6. **A red test to settle:** `reports::connector_plan::every_pin_is_listed…` looks for a label "-X20" in Properties; since DEV-88 the tag is a text box there. Confirm that this is the cause, then let the test look for the tag where it is now, as strict as before.

- Stores: the offset, the ticks of the reference and the user fields. The record version stays **17** (still open). Raw and Readable show them, with their test.
- A symbol whose texts were set before keeps them: only what is new starts at its standard. The approved printed look must not change.
- An edit costs what it reaches: a tick or an offset on one symbol redraws that symbol; the project's redraws the pages. A counted test, no clock.
