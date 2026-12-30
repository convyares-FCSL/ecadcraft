## Placing terminals

- **Terminal** has a card: the strip, or a new one made by typing its tag; the usual types as pictures and **All types** as a list; and the next number. See [Terminal strips](../terminal-strips.md#place-terminal-blocks).
- **Space** changes between one terminal at each click and a line across wires.
- The strip and the type last used are there the next time.

## Terminal strip pages

- A cable is drawn on the side of the strip its cores land on, and each core's lead runs on to the cable's bar.
- Each core names its colour (`BN`, `BK`), from the core, a colour-code label or the cable type.
- The cable box holds the cable's tag, type and part number.
- PE positions are green and yellow, on screen and in a colour print or DXF; printed black, the green stripes are an ink hatch. The text stays in ink.
- Terminal numbers and other connection point labels are 1.8 mm high.
- An option shows each far end device beyond the targets: neighbouring positions to the same device share one box with its tag and place (off by default, per project or page).
- The BOM counts a jumper bar between the levels of one position as a piece one position long, cut from the same bars as the jumper bars along a level, whether its positions are written as a range (`1.1-1.3`) or as points (`1, 1.2, 1.3`).
- The BOM buys a row of jumper bars longer than one bar as whole bars of its own (a 24-position row: 3 bars of 10); shorter jumper bars are cut from those rows' offcuts, then from new bars, and two rows never share an offcut.
- Ctrl+C copies the rows picked in a terminal strip: into a spreadsheet as they stand on screen, and with Ctrl+V into another strip as terminals, with their types, labels, jumper bars and accessories.
