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
  `crates/craft-plugin/wit/plugin.wit` at tag `v0.54.1` (MIT OR Apache-2.0), copied unmodified as SolidCraft's
  plugin guide says to; its copyright and licence notice is `wit/NOTICE`. Nothing else of SolidCraft is copied.
- The only `unsafe` is the Component Model glue wit-bindgen generates from that file, alone in
  `plugin/src/bindings.rs`, which allows `unsafe_code` for itself; the workspace denies it, so the hand-written
  code (`guest.rs`, the host over SolidCraft's imports, included) cannot use it. ECAD's `cargo xtask layers`
  refuses `unsafe` or its allowance in any other Rust file of the repository.
- Licence: MIT OR Apache-2.0, as the repository.

## What it does

| Entry | Effect | What it does |
| --- | --- | --- |
| `import` | edit | Reads a panel exchange file, given as its text (`exchange`) or as a file name in the approved folder (`file`). Checks `format`, `version` and the fingerprint, and refuses in words an id not shaped as ECAD writes it, a device on a rail the file does not hold, or a size below zero. Makes the enclosure's walls, the mounting plate, the door, the rails and trunking, and one component per device: a box of its size at its placement, named by tag, with its part number and the property `ecad.device` = its ECAD id. A device with no size is a 50 mm placeholder (property `ecad.placeholder`); a device not in panel yet stands in a row on the enclosure's floor line, 20 mm right of it. One run is one undo step. |
| `drawing` | edit | Reads the components as they are now (after any moves in 3D) and makes a drawing `Panel <location>`: the plate's front view and the door seen from outside, at the largest ISO scale at which each whole view fits its half of the sheet (A3 unless `paper` says otherwise), so a box moved past the plate shrinks the drawing rather than running off it. Projects each device's box to an outline and writes each drawn device's tag as DXF text centred in it (layer `ECAD-TAGS`, 1.8 to 3.5 mm high, for other DXF viewers: ECAD hides that layer and draws the tags from the map) and each view's title (`Mounting plate`, `Door`) as text under the view on the layer `ECAD-TITLES`, 3.5 mm high, which ECAD shows, then writes `<name>.dxf` and `<name>.map.json` into the approved folder (`name` defaults to the location, `+CP1`), with `built_from` = the export's fingerprint, each view's `scale` (paper mm per real mm, as SolidCraft reports it: 0.2 for 1:5) and a device with no tag given no tag in the map, and `devices` = each device's place, size and part as exported and as they are in 3D now (its box, on the face it was imported on, and its part number), so ECAD can name one that was changed on either side, and returns the map (and the DXF with `include_dxf: true`). The sheet has no title block; SolidCraft has no sheet without its border, so the map's `drawing_area` is the views and their titles with 2 mm round them, kept 12 mm inside the paper's edges (inside the 10 mm border), and ECAD crops the border off. Its `message` says how many devices it drew and names any placed device it could not. |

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

The plugin has no network access and touches no file outside the approved folder. A file refused because the
folder was not approved is reported with the approval it needs.

**Limits of one run.** At 4000 commands, `import` handles a panel of up to about 1,300 devices and refuses a
larger one before building anything (a unit test keeps the manifest's `host_calls` and the plugin's count equal).
A plugin's reply is at most 1 MiB: SolidCraft refuses a sheet whose DXF alone is larger at `drawing.export`, and
`drawing` refuses, in words and before writing any file, a reply that would pass it (with `include_dxf: true`,
run it again without and read the files).

## Run

From the Plugins menu (or the Model tab's Plugins group), in a new design: **ECAD Panel › import**, give the
exchange file's name (`+CP1.panel.json`), lay the panel out, then **ECAD Panel › drawing**.

An agent with SolidCraft's MCP server calls `plugin.inspect` on the package folder, then `plugin.run` with the
hash, `entry: "import"` and `params: {"exchange": <the JSON ECAD's panelexport returned>}`, and later
`entry: "drawing"` with `params: {"files": false, "include_dxf": true}`; it passes the reply's `dxf` and `map` to
ECAD's `underlay`.

Without the SolidCraft window, `ecad-solidcraft-draw <folder> <exchange file> <plugin .zip> [<name>]` (in the
`e2e` crate) runs the SolidCraft step headless: it installs the plugin into `<folder>/plugins` with only
`<folder>` granted (it copies the `.zip` there first, as SolidCraft reads only inside the folders it is allowed),
imports the file, writes the DXF and map there and prints the import's and the drawing's messages. It leaves the
person's own SolidCraft, its plugins and approvals alone. It waits at most 120 s for each SolidCraft reply and
then stops, naming the step and SolidCraft's log (`solidcraft.log` in the folder).

## Tests

- Unit tests (the exchange reader, with a real ECAD export in `plugin/tests/fixtures/` so the fingerprint stays ECAD's, the 3D layout, the projection, the map, the tags and view titles added to the DXF, and both entries end to end against a stand-in
  host): `cargo test -p ecad-solidcraft-plugin`.
- The round trip, end to end, `cargo test -p ecad-solidcraft-e2e -- --ignored`: builds the package, drives
  ECAD's `ecad-mcp` (as an agent) and `solidcraft-cli mcp --headless`, exports a small panel, imports and draws
  it with the plugin, places the drawing in ECAD and checks it by relations (outlines inside the plate view,
  order and spacing at one scale, the DXF's plate edges where the map puts them, a door device placed off the
  door's centre inside the door's edges on the side and at the distance it was placed, every placed device's tag as
  DXF text inside its outline, each view's title as DXF text under it, a drawing area holding every outline inside the sheet's border, every placed device on the
  underlay page, the status `from data` (the best a drawing placed from data reaches: nothing out of date or
  unknown) and then `out of date` after a change). It is in the slow set (about a minute with the build, a few
  seconds after) and skips, saying why, when SolidCraft (`SOLIDCRAFT_CLI`) or a built `ecad-mcp` (`ECAD_MCP`, or
  `cargo build -p ecad-mcp` in `ecad/`, debug or release) is missing. **A skipped run still shows as `ok`**: run
  it with `-- --ignored --nocapture` to see the `skipped:` line. It writes only in
  `C:\dev\ecad-try\plugin-e2e` (`ECAD_PLUGIN_E2E_DIR` elsewhere), the one folder it grants the plugin.

ECAD's CI does not build this folder.
