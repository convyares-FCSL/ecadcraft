# ecad-canvas

Layer: Canvas

## Purpose
The drawing canvas: a page's shapes, how they are picked and drawn, the commands that change them, and the page view.
The rest of ECAD reaches it only by the names on this crate's list.

## Contents
- `lib.rs`: the names the rest of ECAD uses.
- `atomic_write.rs`: writing a file whole or not at all. `file_access.rs`: the folders an agent may read and write.
- `fonts.rs`: the fonts the interface and the drawing share.
- `view/`: the page view and what it shares with the window (language, theme and the closing question), behind the
  `view` feature. `view/canvas.rs` takes the clicks and `view/paint.rs` draws a frame; prompts and typed values are in
  `view/typing.rs`, `view/value_boxes.rs` and `view/value_entry.rs`.
- `own/`: the canvas itself.
  - `own/geom/`: points, boxes, transforms, lines, arcs, circles, polylines and where they cross.
  - `own/doc/`: a page's drawing: eleven kinds of shape (line, polyline, arc, circle, point, text, paragraph, placed block, filled
    shape, wipeout with holes, picture), with layers, line types, text styles, blocks, groups and settings. A closed polyline or a circle can
    have a fill (`own/doc/fill.rs`).
  - `own/snap/`: object snaps, tracking, ortho, polar and the grid. `own/grips.rs`: what dragging a grip does.
  - `own/pick.rs`: what a click, a window, a fence or a polygon selects.
  - `own/pictures.rs`: the pixels of the pictures on a page, read at the size they are shown at.
  - `own/text/`: font files and SHX fonts, how wide a text is, and where each character is drawn.
  - `own/render/`: the picture of a drawing as lines, filled areas and dots, and the image made from it.
  - `own/session/`: the open drawings, the running command and its prompts, typed distances, points
    and the words that help to give one, undo, and the owner's part.
  - `own/cmd/`: the commands.

## Must not depend on
Canvas rules: no other ECAD crate. A window or UI toolkit only through the `view` feature, which only the app and the
desktop program turn on (and tests). No glob re-exports: each name is listed.

## Key types
`Session`, `doc::Drawing`, `doc::Entity`, `ext::DocumentOwner`, `doc::EntityKind`, `view::CadApp`.

## How to test
`cargo test -p ecad-canvas`: the tests in the sources, and `tests/all/`, which puts awkward shapes, texts and long pieces of
work through the canvas and holds what it does against `tests/recorded/`. After a change that is meant, write the records
again with `ECAD_RECORD` set, and read what changed in them like any other change:

```
ECAD_RECORD=1 cargo test -p ecad-canvas --test all
```

The commands on a project's pages are tested in `ecad-engine`, the page view in `ecad-app`.
