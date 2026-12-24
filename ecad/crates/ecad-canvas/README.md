# ecad-canvas

Layer: Canvas

## Purpose
The one doorway to CADCraft. Every drawing type and function ECAD takes from CADCraft is on this crate's list, and no
other ECAD crate depends on a `cadcraft-*` crate or names one. Later its inside becomes ECAD's own code, and the
names stay.

## Contents
- `lib.rs`: the drawing engine's names, in CADCraft's own module layout (`doc`, `geom`, `fonts`, `cmd`, `ext`).
- `io.rs`: reading and writing DXF, and the PDF plotter.
- `mcp.rs`: the agent server.
- `view.rs`: the window and the page view, behind the `view` feature. It also builds CADCraft's control server and its
  reader of the system's animation setting from their own sources.

## Must not depend on
Canvas rules: no other ECAD crate. A window or UI toolkit only through the `view` feature, which only the app and the
desktop program turn on (and tests). No glob re-exports: each name is listed, and `cargo xtask layers` counts them.

## Key types
`Session`, `doc::Drawing`, `doc::Entity`, `ext::DocumentOwner`, `view::CadApp`.

## How to test
```bash
cargo test -p ecad-canvas --features view
```
The tests are CADCraft's own, in the two sources `view.rs` builds. The drawing itself is tested through `ecad-engine`.
