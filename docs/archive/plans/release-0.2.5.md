Historical record (2026-12-01). Not current; see [roadmap.md](../../roadmap.md).

# Release 0.2.5: features

Status: Approved 2026-12-01, in progress
Release ladder: [0.2.4 tidy-up](release-0.2.4.md) → 0.2.5 features → [0.2.6 UI](release-0.2.6.md) →
[0.2.8 format release](release-0.2.8.md) → 0.3.0 ([roadmap](../../roadmap.md)).

## Goal

New features on the framework 0.2.4 leaves: a recovery journal, an agent tool set, languages, the panel layout
page, power, the potentials editor and DXF export.

## How the work runs

Each feature has its own `feature/0.2.5-<name>` branch and reaches `dev` by one PR after one review and one fix
round, as the [roadmap](../../roadmap.md) says. Panel layout and power get a design (with owner questions) before
their workers start. Datasheet values (sizes, dissipation, current) are typed on a device's part set until the
parts catalogue arrives in 0.4.0.

## Rule from this release

New electrical interactions are ECAD tools that emit ops directly, not CADCraft drawing diffs translated
afterwards (A3). Existing tools are not rewritten for it.

## Items

1. **Recovery journal for unsaved work (B7).** Unsaved work has no journal today, so a crash loses everything
   since the last save. Append pending transactions to a side journal every few seconds or transactions; on
   the next open, offer to replay it (the hash chain validates it). A crash should not lose an afternoon's
   work.
2. **An ECAD-domain agent tool set (A5).** Typed reads (project, nets from `Connectivity`, devices,
   references) and typed intent commands with `dry_run`, which returns the ops and a diff before committing,
   so agent behaviour can be tested without CADCraft. Builds on 0.2.4's agent allowlist and trimmed
   `list_commands` (B9, B11).
3. **Languages for the UI string table.** Every on-screen text gets a stable message id (`area.name`), read
   with `tr!`, which checks the id and its placeholders against `locales/en.json` at build time. French and
   German live beside it as JSON catalogs, each translation marked draft or checked; new messages arrive in
   one pending file per pull request and are folded in by hand on `dev`. `cargo xtask i18n` reports coverage
   and exports and imports a review sheet (.xlsx or CSV). The language is chosen in Settings ▸ Appearance
   (`ui.language`), per computer: Auto, English, Français or Deutsch. CADCraft's lookup takes an overlay
   catalog from the embedder, so ECAD's words drawn by CADCraft (prompts, command labels) translate too. The
   first-pass French and German are unchecked drafts; who checks them is still to be decided. Also fixed:
   ECAD's own panels were always drawn in English, whatever the language.
4. **Panel layout page.** A page type for the enclosure: plate and door, rails, trunking with fill %,
   cut-outs, dimensions, and devices placed from the schematic at real size. No routing, no 3D. A placed
   device may propose its location, as boxes do.
5. **Power.** The load tree traced from the drawing, budgets per source with peak and diversity, and
   enclosure heat from the devices on the panel layout (item 4).
6. **[Potentials editor](../briefs/075-potentials-editor.md).** The potentials table in project settings. Power's load tree
   traces supplies through potentials, so it lands with item 5.
7. **[DXF export](../briefs/081-dxf-export.md).** Pages as DXF beside PDF and Print Book, through CADCraft's DXF writer.
8. **[Agent panel and status](../designs/080-agent-panel.md).** The agent's status chip and popup, a right-rail Agent
   panel replacing the banner, the Agent access settings page; room for a later in-app chat.
9. **First link with SolidCraft: panel exchange file out, drawing underlay back.** An enclosure's devices (ids,
   tags, parts, sizes, placements) go to SolidCraft as a panel exchange file; a sheet's DXF and its drawing map
   come back as an underlay linked to its file, with a kept copy, Reload and device picks. ECAD itself still does
   no 3D. Design: [solidcraft-link-design.md](../designs/079-solidcraft-link.md).

Also in this release: the 60 s limit of the hostile-documents cable test is raised, since it ran out of time
under build load in the 0.2.4 end gate; `cargo deny` in `xtask lint` once storytold/craft-contrib#91 settles
the licences it would flag.

Not placed yet ([roadmap](../../roadmap.md)): tests and FAT, network, and title blocks built from elements.
