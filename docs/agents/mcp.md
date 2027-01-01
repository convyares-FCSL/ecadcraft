# ecad-mcp: ECAD for agents

`ecad-mcp` lets an AI agent such as Claude Code read and change an ECAD project through the Model Context Protocol
(JSON-RPC on stdin and stdout; logs go to stderr). It has the ECAD commands and one ECAD project open, behind a write
gate and with agent authorship. An agent's edits are the same checked transactions a person makes, recorded as the
agent's.

It runs in one of two ways:

- **Headless:** no window. The agent works on a project file in a process of its own.
- **Live** (`--connect <port>`): the agent drives the running ECAD window while the person watches. The server is
  headless until the window answers on the port, and bridged once it does.

What the person sees and controls (the agent access setting, the agent icon, the Agent panel, Undo session) is in
[../user/agent-access.md](../user/agent-access.md). The wire protocol of the live mode is in
[control-protocol.md](control-protocol.md).

## Run it

Build once, from the repository's folder: `cargo build --release -p ecad-mcp` (add `-p ecad-desktop` for the live mode). The
program is `target/release/ecad-mcp` (`ecad-mcp.exe` on Windows).

```
ecad-mcp --automation-read-root <dir> --automation-write-root <dir> [--write] [--agent <name>] [--connect <port>]
         [--launch] [--create] [--script <file> [--keep-going]] [<project.ecadproj>]
```

| Option | Does |
| --- | --- |
| `--automation-read-root <dir>` | required: the folder the agent's files may be read from. Headless, the drawings of panels from 3D are looked for there, laid out as in the folder for the 3D link |
| `--automation-write-root <dir>` | required: the folder the agent's files may be written to. With `--write` or `--create` the project must lie in it; read-only, in either root. With `--write`, [the PDF of `printbook`](#the-gate) goes there too. The server refuses to start without both roots, or with a project outside them |
| `<project.ecadproj>` | the project to open headless; without one, a new project in memory, with no file |
| `--write` | let the agent change the project through ECAD commands; without it the server is read-only |
| `--create` | create `<project.ecadproj>` (it must not exist yet, and its folder must) before serving |
| `--agent <name>` | record the agent's changes under this name instead of the client's own |
| `--connect <port>` | live: drive the ECAD window listening on `127.0.0.1:<port>` (1024–65535) |
| `--launch` | with `--connect`: open the ECAD window when nothing answers |
| `--script <file>`, `--keep-going` | run the commands of a file, or of stdin, instead of serving a client, and end: [Scripts](scripts.md) |
| `--check-library <folder or file>...`, `--missing` | check libraries instead of serving a client, and end; goes alone: [Checking a library](libraries.md) |
| `--build-library <folder> <file>`, `--write-library <file> <folder>` | make one file of a library's source folder, or write one out as text, and end; each goes alone: [the same page](libraries.md) |
| `--help`, `--version` | usage; the version and the commit it is built at, as **About ECAD** shows them |

Register it with Claude Code, headless on one file:

```sh
claude mcp add ecad -- <path to ecad-mcp> --automation-read-root <folder> --automation-write-root <folder> --write <folder>/<project.ecadproj>
```

or live, for every folder, with agent access turned on in the window (default port 47823):

```sh
claude mcp add --scope user ecad -- <path to ecad-mcp> --automation-read-root <folder> --automation-write-root <folder> --connect 47823 --write
```

The same can go in a project's `.mcp.json`:
`{"mcpServers": {"ecad": {"command": "<path to ecad-mcp>", "args": ["--automation-read-root", "<folder>", "--automation-write-root", "<folder>", "--write", "<folder>/<project.ecadproj>"]}}}`.

**What the agent is told.** The server's instructions (sent on `initialize`) give a workflow: plan the devices
and their tags first (a terminal strip is one device: every terminal of `-X1` has the tag `-X1`), place and wire
them, then run `checks` and fix every error and warning. A command that leaves new Checks errors or warnings lists
them in its reply as `new_checks`, one line each (`Warning: -X1 has one terminal; …`), at most 20. They are worked
out from the check rows the command changed, so a reply takes no longer on a large project; a new problem is named
even when another object already has one in the same words. A server with `--write` starts the first build of the checks
when it opens the project; a command answered before that is done does not wait for it and says so in `checks_pending`:
run `checks` when the work is finished.

