# Plugins: what building one for SolidCraft taught us

Status: Notes for the design of ECADCraft's own plugins (TOOL-20, 0.5.0). Not a design, and nothing here is approved.

From [our plugin for SolidCraft](../../plugins/solidcraft/README.md), against SolidCraft 0.72.1. That page has the details; a later SolidCraft may differ.

## What a plugin declares, and what it is allowed

- One file, the manifest: its id, name and version, the oldest app it works with, every app command it calls, its entries (what a person or an agent can run, each
  with its fields), its panels, and its limits on work, memory, time and commands.
- What reaches outside the design is asked for by name and approved by the person at install: a folder, to read or write, and a group of commands such as those
  for files. **Run** stays off until all of it is approved. A plugin gets no network, and no list of what is in its folder.
- The program is a sandboxed module, with no way to the computer but the app's own calls.

## What worked well

- **The app's own commands are the plugin's.** We learned one set, and an agent runs the same entries as the person.
- **One run is one undo step.** A run that fails or is stopped leaves the design as it was. A checkpoint inside a run let us draw each part and go back.
- **Data kept in the design, on the parts themselves.** Undo, delete and paste needed no repair from us.
- **Long jobs** have progress and Cancel from the app, and room for a real cabinet.
- **A package checker**, run without the app's window, that says what is wrong and how to mend it.

## What hurt

**Installing**

- Installed over an older version, the plugin keeps the folder approved before, without a word. To change it: Remove, Install, restart.

**Buttons and forms**

- A button whose entry has any field opens a form instead of running, so each of our plain buttons is an entry with no fields.
- A button in the ribbon is not told which row is picked in a panel. We keep each click ourselves, and the button reads it.
- One button for assign and unassign has to guess from what is selected, and a selection left from the click before looks like a choice. Agents have the
  two apart.
- The tip of a ribbon button shows only the plugin's name and the button's label, not the description we wrote.
- A plugin adds a group to one of the app's tabs, not a tab of its own.
- A form cannot ask which panels are open. Ours shows what was chosen last, which may be wrong.

**Panels**

- There is no tree yet, so our groups are rows of a table that open and close on a click.
- A table column must have a heading, and all columns are equally wide: a plugin cannot give a width, and the person cannot drag one. A cell is cut off, not wrapped.
- A cell holds text alone: no icon, no colour, no dimmed text. We show a part with a hexagon, which the app takes from a font of the computer.
- Only a table shows changing text over the full width. A form's field keeps a third for its label, a progress bar says only its per cent, and fixed text cannot change. So our last message is a
  table of one row.
- Nothing can be put at the foot of a panel. What comes after a table follows its last row, and is at the foot only when the table is long enough to scroll. So we fill a short list up with empty rows, which can be clicked.
- A row has a click and a double-click, and no right-click menu.
- The app draws the panel's header, with the plugin's name before the title. A plugin cannot ask for a width.
- A panel opens as soon as the plugin loads unless the manifest says not to.
- The plugin is not told that a panel was closed, nor of an undo. The list is out of date until **Import/Refresh**.

**Marks in the 3D view**

- A note has a fixed place: it does not move with a part, nor is it hidden with one. We put ours right at each button, and hide them ourselves.
- An update that changes nothing still makes an undo step, so we compare first.
- What we add to the design looks like the person's own. We keep the id of each note, and never go by its text.

**Limits**

- A reply is at most 1 MiB. The drawing of a real cabinet is more, so the app writes each view to a file, which we read back.
- 256 commands a run is too few when each component takes at least one, so every entry of ours is a long job.
- A plugin cannot delete a file. We use one name again and again, and leave it empty.

## What we would copy

- The app's own commands as the only way in, the same for people and agents.
- Everything declared in one file, shown at install, and approved folder by folder. No network.
- Forms and panels described by the plugin and drawn by the app.
- One undo step for each run, limits on every run, progress and Cancel from the app, and the checker.

## What we would do otherwise

1. Installing again shows what was approved and lets the person change it there.
2. Every run is told what is selected, on the page and in the plugin's own panel.
3. A button says whether it runs or asks. Having a field does not decide it.
4. A button's tip shows its label and its description.
5. A tree, wrapped text, an optional heading and a right-click menu from the first version. We needed all four for one list.
6. A mark can belong to a part: it moves, hides and goes with it, and the app knows whose it is.
7. A plugin is told when its panel opens or closes, and after an undo, and can ask what is open.
8. Panels are closed until asked for.
9. A long reply comes in parts. Limits are on work, memory and time, not on the number of commands.
10. A plugin may list its approved folder, and delete the files it made there.

Open for the design: whether a plugin gets a tab of its own, or a group as here.
