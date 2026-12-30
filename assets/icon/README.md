# The app's icon

The letters E and C drawn as wires that end in terminal screws: white `#FFFFFF` and orange `#FF9500` on navy `#0B1E38`.

| Size in pixels | Drawing | What it shows |
| --- | --- | --- |
| 16, 20, 24 | `ecadcraft-icon-16.svg`, `-20`, `-24` | Solid letters with plain ends, each on its own pixels |
| 32 | `ecadcraft-icon-32.svg` | Solid letters with slotted screws |
| 48 | `ecadcraft-icon-small.svg` | The same, for a size between |
| 64, 128, 256 | `ecadcraft-icon.svg` | Double lines with slotted screws |
| 1024 | `ecadcraft-hero.svg` | The same with a piece of schematic behind it: the large picture in About |

`icon-<size>.png` and `hero-1024.png` are these drawings at those sizes. After a change to a drawing, make its PNG files again
with any SVG renderer (`rsvg-convert -w 32 -h 32 ecadcraft-icon-32.svg -o icon-32.png`). `ecad-app` holds the PNG files
(`src/shell/brand.rs`).
