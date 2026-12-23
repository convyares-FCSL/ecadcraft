# Open briefs

Work not started or in progress: release briefs, briefs with their design specs, and draft briefs for work
put off. Each says its status and, where one is set, its release. The [roadmap](../roadmap.md) is the one
list of work: a brief says how an item is built, and never holds one the roadmap does not. A brief is approved before work starts; when the work is done its still-true facts
go into the current docs and the brief moves to the [archive](../archive/README.md). Draft briefs are named
by topic; a brief gets a number when it is approved.

## Release briefs

| Release | Brief | Status |
| --- | --- | --- |
| 0.2.5 | [Features](release-0.2.5.md) | Released |
| 0.2.6 | [Good to draw with, good to print](release-0.2.6.md) | Released |
| 0.2.7 | [Full parity](release-0.2.7.md) | Approved |
| 0.2.8 | [The format release](release-0.2.8.md) | Draft |

## Briefs and drafts

| Brief | What | Release | Status |
| --- | --- | --- | --- |
| [058 Paged reports](058-paged-reports.md), [design](058-paged-reports-design.md) | Each report sheet a page of its own, updated per sheet | 0.2.6 | Draft |
| [Leaving CADCraft](leaving-cadcraft.md) | Outputs and shell onto `craft-libs`, one canvas crate of our own for pages, symbols and title blocks | beside 0.2.x, merged in 0.3.0 | Approved, not started |
| [Upstream sync policy](upstream-sync-policy.md) | Path categories and a sync script for upstream merges | with the 0.2.4 sync | Draft |
| [EEP-0003: compact binary encoding](eep-0003-binary-encoding.md) | A `bin/1` codec; the seed of the codec decision | 0.2.8 | Draft |
| [Versioned built-in defaults](versioned-defaults.md) | Numbered built-in sets a project names | 0.2.8 | Draft |
| [Forward compatibility of stored words](forward-compatibility.md) | Words from newer builds, and importing other tools' files | 0.2.8 | Draft |
| [Potentials editor](potentials-editor.md) | The potentials table in project settings | 0.2.5 | Approved |
| [Small code follow-ups](code-follow-ups.md) | Definition hash into the model, an explicit branch seed | not placed | Draft |
| [DXF export](dxf-export.md) | Pages as DXF | 0.2.5 | Approved |
| [SolidCraft link design](solidcraft-link-design.md) | Panel exchange file out, a linked DXF underlay with a device map back | 0.2.5 | Approved |
| [Agent tool set](agent-tools-design.md) | Typed reads, `connectpoints`, `dry_run` on `execute` | 0.2.5 | Approved |
| [Agent panel and status](agent-panel-design.md) | The agent popup, the Agent panel, Settings ▸ Agent access; the banner goes | 0.2.5 | Approved |
| [Recovery journal design](recovery-journal-design.md) | A side journal of unsaved transactions, offered for replay on open | 0.2.5 | Approved |
| [Ratings from parts](ratings-from-parts.md) | A part's library entry sets a device's rating | with the parts catalogue | Draft |
| [Company standard file](company-standard-file.md) | A house standard from a file, and more defaults as data | with libraries | Draft |
| [Panel layout: the parts still to build](panel-layout-remaining.md) | Devices list columns, the Wires Show link, the fill pill, the delete-enclosure prompt | not placed | Draft |
| [Checkpoints and Save a Copy As](checkpoints.md) | Faster opening of long histories; a copy with a new project ID | on hold | Draft |
