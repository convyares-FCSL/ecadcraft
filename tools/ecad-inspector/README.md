# ecad-inspector

Layer: Dev

## Purpose
A developer tool for looking inside a `.ecadproj` file, or a library's `.ecadlib`, without changing it: text views on the command
line, and a web page served on this machine. It never ships, and no product crate depends on it.

## What it is not
- **Not a repair.** It shows damage and mends nothing. The program itself opens what is sound of a damaged file.
- **Not a view of the drawing.** It shows records, steps and sizes, not pages.
- **Not the debugger in the window.** That one looks at the project that is open, and is `ecad-app`'s (`developer/`).

## How it works together
Someone wants to know what step 1,200 changed. `FileSource` opens the file for reading and checks the chain. The question goes to `protocol::handle`
as JSON, and an answer in JSON comes back: the step, raw and in words. The page in the browser asks over a WebSocket (`serve`), and the command line
asks for the text views (`cli`, `text`). `serve` listens on this computer alone, for whoever has the token it printed. Verify reads the whole file, so
it runs on a thread of its own.

A library has tables and no steps: the page shows **Tables** for it, each row raw and readable, and the command line `tables`. Its rows are read by
`ecad_library::file::Shown`.

## Contents
- `protocol`: a versioned JSON protocol (`PROTOCOL_VERSION`), handled by `handle`, which does no I/O.
- `source`: a file opened read-only (`FileSource`, behind the `Source` trait), chain check on load, Verify on a background thread.
- `sizes`: what a file is made of, by kind of record, in the file and as JSON; the page, the text view and `ecad-bench` use it.
- `serve`: `ecadinspect serve`, the page and the protocol over a WebSocket on 127.0.0.1.
- `text`, `cli`: `ecadinspect <file> <view>`, the text views.
- `page/index.html`: the inspector page (HTML and JavaScript, allowed for developer tools; it escapes every value it shows).
- `src/bin/ecadinspect.rs`: the program.

## Must not depend on
Dev may use any crate; this one uses `ecad-file`, `ecad-library`, `ecad-model` and a WebSocket crate. Nothing here
writes a project file. Left out: drawing checks and attaching to a running app.

## Key types
`source::Source`, `source::FileSource`, `protocol::handle`.

## How to test
```bash
cargo test -p ecad-inspector
```
Tests are in `tests/all/`. To run the tool, see [`docs/developer/debugger.md`](../../docs/developer/debugger.md) ("The inspector").
