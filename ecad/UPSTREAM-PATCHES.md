# Files changed outside `ecad/`

Every file in the upstream tree that differs from the incorporated CADCraft commit
([`UPSTREAM.md`](UPSTREAM.md)) is listed here. `cargo xtask patches` fails if a changed file is
missing. Code patches are marked in the source with `// ECAD-SEAM(owner):`.

## ECAD-owned files outside `ecad/`

These are ours. On upstream merges, conflicts are resolved by keeping ours.

| File | Why |
| --- | --- |
| `README.md` | ECAD repository front page |
| `CONTRIBUTING.md` | How to contribute to ECADCraft: build, test, house rules, clean room, review (GitHub shows it on the repository page and on new issues and pull requests) |
| `SECURITY.md` | ECAD's security policy: private vulnerability reporting on this repository, what counts, what to expect (replaces upstream's, which points to CADCraft's advisories) |
| `.github/pull_request_template.md` | ECAD's pull request template |
| `.github/ISSUE_TEMPLATE/bug_report.yml` | ECAD's bug report form |
| `.github/ISSUE_TEMPLATE/feature_proposal.yml` | ECAD's feature proposal form |
| `.github/ISSUE_TEMPLATE/config.yml` | Points questions and proposals to Discussions, security reports to private reporting |
| `.git-blame-ignore-revs` | Commits `git blame` skips: the ECAD workspace reformat (PR #46) |
| `.github/workflows/ci.yml` | CI: quick ECAD check (fmt, clippy, fast tests of changed crates and their dependents) on PRs into `dev`; full CADCraft and ECAD suite on PRs into `main`, pushes to `main` and by hand (ECAD tests through cargo-nextest, sharded; large bench on the gate); pushes to `dev` build the quick check's cache; actions pinned to commit hashes; every checkout with `persist-credentials: false` |
| `.github/workflows/release.yml` | Disabled: upstream's release pipeline, which passes signing secrets to an unpinned reusable workflow in another organisation. Its schedule and push triggers are removed and both jobs carry `if: false` |
| `.github/workflows/nightly.yml` | Disabled with `false &&` in its job guard: upstream's nightly pipeline, not used by ECAD |
| `.github/workflows/nightly-sign.yml` | Disabled with `false &&` in its job guard: upstream's nightly signer, not used by ECAD |
| `.github/workflows/house-rules.yml` | Removed: it calls an upstream reusable workflow the repository's actions policy blocks, so it failed at start-up on every pull request that touched `AGENTS.md` or `CLAUDE.md` |
| `.github/workflows/packaging-lint.yml` | `persist-credentials: false` on its checkouts (the workflow is disabled in this repository) |
| `.github/dependabot.yml` | Only GitHub Actions pins, weekly, into `dev`; upstream's daily root Cargo updates removed (root dependencies arrive with the upstream sync) |
| `NOTICE` | Shared with upstream: the ECADCraft section (copyright and licence of the `ecad/` directory and these upstream changes) after the CADCraft block; on upstream merges keep upstream's text and ours |
| `ATTRIBUTION.md` | Shared with upstream: ECAD's rows for the embedded IBM Plex Sans and Barlow Semi Condensed faces under `ecad/assets/fonts/` (ECAD keeps these fonts in its own repository), the README screenshots under `ecad/docs/images/`; on upstream merges keep upstream's rows and ours |
| `AGENTS.md` | `## This repository`: the `unsafe` line names the one exception, the SolidCraft plugin's generated WebAssembly glue (`ecad/plugins/solidcraft/plugin/src/bindings.rs`, outside the workspaces; `cargo xtask layers` refuses `unsafe` anywhere else); on upstream merges keep upstream's text and this line |
| `Cargo.toml` | The egui family and winit at the commits `ecad/Cargo.toml` uses, so CADCraft's crates build the same way in both workspaces |
| `Cargo.lock` | The same commits as `Cargo.toml` |

## Upstream files ECAD compiles unchanged

ECAD builds these upstream files into its own crates by `#[path]`, without changing them. They are
not patches, so `cargo xtask patches` does not list them, but each upstream sync checks what
upstream changed in them, as it does for the patched files below.

- `apps/cadcraft/src/control_server.rs`: CADCraft's loopback control server (port, token, request
  bounds and replies). `ecad-canvas` compiles it as `view::control_server`
  (`ecad/crates/ecad-canvas/src/view.rs`) and `ecad-app` starts it from the agent bridge when the control
  channel is turned on. A change to its `start` signature, its request or reply shapes, or its
  bounds changes ECAD's control channel (`ecad/docs/agents/`).
