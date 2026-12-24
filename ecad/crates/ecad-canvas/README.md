# ecad-canvas

Layer: Canvas

## Purpose
The one doorway to CADCraft. Every drawing type and function ECAD takes from CADCraft is on this crate's list, and no
other ECAD crate depends on a `cadcraft-*` crate or names one. Later its inside becomes ECAD's own code, and the
names stay.

## Contents
- `lib.rs`: the drawing engine's names, in CADCraft's own module layout (`doc`, `geom`, `fonts`, `cmd`, `ext`).
- `view.rs`: the page view and what it shares with the window (language, theme and the closing question), behind the
  `view` feature.
- `own/`: ECAD's own canvas, built beside CADCraft's until ECAD switches to it. Nothing outside the tests uses it yet.
  - `own/geom/`: points, boxes, transforms, lines, arcs, circles, polylines and where they cross.
  - `own/doc/`: a page's drawing: nine kinds of shape (line, polyline, arc, circle, text, point, placed block, filled
    shape, wipeout), with layers, line types, text styles, blocks, groups and settings.
  - `own/snap/`: object snaps, tracking, ortho, polar and the grid. `own/grips.rs`: what dragging a grip does.
  - `own/pick.rs`: what a click, a window, a fence or a polygon selects.
  - `own/text/`: font files and SHX fonts, how wide a text is, and where each character is drawn.
  - `own/render/`: the picture of a drawing as lines, filled areas and dots, and the image made from it.
  - `own/session/`: the open drawings, the running command and its prompts, typed distances, points and the words that help to give one, undo, and the
    owner's part.
  - `own/cmd/`: the commands.
  - `own/compare.rs`: a CADCraft drawing read into ours and what differs, behind the `compare` feature. It goes at the
    switch.

## Must not depend on
Canvas rules: no other ECAD crate. A window or UI toolkit only through the `view` feature, which only the app and the
desktop program turn on (and tests). No glob re-exports: each name is listed, and `cargo xtask layers` counts them.

## Key types
`Session`, `doc::Drawing`, `doc::Entity`, `ext::DocumentOwner`, `view::CadApp`; `own::doc::Drawing`,
`own::doc::EntityKind`, `own::session::Session`.

## How to test
`cargo test -p ecad-canvas`: `own`'s own tests, and awkward shapes put through both canvases (`tests/all/`). The
demo's pages go through both in `ecad-app` (`canvas/own_canvas_on_the_demo.rs`). CADCraft's drawing is tested through
`ecad-engine`, its page view through `ecad-app`.
