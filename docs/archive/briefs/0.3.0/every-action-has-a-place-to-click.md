Historical record (2026-12-26). Not current; see [design/ui.md](../../../design/ui.md), [user/workspace.md](../../../user/workspace.md).

# Every action has a place to click

Roadmap rows: UI-26, WIR-81.

The owner asked which actions can only be found with the search and have no ribbon button.
| Action | Ribbon | Wheel |
|---|---|---|
| Wire number at another place (WIR-81; the copy drawn blue, its colour in Settings > Wire labels) | Draw > Schematic, by Renumber: **Copy number** | wire |
| Make busbar | Draw > Schematic, by Bridge | wire (several selected) |
| Link symbols | Draw > Schematic, by Device | device symbol |
| Make component (drawn lines into a symbol) | Library > Symbols: **Symbol from drawing** | none |
| Rename pin (asks for the name in a box, not a typed command line) | none | connector pin |
| Make strip position | Terminals | terminal |
| Make main symbol | none | device symbol, and the Symbol panel |
| Show hidden text | View > Display, a toggle | none |
Guard: every searchable action is on a ribbon, a wheel, a key shown on screen, or a menu; the exceptions are named with where the person clicks instead.
The owner agreed the table. At 1366 the new buttons fold before Place and Connect do.
The owner said yes to `dirs` (7.0.0, the version already in Cargo.lock) as a direct dependency of the crate that finds the Documents folder. Use `dirs::document_dir()` in place of our own search on every system (a Documents folder moved to another drive, a server or OneDrive is then found; on Linux it reads the user's own folder names). Our own search goes. No other use of the crate. Rows: FIL-39.
Two small ones:

- **Panels** means two things: the cabinets (workspace Panels, "Schaltschränke") and the panels at the side of the window (View ▸ Panels). In German the button for the second reads as the first. Give the side panels a word of their own in French and German (a message id for each meaning), wherever the guides, the tooltip and "Turn off" name them.
- TER-44: the strip tests take a jumper bar's dot as the filled line it is (DRW-33). They must still fail when the dot is missing, too small, or somewhere else: see one of them fail that way before you call it mended.
