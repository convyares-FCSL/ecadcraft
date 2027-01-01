# ECAD crates: the overall structure

ECAD is one Cargo workspace (`crates/`, `apps/`, `tools/`). Every crate belongs to
one of the **layers** below, listed from the bottom up: a crate uses only crates of layers below its own. The full description
is in [`docs/developer/architecture.md`](../docs/developer/architecture.md); the binding decisions on names, crates, layers and
source layout are in [`docs/design/decisions.md`](../docs/design/decisions.md). ECAD is desktop-only: there is no web
build.

## The layers

| Layer | What it is |
|---|---|
| **Macro** | Macros that run while a crate is built. Used only by the crates that call them. |
| **Core** | What an ECAD project *is* and what it *means*, including how its drawing is defined, with no screen and no drawing engine. |
| **Canvas** | The drawing canvas: a page's shapes, picking and drawing them, and the page view. Knows nothing about projects. |
| **Engine** | The link between the project and its drawing: draws pages from the model, turns edits into transactions, runs commands. |
| **UI kit** | ECAD's widgets and screen look: how a value, button, table or panel looks. Knows nothing about projects. |
| **App** | The ECAD application: shell, workspaces, panels, dialogs, lists and tabs. |
| **Programs** | Things a person or agent starts: each a thin start. |
| **System** | The ways to a PLC, through another manufacturer's program or server. Knows nothing about projects. |
| **Dev** | Developer and test tools under `tools/`. Never shipped. |

## Who may use whom

An arrow means "uses". One already implied by the way through another crate is left out: `ecad-app` also uses `ecad-canvas`, for example.

```mermaid
flowchart TD
    subgraph Dev["Dev (never shipped)"]
        bench[ecad-bench]
        inspector[ecad-inspector]
        xtask[xtask]
    end
    subgraph Programs
        desktop[ecad-desktop]
        mcp[ecad-mcp]
    end
    subgraph App
        app[ecad-app]
    end
    subgraph Kit["UI kit"]
        widgets[ecad-widgets]
    end
    subgraph Engine
        engine[ecad-engine]
    end
    subgraph Canvas
        canvas[ecad-canvas]
    end
    subgraph Core
        style[ecad-drawing-style] --> electrical[ecad-electrical] --> file[ecad-file]
        electrical --> iso[ecad-iso] --> library[ecad-library]
        library --> file
        simulation[ecad-simulation] --> electrical
        plclink[ecad-plc-link]
        file --> store[ecad-store]
        file --> model[ecad-model]
    end
    subgraph Macro["Macro (build time)"]
        text[ecad-text-macros]
        merge[ecad-merge-derive]
    end
    subgraph System
        twincat[twincat-ads]
        opcua[ecad-opcua] --> plclink
    end
    bench --> app
    bench --> inspector
    inspector --> file
    desktop --> app
    desktop --> plclink
    desktop --> twincat
    desktop -. "feature opcua" .-> opcua
    mcp --> engine
    app --> engine
    app --> widgets
    app --> text
    engine --> canvas
    engine --> style
    engine --> simulation
    engine --> plclink
    widgets --> model
    model --> merge
```

Engine and UI kit are siblings: neither uses the other. The Programs may use each other. `xtask` uses no crate of ours, and nothing in the product uses a Dev crate. Only `ecad-desktop` uses `twincat-ads`, which uses no crate of ours, and `ecad-opcua`, which uses `ecad-plc-link` alone.

Inside Core the order is fixed: `ecad-model`, `ecad-store`, `ecad-file`, `ecad-library`, `ecad-iso`, `ecad-electrical`,
`ecad-simulation`, `ecad-plc-link`, `ecad-drawing-style`. A Core crate uses only Core crates before it in that list, so a
cycle cannot be written. The model defines what things are, electrical what they mean, the
simulation what a circuit does when it is tried, the PLC link how a PLC is talked to by name, and the drawing style how they look. The UI kit uses `ecad-model` for the canvas palette.

## Every crate

