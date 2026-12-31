# Pictures in the main README and the user guides

**What it is.** The pictures of the repository's [`README.md`](../../README.md), of two design documents and, in `guides/`, of the
[user guides](../user/). Those of the app are made from the demo project, or from a new one.

**What it is not.** Never a picture of another product or of a real project.

## What is in it

- `main-window.png`, `panel-layout.png`, `reports.png`, `schematic-page.png`, `simulation.png`: taken by `cargo xtask readme-shots`.
- `panel-3d.jpg`: shown nowhere now. It is an earlier window, and a way of placing a drawing from 3D that is gone. A new one is taken by hand.
- `panel-side-views.png` and `panel-items.svg`: drawings of a design, not of the app, shown in [side views of a cabinet](../design/panel-side-views.md)
  and [items on a panel](../design/panel-items.md).
- `guides/`: taken by `cargo xtask guide-pictures`, never by hand. They are in the program, and Help shows them. The list, with what
  each picture shows, is in `crates/ecad-app/tests/all/shell/guide_pictures.rs`. One with a part of the window on it has a second one
  for the dark theme, `<name>-dark.png`, which Help takes by itself. One of a panel ends below its last row.

## What it may depend on

The demo project in [`examples/`](../../examples/README.md).

## Test or change it

Run `cargo xtask readme-shots` after a change to the demo or to how pages look, and open each picture before committing it.
Run `cargo xtask guide-pictures` after a change to what a guide's picture shows, and open those too. A guide has at most three, none
wider than 1000 pixels, and all of them stay under 3 MB. A new one is a row in the list, a run, and a line of its own in its guide:
`![What it shows](../images/guides/<guide>-<what>.png)`. The words are under it in Help, and are what a screen reader says.
A new picture gets a row in [`ATTRIBUTION.md`](../../ATTRIBUTION.md).
