Historical record (2026-12-01). Not current; see [agents/mcp.md](../../agents/mcp.md).

# Agent tool set: design

Status: Approved by the overseer 2026-12-01 (all four points); built on `feature/0.2.5-agenttools`, in review
Brief: [release-0.2.5.md](../plans/release-0.2.5.md), item 2. Builds on the agent gate and `list_commands` in
[../agents/mcp.md](../../agents/mcp.md) and [../agents/commands.md](../../agents/commands.md).

## What an agent gets

An agent reads the project through typed read commands and changes it through typed intent commands. Every
intent command can be run with `dry_run`: it answers with the ops it would record and what they change, and
records nothing. All of it is generic commands (declared in `ecad-electrical`, one `Entry` each), so it needs no
CADCraft session and is tested without one.

## No second command path

The tool set is commands, not new MCP tools. They are listed by `list_commands`, described by
`describe_command` (params, reply schema, `read` or `write`) and run by `execute`, through the same gate,
allowlist, write gate, one-transaction cap and agent authorship as today. The command line, scripts and the
control channel reach them the same way. The one new thing at the edge is the `dry_run` argument of `execute`
(below).

## Typed reads

All four are generic read commands (`Access` read), so they run with writes off.

| Read | Command | State |
| --- | --- | --- |
| Project | `project` (new) | name, project properties, pages in book order (id, number, title, type, folder), folders, and counts of devices, wires, cables and nets; the head transaction |
| Nets | `nets`, `net` | exist; read from `Connectivity` (wires, connection points with labels, continuations, numbers, potential, wire type, pages), paged |
| Devices | `devices` | exists; its row gains the device's connection points (id, label) and its representations' pages, so an agent can find what to wire without `ecadinspect` |
| References | `references` | exists (cross references between a device's representations, paged) |

`ecad_project` keeps only what is not in the document and so cannot be a command: file, read-only reason,
whether writes are on, the agent name, head, unsaved changes. Its device, wire, cable and net lists go: they
are the commands above (no compatibility before v1). Its reply gets a typed struct and schema like a command
reply.

## Intent commands

An intent says what the agent wants in electrical words; the command works out the ops (ECAD tools emit ops
directly, the release rule). The existing generic edits are already intents and get `dry_run` with no change:
`setprop`, `deviceprops`, `devicedelete`, `connect`, `disconnect`, `cablenew`, `cableedit`, `cableremove`,
`cablecores`, `setlocation`, `setfunction`, `link`, `unlink`, `wirenumber`, `potential`, `wiretype`, `jumper`,
`renamepage`, `movepage` and the rest of the `GENERIC` list.

One new intent fills the gap an agent hits first: wiring two devices needs `wire` today, a session command that
draws on the CADCraft page.

- **`connectpoints {from, to, via?}`** (new, write): one wire between two connection points on one page. The
  route runs from `from` to `to`, through the `via` points when given, else straight or one bend (horizontal
  first). Ops: `CreateWire` and `AddRoute` with both ends on the connection points, as `wire` records when both
  clicks land on points; the numbering pass numbers it in the same transaction. Refused in its own words when
  the points are on different pages, are the same point, are already joined by a wire, or the join would short
  two potentials. Reply: the wire, its route, its net and wire number.

No new op and no `.ecad` change: `project` and the `devices` row are replies only; `connectpoints` records ops
that exist.

## `dry_run`

`execute {command, params, dry_run: true}` runs a generic command up to its commit and stops:

1. The declaration runs as now on a `Cx` (the indexes it touches are put back afterwards, as for a refusal).
2. The ops go through everything a commit adds (the generated-page refusal, the rack page, the numbering pass)
   and are tried by the ledger without recording (`Ledger::trial`: the commit's own checks and passes, then reverted), so a dry run refuses
   exactly what the commit would refuse, in the same words.
3. The reply is read from the document as it would be (`Answer::Committed` sees the applied document).

It answers:

```json
{
  "dry_run": true,
  "label": "Connect -K1:A1 to -X1:3",
  "ops": [ ... each op in its `.ecad` form ... ],
  "diff": {
    "added":   [{"kind": "wire", "id": "…", "text": "W-K1:A1 → -X1:3", "page": "…"}],
    "changed": [{"kind": "device", "id": "…", "text": "-K1"}],
    "removed": [],
    "nets":    {"joined": [{"before": [{"number": null, "points": ["-K1:A1"]}, …], "after": {…}}],
                "split": [], "renumbered": [{"points": [...], "from": "12", "to": "13"}]}
  },
  "reply": { ... the command's own reply, as it would be ... }
}
```

The diff reads the ops as objects once (`ecad_model::merge::state::objects_of`, named with `name_of` as the merge
preview names them); the net part compares the nets of the connection points those objects reach, before and
after. The document before is copied once per dry run. The project, its head, its unsaved count, its indexes, its conflicts and the
drawing are unchanged; `ecad_history` shows nothing.

Rules:

- `dry_run` runs with writes off too: it records nothing. The allowlist and the file-parameter refusal still
  apply.
- A read command with `dry_run` answers its reply with `ops: []`.
- A session command (`wire`, `place`, `newpage`, a CADCraft drawing command) refuses `dry_run`: "Refused:
  `<command>` needs the drawing session and cannot be dry-run; generic commands can (describe_command marks
  them `dry_run: true`). Nothing was changed." `list_commands` and `describe_command` gain a `dry_run` flag.
- A command that writes a file (`bom` with `path`, `plcexport`) dry-runs without writing it.

## Where the code goes

- `ecad_engine::generic::plan`: the one path from a generic command's params to its ops, for the commit and the
  dry run alike. The transaction is then committed (`Project::apply_edit`) or tried (`Project::trial_edit`), which
  share the commit's refusals and added ops; the ledger's `trial` shares `commit_extended`'s checks and passes and
  reverts instead of keeping.
- `ecad-electrical::commands::dry_run`: the engine-free diff and the dry run's answer.
- `ecad-electrical`: `project` (read), `connectpoints` (intent), the `devices` row; each one `Entry` in
  `GENERIC`.
- `ecad-engine::generic`: commit = plan, then `apply_edit`; dry run = plan, put the indexes back, answer.
- `ecad-engine::agent::gate`: the `dry_run` argument; `policy`: dry run allowed with writes off.
- `ecad-mcp`: `execute`'s schema and description, `ecad_project` trimmed.

## Tests

- **Without CADCraft** (`ecad-electrical/tests/all/wires/connect_points.rs`): a ledger built from ops with placed
  coils; `connectpoints`' plan, the ledger's trial and the diff; the document, log and head unchanged; the commit
  then recording exactly the tried ops; the refusals (short, one point, already joined) in their words.
- **MCP contracts** (`ecad-mcp/tests/all/agents/`): per tool and command, through `execute`: `project`, `nets`,
  `devices`, `references` with writes off; `connectpoints` recording one transaction by `Author::Agent`, and
  refused with writes off; `dry_run` of `connectpoints` with writes off and on: ops and diff returned,
  `ecad_history`, head and `unsaved` unchanged, and the same command without `dry_run` then recording exactly
  those ops. `connectpoints` gets its row in `generic_commands_contracts.rs`.
- **Session command refusal:** `wire` with `dry_run` refused in the words above.

## Docs in the same commit

`docs/agents/mcp.md` (`execute` and `dry_run`, `ecad_project`), `docs/agents/commands.md` (dry runs, the read
commands an agent starts from), `docs/user/agent-access.md` if what the person sees changes (it should not).

## For the overseer

1. No new op and no `.ecad` change. Yes?
2. Two new generic commands, `project` (read) and `connectpoints` (write), and the `devices` row gaining
   connection points. Yes?
3. `ecad_project` trimmed to session facts, its lists moving to the read commands (no compatibility before v1).
   Yes, or keep the lists for now?
4. `dry_run` as an argument of `execute`, allowed with writes off. Recommended over a separate tool, which would
   be a second path.
