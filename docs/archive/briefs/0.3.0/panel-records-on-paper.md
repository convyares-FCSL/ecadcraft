Historical record (2026-12-27). Not current; see [design/panel-items.md](../../../design/panel-items.md).

# The records of three panel rows on paper

Roadmap rows: PAN-40, PAN-6, PAN-10, PAN-24.

1. **PAN-40, code**: Show row on a fitted plate goes to its part in the Parts list. It holds for every kind of panel item that has a part, one way for all, no list of kinds that must be kept up by hand.
2. **On paper, no code**: docs/design/panel-items.md, in the manner of docs/design/panel-side-views.md, for these three rows together, because the 3D link stores and reads the same records and its author needs them before anything is built:
   - PAN-6: busbars and notes on a panel from a button; a busbar is ONE thing in the circuit, on the panel and in the BOM.
   - PAN-10: a device's real shape from typed sizes, and its pins in their printed order.
   - PAN-24: trunking has a type instead of a style, and an enclosure an IP rating and a description.
   For each row: what a person does, step by step; what is stored, field by field with its word, its kind and what is worked out instead; what is NOT stored twice; what the 3D link would read or write; what it does to the BOM, the drilling drawing, the depth view and the checks; how large it is; the calls you made. Store each thing once; no silent guess: the person chooses and the screen shows it, or picks Auto; blank data gives no result, never a nag; the types always offer Custom. Nothing for calculations. At most two pages.
   End it with the questions only the owner can answer (at most three, each with options, costs and your recommendation). Sketch the panel shapes as small SVGs if words do not do.