- `apps/cadcraft/src/system_animations.rs`: whether the system asks for reduced motion. `ecad-canvas` compiles it as
  `view::system_animations` and `ecad-desktop` reads it.

## Code patches to upstream crates: the generic extension interface

Capabilities X1-X7, X8 (Tool Sets tabs supplied by the embedder), X9 (overlay marks drawn by a
document's owner), X10 (a section of the Properties palette drawn by the embedder), US2
(CADCraft's interface font set as a value the embedder extends), US4 (a catalog overlay the embedder supplies), MS1 (the canvas drawn multisampled, at the embedder's sample count) and US1 (CADCraft's drawing
embedded in a window the embedder draws). One shape, one marker (`ECAD-SEAM(owner)`), nothing
ECAD-specific: the interface passes drawings, handles, command ids and provenance. Documents
without an owner behave exactly as before.

| File | Capability | What changes |
| --- | --- | --- |
| `crates/engine/src/ext.rs` | X2-X7, X9 | **new file**: `DocumentOwner` trait, `Extensions` registry, start check (`refuse_start`, `Start`: the owner may refuse a command or a LISP evaluation before it starts, added with the 0.15.1 sync), commit gate, history/save/close/drag hand-over, provenance records, owner-aware `Session::doc_unsaved`, `close_needs_prompt`, `has_unsaved_work`, `active_owned` (whether the active document has an owner); a busy owner's refused commit is undone with `restore_drawing`; X9: `Mark`, `MarkShape`, `DocumentOwner::overlay` (default none) and `Session::owner_overlay` (drawable marks only, at most `MAX_MARKS`; a busy or panicking owner draws none) |
| `crates/engine/src/lib.rs` | X2-X4 | `pub mod ext`; `Session::ext` field |
| `crates/engine/src/session/execute.rs` | X2-X4 | start check before the command runs; gate at the `execute` commit point, before LISP undo grouping, with no engine undo step for owned documents; `undo`/`redo` hand-over (before upstream's REFCLOSE undo barrier) |
| `crates/engine/src/session/interactive.rs` | X2, X3, X7 | start check before an interactive command begins, also on the `launch_interactive` path (a command started with its machine already built, as PASTETABLE does); gate at the `finish` commit point (after the transparent-command return, before LISP undo grouping; a LISP host command ending there still rebases the routine's undo step); a new top-level interactive command starts with nothing recorded; drag preview contribution |
| `crates/engine/src/lisp.rs` | X2 | start check in `lisp_start`, the one entry of every LISP evaluation (command-line expressions, loaded files, `c:` commands), before the drawing changes |
| `crates/engine/src/cmd.rs` | X1 | `set_extension_commands`: embedder commands appended to the registry |
| `crates/engine/src/cmd/file.rs` | X5 | QSAVE/SAVEAS hand-over; CLOSE/CLOSEALL tell the owner, and stop with the document still open when the owner fails (CLOSEALL still forgets the LISP state of the documents it closed before) |
| `crates/engine/src/cmd/edit.rs` | X4 | UNDO options other than a count (Mark, Back, BEgin, End, Auto, Control) are reported as unsupported on owned documents |
| `crates/engine/src/autosave.rs` | X5 | owned documents are not autosaved as drawings |
| `crates/engine/src/cmd/modify/transform.rs` | X6 | provenance for COPY and the copy forms of MOVE-family transforms (`transform_entities`); upstream's group copy is skipped on an owned document (its groups are its owner's) |
| `crates/engine/src/cmd/clipboard.rs` | X6 | COPYCLIP reported with its serial; PASTECLIP provenance; upstream's group copy is skipped on an owned document |
| `crates/ui-egui/src/closing.rs` | X5 | close and quit prompts ask the session (owner-aware); quit still waits first for a busy file provider |
| `crates/ui-egui/src/chrome.rs` | X5 | file tab unsaved marker asks the session (owner-aware) |
| `crates/ui-egui/src/canvas.rs` | X9, US1 | US1: without `Embedding::idle_typing`, keys reach the command line only while a command prompts (or its options menu is open); without `Embedding::canvas_menus`, a right-click on the drawing while no command runs opens no shortcut, grip or snap menu, is not Enter (a quick click does not repeat the last command) and is kept for `CadApp::take_secondary_click`; right-click during a command is unchanged. X9: the drawing area paints the active document's overlay marks (`owner_mark_shapes`: a ring, dot or square centred on a drawing position, at a constant size on screen, after the drawing and before grips and previews); a plain drawing has none, so it is drawn as before |
| `crates/engine/tests/ext_owner.rs` | tests | **new file**: owner interface tests, including the start check (commands and LISP refused before the drawing changes; a table pasted from the clipboard asks first; plain drawings unaffected; a panicking check refuses and recovers) overlay marks (`the_owner_draws_overlay_marks`: plain drawings have none; undrawable marks dropped; capped; busy or panicking owner draws none; asking changes nothing) and copies of a group (`copies_on_an_owned_document_copy_no_groups_but_still_report_provenance`: COPY and PASTECLIP add no group to an owned document and still report each copy; a plain document still gets a new group) |
| `crates/engine/tests/ext_commands.rs` | tests | **new file**: extension command registration test |
| `crates/ui-egui/src/palettes.rs` | X8, X10 | Tool Sets tabs supplied by the embedder (`ExtraToolTab` of `ExtraToolGroup`s of `ExtraTool`s): shown after Drafting and Modeling, each with collapsible groups of text buttons; a click is queued, never started; without extra tabs the strip and palettes are unchanged; X10: `properties_section` calls `CadApp::owner_properties` under its header, before CADCraft's own rows; without it the palette is unchanged |
| `crates/ui-egui/src/lib.rs` | X8, X10, US1 | US1: `Embedding { chrome, idle_typing, canvas_menus, style }` (default all on: CADCraft's interface unchanged), `CadApp::embedding`, `CadApp::ui_embedded` (everything `ui` does, the drawing filling the given `Ui`), `CadApp::take_secondary_click`; without `chrome`, `draw` paints only the drawing area and CADCraft's dialogs and protective prompts (`draw_overlays`, split out of `draw` unchanged); without `style`, `ui_frame_begin` installs none of CADCraft's interface fonts (nor the faces for names' scripts) and applies no visuals (canvas colours still set); the drawing-text font provider (`drawing_fonts::install`) is installed either way, since it is not a look. Without `chrome`, the drawing is still declared to the UI runtime as the window's document canvas (`framework::host_canvas`, as the docked view does), so the command line keeps Enter, the arrows and the edit keys while nothing is focused; the runtime's dialogs (`run_framework_dialogs`) are drawn in `draw_overlays`, the window edges only with chrome. X8: `CadApp::extra_tool_tabs` (empty by default) and the click queue, `CadApp::take_tool_requests` (each click returned once); X10: `CadApp::owner_properties`, a section of the Properties palette drawn by the embedder (`None` by default); MS1: `CadApp::set_wgpu_with_samples` (`set_wgpu` is it with 1) |
| `crates/ui-egui/src/gpu.rs` | MS1 | MS1: `GpuTarget::samples`; `install_with_samples` builds the canvas pipelines for a render pass with that many samples per pixel (`install` is it with 1, so CADCraft is unchanged); `supported_samples(adapter, formats, wanted)`: `wanted` when the adapter offers it for every format, else 1. ECAD turns on 4× multisampling so lines and filled text have smooth edges on screen. The hairline under thin wide-polyline bands in `crates/render/src/draw.rs` stays: CADCraft still draws with one sample |
| `crates/ui-egui/tests/owner_overlay.rs` | tests | **new file** (X9): marks keep their screen size at every zoom and sit on their drawing position; marks off the drawing area or off any screen are left out; an owned drawing asks its owner every frame and drawing the marks changes nothing |
| `crates/ui-egui/tests/toolsets_extra.rs` | tests | **new file**: without extra tabs Drafting and Modeling are unchanged; an extra tab shows its groups, queues a click once without starting it, and keeps the selection; a tab named like a built-in one is ignored |
| `crates/ui-egui/src/theme.rs` | US2 | font definitions builder: `font_definitions(language) -> egui::FontDefinitions` is the font set `install_fonts` installs (upstream's `cached_language_fonts`, read once per language: system UI font, CJK, Arabic, Korean and craft-fonts fallbacks for the language); `load_fonts(ctx, fonts)` gives a set to the UI runtime (`craft_ui::fonts::load`), as `install_fonts` does. An embedder extends the set (ECAD puts IBM Plex Sans first) and loads it itself |
| `crates/ui-egui/src/framework.rs` | US1 | `widget_has_keyboard` is public: an embedder's own keys follow CADCraft's rule (a widget other than the drawing has the keyboard), since the runtime keeps the drawing focused as the window's document canvas; `escape_pressed` is public and `take_escape` is new (the key and the window's cancel, taken so the command line does not act on it too), since the runtime keeps a bare Escape out of egui's input; `close_path_with` is new (the root window's close path with the host's own quit decision), since the runtime keeps the close request out of egui's input and ECAD's quit closes its project before CADCraft's quit asks |
| `crates/ui-egui/tests/embedded_view.rs` | tests | **new file** (US1): `Embedding::default()` draws CADCraft's window and idle typing starts a command; without chrome only the drawing is drawn, in the rect given; without idle typing `L` + Enter starts nothing while a prompt still takes `10,10`; without canvas menus an idle right-click opens no menu, a quick one is not Enter (the last command is not repeated), it is reported once, and right-click during a command is unchanged |
| `crates/ui-egui/tests/font_definitions.rs` | tests | **new file** (US2): after `install_fonts` the fonts in use equal `font_definitions` for English and Japanese; the builder's result is an independent value |
| `crates/ui-egui/src/i18n.rs` | US4 | catalog overlay for an embedder: `Overlay` (language, context, English in; translation or `None` out), `set_overlay` (once per process). `tr`, `tr_menu` and `count` ask the overlay first, then the built-in catalog; with no overlay set, lookups are unchanged. for ECAD's own French and German catalogs, so that its words drawn by CADCraft (prompts, command labels, the ECAD Tool Sets tab) translate too |

Not yet covered by provenance (copies through them are refused by the adapter until added):
ARRAY, grip copy (`gripcmds.rs`), ROTATE/SCALE through other code paths, PASTEBLOCK,
and any other command that creates entities from existing ones (see the census in the experiment
report). COPYBASE, CUTBASE and PASTEORIG go through the same clipboard copy and paste as
COPYCLIP and PASTECLIP, so they are covered. MIRROR goes through `edit_entities` (`mirror_entities`), so its copies carry provenance.

Paths CADCraft 0.15.1 added that change a drawing outside the commit gate or keep engine undo
steps of their own are refused on owned documents by the start check instead (the ECAD adapter's
`REFUSED_COMMANDS` and `LISP_REFUSED`): the Block Editor (BEDIT, BSAVE,
BSAVEAS, BCLOSE), in-place reference editing (REFEDIT, REFSET, REFCLOSE), and LISP (expressions
typed at the command line, APPLOAD, the LISP command, `c:` commands and `(command …)` routines).

The sync to CADCraft 0.19.0 needed no new seam points; the three
conflicting files (`execute.rs`, `interactive.rs`, `file.rs`) keep the same hand-overs, ordered
before upstream's LISP `U` handling and save options. Paths CADCraft 0.16.0 to 0.19.0 added that
change a page all reach the commit gate, and the ECAD adapter records or refuses them:
- BREAK and TRIM keep the object's handle for one piece (#2545). The adapter refuses a commit
  that changes an object with an electrical meaning in place while adding objects without
  provenance, as it refuses a replacement; on plain drawing they are recorded.
- OOPS brings back erased objects with their old handles. The adapter records it when it brings
  back only plain drawing removed by the last erase on the same page, and refuses it, with a
  reason, otherwise (`ecad-engine/src/oops.rs`).
- `-ARRAY` copies carry provenance (the transform copy path) and are recorded as copies; MINSERT
  of an ECAD symbol is refused by the gate, and BLOCK stays refused, so MINSERT has nothing else
  to insert on an ECAD page.
- The Find and Replace and TEXTEDIT windows run commands, so they pass the gate.

The sync to CADCraft main at `414e54428` (the 0.21.0 line) added two seam points and kept the rest
in place: `launch_interactive` (the start path PASTETABLE takes) gets the start check and the
fresh command record, and the drawing-text font provider (`drawing_fonts::install`) is installed
also when the embedder owns fonts and style. Upstream's own file access check (automation roots
in `file_access`) runs before the start check; ECAD's headless session sets no roots, so its agent
gate decides which files a command may name.

The sync to CADCraft main at `e07c3f0c1` (2026-12-04) brought the craft-ui runtime (CADCraft's
interface now runs on it). Four seam points changed with it: `ui_embedded` declares the drawing to
the runtime as its document canvas, `framework::widget_has_keyboard` tells an embedder whether a field (not the
drawing) has the keyboard, `framework::escape_pressed` and `take_escape` read and take the window's Escape, and `theme::load_fonts` loads an embedder's font set through
the runtime. `register_faces` also clears the per-thread font lookup caches upstream added, and
the seam tests that draw CADCraft's window install the runtime (`framework::install_headless`)
as upstream's own tests do. ECAD's desktop host installs the runtime and calls its frame hooks; its own close
handling stays, so the runtime's close path is not used. Paths this sync added that change a drawing
(`-hatch`, `layout.newarea`, `qleader`, array live edits) all end at `execute` or `finish`, so at
the gate. COPY and PASTECLIP now copy whole groups with their objects; on an owned document they do
not, since its groups are its owner's (an ECAD page refuses any group change it did not make). Save's check for a file changed on disk and the
drawing lock files (WHOHAS) sit behind the QSAVE/SAVEAS hand-over and apply only to `.dwg`, `.dxf`
and `.dwt` files, never to an ECAD page.

**Candidate to offer upstream later (not implemented):** CADCraft 0.18.0's UI panic
guard autosaves open drawings through `autosave::plan_with`, which skips owned documents (X5), so
an ECAD page's unsaved work is not saved when the UI panics (the app keeps running, so the
project can still be saved). A generic `DocumentOwner::emergency_save` hook would close that gap.

