# Licences of other people's code

**What it is.** Licence texts that must travel with ECADCraft because code it holds or a library it uses asks for it.

**What it is not.** Not ECADCraft's own licence ([`LICENSE-MIT`](../LICENSE-MIT) or [`LICENSE-APACHE`](../LICENSE-APACHE)),
and not the full list of what we use: that is [`ATTRIBUTION.md`](../ATTRIBUTION.md), with the notices in
[`NOTICE`](../NOTICE). A font's licence is beside the font, in [`assets/fonts/`](../assets/fonts/README.md).

## What is in it

- `allowed.json`: the licences a package we use may have, and the exceptions by package, each with its reason and whether the owner
  has said yes or it is `waiting`. `texts` names the folders here that hold the texts of packages which bring none, by version, and `left_out` the
  files of a package that are not given out with it. `cargo xtask licences` checks every package against it.
- `accesskit-0.25.2/`, `alloc-stdlib-0.3.0/`, `clipboard-win-5.4.1/`, `krilla-0.8.2/`, `lyon-1.0.19/`, `profiling-1.0.18/`, `spirv-0.4.0/`,
  `zune-inflate-0.2.54/`: the texts of libraries whose published package brings none, from their repositories.
- `appimage-runtime-20251108/`: the licences of the small program every AppImage starts with and of the libraries in it, one of them under the LGPL, as
  their repositories have them; `holds.json` lists them, and `SOURCE.txt`, which is ours, says where their source is. Only the AppImage carries them.
- `async-opcua-0.20.1/`: the Mozilla Public License 2.0 of the library that talks to the OPC UA server of a PLC, which only a program built with
  the feature `opcua` holds.
- `cadcraft/`: the licence of CADCraft, which ECADCraft began on and whose code the drawing canvas still holds in part.
- `egui-fonts/`: the licences of Hack and Ubuntu Light, two fonts that the interface library builds into the programs.
- `jpeg-encoder-0.7.1/`: the licences of the library that writes JPEG pictures, one of them from the Independent JPEG Group.
- `option-ext-0.2.0/`: the Mozilla Public License 2.0 of a small helper of the library that finds the user's folders.

## What it may depend on

Nothing.

## Test or change it

Keep each text exactly as its author published it. When a library changes version or goes, change its folder here, its row in
`ATTRIBUTION.md`, its name in `allowed.json` and its part of `NOTICE` together.
