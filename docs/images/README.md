# Pictures in the main README

**What it is.** The pictures that the repository's [`README.md`](../../README.md) shows, all made from the demo project.

**What it is not.** Not pictures for the app or the user guides, and never a picture of another product or of a real project.

## What is in it

- `main-window.png`, `panel-layout.png`, `reports.png`, `schematic-page.png`: taken by `cargo xtask readme-shots`.
- `panel-3d.jpg`: a page with the drawing SolidCraft made of the demo's panel. It is taken by hand.

## What it may depend on

The demo project in [`examples/`](../../examples/README.md).

## Test or change it

Run `cargo xtask readme-shots` after a change to the demo or to how pages look, and open each picture before committing it.
A new picture gets a row in [`ATTRIBUTION.md`](../../ATTRIBUTION.md).
