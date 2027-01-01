Historical record (2026-12-27). Not current; see [design/panel-side-views.md](../../../design/panel-side-views.md), [user/panel-layout.md](../../../user/panel-layout.md).

# Walls of a cabinet by hand

Roadmap rows: PAN-33.

One part. The design is docs/design/panel-side-views.md , approved by the owner "as drawn": nothing in it is to be asked again. Build part 1 of the PAN-33 row only: no fitted plate, no `room`, no `behind`, no depth view, no clash, no outline.

1. Records as the design gives them: the twelve faces (`plate`, `door-outside`, `door-inside`, ...), `View` with only `Face` in it for now, `PanelView.shows` = `Whole { views, overview }` or `Part { face, crop }` in place of `faces` and `crop`, `Mounting` + `wall`. The overview is a setting of the page. Nothing is worked out from a name or a position. The format version stays 13. No reading of old files; the demo writer and the golden files are renewed.
2. The page: views in the design's fixed order, one scale, one level; the next scale that fits, said when it steps; Properties > Page > Views with ticks and what stands there; Views on the Layout ribbon; New page with these views. A hole is stored once and drawn mirrored on the other side.
3. Rail, trunking, cut-out, device, dimension and note go on any view by a click and by `"face"`.
4. Check `face-not-shown` with its button, its Help topic, can be turned off, a row can be ignored.
5. In the 3D link only this: `door-outside` is written and read as `door`; a device on another new face is exported as not placed and the export says so; an update from 3D leaves a device on a wall alone, neither gone nor on a face the page lacks. Tests for each.
6. Speed: moving one device on a panel of 500 stays what PAN-35 made it; measure before and after.
