# ecad-drawing-style

Layer: Core

## Purpose
The look of an ECAD page as it is printed: how high a tag is, in which font, which texts are shown, how heavy the lines of a frame are and what the built-in title
block looks like. It stands on the definitions of `ecad-model` and the electrical rules of `ecad-electrical`, and is the last crate in Core.

## What it is not
- **Not the look of the program.** Colours of panels, spacing and icons are `ecad-widgets`'.
- **Not the paper.** The colours of the sheet, of wires and of markers are `ecad_model::palette`'s.
- **Not what a text says or where it goes.** A tag's words and the place of a label are `ecad-electrical`'s, and so is what each field of a title
  block is filled with.
- **Not the fonts themselves.** Which fonts this computer has, and how wide a text is in them, the engine tells it (`TextMetrics`).

## How it works together
**A device tag is drawn.** The rules of `ecad-electrical` have to know how high the tag is and how wide, to keep it clear of the symbol. They come
before this crate and can't use it, so they ask through `ecad_model::look::Look`:

1. The engine makes one `FontLook` over the canvas' fonts and hands it to the rules as their `Look`.
2. `text::text_style` finds the style chosen for tags, then the height, weight and colour of that style. A setting is looked up from the nearest place
   outwards: the symbol, the device, the page, the project, its standard, and at last what is built in.
3. `text::fonts::Fonts` picks the font: the one the project names, else the sheet font, else the fallback, else strokes. A missing font never stops a
   drawing.
4. The width comes back in millimetres, the rules place the tag, and the engine draws it with the same style. So what was measured is what is drawn.

**A page frame.** `catalogues::frame::frame_draw` gives the weights and colour of its lines. `title_blocks` gives the block: the one the project drew
itself, or the built-in one, worked out for the width of the sheet.

## Contents
- `src/lib.rs`: the crate doc and `REGISTRY`, every crate's defaults and style catalogues together.
- `src/text/`: text styles (a kind's resolved height, weight, colour and style name, own styles,
  which texts are shown), `src/text/fonts.rs` (the fonts a project is drawn with, their widths, `FontLook`)
  and `src/text/commands.rs` (`textstyle`, and the rules of `showtext`).
- `src/catalogues/`: the text, location box and frame style catalogues (fields, built-ins, how a
  field resolves, the frame's and box's resolved look).
- `src/title_blocks/`: the block a frame draws (its own, or the built-in house block computed for
  the sheet) and the title block commands (`titleblocks`, `titleblock`).
- `src/defaults/`: the look's registry entries (font, Shown settings, style choices) and its data
  set, built from `defaults/text.toml` and `defaults/styles.toml`.

## Must not depend on
No canvas, no UI toolkit and no UI kit. It holds neither the screen's own appearance
(shell colours, spacing, icons), which is `ecad-widgets`' tokens, nor the canvas palette, which is
`ecad_model::palette`.

## Key types
- `REGISTRY` (`ecad_model::registry::data::Registry`): what the `defaults` and `style` commands, the
  Standard page and Checks list. The engine passes it to commands and views.
- `text::fonts::FontLook`: answers `ecad_model::look::Look` over the drawing engine's
  `TextMetrics`; the electrical rules lay out and measure their texts through it.
- `text::fonts::Fonts` and `DrawStyles`: the fonts found on this machine, per kind.
- `catalogues::frame::frame_draw` and `catalogues::location::box_draw`: a page's frame and a
  location box as drawn.

## How to test
```bash
cargo test -p ecad-drawing-style
```
