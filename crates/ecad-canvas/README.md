# ecad-canvas

Layer: Canvas

## Purpose
The drawing canvas: a page's shapes, how they are picked and drawn, the commands that change them, and the page view.
The rest of ECAD reaches it only by the names on this crate's list.

## What it is not
- **Not electrical.** To it a wire is a line and a contactor a placed block. What they stand for only the owner of the drawing knows, and that is
  `ecad-engine`.
- **Not where a project is kept.** A project's drawing has an owner, which records, undoes and saves. The canvas has its own undo only for a drawing
  without one.
- **Not the window round the page.** Ribbon, panels and lists are `ecad-app`'s.
- **Not a general CAD program.** It has the shapes and commands that ECAD needs.

## How it works together
**A click draws a line.**

1. `view/canvas.rs` finds what the pointer did, and `view/press.rs` tells a click from a drag. The place on the screen becomes a place on the page,
   and snaps pull it to an end or a crossing.
2. `Session::input` hands the point to the command that is running. A command is a small machine: it gets a point, a number or a word, and says what
   it wants next or that it is done.
3. When it is done, the session checks what it made (no coordinate may be infinite) and asks the **owner** of the drawing (`ext::DocumentOwner`). The
   owner accepts, changes or refuses it. Refused, the drawing is as it was. A drawing without an owner gets an undo step.

**An agent** sends the same command with its parameters at once (`Session::execute`). It goes through step 3 like the click, so there is no second way
to change a drawing. A command that panics is caught, and the drawing put back.

**A frame** (`view/paint.rs`) draws from the back to the front: the sheet, the grid, pictures, the shapes, what is selected, the marks the owner asks
for, grips, what follows the cursor, and the cursor. The shapes are kept as a finished picture for the graphics card, made again only when the drawing
or the view needs it. That is why a full page moves smoothly.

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