**Fix to offer upstream (not a patch here):** `crates/ui-egui/src/canvas/rebuild.rs`
has wasm-only dead code: `Request`, `MeshRequest` and `run` are used only by the native background
rebuild, so a wasm32 build warns that their fields and `run` are never read (an error under
`-D warnings`). A `#[cfg(not(target_arch = "wasm32"))]` on them, or the wasm path using them, would
fix it. Our CI's `cadcraft-wasm` job runs without `-D warnings` because of it; once the fix lands
upstream, that job goes back to denying warnings.

## Code patches to upstream crates: PDF window culling

Generic and not ECAD-specific: a page of a `pages` plot writes only what lies in its window. To
be offered upstream to CADCraft.

| File | What changes |
| --- | --- |
| `crates/io/src/pdf.rs` | `marks` skips a polyline, fill, mask or point primitive whose page-point bounds miss the plot area grown by its stroke width and `CULL_MARGIN_PT` (`outside_plot_area`); infinite lines and images are unchanged. Each page of a `pages` plot builds the whole model, so before this every page's content stream held every page's geometry and the file grew with pages squared. The page clips to the same area, so what shows is unchanged |
| `crates/io/src/tests.rs` | tests: a page of a `pages` plot holds only its window's paths; 20 pages are at most 2.2 times 10; a culled page's content stream equals that of its sheet plotted alone; a wide stroke whose edge reaches the window and text running into it are kept, text wholly outside is culled; a plot without a window draws everything |

