Historical record (2026-12-27). Not current; see [design/panel-side-views.md](../../../design/panel-side-views.md), [user/panel-layout.md](../../../user/panel-layout.md).

# The depth view and its check

Roadmap rows: PAN-33.

The design is docs/design/panel-side-views.md: "What holds" 2, 5, 6; "On the page"; "By hand, with no 3D"; "What each thing is" (Depth(Left | Right), Enclosure `room`, Datasheet `behind`); "Clashes".

- **Plate to door (mm)** on the enclosure and **Depth behind (mm)** on a device, typed in Properties. `room` and `behind` in the record, left out when empty.
- **Two depth views** to tick, from the left and from the right, in the fixed order: the plate, the door and what stands on both, worked out from sizes. A click selects a device there; nothing is placed or moved in one. What is not known is dashed, with `depth?` or `not checked` and what is missing: never that the door clears.
- **The smallest gap** is written for the engineer to judge.
- **The check `depth-clash`**, a warning, with its Help topic and its **?**, can be turned off, a row can be ignored. Exactly the design's rule (more than 1 mm). Checks follow after an edit, changed rows only: n x n over the devices is refused; sort by place, or a grid.
- True outlines from 3D come later, and have a clear place left for them.
- Six views on one page are at 1:20 with crowded tags: a depth view writes no tags but for the devices that meet and the two that make the smallest gap.
