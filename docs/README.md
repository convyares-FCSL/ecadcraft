# ECAD docs

Every current doc, one line each. They describe ECAD as it is now; open work is in [briefs](briefs/README.md). The history (briefs, design specs, quick
starts, discussions, reviews and plans, as written) is in the [archive](archive/README.md). Where a new doc
goes is in "Where docs go" in [`../HOW-WE-WORK.md`](../HOW-WE-WORK.md).

- [roadmap.md](roadmap.md): **the one list** of what is planned, open or put off, numbered, release by release.
- Contributing: [`../CONTRIBUTING.md`](../CONTRIBUTING.md), how to build, test and get a pull request reviewed.
- [images/](images/): the pictures of the repository README and the user guides, made from the demo project.

## Open briefs

Work not started or in progress lives in [`briefs/`](briefs/README.md), outside the current docs: a brief per
release and a draft brief for each piece of deferred work. When the work is done, its facts move into the
docs below and the brief moves to the archive.

- Releases: [0.2.5 features](briefs/release-0.2.5.md),
  [0.2.6 UI improvement](briefs/release-0.2.6.md), [0.2.8 the format release](briefs/release-0.2.8.md).
- Briefs and drafts: paged reports (with its design),
  [compact binary encoding](briefs/eep-0003-binary-encoding.md),
  [versioned built-in defaults](briefs/versioned-defaults.md),
  [forward compatibility of stored words](briefs/forward-compatibility.md),
  [potentials editor](briefs/potentials-editor.md), [small code follow-ups](briefs/code-follow-ups.md),
  [DXF export](briefs/dxf-export.md), [recovery journal design](briefs/recovery-journal-design.md), [agent tool set](briefs/agent-tools-design.md), [ratings from parts](briefs/ratings-from-parts.md),
  [company standard file](briefs/company-standard-file.md), [checkpoints](briefs/checkpoints.md),
  [notes for plugins](briefs/plugins-notes.md). The
  [index](briefs/README.md) gives each one's release and status.

## User guides

- [Quick start](user/quick-start.md): install, open a project, draw a first circuit, close and reopen.
- [Workspace](user/workspace.md): the bars, panels and workspaces of the window.
- [Drawing](user/drawing.md): the tool strip, the wheel, picking, the keys, the canvas and the command line.
- [Projects](user/projects.md): new, open, Save As, locks, read-only files and project settings.
- [What's new](user/whats-new/README.md): one file per feature of the release being built, shown on Home ▸ What's new.
- [Saving](user/saving.md): how work is kept, and the ways back to an earlier state.
- [Recovery](user/recovery.md): what the next open puts back after a crash.
- [Pages](user/pages.md): page types, folders, numbering, front pages, frames and title blocks.
- [Devices](user/devices.md): devices, tags, numbering and renumbering.
- [Library](user/library.md): the built-in symbols, search and the symbol builder.
- [Images](user/images.md): the pictures a project keeps, and where each is used.
- [A background drawing](user/background-drawing.md): a DXF from another program under a page.
- [Wires](user/wires.md): wires, nets, wire numbers and joining.
- [Cables](user/cables.md): cables, cores, the slash, views and the cable manager.
- [References](user/references.md): device and cable references, continuation arrows.
- [Connectors](user/connectors.md): connector halves and pins.
- [Terminal strips](user/terminal-strips.md): terminal blocks and levels, accessories, jumper bars, strip pages.
- [PLC](user/plc.md): nodes, slots, channels, signals and the I/O list.
- [Circuits](user/circuits.md): ratings, wire and cable sizing, volt drop and protection.
- [Power](user/power.md): load budgets, diversity, peak, enclosure heat and the values they read.
- [Locations and functions](user/locations.md): locations, functions and their boxes.
- [Styles](user/styles.md): text styles, wire types, catalogues and project defaults.
- [Properties](user/properties.md): the Properties panel.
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

## Developer guides

- [Architecture](developer/architecture.md): crates and layers, the document model, the contracts.
- [Commands](developer/commands.md): generic and session commands, the runner, how to add one.
- [Adding a feature](developer/features.md): the folders a feature has in each crate, and its tests.
- [UI components](developer/ui-components.md): the components for values in panels and dialogs, and their gallery.
- [Testing and benches](developer/testing.md): the test layout, the slow set, `test-changed`, benches.
- [Building ECAD](developer/build.md): machine setup, build folders and profiles, Windows, Linux and WSL.
- [Guards](developer/guards.md): what each `cargo xtask` check prevents.
- [Localization](developer/localization.md): message ids, `tr!`, the catalogs, pending files and the review sheet.
- [The debugger and the inspector](developer/debugger.md): the live debugger and the inspector page.
- [Plugins for other programs](../plugins/README.md): the SolidCraft plugin of the panel link, its own workspace outside ECAD's.

## For agents

- [ecad-mcp](agents/mcp.md): the MCP tools, the agent gate and authorship.
- [Control protocol](agents/control-protocol.md): ECAD's control port.
- [Scripts](agents/scripts.md): a list of commands from a file or stdin, run without a client.
- [Command reference](agents/commands.md): how to get each command's parameters.

## Reference

- [Glossary](reference/glossary.md): the words used in everything a person sees, with their code names.
- [Translation glossary](reference/translation-glossary.md): the French and German for each term, and the words with two meanings.
- [File format](reference/file-format.md): the `.ecad` file as built.
- [Panel exchange file](reference/panel-exchange.md): the enclosure file ECAD writes for a 3D program.
- [Panel drawing file](reference/panel-drawing.md): what a 3D program writes back; the SolidCraft plugin writes it, ECAD can read it, and nothing uses it yet.
- [Speed](reference/benchmarks.md): what each step took in each version, on which machine, and how to time a build.
- [Design tokens](reference/tokens.md): every colour, size and line weight (read by the doc-sync tests).

## Design: decisions and why

- [Decisions](design/decisions.md): the binding decisions, by topic.
- [What ECAD is for](design/product.md): who it is for, its principles, what it fixes and what is out of scope.
- [Source layout](design/layout.md): the binding source layout.
- Why each part works the way it does: [agent access](design/agent.md), [cables](design/cables.md),
  [checks](design/checks.md),
  [defaults](design/defaults.md), [devices](design/devices.md), [history](design/history.md),
  [importing lists](design/lists.md), [interaction](design/interaction.md), [nets](design/nets.md),
  [numbering](design/numbering.md),
  [object model](design/object-model.md), [panel labels](design/panel-labels.md),
  [a panel from 3D](design/panel-from-3d.md), [side views of a cabinet](design/panel-side-views.md),
  [comb busbars, shapes and types on a panel](design/panel-items.md), [PLC](design/plc.md),
  [references](design/references.md), [saving](design/saving.md), [styles](design/styles.md),
  [terminal strips](design/terminal-strips.md), [UI](design/ui.md), [views](design/views.md).
