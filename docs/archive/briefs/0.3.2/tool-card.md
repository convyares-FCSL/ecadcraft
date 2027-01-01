Historical record (2026-12-29). Not current; see [design/ui.md](../../../design/ui.md), [user/drawing.md](../../../user/drawing.md).

# One card for every tool that asks something

Roadmap rows: DRW-48.

- The look was agreed with the owner first.
- One card, made once: its head with the tool's name, lines of settings, and Enter and Cancel where there is something to confirm. It opens top left beside the left panels, clear of the ribbon, or top middle, top right or floating as chosen from its own menu, and stays as chosen, for each user. It can be made larger, and never leaves the window (1366 x 768 too). It moves when the panels at its side open, close or change width.
- It never takes the keyboard from the page unless the person clicks into a field; Enter and Esc do in it what they do on the page.
- Every tool of Draw that asks something now goes through it: the symbol picker, and what other tools ask at the prompt or in boxes of their own. Move the picker and those that need no new design, with what they ask today unchanged. What each card then holds is the work of the later rows (DRW-49, UI-60, TER-50, PLC-49, WIR-96, WIR-98, DRW-50, DRW-52): build nothing of those, but shape the card so that each is a list of lines given to it.
- What the card replaces goes in the same commit.
- `docs/design/ui.md` says in ten lines how a tool uses the card.
- A small one from the ribbon: in French the words "Espace de travail" run past the Workspace button. Make them fit.
