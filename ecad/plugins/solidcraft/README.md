# ECAD panel plugin for SolidCraft

A SolidCraft plugin that builds an ECAD enclosure in 3D and draws it back for ECAD. It is the SolidCraft side of
the panel link: ECAD writes a **panel exchange file** (`+CP1.panel.json`, **Export for 3D** or `panelexport`);
this plugin builds the panel from it; after the person has laid it out in 3D, the plugin makes the sheet and
writes `<name>.dxf` and its **drawing map** `<name>.map.json`, which ECAD places as an underlay page
(**Place drawing from 3D** or `underlay`). The steps a person follows are in the user guide
[Panel layout in 3D](../../docs/user/panel-3d.md); both files are described in
[Panel exchange file](../../docs/reference/panel-exchange.md).

- Its own Cargo workspace, outside ECAD's. It uses no ECAD crate: the two JSON formats are the whole contract.
- A SolidCraft **command plugin** for the plugin interface `craft:plugin@0.2.0` (world `command-plugin`),
  checked against SolidCraft 0.54.1. The interface file `wit/plugin.wit` is SolidCraft's published
  `crates/craft-plugin/wit/plugin.wit` at tag `v0.54.1` (MIT OR Apache-2.0), copied as SolidCraft's plugin guide
  says to. Nothing else of SolidCraft is copied.
- Licence: MIT OR Apache-2.0, as the repository.

## What it does

| Entry | Effect | What it does |
| --- | --- | --- |
| `import` | edit | Reads a panel exchange file, given as its text (`exchange`) or as a file name in the approved folder (`file`). Checks `format`, `version` and the fingerprint. Makes the enclosure's walls, the mounting plate, the door, the rails and trunking, and one component per device: a box of its size at its placement, named by tag, with its part number and the property `ecad.device` = its ECAD id. A device with no size is a 50 mm placeholder (property `ecad.placeholder`); a device not in panel yet goes in a row beside the enclosure. One run is one undo step. |
| `drawing` | edit | Reads the components as they are now (after any moves in 3D) and makes a drawing `Panel <location>`: the plate's front view and the door seen from outside, at the largest ISO scale that fits (A3 unless `paper` says otherwise). Projects each device's box to an outline, writes `<name>.dxf` and `<name>.map.json` into the approved folder (`name` defaults to the location, `+CP1`), with `built_from` = the export's fingerprint, and returns the map (and the DXF with `include_dxf: true`). |

Cut-outs are not built in 3D; `import` says how many it left out.

### In 3D

World X is the plate's x and world Z its y, from the plate's bottom-left corner; devices stand out from the plate
towards the door, at negative world Y, so SolidCraft's front view shows the plate as ECAD's panel layout page
does. The door is drawn as the operator sees it; a door device's body is on its inside and shows dashed in the
door view.

## Build

Needs Rust's `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`; no WASI: SolidCraft
links none). From this folder:

```sh
cargo build --release --target wasm32-unknown-unknown -p ecad-solidcraft-plugin
cargo run -p ecad-solidcraft-pack -- <target-dir>/wasm32-unknown-unknown/release/ecad_solidcraft_plugin.wasm <out-dir>
```

`ecad-solidcraft-pack` wraps the module as a WebAssembly component (the `wit-component` crate, so no separate
tool is installed) and writes the package folder `<out-dir>/ecad-panel/` (`plugin.json`, `ecad-panel.wasm`) and
`<out-dir>/ecad-panel.zip`. Check it:

```sh
solidcraft-cli plugin check <out-dir>/ecad-panel
```

## Install and approve

Install the `.zip` in SolidCraft (**Preferences › Plugins › Install plugin…**, or `plugin.install`). The install
screen asks for:

- **The folder `panel`**, read and write: where the plugin reads `*.panel.json` and writes `<name>.dxf` and
  `<name>.map.json`. Approve only the folder you export to.
- **Commands per run: 4000.** A run makes about three SolidCraft commands per device. SolidCraft's own ceiling
  is 256, so raise **Max plugin host calls** to 4000 in **Preferences › Plugins** first (headless:
  `"max_host_calls": 4000` in the file given to `solidcraft-cli --plugin-limits`).

The plugin has no network access and touches no file outside the approved folder.

## Run

From the Plugins menu (or the Model tab's Plugins group), in a new design: **ECAD Panel › import**, give the
exchange file's name (`+CP1.panel.json`), lay the panel out, then **ECAD Panel › drawing**.

An agent with SolidCraft's MCP server calls `plugin.inspect` on the package folder, then `plugin.run` with the
hash, `entry: "import"` and `params: {"exchange": <the JSON ECAD's panelexport returned>}`, and later
`entry: "drawing"` with `params: {"files": false, "include_dxf": true}`; it passes the reply's `dxf` and `map` to
ECAD's `underlay`.

Without the SolidCraft window, `ecad-solidcraft-draw <folder> <exchange file> <plugin .zip> [<name>]` (in the
`e2e` crate) runs the SolidCraft step headless: it installs the plugin into `<folder>/plugins` with only
`<folder>` granted, imports the file and writes the DXF and map there. It leaves the person's own SolidCraft,
its plugins and approvals alone.

## Tests

- Unit tests (the exchange reader, the 3D layout, the projection, the map and the entries against a stand-in
  host): `cargo test -p ecad-solidcraft-plugin`.
- The round trip, end to end, `cargo test -p ecad-solidcraft-e2e -- --ignored`: builds the package, drives
  ECAD's `ecad-mcp` (as an agent) and `solidcraft-cli mcp --headless`, exports a small panel, imports and draws
  it with the plugin, places the drawing in ECAD and checks it by relations (outlines inside the plate view,
  order and spacing at one scale, the DXF's plate edges where the map puts them, every placed device on the
  underlay page, the status current and then out of date after a change). It is in the slow set (about a
  minute) and skips, saying why, when SolidCraft (`SOLIDCRAFT_CLI`) or a built `ecad-mcp` (`ECAD_MCP`, or
  `cargo build -p ecad-mcp` in `ecad/`) is missing. It writes only in `C:\dev\ecad-try\plugin-e2e`
  (`ECAD_PLUGIN_E2E_DIR` elsewhere), the one folder it grants the plugin.

ECAD's CI does not build this folder.
