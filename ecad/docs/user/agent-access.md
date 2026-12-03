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
  similar). Other CADCraft commands, such as layers, dimensions, hatching and 3D, are refused.
- **Never**: open, create, close or Save As a project, read or write other files, run LISP or
  scripts, use your mouse, keyboard or command line, or change agent access itself. A parameter that
  names a file is refused.

An agent's `u` and redo take back only its own steps. One agent changes the project at a time;
others can read.

## Writes on or off

**Headless**: writes are off unless the server is started with `--write`, and off for a project
that opened read-only (for example, one open in another window). With writes off, every change and
`save` is refused and nothing is recorded.

**Live**: the ECAD window decides, in **Settings ▸ Agent access** (project menu ▸ Settings ▸ Agent
access). The page has three groups:

- **Listening**: the status with its mark (`Listening on 127.0.0.1:47823`, `Off: nothing listens`,
  `Port 47823 is in use`, or `On for this run (--control 47823)`), the **Port** (47823 unless you
  change it; applied when you press Enter or leave the field), and **Remember this choice**.
- **What an agent may do**: three cards; click one, or move between them with the arrow keys.
  - **Off** (the default): nothing listens; no agent can connect.
  - **Read only**: an agent may read this project and its pages. It cannot change anything.
  - **Read and change**: an agent may also change the project. Every change is yours to undo.
- **Connected now**: the agent connected, if any (`claude-code, since 14:02`), and a link to the
  Agent panel.

Only the computer itself can connect (`127.0.0.1`). The choice is kept in `agent-access.json` in your
ECAD settings folder, never in a project. With **Remember this choice** off, the choice holds for
this run only and ECAD starts with Off next time. `ecad-desktop --control <port>` turns on Read and
change for one run without remembering it; the cards are then disabled, saying so.

## While you work

An agent never interrupts you. A change it asks for while you are in the middle of a command, a
dialog, a drag or typing waits up to 5 seconds for you to finish, then is refused with nothing
changed (`the designer is in the middle of WIRE`); the agent can try again.

## The agent icon

The agent icon at the right of the top bar always says the state of agent access, by its colour and a
small mark beside it (so it reads without colour too):

| State | Mark | Words (its name, read by a screen reader) |
| --- | --- | --- |
| Off | slash | `Agent access off` |
| Available | ring | `Agent access available` |
| Connected | dot | `claude-code connected, waiting`, or `…, reading only` |
| Changing | dot in a ring | `claude-code changing` (for a moment after each change) |
| Waiting for you | three dots | `claude-code waiting for you to finish WIRE` |
| Paused | two bars | `claude-code paused` |
| Stopped | alert | `Agent access stopped: port 47823 is in use` |

Click the icon (or press Enter or Space on it) for its popup: the state, the agent, the port and
whether it may write, and while an agent is connected **Pause writes** (then **Resume**), **Undo
session (n)** and **Disconnect**. Its links open the Agent panel and Settings ▸ Agent access. Esc or
a click elsewhere closes it. Nothing takes room from the drawing: there is no banner.

- **Pause writes** refuses the agent's changes until **Resume**; it can still read.
- **Disconnect** ends this agent's session; restart its MCP server to connect again.
- An agent that makes no call for 10 minutes is finished (its record is kept). When it calls again
  it connects again first, so the icon says it is connected before it changes anything.

## The Agent panel

The Agent panel is a tab of the right rail (over the right column in Library and Publish). It is
there while agent access is on, or while a finished session is kept, and never opens by itself:
open it from the popup, from the command wheel or Ctrl+K (**Agent panel**), or with
`ui.agentpanel on`. Its header shows the state; its sections fold:

- **Connection**: the agent, since when (and for how many minutes), whether it may write, other
  agents reading, the port; **Pause writes** or **Resume** and **Disconnect** while it is connected;
  **Dismiss** for a finished session; and **How to connect an agent**, which names the guide to read.
  With several agents connected, the panel shows the one that may change the project; when it
  leaves, the panel shows another one still connected.
- **Now**: one line, such as `Changing · #57 Wire W12`, `Waiting for you to finish WIRE`,
  `Idle since 14:05` or `claude-code finished at 14:20 · 12 changes`.
- **Last refusal**, only while there is one. A refusal because you were busy is worded in the past
  (`Refused while you were in COPYCLIP; nothing was changed`) and goes when you finish; any other
  stays until the agent's next accepted change, or until you dismiss it with **×**.
- **Changes**: each change of the session, newest first, with its time and its page, and each refusal.
  A change you undid says `undone`. **Undo session (n)** is at its foot.

Select a change (click it, or Up, Down, Home and End in the list) to outline it on the page. Click its
`→ page` link, or press Enter, to go to its page and frame it. **Undo to here** on the selected change
takes back that change and every later one of the session, as your undos. The list keeps the last
500 changes; older ones are in History.

What the panel says is also announced politely to a screen reader: a new state, and a refusal when
it arrives.

## The agent's change on the page

The objects of the agent's newest change on the page shown get a dashed green outline with the
agent's name on a chip; when you select another change in the Agent panel, the outline follows it.
Your own edits in between leave it. The outline is not part of the drawing: it is never printed, and
it is not shown over Library or Publish.

In History, every step says who made it: **You**, or the agent's name. An agent's run of steps
folds into one row; see [history.md](history.md). An agent writes on the branch shown.

## Undo an agent session

**Undo session** (in the popup, at the foot of the Agent panel's Changes, or on the agent's row in
History while it is still connected) takes back the agent's steps in one click. The undos are
recorded as yours.

- When only the agent's steps lie on top, they are taken back at once:
  `Undid 3 agent steps (#55–#57).`
- When you made steps among or after the agent's, the dialog **Undo agent session** names them and
  offers **Undo all** (yours too), **Undo the agent's steps after my last one**, and **Cancel**.
- Only the branch shown is undone; agent steps on another branch are named, not touched.
- Once the session has ended, its steps undo one by one like any others.

## Limits

- One agent changes a project at a time.
- Agent access is loopback only: no other computer can connect.
- `ecad-mcp --launch` opens the ECAD window on Windows and on Linux with a display (under WSL that
  needs WSLg), not on macOS.
- There is no ask-first mode and no built-in chat yet: an agent connects through MCP, its change is
  applied, and you take it back with undo, Undo to here or Undo session.
- Undo to here takes back every later change too; taking back one change and keeping the later
  ones is not possible.