## Code patches to upstream crates: the canvas

Generic, nothing ECAD-specific; offered upstream with US1 and US2. Defaults are unchanged: without `register_faces` the font table is as before, and
`Embedding::default()` still draws the viewport label.

| File | Seam | What changes |
| --- | --- | --- |
| `crates/fonts/src/ttf.rs` | US3 (embedder fonts) | `EmbeddedFace { family, style, bytes }` and `register_faces(&'static [EmbeddedFace]) -> Result<(), FacesAlreadyRegistered>`, called once at start-up: the faces are listed like the embedded craft-fonts fonts (in place of an installed file of the same stem, never of a font in the user's own folders, kept by a rescan) and found by family name, the regular face by the family alone and the others by family and style (`Db::embedder_face`); a second call is refused and the first faces stay; registering bumps the font generation and empties the per-thread lookup caches (a name looked up before may be one of these faces). `embedder_faces()` lists them |
| `crates/fonts/tests/embedder_faces.rs` | tests | **new file** (US3): unregistered, nothing is listed or found; a registered face is found by family and by family and style; a second call is refused, not a panic, and the first faces stay; a rescan keeps them |
| `crates/ui-egui/src/canvas.rs` | US1 (one line) | the viewport label (`+ \| Top \| 2D Wireframe`) is drawn only with `Embedding::chrome`: an embedder without CADCraft's chrome labels its own view |
| `crates/ui-egui/tests/embedded_view.rs` | tests | `the_viewport_label_is_drawn_only_with_cadcrafts_chrome`: drawn with the default and with chrome on, not without |

## Build fixes to upstream code

Upstream code that does not build with the dependency pins of the incorporated CADCraft commit. Drop each row once
upstream has the same fix.

| File | What changes |
| --- | --- |
| `apps/cadcraft-web/src/host.rs` | `receive_open` takes the opened document's name as an `Option`, as craft-web-host's `Message::Open` gives it with the pinned craft-libs; no name opens as `Drawing.dxf`. Without it the web app does not build for wasm32 |
