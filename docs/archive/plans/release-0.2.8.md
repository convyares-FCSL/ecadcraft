Historical record (2026-12-01). Not current; see [reference/file-format.md](../../reference/file-format.md).

# Release 0.2.8: the format release

Status: Draft of December 2026, not built from: its work was done item by item from the [roadmap](../../roadmap.md), with a compact form instead of a freeze
Release ladder: [0.2.4 tidy-up](release-0.2.4.md) → [0.2.5 features](release-0.2.5.md) →
[0.2.6 UI](release-0.2.6.md) → 0.2.7 full parity → 0.2.8 format release → 0.3.0, the functional core done well: good structure,
a good build checked against the reference drawing pack, and the solid foundation `.ecadlib` builds on
([roadmap](../../roadmap.md)).

## Goal

Make the `.ecad` format ready to freeze at 0.3.0: the codec and compression, migration, snapshots decoupled
from the model, versioned built-in defaults, field-level ops and one written statement of what "frozen"
covers. The codec waits until here because the model may still move in 0.2.4 and 0.2.5.

## Decided

- **The container stays redb.** `.ecad` is ECAD's own structure built on redb; redb is pinned (`=4.5.0`) and
  ships upgrade paths, so a pinned version is a known format. A file of ECAD's own or SQLite (A2) are not
  pursued. The crash on damaged redb pages (B1) is fixed by 0.2.4's panic guard; this release adds the
  salvage test: a file with damaged redb pages opens read-only at what verifies, or is refused, and never
  crashes.
- **The CADCraft seam (A3).** From 0.2.5, new electrical interactions are ECAD tools that emit ops directly;
  existing tools are not rewritten. ECAD leaves CADCraft on a branch of its own
  ([leaving CADCraft](../briefs/083-leaving-cadcraft.md)), whose canvas work starts after this release. ECAD stays a focused 2D
  app, and any 3D comes through a SolidCraft plugin with drawings coming back here.
- **Architecture items placed elsewhere:** A4 (where command declarations live) in 0.2.4's typed-commands
  phase; splitting merge and connectivity out of ecad-model at 0.3.0 if build times justify it; A5 (the agent
  tool set) in 0.2.5, its allowlist in 0.2.4 (B9, B11).

## 1. Measure, then decide the codec

**Moved to 0.3.0 on 24 December (owner):** 0.2.9 to 0.2.14 still change what is stored, so the codec, the snapshots kept apart and
the inspector page (FIL-5, FIL-6, FIL-32) come last before the freeze. Field-level changes (FIL-9) follow DEV-30 in 0.2.9.

Recorded sizes of the large bench project (500 pages, 5,000 devices, 25,000 wires):

| History | Size | Recorded in |
| --- | --- | --- |
| lean, about 34,000 changes | 67 MB | [inspector design](../designs/029-inspector.md), section 1 |
| churned, about 170,000 changes | 134 MB | [saving](../../design/saving.md), "Why these times" |

The owner expects 20 to 30 MB with the chosen encoding and compression. The [encoding brief](eep-0003-binary-encoding.md)
estimates 25 to 35 MB, or 12 to 20 MB with Zstandard, for the churned project in its own container; that is not measured, and
the database adds to it. File size does not hold up any earlier release.

Today ([reference/file-format.md](../../reference/file-format.md)): one redb file; transactions are canonical
JSON (RFC 8785, codec `json/1`), snapshots are serde JSON chunks, both Zstandard level 1 when that is
smaller; hashes and chain values are over the uncompressed canonical JSON; `bin/1` is reserved, not built.
At the 0.2.3 end gate (release build) the large project churned to 128.5 MB for 170,000 transactions, ten
times that history to 1 GB (690 MB compacted); opening took 200–240 ms (the latest snapshot plus the tail, so
open time does not grow with history).

1. A bench column first: for medium and large, split file size and open time into JSON encode and decode,
   Zstandard, redb and the rest; the same for saving one transaction. Also try Zstandard at higher levels and
   with a trained dictionary on the same data (the cheapest change, no new codec).
2. Decide with the numbers: keep `json/1` (perhaps with a better Zstandard setting), or build `bin/1`.
   `bin/1` needs its own canonical form for hashing, a spec section, a codec flag on open, and loses files
   readable by eye; weigh that against size on long histories. The case is file size, not open speed. The
   binary-encoding proposal is the seed: [eep-0003-binary-encoding.md](eep-0003-binary-encoding.md).
3. Whatever is chosen is settled before the freeze. Before it, older files need not open.

## 2. Freeze readiness

