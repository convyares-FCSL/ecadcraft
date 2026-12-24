# ecad-canvas

Layer: Canvas

## Purpose
The drawing canvas: a page's shapes, how they are picked and drawn, the commands that change them, and the page view.
The rest of ECAD reaches it only by the names on this crate's list, and no other ECAD crate names CADCraft.

## Contents
- `lib.rs`: the names the rest of ECAD uses.
- `atomic_write.rs`: writing a file whole or not at all. `file_access.rs`: the folders an agent may read and write.
- `fonts.rs`: the fonts the interface and the drawing share.
- `view/`: the page view and what it shares with the window (language, theme and the closing question), behind the
  `view` feature. `view/canvas.rs` takes the clicks and `view/paint.rs` draws a frame; prompts and typed values are in
  `view/typing.rs`, `view/value_boxes.rs` and `view/value_entry.rs`.
- `own/`: the canvas itself.
  - `own/geom/`: points, boxes, transforms, lines, arcs, circles, polylines and where they cross.
  - `own/doc/`: a page's drawing: nine kinds of shape (line, polyline, arc, circle, text, point, placed block, filled
    shape, wipeout), with layers, line types, text styles, blocks, groups and settings. A closed polyline or a circle can
    have a fill (`own/doc/fill.rs`).
  - `own/snap/`: object snaps, tracking, ortho, polar and the grid. `own/grips.rs`: what dragging a grip does.
  - `own/pick.rs`: what a click, a window, a fence or a polygon selects.
  - `own/text/`: font files and SHX fonts, how wide a text is, and where each character is drawn.
  - `own/render/`: the picture of a drawing as lines, filled areas and dots, and the image made from it.
  - `own/session/`: the open drawings, the running command and its prompts, typed distances, points
    and the words that help to give one, undo, and the owner's part.
  - `own/cmd/`: the commands.
  - `own/compare.rs` and `own/compare/`, and `cadcraft.rs` beside `own/`: CADCraft's canvas and what differs between the two, behind the
    `compare` feature. They go with CADCraft.

## Must not depend on
Canvas rules: no other ECAD crate. A window or UI toolkit only through the `view` feature, which only the app and the
desktop program turn on (and tests). No glob re-exports: each name is listed.

## Key types
`Session`, `doc::Drawing`, `doc::Entity`, `ext::DocumentOwner`, `doc::EntityKind`, `view::CadApp`.

## How to test
`cargo test -p ecad-canvas`: the canvas's own tests, and awkward shapes put through both canvases (`tests/all/`). The
demo's pages go through both in `ecad-app` (`canvas/own_canvas_on_the_demo.rs`). The commands on a project's
pages are tested in `ecad-engine`, the page view in `ecad-app`.
