# The panels

## Find on one side, describe on the other

**Browser**, **Devices** and **History** take you places; they start on the left. **Page**, **Device**,
**Symbol** and **Checks** tell you about what you have selected, and only that; they start on the right, in
that order. The right ones start closed, showing their headers (click one to open it), but for the ones you
have pinned; the left ones start as you left them. Drag any panel by the grip in its header to the other side
or over the page; double-click the grip to send it home. Its "…" menu moves it too.

## Page, Device, Symbol, Checks

Four panels, each with its own header, pin and fold:

- **Page**: the page on screen. Its number, title, function, location and sheet, and the defaults that apply
  to it. On a generated page, its blocks; on a panel layout page, its enclosure, rails and trunking.
- **Device**: the device you selected, true of every symbol of it. Tag, function, location, description,
  parts, rating and datasheet values, notes and attributes, how many of its connections are wired, and a list
  of all its symbols: click one to go there. A wire or another object shows its own fields here.
- **Symbol**: this one drawing of the device. Its position, rotation and mirror; for each of its texts,
  whether it shows, where it sits and how big it is. The position is one box that names where the text is now
  (`Above right`, `Auto`, or `Moved by hand` after a drag); click it to pick another place. Its connections:
  each connection point, its wire and what else is on that wire.
- **Checks**: the checks about what you have selected, grouped: the page's (a duplicate page number), the
  device's (a missing part) and the symbol's (an open connection point). Each finding is listed once, here
  only.

When nothing is selected for a panel it says so in one line, such as `No device selected`. Each value appears
in one place only. While something is selected, an open Page folds itself to its header, and opens again when
nothing is; selecting something on a page never opens a panel you have closed. Every field is described in
[Properties](properties.md). `]` closes the four panels, or opens them again.

## Open one, fold the others

With **Auto-collapse** on (the default, Settings ▸ Appearance), opening a panel folds the other panels on the
same side, whichever panels you have put there, and opening a section folds the other sections in that panel.
A panel floating over the page folds nothing. Pin a panel (the pin in its header) or a section (the pin at the
right of its title) to keep it open whatever else you open. Pins are kept: a pinned panel or section is open
the next time you start ECAD. Turn Auto-collapse off to leave everything as you set it.

Typed: `ui.autocollapse on` or `off`; `ui.pin device on` (or `browser`, `devices`, `symbol_library`, `history`, `page`, `symbol`,
`checks`; `off` unpins).

## Checks

The **Checks** panel lists the checks about what you have selected. All the project's checks are on the
**Checks** screen, Release ▸ Checks, beside Output and Revisions. Click the
checks counter in the bottom bar to open it from anywhere. Group the checks by severity, message, object or
page, show only errors, warnings or notes, filter them, use a check's fix button, or go to it on its page. See
[Checks](checks.md).

## Always up to date

The panels follow every change, including a drag on the sheet and a change of language. There is no refresh
button.
