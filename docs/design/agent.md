# Agent access: why it works the way it does

An agent (Claude Code or any MCP client) can drive ECAD in two ways: **headless**, where `ecad-mcp` opens a
project of its own and no one watches, and **live**, where `ecad-mcp` talks to the open ECAD window and the
person watches every change appear. This note explains the design of both and the reasons behind it. How to
turn access on and use it is in [`../user/agent-access.md`](../user/agent-access.md); the tools and the
command-line options are in [`../agents/mcp.md`](../agents/mcp.md); the port's methods are in
[`../agents/control-protocol.md`](../agents/control-protocol.md).

## The aim

The person asks an agent to draw and watches it happen. Every step the agent takes is recorded as the
agent's, and nothing the person does is ever recorded as the agent's. The person can stop the agent, and
take back what it did, without losing their own work.

## One gate, two hosts

The policy (what an agent may run with writes off or on), the per-call caps and their roll-back, the
agent-undo rule and the author all live in one place, the agent gate in `ecad-engine` (`agent/gate.rs`,
`agent/policy.rs`). The headless server and the live bridge in the desktop app call the same functions; only
the session and project they pass differ.

Why: the same project state must give the same reply, word for word, whichever way the agent is connected. A
refusal, a cap or a roll-back that behaved differently live would be a second policy to test and to trust.

- A command runs through the session's own `execute`, never the app's UI path, so commands that exist only
  in the user interface stay unknown to an agent in both modes.
- An agent runs only what is offered: ECAD's own commands and a short, reviewed list of the canvas's drawing
  commands, each marked read or write. Everything else is refused. Why: a denylist lets a new
  command that touches files (under a parameter name nobody listed) through silently; an allowlist fails closed, and a
  test fails until each new canvas command is classified.
- Some commands are never run by an agent, named so even if one were offered by mistake: opening, closing,
  Save As and other file and session commands, every command the canvas marks as touching files, and
  `agentaccess` itself. Parameters that name a file stay refused too, as a second fence. An agent can never turn its own access on, widen it or move the port; the
  refusal says the person sets it in the ECAD window.
- `save` is allowed with writes on, to the project's own file only. Save As and a never-saved project stay
  with the person.

## A refusal has a kind

