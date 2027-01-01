Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [user/pages.md](../../../user/pages.md).

# A stored title block can say all the built-in one does

Roadmap rows: SET-20.

[The plan](title-block-cover-and-sizes-plan.md) is approved with its four proposals (the company's logo in the layer's copy; the seven values stay in Settings; the height value goes; 0.2 mm on portrait sheets is accepted).

1. Chapter 1 of the plan: record, drawing, `house` as `library/base/title_blocks/house.toml`, the block of the frame `sheet`; the reader and checker of `title_blocks/`; commands for a script and the agents; inspector Raw and Readable with a test; `file-format.md`. The editor's new controls come after. What the editor opens that has columns keeps them unharmed through an edit.
2. The company's logo: one in the layer's copy, the project's own wins. The picture's bytes are stored once.
4. **Symbol lines**, a commit of its own, first: one value, set as the weight of each shape in a symbol's block, kept blocks remade when it changes (`project_page_kept`, `ecad-engine/src/project/mod.rs`). Wires, clouds, arrows and hand-drawn lines don't move.
5. Nothing seen changes by default but the 0.2 mm of the logo's box on portrait sheets: the demo's PDF byte for byte, a book on every paper compared as pictures, before and after; look at those that differ. Time a page drawn and a book printed, before and after.

## Added after the pictures of the company's block
7. The default block becomes a new company block, as a strip or in the corner; both need what follows. From then on the demo's PDF is another on purpose.
8. What the record also has to say, each left out when not used:
   a. **A second arrangement for narrow paper:** a block may hold one more set of boxes with the width below which it is used. Keep "left out below" for a column too.
   b. **A text style of its own for the drawing number**, apart from the title's and the project title's.
   c. One field **Sheet**: "2 of 14", in the drawing language.
   d. A title on two lines when one doesn't hold it, before it is squeezed; widths by the font, not estimated.
   e. The notice is a company text, kept with the company's name, blank = no line.
   f. A second logo for Black printing, optional; without one the picture prints as it does now.
9. Fields of the default: put **Function** back beside **Location** and **Next** beside **Sheet** (electrical sets are followed by both), and keep ECR as a revision column that can be switched on. Nothing crowded, on A3 and on portrait A4.
10. The default logo prints until the company's or the project's own is set, or none is chosen: three states, said in Settings in a word each.
11. Seen on the way: a page type given only a `title_block` keeps its old frame's line weights and place, so a corner block lands at the left. Failing test first, then mend it.

**Changed by the owner, 1 January:** new projects have NO company logo (empty space in the block). A logo is only in the demo and the samples, set there as a project's own. This replaces every line above that calls it the default.
