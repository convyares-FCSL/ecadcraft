Historical record (2026-12-27). Not current; see [developer/commands.md](../../../developer/commands.md), [user/quick-start.md](../../../user/quick-start.md).

# Guides with pictures and links between them

Roadmap rows: UI-14.

The reader is an electrical engineer or a technician who has just opened the program, not a programmer.

1. **Links in Help**: a link in a guide to another guide or a heading opens it there, with Back. A web link opens the browser as other web links do. A test: every link in docs/user goes to a guide and a heading there is.
2. **Pictures in Help**: `![words](picture)` in a guide is drawn, fitted to the width, with its words under it and for a screen reader. The same file reads well on GitHub.
3. **The pictures are made by a command, never by hand**: `cargo xtask` takes every guide's pictures from the demo, cropped to what the words talk about (a panel, a wheel, a part of the page), in light and dark if Help needs both. The look still changes, so a list says for each picture: page, what is open, the crop. One run renews them all. Small files: PNG, no picture wider than 1000 px, all of them together under 3 MB; say what the program grows by.
4. **The guides that gain most, first**: quick-start, drawing, wires, references, connectors, panel-layout. At most three pictures a guide: where a picture says it quicker than the words, and then the words get shorter. The ribbon's other tabs will move soon and drawing itself is looked at anew after 0.3.0: no picture of a whole ribbon.
5. While there: a guide's first lines say what a person does, not how the program works; the command lines for agents stand last under one heading. Do not rewrite the rest.
Translations: guides stay English, as now.
