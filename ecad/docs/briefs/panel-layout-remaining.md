# Panel layout: the parts still to build

Status: Draft, not started; put off from the panel layout page of [0.2.5](release-0.2.5.md), release not placed

## Today

The panel layout page draws an enclosure's plate and door with rails, trunking, cut-outs, dimensions and device
footprints; the right panel edits the enclosure and the selected item; Checks lists what is off a face, over a
run's fill or past a rail. How it works now is in [the user guide](../user/panel-layout.md). The design is
[panel-layout-design.md](panel-layout-design.md).

## What

Parts of the approved design not built yet:

- **Project ▸ Devices "Size" and "Mounting" columns**, editable inline, each the `setprop` key of the same name.
- **The trunking "Wires" row's Show link**, opening the Wires table filtered to the wires the fill counts.
- **The on-canvas fill pill** (`ecad.panel.fill`), an overlay on each trunking run that does not print; its
  token goes in `docs/reference/tokens.md`.
- **The delete-enclosure prompt**: a control on the Enclosure section that asks before `deleteenclosure`.

## Needed to pick it up

The design's sections for each part; an MCP contract test for any command a part adds. None needs a format or
op change.
