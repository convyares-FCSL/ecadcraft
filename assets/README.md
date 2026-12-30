# Assets

**What it is.** Files that are not code and are built into the programs, each with its licence beside it.

**What it is not.** Not the pictures in the documents ([`docs/images/`](../docs/images/README.md)), not test files
([`tests/`](../tests/README.md)), and not the icons in the app, which are drawn in code in `crates/ecad-widgets`.

## What is in it

| Folder | What it holds |
| --- | --- |
| [`icon/`](icon/README.md) | The app's icon: its drawings (SVG) and the PNG files made from them, one for each size |
| [`fonts/`](fonts/README.md) | IBM Plex Sans for the interface, Barlow Semi Condensed for pages, with their sources and checksums |

## What it may depend on

Nothing. `ecad-widgets` and `ecad-model` read the fonts when they are built, `ecad-app` the icon.

## Test or change it

An asset is our own work or openly licensed. Add its licence text beside it and its row in
[`ATTRIBUTION.md`](../ATTRIBUTION.md) in the same change. The fonts stay exactly as published: `cargo test -p ecad-widgets`
compares each file with its checksum.
