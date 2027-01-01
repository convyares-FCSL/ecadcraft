# What is in this repository

A short map: what each folder is for, and where to go to change something. How the parts work inside is in
[Architecture](developer/architecture.md); every folder linked here has a README of its own.

## The folders

```text
ecadcraft/
├── apps/                  the programs people start
│   ├── ecad-desktop/        the desktop app
│   └── ecad-mcp/            the agent server; it also builds the demo project
├── crates/                the libraries the programs are made of
│   ├── ecad-app/            the app's screens: panels, dialogs, lists, and the words in each language
│   ├── ecad-widgets/        buttons, tables, colours and icons
│   ├── ecad-engine/         links the project to its drawing, and runs commands
│   ├── ecad-canvas/         the drawing canvas: shapes, picking, the page view
│   ├── ecad-electrical/     the electrical rules: wires, cables, terminals, PLC, checks, reports
│   ├── ecad-drawing-style/  how symbols, text and title blocks look on a page
│   ├── ecad-iso/            the ISO library in the program, made of library/iso
│   ├── ecad-library/        the library file: made, checked and read
│   ├── ecad-file/           the .ecadproj file: read, save, recover
│   ├── ecad-store/          files on disk, and the lock against two writers
│   ├── ecad-model/          what a project is made of, its history and merge
│   └── ecad-text-macros/, ecad-merge-derive/   helpers used only while building
├── plugins/solidcraft/    the plugin that takes a panel to SolidCraft and back
├── tools/                 for developers, never shipped
│   ├── xtask/               the project's own commands: cargo xtask <command>
│   ├── ecad-bench/          measures speed
│   └── ecad-inspector/      shows what a project file holds
├── examples/              the demo project, as the commands that draw it
├── library/               the built-in symbols, one text file each
├── samples/               the list of sample projects Home offers; none yet
├── assets/                the fonts built into the app
├── tests/                 test files several crates share
├── licenses/              licence texts that travel with the app
└── docs/                  everything written: see below
```

## How the parts fit

Each part uses only the ones to its right, so an electrical rule never depends on a screen:

**programs** → **app** → **engine** → **electrical rules** → **file** → **model**

The canvas is under the engine and knows nothing about projects; the widgets are under the app. A person in the app and an agent through
`ecad-mcp` run the same commands. The full picture, with every crate, is in [the crates' page](../crates/README.md).

## Where do I change…

| To change | Go to |
| --- | --- |
| A panel, dialog, list or the ribbon | `crates/ecad-app/src/`, in the folder of its subject |
| A button, table or colour used everywhere | `crates/ecad-widgets/src/` ([UI components](developer/ui-components.md)) |
| A word on the screen, or its French or German | `crates/ecad-app/locales/` ([Localization](developer/localization.md)) |
| A command, for a person or an agent | [Commands](developer/commands.md) |
| A check, a report or an electrical rule | `crates/ecad-electrical/src/`, in the folder of its subject |
| What a project file stores | `crates/ecad-model` and `crates/ecad-file` ([File format](reference/file-format.md)) |
| The demo project | `examples/demo/commands.jsonl` |
| The example of a timer | `examples/two-pumps/commands.jsonl` |
| The 3D link | `plugins/solidcraft/` for SolidCraft's side, [Panel exchange file](reference/panel-exchange.md) for what passes between them |
| What the automatic checks run | `.github/workflows/`, and `tools/xtask/` for the project's own ([Guards](developer/guards.md)) |

A subject has the same folder name in each crate: `cables`, `plc`, `panel`, `wires`, `terminal_strips`.
[Adding a feature](developer/features.md) says what goes in each.

## The documents

| Folder or file | What it holds |
| --- | --- |
| [`docs/roadmap.md`](roadmap.md) | The one list of work, release by release |
| [`docs/user/`](README.md#user-guides) | How to use the app; the same guides are in Help |
| [`docs/developer/`](README.md#developer-guides) | How the code is built, tested and extended |
| [`docs/agents/`](agents/README.md) | For agents and scripts |
| [`docs/reference/`](README.md#reference) | Words, fields and file formats |
| [`docs/design/`](README.md#design-decisions-and-why) | Why things are the way they are |
| [`docs/briefs/`](briefs/README.md) | How work still to come is to be built |
| [`docs/archive/`](archive/README.md) | History, as written |
| [`HOW-WE-WORK.md`](../HOW-WE-WORK.md), [`CONTRIBUTING.md`](../CONTRIBUTING.md) | The working rules, and how to take part |
| [`SECURITY.md`](../SECURITY.md), [`ATTRIBUTION.md`](../ATTRIBUTION.md), [`NOTICE`](../NOTICE) | Reporting a weakness, and credit for other people's work |

Folders that start with a dot hold settings: `.github` the automatic checks, `.cargo` and `.config` the build and the tests, `.claude` the agents
that help with the code.