A headless server holds the project file's writer lock, so the app opens that file read-only meanwhile. A live
server opens its headless project only at the first headless call, and closes the file after every request until
headless has recorded something, so it does not lock a file the person is about to open in the window. Once
bridged, it stays bridged; if the window closes, calls answer "The ECAD window at 127.0.0.1:<port> is not
answering (closed?)…" until it is back. A window that closes during a call says so: that nothing was changed where it had
not begun, else that the change may or may not have been made, and to read `ecad_history` once it is open again.

## Tools

| Tool | Writes | What it does |
| --- | --- | --- |
| `execute` | with `--write` | runs one ECAD command with JSON parameters, through the gate; with `dry_run: true`, answers what a generic command would record and records nothing (see [Dry runs](#dry-runs)) |
| `list_commands` | no | the commands the gate offers, with their parameters, each marked `"agent": "read"` or `"write"` and `"dry_run"` (whether `execute` can dry-run it); `filter` narrows it; `all: true` lists every command, the refused ones marked `"agent": "refused"` and `"enabled": false` with the reason (see [commands.md](commands.md)). The `ecad://commands` resource is the offered list too |
| `inspect_drawing`, `query_entities`, `find_text`, `render` | no | reads of the drawing; `render` returns the image and refuses a `path` |
| `ecad_project` | no | what is not in the project's document, so no command reads it: name, file, why it opened read-only, whether this agent may write now, who has `control`, the agent name, head, whether the file still lacks changes and how many. What is in the project is read with commands (see [Reading the project](#reading-the-project)) |
| `ecad_history` | no | the transactions in order: seq, id, label, kind, author (`user` or `agent <name>`), time, op count; paged by `offset` and `limit` (default the last 100) |
| `ecad_inspect` | no | `ecadinspect`'s read-only JSON snapshot of the project, live or at transaction `seq` |
| `describe_command` | no | one offered command (`id`): its parameters text (`help`), the JSON Schema of its parameters (`params`; `null` for a drawing command, whose text says them) and of its reply (`reply`), for a change what the gate adds to the reply (`recorded`), and of a failed call's `structuredContent` (`refusal`), `agent` (`read` or `write`) and `dry_run` |
| `save` | with `--write` | answers once the project's file has every change; a `path` is refused. Each change is on the disk, in the recovery journal, before its call is answered, and goes into the file by itself shortly after, so it is needed only before the file is handed to another program |
| `hand_back` | no | says the agent is done changing the project: the person has control of it again (see [Control](#control)). Answers who has it |
| `ecad_connection` | no | where calls go: `mode` (`headless` or `bridged`), the port, the window's project and whether it lets this agent write, the agent name, the session and who has `control`: `you`, `person` (your next change takes it), `taken_back` (the person took it back: do not write) or `another_agent` |
| `screenshot` | no | a PNG of the ECAD window; listed by a `--connect` server, answered only when bridged (headless, use `render`) |

There is no `command_line`, `script`, `cancel`, `new_drawing` or `open` tool: typed lines could reach
file commands and several commands per call. Asking for one gives "unknown tool `…`" with the reason.

## Reading the project

Everything in the project is read with read commands through `execute`, which run with writes off and record
nothing:

| Command | Answers |
| --- | --- |
| `project {}` | the title and drawing number, the pages in book order (ID, number, title, kind: `drawn`, `panel` or what ECAD draws on it in `newpage`'s `generated` words, the strip of a one-strip terminal plan, the report of a report page, folder), the folders, how many devices, wires, cables and nets (with a wire) there are, and the head transaction |
| `devices {tag?}` | the devices, each with its properties, its symbols and the pages they are on, and its connection points (`connection_points`: ID and label) |
| `nets {page?, number?, wire?, connection_point?, all?, limit?, after?}`, `net {…}` | the nets as the app, wire numbers and checks see them (joined by wire ends, definition bridges, jumper bars and continuations of one name): wires, connection points with their labels, continuation names, number, potential, wire type, pages |
| `references {…}` | the cross references between a device's symbols |
| `cablelist`, `wirelist`, `wiretypes`, `bom`, `labels` | the report rows ([commands.md](commands.md)) |
| `simulate {test?, setup?, run_ms?, after?}` | the circuit tried: how each device stands, or what came of a test or of several, with what nothing feeds, what is not known and what went wrong ([commands.md](commands.md#trying-the-circuit)) |

## Connecting two points

`connectpoints {from, to, page?, via?}` draws one wire between two connection points by their IDs (from
`devices` or `nets`), with no coordinates: the route runs from one to the other, through `via` when given, else
straight when they line up, else with one bend (across first). Both points must be shown on one page (`page`
says which when they are shown on several). It is refused, with nothing changed, when the points are the same,
are already joined by a wire, or are not shown on one page, and when joining their nets is not electrically
sensible:

- different potentials: ``-K1:A1 carries L1 and -K3:A1 carries N; joining them would short them. Nothing was
  changed. Connect points of one potential, or change a potential first (`potential`).``
- two fixed wire numbers: ``… have fixed wire numbers of their own (12 and 14). Nothing was changed. Change one
  net's number first (`wirenumber`).``

## Dry runs

`execute {command, params, dry_run: true}` runs a generic command (one `list_commands` and `describe_command` mark
`"dry_run": true`) up to its commit and stops. It answers:

| Field | Holds |
| --- | --- |
| `dry_run` | `true`: nothing was recorded |
| `label` | the transaction's label in the history (`null`: the command would record nothing) |
| `ops` | every op the transaction would record, the commit's own passes included (the wire rewrite, wire numbers), each in its `.ecadproj` form ([../reference/file-format.md](../reference/file-format.md)) |
| `diff` | what they would change: `added`, `changed`, `removed` (each `{kind, id, text, page?}`) and `nets`: `joined` (nets becoming one: `before`, `after`), `split` (one net coming apart) and `renumbered` (`points`, `from`, `to`); a net is shown as `{number, points}` |
| `reply` | the command's own reply, as it would be |

- **The same path as the commit.** A dry run works out the ops exactly as the command does and has the history try
  the transaction without recording it, so it refuses what the command would refuse, in the same words, and the
  command run afterwards on the same project records exactly the ops the dry run showed.
- **Nothing changes:** not the history, the head, the unsaved count, the drawing or the conflicts waiting; no file
  is written.
- **Writes off:** a dry run records nothing, so it runs without `--write` and on a project that opened read-only.
  The allowlist and the file refusals still apply.
- **Session commands** (`wire`, `place`, `newpage`, the drawing commands) need the drawing session and refuse it:
  ``Refused: `wire` needs the drawing session and cannot be dry-run; generic commands can (describe_command marks
  them `dry_run: true`). Nothing was changed.`` A read command answers its reply with no ops.
- `dry_run` must be `true` or `false`.
- Not the same as the `dry_run` parameter of `plcimport` and `importlist` (`params: {dry_run: true}`), which reads the
  list and says what it would set; `execute`'s `dry_run` sits beside `params`.

## The gate

`ecad_engine::agent::policy` decides what `execute` may run; `ecad_engine::agent::gate` runs it. The same code
serves headless and live, so the same project state gives the same reply text in both.

- **An allowlist:** an agent runs ECAD's own commands and a short, reviewed list of the canvas's drawing commands
  (`ecad_engine::agent::canvas_commands`), each marked read or write. Every other command is refused in every mode
  (`Refused: <COMMAND> is not available to agents. …`). The canvas commands offered:
  - read: `entities`, `texts`, `shapes`, `usage`, `loops`, `drawing.inspect`, `getvar`, `document.switch`;
  - write: `line`, `pline`, `circle`, `arc`, `rectang`, `text`, `textedit`, `revcloud`, `move`, `grab`, `copy`, `rotate`,
    `mirror`, `scale`, `stretch`, `erase`, `oops`, `explode`, `join`, `trim`, `extend`, `lineup`,
    `array`, `u`, `undo`,
    `redo`, `mredo`.
  A test fails when the canvas gets a command nobody has classified (offered, never, or not offered).
- **Never** (`NEVER_COMMANDS`): closing, and saving the drawing itself (an agent uses `save`); `agentaccess` (an agent never
  turns its own access on, widens it or moves the port) and `agentsession` (an agent never takes control back, disconnects or undoes a
  session).
- **Writes off** (no `--write`, or the project opened read-only): only commands that record nothing run. A
  generic command says so in its declaration (`Access`); ECAD session commands that only read are listed
  (`READ_COMMANDS`: `openpage`, `cablegoto`, `refgoto`, `history`, `branches`, `printbook`, `exportdxf`,
  `prerelease`, `panelexport`, `underlayinfo`, `panelfrom3dinfo`, …), and
  the canvas's are marked read. Some commands only read in one form: `print` without `send`, `projectprops {}`, `pageprops {page}`,
  `numbering {}`, `textstyle {}`, `merge`/`renumber`/`finalise` with `preview: true`, `release {rev}` for an
  issued revision.
- **Writes on:** an offered command runs exactly as for a person, and ECAD refuses or records it.
- **Files:** behind the allowlist, a parameter that names a file (`path`, `file`, `patternFile`, `template`,
  `folder`, `output`, or a file key a command declares) is refused in every mode, except where
  the name is not a file (a page folder), and for the PDF of `printbook` (below). `exportdxf` returns each page's DXF as base64
  data instead, and `panelexport` the panel exchange file as JSON in its reply (`exchange`). `underlay` takes a
  background drawing as data, the DXF's text (`dxf`), and keeps no file's name for it.
  `panelfrom3d` and `panelfrom3dinfo` take no file and no data: they find the drawing 3D last sent of the enclosure by its fixed name, in the
  window's folder for the 3D link (bridged) or under the read root (headless). `panelfrom3d` with something to ask records nothing and returns
  `questions` with the `drawing` they are of; the person decides, and the second call gives that `drawing` and an answer to each.
  `addimage` and `replaceimage` take a picture as base64 `data` (PNG or JPEG) in place of `path`; a request line's cap
  holds for it.
- **The person's folders:** the person can list the folders an agent may use (Settings ▸ Agent, [how](../user/agent-access.md#folders-it-may-use)).
  They count beside the two roots, headless and live: the project and every file have to lie in both. What lies outside is refused with
  the kind `not_allowed` and words that name the setting; no command changes it, so ask the person.
- **The PDF in a file:** `printbook {"path": "<file>.pdf"}` writes the PDF under the write root and answers its path and size.
  It takes `--write` (live, the window's Change the drawing too); the project may be read-only. A relative name starts at the folder the
  server was started in; missing folders are made. A file that is there is refused with the kind `in_use`, unless the command says
  `"replace": true`. A PDF split over several files is `book.pdf`, `book-2.pdf` and so on, all checked before the first is
  written. Without `path` the PDF comes back as base64 data, with writes off too.
- **One step per call:** one `execute` runs one command, which records at most one transaction. A request line
  (a JSON-RPC batch counts as one line) may record at most one; a call that records more is taken back and
  refused. `undo`, `redo` and `mredo` go one step per call (no count above 1, no `undo` back mode, no `mredo`
  all).
- **Caps:** a request line is at most 4 MiB (`MAX_REQUEST_BYTES`), a batch at most 64 messages (`MAX_BATCH`).
- **Live only:** an agent's `u` and `redo` act only on its own session's steps; writes wait for the person (see
  [control-protocol.md](control-protocol.md)).

## Control

One at a time changes the project: the person or one agent.

- An agent's **first change takes control** of it. Reading, dry runs and connecting take nothing.
- While an agent has control the person in the window can look but not edit. So call **`hand_back`** when the work is done, and
  before a long wait. Control also goes back by itself after a minute without a change, and when the agent's server ends.
  The next change takes it again.
- The person can press **Take back control** at any time. The agent's next change is refused with the kind `read_only`:

  > Refused: the designer took back control of the project; nothing was changed. Stop here and do not try again until they
  > let you go on (ecad_connection says when). Then read the project again before changing it.
- While another agent has control a change is refused with the kind `busy`. Once another agent has changed the project, the
  first change after it is refused once, to have the project read again.
- Headless the same rule holds, with nobody there to take control back.

## Authorship

Every transaction an agent makes (edits, undos and redos) is recorded with `Author::Agent(<name>)`, stored in the
file as `{"agent": "<name>"}`, and is one step of undo. The name comes from the client's first `initialize`
(later ones are ignored), or from `--agent`. Hidden characters (control, bidirectional, zero-width) are dropped,
spaces trimmed, and the name cut to 64 characters, so it cannot pose as another; an empty name is recorded as
`unnamed MCP client`. History, the debugger and `ecad_history` show it as `agent <name>`. Live, the agent is the
author for its call only; the person is the author again after it, also when the call is refused, fails or panics.

## Refusals

Every refusal says what happened and that nothing changed, in words an agent can act on:

| When | Reply |
| --- | --- |
| A change without `--write` | `Refused: this ECAD MCP server is read-only (started without --write). Nothing was changed. Restart it with --write to let the agent edit and save the project.` |
| A change to a project that opened read-only | `Refused: the project opened read-only (<why>). Nothing was changed.` |
| A command agents never run | `Refused: <COMMAND> is not available to agents. Opening, creating, closing and saving projects under another name, and reading or writing other files, stay with the person who started the server; …` |
| A command not offered to agents | `Refused: <COMMAND> is not available to agents. Agents run ECAD's commands and a short list of drawing commands; list_commands shows them, each marked read or write. Nothing was changed.` |
| `agentaccess` | `Refused: Agent access is set by the person in the ECAD window. Nothing was changed.` |
| `agentsession` | `Refused: the agent session's controls (take back control, disconnect, undo) are the person's, in the ECAD window. Nothing was changed.` |
| A PDF that is there already | ``<file> is there already. Nothing was written. Give another `path`, or `replace: true` to write over it.`` |
| A file parameter | ``Refused: `<key>` names a file; agents cannot read or write files through <COMMAND> …`` |
| Several undo steps | `Refused: UNDO takes one step per call here …` |
| The project is busy | `Refused: the project could not be checked just now (it is busy). Nothing was changed; try again.` |
| `dry_run` on a session command | ``Refused: `<command>` needs the drawing session and cannot be dry-run; generic commands can (describe_command marks them `dry_run: true`). Nothing was changed.`` |

Live, the window adds its own: Read only, the designer took back control, another agent has control, another agent has
changed the project (read it again), the designer is in the middle of something (after a 5 s wait), and an agent undoing a
step that is not its own.

### The kind of a refusal

A call that fails has `isError: true`, its sentence in `content[0].text`, and in `structuredContent` the same sentence
(`error`) with its kind (`kind`), so an agent acts on the kind and need not read prose:

```json
{"error": "-K02 is used by -K02 (coil, page 3). Give conflict: …", "kind": "in_use", "by": "-K02 (coil, page 3)"}
```

| `kind` | It means | What to do |
| --- | --- | --- |
| `not_found` | the project, or ECAD, does not have what was named; `what` says what was looked for (`device`, `page`, `command`) | read what there is, and name one of those |
| `not_allowed` | a rule stands against it, or it is not for agents | do what the sentence says instead |
| `needs_value` | a parameter is missing, does not read, or has to say which way to go | send it again with the value |
| `in_use` | something else has the name or the place already; `by` says what | choose another, or give the way forward the sentence names |
| `read_only` | nothing can be changed here now: writes are off, the project is open read-only, or the person took back control | stop writing; read only, or ask the person |
| `busy` | the person, another agent or another call has the project just now; nothing was changed | send it again later |
| `damaged_file` | the project file is damaged | tell the person |
| `failed` | ECAD could not do it: a disk that is full, a window that went away, a fault in ECAD | read the sentence; it says whether anything can have changed |

The list is closed. A rule that has only a sentence to give is `not_allowed`, so read the sentence of that kind. An
argument that does not fit a tool is a JSON-RPC error (`-32602`), with its kind in `error.data`.

**Replies.** Most tools answer JSON in `content[0].text` when they succeed (`render` and `screenshot` answer
an image), so check `isError` before reading that text as JSON.

## Every command arrives with its agent access

- Every generic command that may edit has a row in `apps/ecad-mcp/tests/all/generic_commands_contracts.rs`:
  parameters that change a small project; with writes off it is refused in the gate's words and records nothing,
  with writes on it records exactly one transaction by `Author::Agent(<client name>)`. A new generic command fails
  `every_generic_edit_command_has_a_row` until its row is added.
- A new or changed session command, or a generic command's own edge (a form that only reads, a refusal in its own
  words), gets an MCP contract test that drives it through `execute` (as `mcp_contracts.rs` does) and checks the
  transaction, its author, and the refusal with writes off.

## Not offered

Several agents, or an agent and the person, changing one project at once, proposals held outside the history until a person accepts them,
library tools, and anything beyond loopback on this machine.
