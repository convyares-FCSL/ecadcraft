<div align="center">

# ECADCraft

**Open-source electrical CAD for the lone designer and the small team. You draw; it works out the rest.**

[![Rust](https://img.shields.io/badge/Rust-1.95%2B-b7410e?logo=rust&logoColor=white)](ecad/rust-toolchain.toml)
[![Platforms](https://img.shields.io/badge/desktop-Windows%20%7C%20Linux-2f6fb3)](ecad/docs/developer/build.md)
[![Licence](https://img.shields.io/badge/licence-MIT%20%2F%20Apache--2.0-3c873a)](#licence)
[![Status](https://img.shields.io/badge/status-pre--alpha-d97706)](ecad/docs/roadmap.md)
[![CI](https://github.com/convyares-FCSL/ecadcraft/actions/workflows/ci.yml/badge.svg?branch=dev)](https://github.com/convyares-FCSL/ecadcraft/actions/workflows/ci.yml)

[Quick start](ecad/docs/user/quick-start.md) · [User guides](ecad/docs/README.md#user-guides) ·
[Roadmap](ecad/docs/roadmap.md) · [Contributing](CONTRIBUTING.md) · [Discussions](https://github.com/convyares-FCSL/ecadcraft/discussions)

<img src="ecad/docs/images/main-window.png" alt="ECADCraft's main window: the page list on the left, a motor control schematic on an A3 sheet in the middle, and the page's properties on the right" width="100%">

</div>

ECADCraft draws electrical schematics and panel books. It works out wires, nets, cables, cross-references and reports from
what you draw, instead of asking you to set up databases, projects and libraries first. Every project is one `.ecad` file
that records every change, so it opens anywhere, works offline, and is never a black box.

It is for the designer who draws control panels without a CAD administrator: one person, or a team of two or three. Why
and how: [What ECAD is for](ecad/docs/design/product.md).

> **Pre-alpha.** The file format and the model are still changing, and a file from one build may not open in the next until
> the format freezes at 0.3.0. Don't use it for production drawings yet. ECADCraft runs natively on Windows and Linux; there
> is no web build. It is built on the [CADCraft](https://github.com/storytold/cadcraft) drawing engine.

## What works today

**Drawing and the project**
- One `.ecad` file per project: save, a lock against two writers, recovery from a damaged file, and an undo history saved
  with the project, with branches. A [recovery journal](ecad/docs/user/recovery.md) keeps unsaved work through a crash.
- Devices with several symbols each, wire numbers and potentials, cross-references that follow renumbering, continuation
  arrows across pages, connectors with mating halves, and a symbol builder.
- Cables from a slash across wires, with cores, traditional and fan views, and a cable manager.
- Terminal strips and their pages; PLC racks, cards, channels, signals and an I/O list.
- Page types, frames, title blocks and generated front pages.

**Panel, power and output**
- A [panel layout](ecad/docs/user/panel-layout.md) page: enclosure, plate and door, DIN rails, trunking with fill, cut-outs,
  dimensions, and devices placed from the schematic.
- Rule checks, wire and cable ratings, the parts list and other [reports](ecad/docs/user/reports.md), and the PDF book.
  [DXF export](ecad/docs/user/publish.md) of every page.
- In 0.2.5: [power budgets and enclosure heat](ecad/docs/user/power.md), a
  [potentials editor](ecad/docs/user/wires.md#the-potentials-table), the link to SolidCraft for
  [3D panel layout](ecad/docs/user/panel-3d.md) (export, a SolidCraft plugin, and the 2D drawing placed back),
  [French and German](ecad/docs/user/projects.md#project-info-and-project-settings), and an
  [Agent panel](ecad/docs/user/agent-access.md#the-agent-panel) in the app.

**For agents and developers**
- An MCP server (`ecad-mcp`) with typed reads and dry runs, so an AI agent can read a project and, when you allow it, draw in
  the running app. Its changes are recorded under its own name and can be undone as one session
  ([agent access](ecad/docs/user/agent-access.md)).
- A read-only debugger, the `ecadinspect` file inspector, and a load benchmark.

Not yet: symbol libraries and a parts catalogue (0.4.0), tests and FAT sheets, network pages, and DWG.

<table>
  <tr>
    <td width="50%"><img src="ecad/docs/images/panel-layout.png" alt="A panel layout page: the mounting plate with a DIN rail of devices and trunking, and the door with its buttons and lamp"></td>
    <td width="50%"><img src="ecad/docs/images/panel-3d.jpg" alt="A page holding the 2D drawing of the panel built in SolidCraft, with the plate and door views"></td>
  </tr>
  <tr>
    <td align="center"><b>Panel layout</b>: plate and door, rails, trunking and devices at real size</td>
    <td align="center"><b>Back from 3D</b>: SolidCraft builds the panel and its drawing comes back to a page</td>
  </tr>
  <tr>
    <td width="50%"><img src="ecad/docs/images/reports.png" alt="The Devices workspace's parts list, grouped by location, with the panel's rail, trunking and enclosure"></td>
    <td width="50%"><img src="ecad/docs/images/schematic-page.png" alt="A motor control schematic page with its column grid and title block, as it prints"></td>
  </tr>
  <tr>
    <td align="center"><b>Reports</b>: the parts list and other lists, worked out from the drawing</td>
    <td align="center"><b>Print-ready pages</b>: frames, references and title blocks</td>
  </tr>
</table>

## Try it

You need Rust through [rustup](https://rustup.rs) (the toolchain is pinned, so rustup fetches the right one), a C compiler
and linker, and git.

```sh
git clone https://github.com/convyares-FCSL/ecadcraft.git
cd ecadcraft/ecad
cargo xtask demo                     # writes a small demo project
cargo run --release -p ecad-desktop  # then open the demo, or start a new project
```

The [quick start](ecad/docs/user/quick-start.md) walks through a first circuit, and
[Building ECAD](ecad/docs/developer/build.md) covers machine setup, Linux packages and build folder sizes.

## Contributing

Bug reports, tests, translations and features are all welcome, especially from people who draw panels for a living.

- **Questions:** [Discussions › Q&A](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/q-a).
- **Ideas and larger changes:** [Discussions › Proposals](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/proposals), before the code.
- **Bugs:** [Issues](https://github.com/convyares-FCSL/ecadcraft/issues/new/choose).
- **Security problems:** [private vulnerability reporting](https://github.com/convyares-FCSL/ecadcraft/security/advisories/new), never in public ([`SECURITY.md`](SECURITY.md)).

How to build, test and get a pull request reviewed: [CONTRIBUTING.md](CONTRIBUTING.md). What is being built right now:
the roadmap's [In progress](ecad/docs/roadmap.md#in-progress) section.

## Documentation

| For | Start here |
| --- | --- |
| Using ECAD | [Quick start](ecad/docs/user/quick-start.md), then the [user guides](ecad/docs/README.md#user-guides) by feature |
| Why it works the way it does | [What ECAD is for](ecad/docs/design/product.md), [Decisions](ecad/docs/design/decisions.md) |
| How the code is built | [Architecture](ecad/docs/developer/architecture.md), [crates](ecad/crates/README.md), [Testing](ecad/docs/developer/testing.md) |
| Agents and automation | [ecad-mcp](ecad/docs/agents/mcp.md), [control protocol](ecad/docs/agents/control-protocol.md) |
| The `.ecad` file | [File format](ecad/docs/reference/file-format.md) |
| What comes next | [Roadmap](ecad/docs/roadmap.md) |

Every ECAD doc is listed in [`ecad/docs/README.md`](ecad/docs/README.md). The ECAD code is in [`ecad/`](ecad/); the root of
the repository is the CADCraft engine, whose own docs stay under [`docs/`](docs/) (its [`ROADMAP.md`](ROADMAP.md) is the
engine's, not ECAD's).

## Licence

ECADCraft is open source under the MIT License or the Apache License 2.0, at your option. That is why there are two licence files, `LICENSE-MIT` and `LICENSE-APACHE`; you can use either.

ECADCraft is built on CADCraft. CADCraft's copyright notice ("ArtCraft Team and the CADCraft contributors") stays in both files and in `NOTICE`, as its licence requires. The ECADCraft layer (the `ecad/` directory and the upstream changes listed in `ecad/UPSTREAM-PATCHES.md`) is Copyright (c) 2026 Fuel Cell Systems Ltd and the ECADCraft contributors.

Contributions are accepted under the same dual licence. Third-party notices are in `NOTICE` and `ATTRIBUTION.md`.

ECADCraft is open source and developed with the backing of Fuel Cell Systems Ltd. The aim is a good electrical CAD that anyone can use and improve.

## Acknowledgements

Built on [CADCraft](https://github.com/storytold/cadcraft) (MIT / Apache-2.0) by the ArtCraft Team and the CADCraft
contributors. Its original licence and copyright notices are kept in [`NOTICE`](NOTICE), [`LICENSE-MIT`](LICENSE-MIT) and
[`LICENSE-APACHE`](LICENSE-APACHE). The ArtCraft name and logos in `docs/brand/` are trademarks of the ArtCraft Team and are
not covered by the open-source licence.

## Contact

Use [Discussions](https://github.com/convyares-FCSL/ecadcraft/discussions) for questions and proposals,
[Issues](https://github.com/convyares-FCSL/ecadcraft/issues) for bugs, and the
[private security advisory](https://github.com/convyares-FCSL/ecadcraft/security/advisories/new) for vulnerabilities.
