# The panels (draft)

Draft: this describes the panels as planned for 0.2.7. Today's panel is described in
[properties.md](properties.md).

## Left finds, right describes

The **left** side takes you places: the pages (Book), the devices and the history. The **right** side tells
you about what you have selected, and only that.

## The right side: Page, Device, Symbol

Three levels, always in this order, top to bottom:

- **Page**: the page on screen. Its number, title, function, location and sheet, and the defaults that apply
  to it. On a generated page, its blocks; on a panel layout page, its enclosure, rails and trunking.
- **Device**: the device you selected, true of every symbol of it. Tag, function, location, description,
  parts, rating and datasheet values, notes and attributes, and a list of all its symbols: click one to go
  there. A wire, a cable or another object shows its own fields here.
- **Symbol**: this one drawing of the device. Its position, rotation and mirror; for each of its texts,
  whether it shows, where it sits and how big it is. The position is one box that names where the text is now
  (`Above right`); click it to pick another place. Its connections: each connection point, its wire and what
  else is on that wire (the Device level shows how many are wired, with a link here).

When nothing is selected at a level it says so in one line, such as `No device selected`. Each value appears
in one place only. While a device is selected, Page folds to one line.

## Open one, fold the others

With **Auto-collapse** on (the default), opening a section folds the other sections on the same side. Pin a
section to keep it open whatever else you open. Turn Auto-collapse off to leave sections as you set them.

## Checks

Each level ends with the checks about its own thing: a duplicate page number under Page, a missing part under
Device, an overlapping label under Symbol.

All the project's checks are on the **Checks** screen, beside Revisions and Output. Click the checks counter in
the bottom bar to open it from anywhere. Group the checks by page, kind or severity, filter them, use a check's
fix button, or go to it on its page. See [checks.md](checks.md).

## Always up to date

The panel follows every change, including a drag on the sheet and a change of language. There is no refresh
button.
