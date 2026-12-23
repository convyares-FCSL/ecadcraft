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

## Must not depend on
Canvas rules: no other ECAD crate. A window or UI toolkit only through the `view` feature, which only the app and the
desktop program turn on (and tests). No glob re-exports: each name is listed, and `cargo xtask layers` counts them.

## Key types
`Session`, `doc::Drawing`, `doc::Entity`, `ext::DocumentOwner`, `view::CadApp`.

## How to test
It has no tests of its own: the drawing is tested through `ecad-engine`, the page view through `ecad-app`.
