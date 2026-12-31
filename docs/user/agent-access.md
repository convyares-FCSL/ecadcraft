# Agent access

An AI agent, such as Claude Code, can read and change an ECAD project through `ecad-mcp`, ECAD's
Model Context Protocol server. It works either **headless** (on a project file, with no window) or
**live** (driving the ECAD window while you watch). Either way it goes through the same commands,
checks and refusals as you, and every change it makes is recorded with its name as the author. How
to set up the server, its tools and the protocol are in [../agents/mcp.md](../agents/mcp.md).

## What an agent may do

- **Read**, always: the project's pages, devices, wires, cables, nets and history, and every
  command that only reads (lists, reports, checks, a printed book returned as data).
- **Change**, only when writes are on: one command per call, as you would type it. Each change is
  one step in the history by `agent <name>` and one step of undo.
- **Only ECAD's commands and a few drawing commands** (line, text, move, copy, erase, undo and
  similar). Anything else is refused.
- **Never**: open, create, close or Save As a project, read or write other files, use your mouse, keyboard or command line, or change agent access itself. A parameter that
  names a file is refused, except the PDF an agent may [save in the folder it was given](../agents/mcp.md#the-gate).
- **Only in the folders you set**, if you set any ([Folders it may use](#folders-it-may-use)).

An agent's `u` and redo take back only its own steps. One at a time changes the project: you or one agent
([Who has control](#who-has-control)).

## Writes on or off

**Headless**: writes are off unless the server is started with `--write`, and off for a project
that opened read-only (for example, one open in another window). With writes off, every change and
`save` is refused and nothing is recorded.

**Live**: the ECAD window decides, in the Agent panel (click the agent icon) or in **Settings ▸
Agent** (**File ▸ Settings**). They work in every state, with or without an agent connected:

- **Agent access**: a switch. Off (the default) is one click: nothing listens and no agent can
  connect. On turns access on with what an agent may do.
- The status (`Listening on port 47823`, `Off: nothing listens`, `Port 47823 is in use`, or
  `On for this run (--control 47823)`).
- **What it may do**: two cards; click one, or move between them with the arrow keys.
  - **Read only** (the default): an agent may read this project and its pages. It cannot change
    anything.
  - **Change the drawing**: an agent may also change the project. Every change is yours to undo.

  With access on, a card changes it at once; with access off, it chooses what the switch turns on.

The Settings page also says which agent is connected, if any (`claude-code, since 14:02`), with a link to the Agent panel.
Under **More** are:

- **Port** (47823 unless you change it; applied when you press Enter or leave the field). A new
  port is used the next time ECAD starts.
- **Remember this choice** (off unless you turn it on).

Only the computer itself can connect (`127.0.0.1`). The choice is kept in `agent-access.json` in your
ECAD settings folder, never in a project. With **Remember this choice** off, the choice holds for
this run only and ECAD starts with Off next time. `ecad-desktop --control <port>` turns on Change the
drawing for one run without remembering it; the switch and the cards still work, and what you choose
holds for this run (a new port is saved for the next start without `--control`).

## Folders it may use

**Settings ▸ Agent ▸ Folders it may use** says which of your files an agent can reach through ECAD, with a window or without:

- **The open project** (as it is until you change it): an agent has the project that is open in the window, wherever it lies, and
  names no other file. A release it makes goes in the project's own release folder, and drawings from 3D come from the folder for the
  3D link. An agent without a window has the two folders its server was started with.
- **Only these folders**: add each with **+ Folder**, and take one off with **Remove**. An agent then uses only what lies in them or in
  a folder under them, the project itself included. With no folder in the list it can use no project at all.

Links and `..` are followed before a file is judged, so a link in one of the folders opens nothing outside it. A file outside is
refused, and the agent is told that the setting here is the reason. The folders its server was started with still count: a file has to
lie in both. A change holds from the agent's next call. An agent can't change this setting: none of its commands reaches it.

This is a limit on what an agent does **through ECAD**. An agent that also has a command line or other tools on your computer can open
files with those; limit that in the agent's own program.

## Lately

**Settings ▸ Agent ▸ Lately** lists the last 20 times an agent worked on a project: the agent's name, how many changes it made
(`only read` when none), the project and when. It is kept on this computer in `agent-lately.json` in your ECAD settings folder, without
what was drawn. What was drawn is in each project's own history. When the list is longer than the room, it is in pages, with their numbers
below it.

## Who has control

While an agent changes the project it has **control** and you look on. The title bar says so, left of the agent icon:
`claude-code is changing this project · Wire W12 · page 3`, with the button **Take back control** (or press **F6**).

- **It starts with the agent's first change**, not when it connects or reads.
- **You can** pan, zoom, turn pages, open the lists, pick things and read their properties. What would change the project
  does nothing, and the bar says `Nothing changed: claude-code has control`.
- **Take back control** works at once. The agent's next change is refused and it is told to stop. It can still read. The bar
  then says `You have control · claude-code waits`, until you press **Let it go on** (or F6 again).
- **It comes back by itself** when the agent says it is done, has changed nothing for a minute, or has gone.
- Undo session and Undo to here take back control for you first.
- With several agents, one has control at a time; the others can read. An agent whose project another one has changed is told
  once to read it again.

You can give the key another shortcut in **Settings ▸ Keys**.

## While you work

An agent never interrupts you. A change it asks for while you are in the middle of a command, a
dialog, a drag or typing (a command, or a cell of a table) waits up to 5 seconds for you to finish, then is refused with nothing
changed (`the designer is in the middle of WIRE`); the agent can try again.

## The agent icon

The agent icon at the right of the top bar always says the state of agent access, by its colour and a
small mark beside it (so it reads without colour too):

| State | Colour | Mark | Words (its name and tooltip, read by a screen reader) |
| --- | --- | --- | --- |
| Off | grey | a line through the whole icon | `Agent access off` |
| Available | blue | ring | `Agent access available` |
| Connected | green | dot | `claude-code connected, waiting`, or `…, reading only` |
| Changing | green | dot in a ring, pulsing | `claude-code changing` (for a moment after each change) |
| Waiting for you | green | three dots | `claude-code waiting for you to finish WIRE` |
| You have control | green | two bars | `claude-code waits: you have control` |
| Stopped | yellow | alert | `Agent access stopped: port 47823 is in use` |

Yellow is kept for problems: a stopped listener, and refusals in the Agent panel. When your system asks
for reduced motion (Windows: Settings ▸ Accessibility ▸ Visual effects ▸ Animation effects off), the
Changing mark stands still.

Click the icon (or press Enter or Space on it) to open the Agent panel; click it again to close it.
Nothing takes room from the drawing: there is no banner.

- **Take back control** refuses the agent's changes until **Let it go on**; it can still read.
- **Disconnect** ends this agent's session; restart its MCP server to connect again.
- An agent that makes no call for 10 minutes is finished (its record is kept). When it calls again
  it connects again first, so the icon says it is connected before it changes anything.
- When another agent takes control, the Agent panel shows that one, with a line under **Now**: `Control passed from
  first to second.`

## The Agent panel

**Agent** is a panel of its own, the last at the right ([The panels](panels.md)); beside a list it stands under the row's properties
while it is open, and in Publish and in the symbol builder it lies over the right column. Open it from its header,
with the agent icon, in any state, Off included; from the command wheel or Ctrl+Space (**Agent panel**);
or with `ui.agentpanel on`. It never opens by itself, and it is closed when ECAD starts, even if it
was open when ECAD last closed, unless you pinned it. Its head names the agent (`claude-code`; `No agent` before any) with its
state beside it, and one line under it says what it may do and since when (`Agent · Change the drawing ·
since 14:02`). It has the same three sections, which fold, in every state and at every width:

- **Status**: the **Agent access** switch and **An agent may**: Read only or Change the drawing, one beside
  the other. **Dismiss** for a finished session. **Agent settings** opens the Settings page, where
  what listens and the port are. With several agents connected, the panel shows the one in control; when it leaves, the panel shows another one still connected.
- **Now**: **Take back control** or **Let it go on**, and **Stop** (it disconnects the agent), under one line, such as `Changing · #57 Wire W12`, `Waiting for you to finish WIRE`,
  `Idle since 14:05` or `claude-code finished at 14:20 · 12 changes`. With no agent connected it
  says how to connect one (`ecad-mcp --connect` with the port shown; with access off, turn it on
  first) and has **How to connect an agent**, which names the guide to read. The last refusal is under it, in yellow, while there is
  one: a refusal because you were busy is worded in the past (`Refused while you were in COPYCLIP;
  nothing was changed`) and goes when you finish; any other stays until the agent's next accepted
  change, or until you dismiss it with **×**.
- **Changes**: each change of the session, newest first, with its time and its page, and each refusal.
  A change you undid says `undone`. **Undo session (n)** is at its foot. Before any session it says
  `No changes yet.`

Select a change (click it, or Up, Down, Home and End in the list) to outline it on the page. Click its
`→ page` link, or press Enter, to go to its page and frame it. **Undo to here** on the selected change
takes back that change and every later one of the session, as your undos. The list keeps the last
500 changes; older ones are in History.

What the panel says is also announced politely to a screen reader: a new state, and a refusal when
it arrives.

## The agent's change on the page

The objects of the agent's newest change on the page shown get a thin dashed green outline, the same
weight at every zoom, with a chip that names the agent (`claude-code · last change`); when you select another change in the Agent panel, the outline follows it.
Your own edits in between leave it. The outline is not part of the drawing: it is never printed, and
it is not shown over Library or Publish.

In History, every step says who made it: **You**, or the agent's name. An agent's run of steps
folds into one row; see [history.md](history.md). An agent writes on the branch shown.

## Undo an agent session

**Undo session** (at the foot of the Agent panel's Changes, or on the agent's row in
History while it is still connected) takes back the agent's steps in one click. The undos are
recorded as yours.

- When only the agent's steps lie on top, they are taken back at once:
  `Undid 3 agent steps (#55–#57).`
- When you made steps among or after the agent's, the dialog **Undo agent session** names them and
  offers **Undo all** (yours too), **Undo the agent's steps after my last one**, and **Cancel**.
- Only the branch shown is undone; agent steps on another branch are named, not touched.
- Once the session has ended, its steps undo one by one like any others.

## Limits

- One at a time changes a project: you or one agent.
- Agent access is loopback only: no other computer can connect.
- `ecad-mcp --launch` opens the ECAD window on Windows and on Linux with a display (under WSL that
  needs WSLg), not on macOS.
- There is no ask-first mode and no built-in chat yet: an agent connects through MCP, its change is
  applied, and you take it back with undo, Undo to here or Undo session.
- Undo to here takes back every later change too; taking back one change and keeping the later
  ones is not possible.