A failed call answers its sentence and an `ErrorKind`: a closed list of eight, with what each holds beside it. Why: an agent
has to tell a name it got wrong from a rule, and both from a project that is busy, and prose is a poor thing to match on.
The kind is worked out at the edge (`ProjectError::kind`, `CmdError::kind`): most rules have only a sentence, which reads as
`not_allowed`, and a rule says more only where it knows more. What each kind means is in
[../agents/mcp.md](../agents/mcp.md#the-kind-of-a-refusal).

## The author is set for one call only

For each agent call the gate records `Author::Agent(<name>)`, runs the call, and restores the person as the
author afterwards: on success, refusal, error and panic. If the author cannot be set, the call is refused and
nothing runs. At the top of every frame the window checks again that the author is the person and resets it
if not, before any of the person's input in that frame is handled.

Why: the person's input can only arrive between frames, so checking at the frame boundary makes it
impossible for a person's edit to be recorded under the agent's name, even after a failure inside a call.

## The live bridge

The window listens only when the person has turned **Agent access** on (Settings ▸ Agent: Off, Read
only, Change the drawing, and a port; default port 47823). The preference is stored per user, outside any
project, and a damaged or unknown preference reads as Off. `--control PORT` on the desktop app's command line
turns access on as Change the drawing for one run and writes nothing. No environment variable turns it on: one
is too easy to inherit without noticing.

The transport is craft-libs' `craft-control`: loopback only, token-checked, bounded. The window answers ECAD's own
methods (`ecad.hello`, `ecad.execute`, `ecad.tool`, `ecad.bye`) and a short list of reads (screenshot, render,
inspect), and refuses everything else without running it.

`ecad-mcp --connect <port>` starts undecided. Each call probes the port: when the window answers, the server
is **bridged** and stays bridged; when nothing answers, the call runs headless. Headless sticks once it has
recorded a transaction or saved, because the work would otherwise be split between two places. Until then a
later call probes again, so opening the window after the agent started still connects. `--launch` opens the
desktop app when nothing answers (Windows and Linux; on Linux only when there is a display).

## The folders an agent may use

The person can list the folders an agent may use (Settings ▸ Agent; `ecad_engine::agent::folders`). The list is kept beside the mode in
`agent-access.json`, in the user's settings and never in a project.

- **Enforced where files are opened, not in the commands.** Core and Engine open every file through `ecad_store::disk`, which asks the
  rules of `ecad_store::limit` first; the canvas's one writer asks `file_access`. An agent's call runs within these rules, so a command
  that finds its files itself (a release, a drawing from 3D) is held like one that is given a path, and a new command is held without a
  line of its own. Links and `..` are resolved before a path is judged.
- **The project counts too.** At every request the open project's file has to lie in the folders. Outside, nothing is read or changed,
  no picture is taken, and `ecad.hello` leaves out the project's name.
- **Limits only add up.** The window's list, the user's list as `ecad-mcp` reads it at every call, and the two roots `ecad-mcp` is
  started with are nested, and a file must pass them all. None can widen another.
- **Nothing set is as narrow as before:** the project open in the window, with its release folder and the folder for the 3D link, and no
  path as a parameter; without a window, the two roots.
- **What can't be read allows nothing:** a damaged `agent-access.json` is Off and no folder.
- **Only the page sets it.** `agentaccess`, the person's command, has no field for the folders, and no agent may run it.

Known limits. The rule holds the thread that runs the call; saving the project's own file and journal goes on in the background, on work
already accepted. A file is judged and then opened, so another program that swaps a link between the two gets past it, and a hard link in
a folder is a file of that folder. The rule binds what goes through ECAD: an agent with a shell of its own can open files, and settings,
without ECAD.

**Lately** (`ecad_engine::agent::lately`) keeps the last 20 visits in `agent-lately.json`: agent, project name, number of changes and
two times. It never holds a path, a session, a token or text of the drawing.

## Calls run on the UI thread, between frames

Agent requests wait in a bounded queue. At the top of each frame the window takes up to 8 of them and runs
each one whole (author set, command, cap check, roll-back, author restored) before the person's input of that
frame. The rest wait for the next frame, which the window asks for at once.

Why: the project has one writer at a time, and the person's session is the one the agent edits. Running the
call between frames means no lock is shared with drawing, the person never sees half a call, and a burst of
calls cannot freeze the window.

### The busy rule

A call that may change the project waits while the person is in the middle of something: a running command,
an open dialog, a drag on the drawing, a table cell open for typing, or unsent text in the command field. It is re-checked each frame; after
5 seconds it is refused unrun, with the reason ("the designer is in the middle of WIRE"). Every `execute` is
held, reads included, because starting any command would cancel the person's. The read tools answer at once, and so does a
write that is refused for want of control. So an agent never takes control from under what the person is doing.

Why: an agent must never take the drawing out from under the person's hands, and a clear refusal is better
than a change the person did not see coming.

## One at a time has control

While an agent works in the window it has **control** and the person looks on, until they take it back. Both editing at once
made undo the only way out of a surprise; one at a time makes it plain whose drawing it is now.

- **It passes with the first write.** Connecting and reading take nothing, so an agent that only looks never stands in the
  person's way. Dry runs take nothing either.
- **It goes back by itself** when the agent has written nothing for a minute (`QUIET`), says it is done (the `hand_back`
  tool), says goodbye, is disconnected, or access is turned off. Each call of an agent has a connection of its own, so a
  killed client is seen only by its silence; the minute covers it. The person never waits for an agent that has gone away.
- **The person looks on:** they pan, zoom, turn pages, open lists, pick and read. An edit of theirs is refused in one
  sentence that names the button. Nothing is greyed: a hundred buttons greyed one by one would be a hundred places to
  forget. The project itself refuses: before a command that may change it begins (`Project::refuse_start`, by the policy's
  own list of what reads and what writes), and again where every transaction is recorded. The refusal is said in the title
  bar too, beside the button, wherever the edit came from; a table cell says it under the cell and does not open.
- **Take back control** works at once. A call of the agent runs whole between two frames, so nothing is ever half done; its
  next write is refused with the kind `read_only`, without the busy rule's wait, and the words tell it to stop. This never
  runs out: only **Let it go on** ends it, or the last agent leaving. Let go in the middle of a command, the person finishes it first and the
  agent's next write waits. Why `read_only` and not `busy`: `busy` means "send it
  again later", which is what the person has just said no to.
- **Undo session** and **Undo to here** take control back first: they are the person's.
- **Another agent** is refused while one has control (`busy`, naming it). When it then takes control, the first is told once
  to read the project again before it changes anything. The Agent panel shows the one in control, and says when control
  passed from one agent to another.

One place holds who has control: `ecad-engine`'s `agent/control.rs`. The project carries it and its commits ask it; the
window, or the headless server, keeps the same one. So agents without a window go by the same rule, though nobody is there
to take control back from them.

The gate checks a write in a fixed order: access off; Read only; the server started without `--write`; the project
read-only; then control. Each refusal is reported as not run, and history is unchanged.

## The agent's status: icon and Agent panel

What the person sees of a live session takes no room from the drawing. The top bar's agent icon always says
the state (Off, Available, Connected, Changing, Waiting for you, You have control, Stopped) by its colour and a status
mark, so the state reads without colour too (off strikes the whole icon through, since a small grey
slash on a grey icon does not read); its words are its accessible name and tooltip. The colours:
grey (`text_3`) off, blue (`accent_text`) available, green (`ok`) while an agent is connected, whether it
waits, was stopped by the person or changes the project, and yellow (`warning`) only for a problem (stopped, a refusal).
Waiting for the person is not a warning, so it is not yellow. While the agent changes the project the mark
pulses (only the dot's size moves, so its contrast holds); with the system's reduced motion on it stands
still. The desktop app reads that setting from the system. Clicking the icon opens or
closes the Agent panel; there is no popup.

Left of the icon the title bar says who has control while an agent works: its name, its newest change and that change's
page, and **Take back control** (F6); after that, that the person has it, and **Let it go on**. It stands in the bar and not in
a banner, so nothing on the page moves when an agent starts or stops.

The **Agent panel** is the shell's own right-rail tab (over the right column in Library and Publish). It
opens from the icon in every state, Off included, and never by itself (it is closed at every start,
whatever the stored shell state says); its tab stays on the rail while
access is on, a finished session is kept, or the panel is open. Its layout is the same in every state and
at every width: **Status** (the Agent access switch, what listens, the port, and the session's facts and
buttons), **What an agent may do** (two stacked cards), **Now** (one line, or how to connect an agent while
none is; the current refusal under it), and the session's **Changes**: each accepted change and each refusal, newest
first, at most 500. Selecting a change outlines it on the page; **Undo to here** takes back that change and
every later one of the session (Undo session cut at that step). Taking back one change while keeping later
ones is not offered: it would be a new kind of edit, not an undo.

A refusal carries its kind. A refusal because the person was busy is worded in the past and leaves when the
person finishes; any other stays until the agent's next accepted call or until the person dismisses it.

The switch, the port and the cards are the same controls as on Settings ▸ Agent access, and work in
every state: off, available, connected, waiting, and under `--control`, where a new mode holds for this run
(the file's mode is never written) and a new port is saved for the next start. Off is one click; On turns
access on with what an agent may do, Read only unless the person chose the other card.

Every control is a command: `agentsession` (read the session; `{"do": "take_back" | "go_on" | "disconnect" |
"dismiss" | "undo"}`, `from` with `undo` for Undo to here) and `ui.agentpanel` (on, off, `{"show": seq}`).
`agentsession` is the person's only: it is on the policy's never-list beside `agentaccess`, so no agent
can take control back, disconnect or undo a session. It refuses in words what the window would refuse, judged on the
session as the window last reported it (Take back control with no agent connected, Dismiss while connected, Undo to a
change that is not the session's or is already undone); the window checks again when it applies it.

The state never says less than what is happening. The panel shows the agent in control, else the newest connected
session; when the session shown ends while another is still connected, it shows that one. A session that
ended by idle (10 minutes without a call) is asked to say hello again before its next call runs, so it reads
Connected again before it writes. Its Writes are worked out again whenever the preference, control or the
sessions change, and a session's changes are only shown and undone in the project they were made in.

The objects of the selected change (the newest unless the person picked another) on the page shown get a
dashed outline with a name chip. It is painted over the page, never as a drawing entity, so it is never
printed.

The panel draws from a copy the app keeps up to date (`ecad-app` `agent/status.rs`, `AgentView`). It
changes only on agent events (hello, a call, the changing mark ending, hold start and end, Take back control,
Disconnect, bye, the idle mark, access off, Undo session); its rows are read again on those and on any undo,
redo or branch switch. A person's ordinary edit changes nothing in it, and drawing it reads no project
state. Checking for that undo, redo or branch switch reads the ledger's length and branch once a frame
while a record is kept, alongside the frame's author check. State changes and refusals are announced
through a polite live region: once when the state's kind changes (not once per write while Changing), and
once per new refusal.

## Undo: an agent undoes only its own steps

Over the bridge an agent's `u` is allowed only when the step it would take back is one this session
recorded, and `redo` only when the undo it would redo was this session's. Otherwise it is refused: "the last
step is the designer's; an agent undoes only its own steps". Headless is not limited, because only the agent
edits there.

**Undo session** (the Agent panel or History) is the person's action, recorded as the person's: ordinary undos, one per
step, using the usual step mapping (`u`, `undomerge`, `undoissue`, or a redo for an undo). No new op is
needed.

- When every step from the top of the log down to the session's oldest is the session's, they are taken back
  at once.
- When the person (or anyone else) recorded steps among or after them, a dialog names those steps and offers
  **Undo all**, **Undo the agent's steps after my last one** (when there are any) and **Cancel**.
- Only the branch shown is touched; steps on another branch are named, not undone.
- A step that fails to undo stops the run and says where the project now stands.

Why: the history is a single line of transactions, so "undo the agent's work" can only be a run of ordinary
undos from the top. Making the person confirm when their own steps are in the way keeps the rule simple and
honest: nothing of theirs disappears without them choosing it.

## Tests that hold this in place

Every generic command that may edit has a row in one contract table in `ecad-mcp`'s tests: with writes off it
is refused in the gate's words and records nothing; with writes on it records exactly one transaction by
`Author::Agent(<client name>)`. A new generic command fails the table until its row is added. Session
commands, and a generic command's own edges, get an MCP contract test that drives the command through
`execute`. See [`../developer/testing.md`](../developer/testing.md).

## Everything the window does, an agent can do

Each window action, in the action table and on the ribbon, has a reach (`ecad-app` `commands/reach.rs`): the
command an agent runs for the same result, why only the window does it (a view, a go-to, a selection, an
editor's own state, the operating system's file manager), or a listed gap waiting for a command. A test fails
when a named command is not offered to agents, an action names no command and gives no reason, or a listed
action has become reachable. The window's own actions are matched whole, so a new one does not build until its
reach is written. Why: an agent should never meet a feature it can see a person use but cannot reach; a list
that fails closed finds it when the button is added, not when an agent needs it.

Inside the window's cards, panels, Settings pages and dialogs, a button or an edit changes the project only by
running a registered command. A second test reads `ecad-app`'s sources for the commands they run (an id given to
the run calls, a command line's first word, a typed request) and the parameters they write out, and fails when an
agent is not offered such a command or is refused such a parameter, unless `WINDOW_COMMANDS` or `WINDOW_PARAMS`
says why (agent access is the person's; snap and grid are pointer aids; saving is the `save` tool; a path on disk
is passed as data by an agent). A third fails when a source file changes the open project's state outside a
command (`ProjectHandle::configure`) without a `CONFIGURE` row saying what it changes: the view, the window's
questions, kept copies, never the design. Rows that stop being true fail as stale. The scan sees ids written
out in those forms; an id kept in a variable is seen only where one of those forms writes it. Why: the house rule is that every
panel action works without the GUI, and this keeps it true as cards grow.
