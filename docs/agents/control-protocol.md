# ECAD's control port

The ECAD desktop app listens on `127.0.0.1:<port>` only while the person has turned **agent access** on (Settings ▸
Agent, Read only or Change the drawing), or for one run with `ecad-desktop --control <port>` (Change the
drawing). When access is off, nothing listens. The default port is 47823; ports below 1024 are refused.

`ecad-mcp --connect <port>` is the client; nothing else is supported. See [mcp.md](mcp.md) for how an agent uses
it.

## Transport

The transport is craft-libs' `craft-control` (`ecad_engine::agent::channel`): one JSON object per line, one reply
per line, loopback only.

- **Token:** a connection's first request carries `token`. It is made anew for every window and kept in a file only
  its user can read: `%LOCALAPPDATA%\ECAD\control\<port>.token` on Windows, else `ecad/control/<port>.token` in
  `$XDG_RUNTIME_DIR` or `~/.cache`. A connection without it is refused and closed.
  A window deletes the file when it closes. What a killed window left is deleted by the next window of that port, and by any
  start of ECAD once nothing on the port takes the token.
- **Bounds:** at most 64 requests wait for the window; more are refused `not-run` (`busy`).
- **A request waits 60 s.** Then it is answered `running: true`. `control.cancel` takes it back unless the window
  has begun it, and `control.pending` gives its reply once it has one. A request the window has not begun after 60 s
  never runs, also when its client is gone.
- **When the window closes**, a request it has not begun is answered `not-run`; one it has done is answered with its reply.
- **`state: "not-run"`** in a reply means nothing ran, so the request may be sent again.

## Methods

Every `ecad.*` request carries `session` (16 hex digits, chosen by the client) and the agent `name`, so
authorship never depends on the connection.

| Method | Params | Reply `result` |
|---|---|---|
| `ecad.hello` | `{session, name, write, client_version}` | `{writes, why?, project: {name, file}, control, folders, app_version}`. `folders`: the folders the person set, `null` when none are set; a client holds the files it opens itself to them too. `project` is left out while the open project lies outside them. `control`: `you`, `person`, `taken_back` or `another_agent`. `writes`: whether a write would be accepted now |
| `ecad.execute` | `{session, name, line, command, params, dry_run?}` | `ecad-mcp`'s `execute` result, with `ecadTransactions` (the transactions the call recorded); with `dry_run`, the dry run's answer ([mcp.md](mcp.md#dry-runs)) |
| `ecad.tool` | `{session, name, line, tool, arguments}` | the tool's MCP result (`ecad_project`, `ecad_history`, `ecad_inspect`, `describe_command`, `save`, `hand_back`); `{protocolError: {error, kind}}` for invalid arguments or an unknown tool |
| `ecad.bye` | `{session}` | `{}` |

Answered by the window's own handler: `drawing.inspect`, `engine.commands`, `ui.render` and `ui.screenshot`
(both without `path`; the PNG comes back inline as `pngBase64`), `ping` (`"pong"`), and `control.methods`, which
lists the methods above. The transport itself answers `control.pending` and `control.cancel`. **Every other method** (`cmdline.*`, `app.*`, `ui.click`, `ui.key`, `engine.execute`…)
is refused without running:

```json
{"ok": false, "error": "not offered over ECAD's port: <why>", "kind": "not_allowed", "state": "not-run"}
```

Every failed reply has its `kind` beside `error`, with `what` or `by` where the kind has one ([the
kinds](mcp.md#the-kind-of-a-refusal)). `not-run` says that nothing ran.

## Rules

- **Folders.** While the person has set folders and the open project lies outside them, every request but `ecad.hello`, `ecad.bye` and
  `control.methods` is refused (`not_allowed`).
- **Say hello first.** `ecad.execute` and `ecad.tool` from a session the window does not know (it never said
  hello, or the window restarted) get `say ecad.hello first` (`not-run`); the client says hello again and resends
  once.
- **One step per line.** `line` counts request lines in `ecad-mcp`; one line may record at most one transaction
  (batches included), as headless.
- **The same gate as headless.** The window runs each call between two frames, as the agent
  (`Author::Agent(<name>)`) for that call only, through the same gate as `ecad-mcp` headless
  (`ecad_engine::agent::gate`): the same refusals, the same cap and roll-back. The person is the author again
  after it, also on refusal, error or panic, and the author is checked again at the top of every frame.
- **The person comes first.** A call that may change the project (`ecad.execute`, `ecad.tool` `save`) waits up to
  5 s while the person is in the middle of a command, a dialog, a drag or typing, then is refused `not-run` with
  the reason. A write refused for want of control is answered at once. Reads are answered at once. Order is kept per session.
- **Write refusals** (`not-run`), checked in this order: access off; Read only; server started without `--write`; the
  project opened read-only; the designer took back control; another agent has control. `ecad.hello` reports the first
  that applies as `why`.
- **Control passes with the first write**, not with `ecad.hello` or a read. While an agent has it, the person's edits are
  refused. It goes back after 60 s without a write, on `hand_back`, `ecad.bye` or Disconnect, and when access is turned
  off.
- **Taken back:** after the designer presses **Take back control**, every agent's write is refused with the kind
  `read_only` ("Refused: the designer took back control of the project…") until they press **Let it go on**. Do not send it
  again; `ecad_connection` says who has control.
- **Two agents:** a write while another agent has control is refused with the kind `busy`. An agent whose project another
  one changed since its own last write gets one refusal at its next write, "Refused: another agent has changed the
  project since your last change…", and should read the project again; a new hello after the session ended clears it.
- **A finished session says hello again:** a call of a session that ended by idle or by access turned off is
  answered `not-run` with "say hello", and the bridge sends `ecad.hello` and the call once more, so the window
  shows the agent connected again before the call runs.
- **An agent undoes only its own steps:** `u` and `redo` act only on the session's own steps.
- **A burst cannot freeze the window:** at most 8 agent requests are answered per frame.
