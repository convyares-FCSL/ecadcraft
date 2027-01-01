Historical record (2026-12-29). Not current; see [user/cables.md](../../../user/cables.md).

# After a cable is drawn, the card asks

Roadmap rows: WIR-98.

The look was agreed with the owner first. The card is `crates/ecad-app/src/shell/tool_card.rs` with its sisters (`plc_card.rs`, the location card), which already have Enter and Cancel.

1. **The question.** When a cable has been drawn, the tool card asks: name (the next tag is in the box), type (the project's cable types, and a new one as the cable editor makes it), length, and a table of its cores: core, colour, and the wire or point each is joined to, in which a core can be given to another of the wires crossed. **Enter** takes it, **Cancel** (and Esc) takes the drawn cable away again; drawing and answers are one undo. The cable is on the page while it asks. What is wrong is said beside its box and the card stays open: a name already taken, a type with fewer cores than wires crossed.
2. **Don't ask again** on the card: from then on a cable is drawn as today, with the next tag. It is a setting of the user, in Settings where the other drawing habits are, and can be turned on again there.
3. **The line of a cable is dashed,** by a project setting (dashed from the start; solid is the other). On screen and in every output (print, PDF, DXF). In the cable view the trunk follows it, the cores stay solid. Look first whether the line look of DRW-15's kind or a style already holds a dash, and use that: no second way. A stored field is part of record version 17, which is open: the inspector's views renewed, no other version number.
- The commands stay complete without the card: an agent draws a cable with its name, type, length and cores in one call. If it cannot today, add what is missing.
- No silent guess: what ECAD chose (tag, cores in order) stands in the card to be seen and changed.
- Tests: on the demo project, a cable drawn over three wires, answered, cancelled, with the question off, and one undo.
