<div align="center">

# ECADCraft

**Open-source electrical CAD for the lone designer and the small team. You draw; it works out the rest.**

[![Rust](https://img.shields.io/badge/Rust-1.95%2B-b7410e?logo=rust&logoColor=white)](rust-toolchain.toml)
[![Platforms](https://img.shields.io/badge/desktop-Windows%20%7C%20Linux-2f6fb3)](docs/developer/build.md)
[![Licence](https://img.shields.io/badge/licence-MIT%20%2F%20Apache--2.0-3c873a)](#licence)
[![Status](https://img.shields.io/badge/status-alpha-d97706)](docs/roadmap.md)
[![CI](https://github.com/convyares-FCSL/ecadcraft/actions/workflows/ci.yml/badge.svg?branch=dev)](https://github.com/convyares-FCSL/ecadcraft/actions/workflows/ci.yml)

[Quick start](docs/user/quick-start.md) · [User guides](docs/README.md#user-guides) ·
[Roadmap](docs/roadmap.md) · [Contributing](CONTRIBUTING.md) · [Discussions](https://github.com/convyares-FCSL/ecadcraft/discussions)

<img src="docs/images/main-window.png" alt="ECADCraft's main window: the page list on the left, a motor control schematic on an A3 sheet in the middle, and the panels for the page, its checks and devices closed on the right" width="100%">

</div>

ECADCraft draws electrical schematics and panel layouts. It works out wires, nets, cables, cross-references and reports from
what you draw, instead of asking you to set up databases, projects and libraries first. Every project is one `.ecadproj` file
that records every change, so it opens anywhere, works offline, and is never a black box.

It is for the designer who draws control panels without a CAD administrator: one person, or a team of two or three. Why
and how: [What ECAD is for](docs/design/product.md).

> **Alpha, version 0.3.0.** You can take a job from the first page to an issued book and a panel layout, and most of what the app is
> meant to do is there. It is not for production drawings yet: the file format is still changing, and a file from one version may not
> open in the next until the format is fixed in 0.5.0, the planned beta and first public release. There is no installer or download:
> you [build it from source](#try-it), on Windows or Linux.

## What it does today

**Schematics**
- [Devices](docs/user/devices.md) with several symbols each, such as a coil and its contacts on other pages, with
  [cross-references](docs/user/references.md) and contact tables that follow every change. A built-in set of IEC symbols, and a
  [symbol builder](docs/user/library.md) for your own.
- [Wires](docs/user/wires.md) with numbers and potentials, [cables](docs/user/cables.md) from a slash across the wires, and
  [connectors](docs/user/connectors.md) with mating halves.
- [Terminal strips](docs/user/terminal-strips.md) with levels and jumper bars, and [PLC](docs/user/plc.md) nodes, slots, channels and
  networks, with an I/O list and an I/O test sheet.
- [Pages](docs/user/pages.md) with frames, title blocks, a cover and a contents page, printed in English, French or German.

**Panels**
- A [panel layout](docs/user/panel-layout.md) to scale: the mounting plate, the door and every side of the enclosure, inside and outside, with
  rails, trunking (slotted, closed, tray or your own type), comb busbars, cut-outs and fitted plates. A device can be round, stepped or a shape of your own. A depth
  view shows whether the door shuts, and a drilling drawing gives the holes.
- The [link to SolidCraft](docs/user/panel-3d.md): the enclosure's devices go to a 3D cabinet through a plugin, and the places, sizes and pictures come
  back onto the layout page.

**Checks and output**
- [Checks](docs/user/checks.md) of the wiring, tags, parts, ratings and panel. They point things out and never stop you, and each can be turned off.
- [Simulation](docs/user/simulation.md): run a circuit on its own pages, press its buttons, trip a breaker or cut a wire, see what is live and why
  something is off, and keep what you tried as tests.
- [Wire and cable sizing](docs/user/circuits.md), and [power budgets and enclosure heat](docs/user/power.md).
- [Reports](docs/user/reports.md) that follow the drawing: the BOM, a purchase list, wire, cable, terminal and connector lists, on a page or as CSV and
  Excel. [Label files](docs/user/labels.md) for ferrules and devices.
- [PDF, DXF and print](docs/user/publish.md), and [revisions](docs/user/releases.md) with a comparison and clouds round what changed.

**The app and the file**
- [Home](docs/user/projects.md#home) shows your projects as pictures. The [window](docs/user/workspace.md) has one top bar on Windows and Linux, and
  light, dark and full dark [themes](docs/user/drawing.md#themes). The guides are in the app, under Help.
- [Saving](docs/user/saving.md) is automatic: there is no Save button, and a [recovery journal](docs/user/recovery.md) keeps the last changes through a crash.
  The compact file keeps the whole [history](docs/user/history.md), with undo, branches and merge.
- The interface is in English, with [French and German](docs/user/projects.md#project-info-and-project-settings) as drafts no native speaker has checked.
- An AI agent can read a project and, when you allow it, draw in it. Its changes carry its name and can be undone as one
  session ([agent access](docs/user/agent-access.md)).

## What it does not do yet

- **Libraries and parts.** There are no library files to share between projects and no parts catalogue: you type a part's data yourself.
- **US style.** The built-in symbols are IEC; there are no US symbols or ladder pages.
- **Routing.** ECADCraft does not route wires through the trunking, so it does not know wire lengths from the panel or how full a run is.
- **Fault protection.** No earth loop, short circuit or selectivity calculation.
- **Other systems.** It exports DXF and takes a DXF as a background, but reads no other electrical CAD's projects. There is no macOS or web version.

What is planned, and for when: the [roadmap](docs/roadmap.md).

<table>
  <tr>
    <td width="50%"><img src="docs/images/panel-layout.png" alt="A panel layout page: the mounting plate with a DIN rail of devices and trunking, and the door with its buttons and lamp"></td>
    <td width="50%"><img src="docs/images/guides/panel-layout-drilling.png" alt="The top of a door's drilling drawing: three holes of 22.5 mm with their tags, measured from the door's corner"></td>
  </tr>
  <tr>
    <td align="center"><b>Panel layout</b>: plate and door, rails, trunking and devices at real size</td>
    <td align="center"><b>Drilling drawing</b>: the holes of a door, a side or a plate, measured from its corner</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/reports.png" alt="The Devices workspace's parts list, grouped by location, with the panel's rail, trunking and enclosure"></td>
    <td width="50%"><img src="docs/images/schematic-page.png" alt="A motor control schematic page with its column grid and title block, as it prints"></td>
  </tr>
  <tr>
    <td align="center"><b>Reports</b>: the parts list and other lists, worked out from the drawing</td>
    <td align="center"><b>Print-ready pages</b>: frames, references and title blocks</td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/simulation.png" alt="The Simulation workspace: the pump's control page with the contactor pulled in, its live wires in colour, and the motor turning on the Watch card"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><b>Simulation</b>: a circuit tried on its own pages before it is built</td>
  </tr>
</table>

## Try it

You need git, Rust through [rustup](https://rustup.rs) (it fetches the pinned toolchain by itself), and a C compiler and linker:

- **Windows 11:** the Visual Studio Build Tools with the "Desktop development with C++" workload.
- **Linux:** `build-essential` and `pkg-config` on Debian or Ubuntu.

The same commands work on both. The first build takes several minutes and several GB of disk.

```sh
git clone https://github.com/convyares-FCSL/ecadcraft.git
cd ecadcraft
cargo xtask demo                     # writes demo.ecadproj, a small motor control panel, and says where
cargo run --release -p ecad-desktop  # starts the app: Open project… for the demo, or New project
```

Then draw a first circuit with the [quick start](docs/user/quick-start.md). [Building ECAD](docs/developer/build.md) has the rest:
build settings, WSL and folder sizes.

## Contributing

Bug reports, tests, translations and features are all welcome, especially from people who draw panels for a living.

- **Questions:** [Discussions › Q&A](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/q-a).
- **Ideas and larger changes:** [Discussions › Proposals](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/proposals), before the code.
- **Bugs:** [Issues](https://github.com/convyares-FCSL/ecadcraft/issues/new/choose).
- **Security problems:** [private vulnerability reporting](https://github.com/convyares-FCSL/ecadcraft/security/advisories/new), never in public ([`SECURITY.md`](SECURITY.md)).

How to build, test and get a pull request reviewed: [CONTRIBUTING.md](CONTRIBUTING.md). What is being built right now:
the roadmap's [In progress](docs/roadmap.md#in-progress) section.

## Documentation

| For | Start here |
| --- | --- |
| Using ECAD | [Quick start](docs/user/quick-start.md), then the [user guides](docs/README.md#user-guides) by feature |
| Why it works the way it does | [What ECAD is for](docs/design/product.md), [Decisions](docs/design/decisions.md) |
| How the code is built | [The repository map](docs/repository.md), [Architecture](docs/developer/architecture.md), [crates and how they fit together](crates/README.md), [Testing](docs/developer/testing.md) |
| Agents and automation | [ecad-mcp](docs/agents/mcp.md), [control protocol](docs/agents/control-protocol.md) |
| The `.ecadproj` file | [File format](docs/reference/file-format.md) |
| What comes next | [Roadmap](docs/roadmap.md) |

Every document is listed in [`docs/README.md`](docs/README.md).

## What is in this repository

| Folder | What it holds |
| --- | --- |
| [`apps/`](apps/README.md) | The programs people run: the desktop app and the agent server |
| [`crates/`](crates/README.md) | The libraries the programs are made of, one job each |
| [`plugins/`](plugins/README.md) | Add-ons for other programs (SolidCraft) |
| [`docs/`](docs/README.md) | The roadmap, the user guides, the design and developer documents |
| [`tools/`](tools/README.md) | For developers, never shipped |

**[The repository map](docs/repository.md)** has every folder on one page, how the parts fit, and where to go to change something.

## Licence

ECADCraft is open source under the MIT License or the Apache License 2.0, at your option. That is why there are two licence files, `LICENSE-MIT` and `LICENSE-APACHE`; you can use either.

ECADCraft is Copyright (c) 2026 Carl von Ayres and the ECADCraft contributors. It began on [CADCraft](https://github.com/storytold/cadcraft), and its drawing canvas holds code adapted from it, so CADCraft's copyright notice ("ArtCraft Team and the CADCraft contributors") stays with us, as its licence requires: in [`licenses/cadcraft/`](licenses/cadcraft/LICENSE-MIT), in `NOTICE` and at the top of each adapted file.

The interface was inspired by [SolidCraft](https://github.com/tangency-labs/solidcraft). ECADCraft is an independent project, not affiliated with SolidCraft or ArtCraft.

Contributions are accepted under the same dual licence. Third-party notices are in `NOTICE` and `ATTRIBUTION.md`. `cargo xtask licences` checks the licence of every package the programs are built from.

ECADCraft is open source and developed with the backing of Fuel Cell Systems Ltd. The aim is a good electrical CAD that anyone can use and improve.
