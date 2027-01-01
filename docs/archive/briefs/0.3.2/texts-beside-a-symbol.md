Historical record (2026-12-29). Not current; see [design/styles.md](../../../design/styles.md), [user/references.md](../../../user/references.md), [user/properties.md](../../../user/properties.md).

# The texts beside a symbol

Roadmap rows: DRW-55.

The owner chose the first arrangement, all texts at one side. This changes the project file: one move of the record version for 0.3.2, shared with WIR-106.

- **Fixed places.** Tag (2.5), description (2.0), then manufacturer and part number on one line, location and function on one (1.5). Same arrangement on every symbol. The app never moves a text to find room, never changes its side, never drops a line. If a tag is shifted by itself for room today, that goes. Overrun is the drafter's to solve; Checks still lists text over text (CHK-41). A text moved by hand stays.
- **The place of the coil or contacts** prints under the description, red. One setting for the whole project puts it at the other side. Red on screen and in a **Colour** print; in **Black** it is black as all else.
- **A symbol with a coil to point to** (a contact) prints tag, description and place. The coil, and a contact with no coil, such as a push button's, print the full set.
- **A symbol joined to its device's other symbol by the dotted line** shows only its terminal labels: no tag, no texts, no place.
- **The tag** is one setting for the project: **Tag** alone (the start value; function and location are the separate line) or **Full tag**, function, location and tag in one (`=TRF+CP1-K11`, the app's order). This takes the place of the choice for each in Settings > Tags and numbering.
- **When function and location are seen** is one rule for both settings: each of the two is shown where it differs from the symbol's page or the location or function box it stands in, and hidden where it is the same. It is visibility only: the data never changes. So on a page for +CP1 a device in +CP1 shows no location, one in +SKID shows +SKID, in its line or in its full tag. This holds for a contact as well, over the short set. The person can turn either on where it is hidden: symbol, page, project.
- **Every one of these is a start value.** A tick for each text, on a symbol, a page and the project, turns it on or off, also on a contact and on a dotted-linked symbol.
- To be judged first on paper: the same relay page printed by the app at A3, Colour and Black, and one with a dotted-linked contact.

Record version 17 holds the five settings this needs, stored and settable by command but read by nothing yet: `text.tag.form`, manufacturer, location and function shown, side of the place, and the text style of the small lines. `ShownPlace`: `Differs` must be the start value of location and function. No further change of the record version; a tick for a text on a symbol or page that has no place to be stored is not worked around.
