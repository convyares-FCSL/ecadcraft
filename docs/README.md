# ECAD docs

Every current doc, one line each. They describe ECAD as it is now; work to come is on the [roadmap](roadmap.md). The history (briefs, design specs, quick
starts, discussions, reviews and plans, as written) is in the [archive](archive/README.md). Where a new doc
goes is in "Where docs go" in [`../HOW-WE-WORK.md`](../HOW-WE-WORK.md).

- [roadmap.md](roadmap.md): **the one list** of what is planned, open or put off, numbered, release by release.
- [repository.md](repository.md): the map of the repository, every folder on one page and where to change what.
- Contributing: [`../CONTRIBUTING.md`](../CONTRIBUTING.md), how to build, test and get a pull request reviewed.
- [images/](images/README.md): the pictures of the repository README and the user guides, made from the demo project.

## Briefs

[`briefs/`](briefs/README.md) holds how a piece of work on the roadmap is to be built, and drafts for
work put off, each with a number. Its page lists them all with their status. When the work is finished its facts move into the docs below and the brief to the archive.

## User guides

- [Quick start](user/quick-start.md): install, open a project, draw a first circuit, close and reopen.
- [Workspace](user/workspace.md): the bars, panels and workspaces of the window.
- [The panels](user/panels.md): what each panel beside the page shows, and how to move, pin and fold them.
- [Drawing](user/drawing.md): the tool strip, the wheel, picking, the keys, the canvas and the command line.
- [Projects](user/projects.md): new, open, Save As, locks, read-only files and project settings.
- [What's new](user/whats-new/README.md): one file per feature, by release, shown on Home ▸ What's new.
- [Saving](user/saving.md): how work is kept, and the ways back to an earlier state.
- [Recovery](user/recovery.md): what the next open puts back after a crash.
- [Pages](user/pages.md): page types, folders, numbering, front pages, frames and title blocks.
- [Devices](user/devices.md): devices, tags, numbering and renumbering.
- [Library](user/library.md): library files, the built-in symbols, search and the symbol builder.
- [Images](user/images.md): the pictures a project keeps, and where each is used.
- [A background drawing](user/background-drawing.md): a DXF from another program under a page.
- [Wires](user/wires.md): wires, nets, wire numbers and joining.
- [Cables](user/cables.md): cables, cores, the slash, views and the cable manager.
- [References](user/references.md): device and cable references, continuation arrows.
- [Single-line drawings](user/single-line.md): a plant on one page: devices, busbars and a line for each cable.
- [Connectors](user/connectors.md): connector halves and pins.
- [Terminal strips](user/terminal-strips.md): terminal blocks and levels, accessories, jumper bars, strip pages.
- [PLC](user/plc.md): nodes, slots, channels, signals and the I/O list.
- [Circuits](user/circuits.md): ratings, wire and cable sizing, volt drop and protection.
- [Simulation](user/simulation.md): trying a circuit on its pages before it is built.
- [A PLC over OPC UA](user/opc-ua.md): the program of a PLC of another maker with the simulated drawing, in a program that was built with it.
- [Power](user/power.md): load budgets, diversity, peak, enclosure heat and the values they read.
- [Locations and functions](user/locations.md): locations, functions and their boxes.
- [Styles](user/styles.md): text styles, wire types, catalogues and project defaults.
- [Properties](user/properties.md): what the page, device and symbol properties hold.
- [Panel layout](user/panel-layout.md): enclosures, rails, trunking, cut-outs, dimensions and footprints.
- [Panel layout in 3D](user/panel-3d.md): the panel exchange file for a 3D program, the SolidCraft plugin, and its drawing back.
- [Checks](user/checks.md): the Checks tab and the list of every check. What each check of a group means has a page of its own:
  [wiring that can't work](user/checks/wiring.md), [wires, nets and numbers](user/checks/nets.md), [devices, tags, locations
  and functions](user/checks/devices.md), [parts and the BOM](user/checks/parts.md), [ratings](user/checks/ratings.md),
  [terminal strips](user/checks/terminals.md), [cables](user/checks/cables.md), [PLC](user/checks/plc.md), [connectors](user/checks/connectors.md),
  [pages, styles and title blocks](user/checks/pages.md), [panel layout](user/checks/panel.md), [power and heat](user/checks/power.md).
- [Reports](user/reports.md): the BOM, lists and report pages.
- [Labels](user/labels.md): the files for the ferrule and label printer.
- [History](user/history.md): history, checkpoints, branches and merge.
- [Revisions and release](user/releases.md): revisions, issue, release and the pre-release check.
- [Publish](user/publish.md): Print Book, PDF and DXF.
- [Agent access](user/agent-access.md): what an agent may do, the agent icon and the Agent panel, undoing an agent's session.
- [Commands and scripts](user/scripts.md): the commands of the features by subject, the command window, and the names of the settings.

## Developer guides

- [Architecture](developer/architecture.md): crates and layers, the document model, the contracts.
- [Names in code](developer/names.md): the name in code of each word of the glossary.
- [Commands](developer/commands.md): generic and session commands, the runner, how to add one.
- [Adding a feature](developer/features.md): the folders a feature has in each crate, and its tests.
- [UI components](developer/ui-components.md): the components for values in panels and dialogs, and their gallery.
- [Testing and benches](developer/testing.md): the test layout, the slow set, `test-changed`, benches.
- [Building ECAD](developer/build.md): machine setup, build folders and profiles, Windows, Linux and WSL.
- [Guards](developer/guards.md): what each `cargo xtask` check prevents.
- [Localization](developer/localization.md): message ids, `tr!`, the catalogs, pending files and the review sheet.
- [The debugger and the inspector](developer/debugger.md): the live debugger and the inspector page.
- [Trying the plugin in SolidCraft](developer/solidcraft-check.md): the steps by hand before a release, and after a big change of SolidCraft.
- [Plugins for other programs](../plugins/README.md): the SolidCraft plugin of the panel link, its own workspace outside ECAD's.

## For agents

- [Overview](agents/README.md): what these pages cover.
- [ecad-mcp](agents/mcp.md): the MCP tools, the agent gate and authorship.
- [Control protocol](agents/control-protocol.md): ECAD's control port.
- [Scripts](agents/scripts.md): a list of commands from a file or stdin, run without a client.
- [Checking, building and writing out a library](agents/libraries.md): what is wrong in a library and what to write, one file made of its folder, and the file as text again.
- [Command reference](agents/commands.md): how to get each command's parameters.

## Reference

- [Glossary](reference/glossary.md): what the words mean that a person sees. Their names in code are in [Names in code](developer/names.md).
- [Translation glossary](reference/translation-glossary.md): the French and German for each term, and the words with two meanings.
- [Fields](reference/fields.md): every field ECAD stores, by object, and its word in the project file.
- [What a project file holds, and what we keep](reference/what-the-file-keeps.md): what opens later, an aim in the beta and a promise from 1.0.0.
- [File format](reference/file-format.md): the `.ecadproj` file as built.
- [Panel exchange file](reference/panel-exchange.md): the enclosure file ECAD writes for a 3D program.
- [Panel drawing file](reference/panel-drawing.md): what a 3D program writes back, read by **Update from 3D**.
- [Speed](reference/benchmarks.md): what each step took in each version, on which machine, and how to time a build.
- [Design tokens](reference/tokens.md): every colour, size and line weight (read by the doc-sync tests).

## Design: decisions and why

- [Decisions](design/decisions.md): the binding decisions, by topic.
- [What ECAD is for](design/product.md): who it is for, its principles, what it fixes and what is out of scope.
- [The learning path](design/learning-path.md): the lessons and samples to come, chapter by chapter, with what each needs made.
- [Source layout](design/layout.md): the binding source layout.
- [Libraries](../library/README.md): how a built-in symbol is written in its file, and how to change one.
- [ECM](../samples/libraries/ecm/README.md): the library of a made-up manufacturer, for the samples, the lessons and the tests.
- [The library file](design/library-file.md): the `.ecadlib` file, as it is and as it is to be used: its groups, its text, names, layers, updates, what still has to leave the code and the order of building.
- [How `ecad-electrical` is divided](design/electrical-modules.md): what stands on what in it, how it should stand, and the steps there.
- Why each part works the way it does: [agent access](design/agent.md), [cables](design/cables.md),
  [checks](design/checks.md),
  [defaults](design/defaults.md), [devices](design/devices.md), [history](design/history.md),
  [how a part is bought](design/bom.md), [importing lists](design/lists.md), [interaction](design/interaction.md), [which part has the keys](design/keys.md), [nets](design/nets.md),
  [numbering](design/numbering.md),
  [object model](design/object-model.md), [panel labels](design/panel-labels.md),
  [a panel from 3D](design/panel-from-3d.md), [side views of a cabinet](design/panel-side-views.md),
  [comb busbars, shapes and types on a panel](design/panel-items.md), [PLC](design/plc.md), [the link to a PLC](design/plc-link.md),
  [references](design/references.md), [what a device does in a circuit](design/behaviour.md), [tests kept in the project](design/kept-tests.md), [saving](design/saving.md), [single-line drawings](design/single-line.md), [styles](design/styles.md), [the symbol builder](design/symbol-builder.md),
  [terminal strips](design/terminal-strips.md), [UI](design/ui.md), [views](design/views.md),
  [wires and potentials](design/wires.md).