The ledger model is right; the format is not freezable yet. These are the entry criteria for the freeze at
0.3.0, all in this release:

- **B3 Migration.** Every record-version bump strands existing files today. An upcast layer (a version `v` on
  each record and each op), a golden corpus of every released version, each of which opens fully and
  verifies after upcasting; the chain is checked on the stored bytes before upcasting (L).
- **B4 Snapshot chunks.** Chunks are serde's form of the live model types, so the model's shape is the file
  format; some model types lack `deny_unknown_fields`, and 314 fields carry `serde(default)`. Either chunk
  record types of their own, or chunks declared a rebuildable cache with a `chunk_format` number (cheaper,
  and fits "derived is never read back as fact") (M–L).
- **B5 The loaded-snapshot check.** Release builds skip the invariant check of a loaded snapshot. Measure it
  on large, then run it always or in the background (M).
- **B6 Versioned built-in defaults,** recorded in the project, and unparsable stored values shown as Checks
  rows rather than silently falling back: [versioned-defaults.md](../../briefs/091-versioned-defaults.md) (M).
- **A1 Field-level modify ops** (`SetDeviceField`) as the stored form for typed fields. Branches and merge are
  frozen deliberately, or marked experimental in the format.
- **Locations and functions as trees** (`+SITE+ROOM+CP1`), after A1: a parent on each list entry, per-entry
  ops for the lists, full designations read and written, moving and merging levels, and the tree reaching
  boxes, the panel layout, the BOM, title blocks, tags and Checks (slices S5–S9, about 12.5 days). Design,
  approved: [structure-tree-design.md](../designs/082-structure-tree.md).
- **Forward compatibility of stored words:** decided for v1
  ([forward-compatibility.md](../../briefs/088-forward-compatibility.md)).
- **A per-device digest in the panel exchange and drawing map files** (later item, if the format work leaves
  room): each device entry carries the SHA-256 of its canonical entry, and the map copies it, so a drawing from
  3D's **Show changes** can name a resized, re-parted or moved device (`-K01: changed`); today it names tags,
  additions and removals only. A new version of both file formats.
- **The salvage test** for damaged redb pages (above).
- **What a library part leaves in a project.** Parts come from `.ecadlib` files (EU, US, a company's own), never built
  in, and a project keeps its own copy of what it uses. An embedded symbol already records its library, its ID there,
  its version and a hash of its content (`Origin`); a part line (`PartLine`) holds only maker, part number, supplier,
  description, quantity, unit and pack. Take one real contactor and one cable and write down exactly what choosing each
  from a library leaves in the file: where it came from (library, ID, version, hash), its ratings and size, its
  connection points or cores, and its symbol. Then check that the frozen records can hold it, and that a part changed
  in its library can be told from one changed in the project. A design check with its record changes; the libraries
  themselves stay in 0.4.0.
- **Room for ladder drawings (US).** The feature is not placed in a release (roadmap); the frozen records must not
  stand in its way. Known today: a sheet's width and height are whole millimetres (`SheetSpec`), so an 11 × 17 in
  sheet (279.4 × 431.8 mm) can't be stored exactly; a reference is written as page and zone, page, column and row, or
  page and column (`ReferenceStyle`), never as a line number; and no record says a page is a ladder, where its rails
  are, or what its first line number is. Settle the sheet size before the freeze, and write down what a ladder page
  would add to the rest.
- **Drawing content the records can't hold yet** (owner; [leaving CADCraft](../briefs/083-leaving-cadcraft.md), section 3). The new
  tools that draw it come with that branch; the records and their operations are settled here:
  - a **fill** on a closed polyline and a circle: none, solid, 45° lines or dots, with its colour, and a spacing for
    lines and dots;
  - a **fill on trunking and cut-outs**, from their style: trunking solid light grey and cut-outs 45° lines by default;
  - **multi-line text:** one text with line breaks, one height and style;
  - **plain shapes in a title block** (`BlockItem`): the same shapes as a page and a symbol (`Primitive`);
  - **revision clouds and revision marks** that name their revision.
- **Each cable slash remembers which cores it shows.** Today the cores are worked out when it is drawn.
- **A printed language held by the project,** apart from the app's own language: the words printed on pages and reports.
- **What the other lanes must store.** The PLC, terminal, device and drawing lanes of 0.2.9 to 0.2.12 say which fields they need, and
  this release adds them together, so the record version moves once.
- **Polarity on connection points:** + or − where a point has one, so a reversed supply is caught.
- **One written statement of what "frozen" covers:** records and ops, chunks, meta, and the `.ecadlib` seams.
