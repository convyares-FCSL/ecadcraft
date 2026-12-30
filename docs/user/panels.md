# The panels

## Find on one side, describe on the other

**Page browser**, **Device browser**, **Symbol library** and **History** take you places; they start on the left. **Page
properties**, **Device properties**, **Symbol properties** and **Check** tell you about what you have selected, and only that; they
start on the right, in that order, with [**Agent**](agent-access.md#the-agent-panel) under them. The right ones start closed, showing their headers (click one to open it), but for the ones you
have pinned; the left ones start as you left them. Drag any panel by the grip in its header to the other side
or over the page; double-click the grip to send it home. Its "…" menu moves it too.

## Page, device and symbol properties, and Check

Four panels, each with its own header, pin and fold:

- **Page properties**: the page on screen. Its number, description, location, function, sheet, type and folder, and the defaults that apply
  to it. On a generated page, its blocks; on a panel layout page, its enclosure, rails and trunking.
- **Device properties**: the device you selected, true of every symbol of it. Tag, function, location, description,
  parts, rating and datasheet values, notes and attributes, how many of its connections are wired, and a list
  of all its symbols: click one to go there. A wire or another object shows its own fields here.
- **Symbol properties**: this one drawing of the device. Its position, rotation and mirror; for each of its texts,
  whether it shows, where it sits and how big it is. The position is one box that names where the text is now
  (`Above right`, `Auto`, or `Moved by hand` after a drag); click it to pick another place. Its connection points,
  each in one row: its label, its wire and what it goes to.
- **Check**: the checks about what you have selected, grouped: the page's (a duplicate page number), the
  device's (a missing part) and the symbol's (an open connection point). Each finding is listed once, here
  only.

When nothing is selected for a panel it says so in one line, such as `No device selected`. Each value appears
in one place only. While something is selected, an open **Page properties** folds itself to its header, and opens again when
nothing is; selecting something on a page never opens a panel you have closed. Every field is described in
[Properties](properties.md).

## Make a side wider

Drag the inner edge of any panel, the edge towards the page, and every panel on that side takes the width: one width for the
left and one for the right, in every workspace. The pointer turns to the resize arrows over the edge. Until you drag it, each
workspace has its own width; a double-click on the edge gives that back. A side goes down to 150 pixels, where
long names and values are cut off, and up to a third of the window; Publish and the symbol builder keep at least the width their settings
need. Long
names in the lists use the new room. The drawing stays where it is while you drag; **Fit**, and a page opened for the first
time, put the sheet between the panels as they stand. The width is kept on this computer, not in the project.

**View ▸ Panels ▸ Reset layout** puts back where the panels and the bottom bar stand and how wide and tall they are. Which panels
are on, open and pinned stays.

## Turn panels on and off, and choose their side

**View ▸ Panels** (the ribbon's View tab, in every workspace) opens a list of the panels the workspace has, always in the same order, each with a
tick and with **Left** and **Right** beside it. Untick a panel and it leaves the screen, header too, and the others take its room.
Tick it and it is back in the place, side and state it had. Click **Left** or **Right** and the panel goes to that side, to its
place in the order of the list; neither is lit for a panel floating over the page. The list stays open while you do this; **Show all**
under it turns every panel on. A panel's own "…" menu has **Turn off**.

All panels are on to start with. What you turn off is kept for you on this computer, not in the project. A panel you turned off
comes back when something asks for it by name: **Properties** on a symbol, **Edit** on the ribbon, a link that opens
History. Selecting something on a page, or picking a row in a list, never brings one back.

## Fold a whole side

`]` folds every open panel that stands on the right, `[` every one on the left, whichever panels you have put there.
Press the key again and the ones that were open come back; if none has been folded this way, all of that side open. A panel
floating over the page belongs to neither side, and one that is off stays off. The keys count while the pointer is over the page.

## Open one, fold the others

With **Auto-collapse** on (the default, Settings ▸ Appearance), opening a panel folds the other panels on the
same side, whichever panels you have put there, and opening a section folds the other sections in that panel.
A panel floating over the page folds nothing, and the four of Simulation stay as you left them. Pin a panel (the pin in its header) or a section (the pin at the
right of its title) to keep it open whatever else you open. Pins are kept: a pinned panel or section is open
the next time you start ECAD. Turn Auto-collapse off to leave everything as you set it.

Typed: `ui.autocollapse on` or `off`; `ui.pin device_properties on` (or `page_browser`, `device_browser`, `symbol_library`, `history`,
`page_properties`, `symbol_properties`, `check`, `agent`, and of Simulation `operate`, `watch`, `script`, `simulation_check`; `off` unpins).

## Checks

The **Check** panel lists the checks about what you have selected. All the project's checks are on the
**Checks** screen, Release ▸ Checks, beside Publish and Revisions. Click the
checks counter in the bottom bar to open it from anywhere. Group the checks by severity, message, object or
page, show only errors, warnings or notes, filter them, use a check's fix button, or go to it on its page. See
[Checks](checks.md).

## Always up to date

The panels follow every change, including a drag on the sheet and a change of language. There is no refresh
button.
