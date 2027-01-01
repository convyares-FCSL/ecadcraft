Historical record (2026-12-27). Not current; see [design/panel-side-views.md](../../../design/panel-side-views.md), [user/panel-layout.md](../../../user/panel-layout.md).

# Fitted plates

Roadmap rows: PAN-33.

The design is docs/design/panel-side-views.md ("By hand, with no 3D", "What each thing is").

- A **fitted plate** (gland plate, connector plate, side mounting plate) is one kind of panel item: its use, its size, its place on a face, and a part, so it is on the BOM and in the purchase list like a loose item of the panel. It is drawn on its view and in the view of the other side as a hole is; its opening in the wall is an ordinary cut-out.
- What stands on it (a rail, a trunking run, a cut-out, a device) names it, and moves with it, in one undo step. A device on a rail names the rail alone. How a thing comes to be on a plate: the person puts it there and the screen says so ("on gland plate 1"), with a choice in Properties; never worked out in silence from a position. Placing onto a plate by a click there is a choice made, and the status line says it.
- Deleting a plate with things on it asks nothing and loses nothing: they stay on the wall where they were, and the message says so. Copy and Array on a panel take a plate with its cut-outs.
- Placed from the Layout ribbon beside Cut-out, by command and by an agent.
- The drilling drawing (PAN-2) of a view: a plate with cut-outs on it can be dimensioned by itself, from its own corner, since it is drilled on the bench and not on the cabinet.
- The 3D files keep their words; an export that meets a fitted plate says it is not taken yet.