| Crate | Layer | Purpose |
|---|---|---|
| [`ecad-text-macros`](ecad-text-macros/README.md) | Macro | `tr!`: an on-screen message by its id, checked while the app is built. |
| [`ecad-merge-derive`](ecad-merge-derive/README.md) | Macro | `derive(Merge3)`: the three-way merge of a stored struct. |
| [`ecad-model`](ecad-model/README.md) | Core | The document, ops, transactions, history, merge, numbering, nets, the canvas palette. |
| [`ecad-store`](ecad-store/README.md) | Core | Bytes under the file: media, the writer lock, atomic replace. The only Core crate that touches the OS. |
| [`ecad-library`](ecad-library/README.md) | Core | The reader and checker of a library's source folder, and the `.ecadlib` file. |
| [`ecad-iso`](ecad-iso/README.md) | Core | The ISO library in the program: a library file made of `library/iso` while the program is built. |
| [`ecad-file`](ecad-file/README.md) | Core | The `.ecadproj` file: records, integrity chain, read, save, recover. |
| [`ecad-electrical`](ecad-electrical/README.md) | Core | The electrical rules, in ten parts: words, library, equipment, circuits, on the sheet, lists, panel, book, checks and commands. One folder per feature. |
| [`ecad-simulation`](ecad-simulation/README.md) | Core | Trying a circuit before it is built: what moves, what is live, what goes wrong, and tests of it. |
| [`ecad-plc-link`](ecad-plc-link/README.md) | Core | Talking to a PLC by the names of its variables, on a thread of its own. |
| [`twincat-ads`](twincat-ads/README.md) | System | The variables of a TwinCAT PLC by name, through the library TwinCAT installs on Windows. The one crate with `unsafe` code, in one module. |
| [`ecad-opcua`](ecad-opcua/README.md) | System | The OPC UA server of a PLC, for the PLC link. In a program only where it is built with the feature `opcua`. |
| [`ecad-drawing-style`](ecad-drawing-style/README.md) | Core | The look of a page on the model's definitions and the electrical rules. |
| [`ecad-canvas`](ecad-canvas/README.md) | Canvas | The drawing canvas: shapes, snaps, text, the drawing commands and undo, with the page view behind a feature. |
| [`ecad-engine`](ecad-engine/README.md) | Engine | The session: draws pages from the model, interaction, the generic command runner and the session commands, in feature folders. |
| [`ecad-widgets`](ecad-widgets/README.md) | UI kit | Widgets (controls, primitives, panels, tables, dialogs) and the screen tokens (`tokens`). |
| [`ecad-app`](ecad-app/README.md) | App | The application: shell, panels, dialogs, lists, the action table. |
| [`ecad-desktop`](../apps/ecad-desktop/README.md) | Programs | The desktop program: command line, window, start-up timing. |
| [`ecad-mcp`](../apps/ecad-mcp/README.md) | Programs | ECAD for agents over MCP, with a write gate. |
| [`ecad-bench`](../tools/ecad-bench/README.md) | Dev | The load benchmark (`cargo xtask bench`). |
| [`ecad-inspector`](../tools/ecad-inspector/README.md) | Dev | `ecadinspect`: look inside a `.ecadproj` file, text or web page. |
| [`ecad-xtask`](../tools/xtask/README.md) (`xtask`) | Dev | The project's own commands: `ci`, `layers`, `bench`, `demo`, `test-changed`. |

## The rules `cargo xtask layers` checks

- **Core has no UI and no drawing**: no `ecad-canvas`, no UI crate, nothing from a layer above it.
- **OS access only in `ecad-store`**: other Core crates may not use files, environment, processes, network, clocks or randomness.
- **Layer order**: each crate uses only what the layers and the Core order allow; nothing outside `tools/` uses a Dev crate, and a crate is under `tools/` exactly when it is Dev.
- **Engine and UI kit stay apart**, and `ecad-canvas` uses no other crate of ours; the engine and `ecad-mcp` build without its view.
- **`anyhow` only in Programs, `xtask` and `ecad-bench`**, none of which uses it at present; every other crate has its own error type.
- **No `tokio`** in any ECAD crate but `ecad-opcua`.
- **UI code uses `ecad-widgets` components**: no new raw `egui::TextEdit` or `ComboBox`.
- **Every crate has a README** with the standard sections (listed under [Reading a crate's README](#reading-a-crates-readme)) and the right `Layer:` line, and every file or
  folder its Contents names exists.
- **Comments carry no history**: no brief, design, lane, finding or pull request numbers, section marks, rulings or
  dates in the comments of any `src/` or of the built-in data (`defaults/*.toml` of a crate, `defaults.toml` of a library). History lives in git and
  `docs/`.

The other checks it makes are in [Guards](../docs/developer/guards.md).

To change a rule, edit the table in `tools/xtask/src/layers.rs` and the matching section of
[`docs/developer/architecture.md`](../docs/developer/architecture.md), and tell the owner: layers are a recorded
decision.

## Reading a crate's README

Each README is there so that a person or an agent can understand the crate without reading its code. In this order:

| Section | What it answers |
|---|---|
| **Purpose** | What is it, in plain words? |
| **What it is not** | What would you look for here in vain, and who does that? |
| **How it works together** | What happens, step by step, when something real is done: a file opened, a wire drawn, a click? |
| **Contents** | Which folder or file holds what? |
| **Must not depend on** | What may it never use? |
| **Key types** | Where do you start reading? |
| **How to test** | Which command, and where are the tests? |

To follow one edit through the program, read `ecad-app`, `ecad-engine`, `ecad-electrical`, `ecad-model` and `ecad-file` in that order.

## Working on a crate

Each README ends with how to test that crate. Everyday checks are scoped to what you changed
(`cargo xtask test-changed`); see [`HOW-WE-WORK.md`](../HOW-WE-WORK.md) for the full process and
[`docs/user/quick-start.md`](../docs/user/quick-start.md) to run the app.
