# Incorporated CADCraft

The CADCraft (upstream) commit this repository incorporates. It is tracked separately from the
ECAD product version (the `version` in `ecad/Cargo.toml`) and from the document format versions in
`ecad-file` (the record version `ecad_file::SCHEMA_VERSION` and the container version
`ecad_file::schema::CONTAINER_VERSION`). See
`ecad/docs/developer/architecture.md`.

Repository: `https://github.com/storytold/cadcraft` (branch `main`, untagged)
Commit: `e07c3f0c11f5bf5e6c1101c3f6fc6f41cafd1236` (CADCraft main, "Add Finnish interface language (#1246)", 2026-12-04)

Each upstream sync PR (`upstream-sync/<date>`) updates the `Commit:` line, and
`cargo xtask patches` (run from `ecad/`) checks every file changed since this commit outside
`ecad/` against [`UPSTREAM-PATCHES.md`](UPSTREAM-PATCHES.md). That file also names the upstream files
ECAD compiles unchanged by `#[path]` (upstream's control server), which the sync checks too.
