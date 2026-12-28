Historical record (2026-12-03). Not current; see [design/agent.md](../../design/agent.md).

# Agent panel and status: design

Status: Approved 2026-12-03 (all twelve recommendations; owner answers below)

## Changed after the owner's try (2026-12-05)

These replace what the sections below say about them:

1. **No popup.** The top-bar icon opens and closes the Agent panel; its tooltip is the state's words.
   The panel holds everything the popup did. `agent/popup.rs` is gone; the shared controls are in
   `agent/controls.rs`.
2. **Port only.** The status says `Listening on port 47823`; the panel has the port field.
3. **Editable in every state.** The switch, the port and the cards work while off, available,
   connected or waiting, and under `--control` (a mode holds for this run and is never written; a port
   is saved for the next start).
4. **A switch.** **Agent access** on or off, in the panel and on the Settings page. Off is one
   click. The cards are two, Read only and Read and change; with access off a card chooses what the
   switch turns on (Read only at first).
5. **Colours.** Grey (`text_3`) off, blue (`accent_text`) available, green (`ok`) connected, waiting,
   paused and changing, yellow (`warning`) only for a problem (stopped, refusals). Changing pulses (the
   dot's size, not its colour); with the system's reduced motion it stands still. The desktop app now
   reads that system setting, as CADCraft's does.
6. **One layout.** The panel's sections are the same in every state and at every width: Status
   (switch, status, port, the session's facts and buttons), What an agent may do (stacked cards), Now
   (or how to connect an agent; the last refusal under it), Changes (`No changes yet.` before any).

After the second try:

7. **Off reads without colour.** Off strikes the whole icon through instead of the small slash.
8. **Remember this choice is off by default** (on only while the file holds a mode that is on). The
   switches carry their words after them, wrapping (`control::switch_row`), so no language cuts them.
9. **Off says how to connect**: turn access on, then `ecad-mcp --connect` with the port shown.
10. **Closed at the start.** A stored open Agent tab starts as the closed rail on Device.
Brief: [release-0.2.5.md](../plans/release-0.2.5.md), item 8. Builds on the agent tool set
([agent-tools-design.md](076-agent-tools.md)) and the live bridge as the user guide describes it
([../user/agent-access.md](../../user/agent-access.md)).

## The goal

While an agent drives the open ECAD window, the person can see at a glance whether one is connected and what
it is doing, look over and take back each of its changes, and set what agents may do, without a banner
pushing the drawing down.

## What changes, in one table

| Today | After |
| --- | --- |
| A 32 px banner under the top bar while an agent is connected | Gone. What it shows moves to the **Agent panel** on the right |
| The top-bar agent icon hides or shows the banner; with no agent it opens the Text panel | The icon opens the **agent popup** |
| The icon's colour is the only difference between "ready" and the active states | Seven looks, each with its own mark and words as well as a colour |
| The last refusal stays until the agent's next accepted call | A refusal that came from you being busy leaves when you finish; others leave on the next accepted call or when dismissed |
| The dashed last-write outline follows the banner's last change and lingers after the agent leaves | The outline follows the change selected in the panel's Changes list |
| History has its own agent card (Pause, Resume, disconnect) | The card goes; History keeps the author chips and Undo session on a live agent's group of steps |
| Settings ▸ Agent access is one row (mode, port, status) | A page: Listening (status, port, Remember), What an agent may do as three cards, Connected now |
| Banner controls are window actions only | Every control runs a registered command (`agentsession`, `agentaccess`, `ui.agentpanel`) |

No new op, no `.ecad` change and no new stored preference field (Remember is explained under its section).

## States and their look

One state model, `AgentState`, replaces `BannerState`. The top-bar icon, the popup's heading and the panel's
header pill all show it the same way. Colour is never the only signal: each state also has a **mark** (a small
shape drawn at the icon's lower right) and its own **words**, which are the icon's accessible name and the
popup heading.

| State | When | Icon and mark colour | Mark | Words (accessible name, popup heading) |
| --- | --- | --- | --- | --- |
| Off | Access is Off | `shell.text_3` | a slash through the icon | `Agent access off` |
| Available | Access is on and listening; no agent connected (also after a session ends) | `shell.text_2` | a hollow ring | `Agent access available` |
| Connected | An agent is connected and not writing just now; also when its writes are off | `shell.warning` (yellow) | a filled dot | `claude-code connected, waiting` / `claude-code connected, reading only` |
| Changing | The agent's last accepted write was less than `ACTIVE_FOR` (3 s) ago | `shell.agent` (green) | a filled dot inside a ring | `claude-code changing` |
| Waiting for you | A write of the agent waits because you are busy | `shell.warning` | three small dots | `claude-code waiting for you to finish COPYCLIP` |
| Paused | You paused its writes | `shell.warning` | two upright bars | `claude-code paused` |
| Stopped | Access stopped (the port is in use, the listener failed) | `shell.error` | a triangle with `!` | `Agent access stopped: port 47823 is in use` |

- Available against the active states is the fix the owner asked for: no fill, grey, a ring. Connected
  (yellow, dot) and Changing (green, dot in a ring) differ in mark and words as well as colour.
- `ACTIVE_FOR` replaces the 1 s `WRITE_FLASH`, so a run of writes stays green instead of flickering
  yellow–green between calls (question 11).
- The mark is 6 px across (`size.status_mark`, a new token), drawn with `line.hairline` for the ring; the
  colours are the existing status tokens, which already meet 3:1 on the top bar in both themes.
- No animation: reduced motion needs no special case.
- Hover text says the words plus `Click for details`.
- A finished session puts the icon back to Available at once. The panel keeps the finished session's
  record (below).

## The top-bar agent icon and its popup

**Icon.** Same place as today (`agent.icon`, accessible name = the state's words, role button,
`expanded` while the popup is open). Click, Enter or Space opens the popup. It never opens the Text panel
any more.

**Popup.** A small panel anchored under the icon, right-aligned to it, 280 px wide, `shell.panel` ground with
the shell shadow (`shadow.offset`, `shadow.blur`, `shadow.color`), `radius.popover`. Non-modal: the drawing does not dim. Esc, a click outside or a second click
on the icon closes it and gives focus back to the icon. Opening it puts focus on its first button. Tab and
Shift+Tab move through it in order and stay inside it until Esc (the menu-button pattern). It needs a new
`ecad_widgets::popover::Popover` component (anchored, focus in and back, Esc), added to the gallery.

What it holds, top to bottom:

1. **Heading row:** the mark and the state's words in `ui_type::BODY_EMPHASIS`
   (`agent.popup.state`).
2. **Facts** as `prim::property_row`s with read values:
   - `Agent`: the name, as the `AI` pill, and `connected since 14:02` (only while connected);
   - `Port`: `127.0.0.1:47823`, or `not listening` when Off;
   - `Writes`: `Read and change`, `Read only`, or the reason writes are off for this session.
3. **Buttons** (`prim::Button`, small, one row that wraps):
   - **Pause writes** / **Resume** (`agent.popup.pause`): runs `agentsession {"do":"pause"}` or
     `{"do":"resume"}`. Shown while an agent is connected.
   - **Undo session (12)** (`agent.popup.undo`, danger): runs `agentsession {"do":"undo"}`. Disabled with a
     reason as today (`Nothing of this session is left to undo`, `Finish the command first`).
   - **Disconnect** (`agent.popup.disconnect`, quiet): runs `agentsession {"do":"disconnect"}`.
4. **Links** (`control::link`), under a hairline:
   - `Open the Agent panel` (`agent.popup.panel`): runs `ui.agentpanel on` and closes the popup;
   - `Agent access settings` (`agent.popup.settings`): opens Settings ▸ Agent access and closes the popup.

Per state: Off shows the heading, `Port: not listening`, and only the settings link (worded
`Turn on in Agent access settings`). Available shows the heading, the port and both links. Stopped shows the
reason in `prim::note` (error tone) and the settings link.

## The Agent panel

**Where.** A fourth tab on the right rail, **Agent** (`RightTab::Agent`, icon `icon.agent`), after Device,
Layout and Checks, in the inspector slot (320 px in Draw, 340 px elsewhere). It is on the rail only while
access is on, or while a finished session's record is kept, so a person who never uses agents never sees it.
In Library and Publish, which keep their own right column with no rail, `ui.agentpanel on` draws it over that
column the way the Text panel is drawn over the inspector (question 8). It opens by the rail tab, the popup's
link, Ctrl+K `Agent panel`, or `ui.agentpanel on`. It never opens by itself when an agent connects: the icon
changing is the signal, and focus stays where it was.

**Header.** The panel header as the other right-rail panels have it: the title `Agent`, the state pill
(`panel::status_pill` with the mark and the short words, `agent.panel.state`), and the close cross.

Under the header, folding sections (`panel::section_header`) in this order, top to bottom. The panel body
scrolls; the bottom edge is kept free for the chat later.

### 1. Connection (`agent.panel.connection`)

Connected:

- `prim::property_row`s: **Agent** `claude-code` (the `AI` pill), **Since** `14:02 (18 min)`,
  **Writes** `Read and change` or the reason they are off, **Also reading** `+1 agent` (only when others are
  connected, read only), **Port** `127.0.0.1:47823`.
- Buttons: **Pause writes** / **Resume** (`agent.panel.pause`), **Disconnect** (`agent.panel.disconnect`,
  quiet). The same commands as the popup.

`control::link` `How to connect an agent` that opens the user guide [agent-access.md](../../user/agent-access.md) the way other help links do.
Finished: `claude-code finished at 14:31 · 12 changes`, with
**Dismiss** (`agent.panel.dismiss`, runs `agentsession {"do":"dismiss"}`), which clears the kept record and
takes the tab off the rail if access is Off.

Off: `Agent access is off.` and the link `Turn on in Agent access settings`.

### 2. Now (`agent.panel.now`)

One line, from live state only, never from the last refusal:

- `Changing · #57 Wire W12` (Changing);
- `Waiting for you to finish COPYCLIP` (a write is held);
- `Idle since 14:05` (Connected, nothing in the last `ACTIVE_FOR`);
- `Paused: its changes are refused` (Paused);
- `Reading only: Agent access is Read only` (writes off).

A change of this line is announced through the panel's live region (polite), at most once per state change,
not per write.

### 3. Last refusal (`agent.panel.refusal`)

Shown only while there is a current refusal. A `prim::note` in the error tone, with its time and the words the
agent got, plus a quiet **×** (`agent.panel.refusal.dismiss`, `Dismiss the refusal`, a window action on view
state only, see "Commands").

The fix for the lingering `the designer is in the middle of COPYCLIP`: a refusal now carries its kind.

- **Busy refusals** (the busy rule: you were in a command, a dialog, a drag or typing) are worded in the past
  tense, `14:03:22 · Refused while you were in COPYCLIP; nothing was changed`, and **leave the section as soon
  as you are no longer busy**, because the reason no longer holds. They stay as a row in the Changes list.
- **Other refusals** (policy, one-transaction cap, read only, paused, a command error) stay until the agent's
  next accepted call, the session ends, or you dismiss them.

Either kind is announced once, politely, when it arrives.

### 4. Changes (`agent.panel.changes`)

The session's activity, newest first: each accepted change and each refusal, one `prim::ListRow` each. The
section header's summary says `12 changes · 3 undone`.

- **A change row** (`agent.panel.change.57`): `#57 Wire W12`, then right-aligned `14:02:11` and its page
  (`2/C3`, or `—` when it touched no page). An undone change is dimmed with `undone`. A change on another
  branch says `on Option B` and has no actions.
- **A refusal row**: the error mark, `Refused`, its first line and its time. No actions; not selectable.
- **Selecting a row** (click, or Up and Down while the list has focus) makes it the outlined change (below).
  Nothing moves on the page.
- **Show** (`agent.panel.change.57.show`, `control::link` `→ 2/C3`, or Enter on the selected row): goes to
  its page and frames its objects. Runs `ui.agentpanel {"show":57}`.
- **Undo to here** (`agent.panel.change.57.undo`, a small danger button, shown on the selected row only):
  takes back this change and every step above it on the branch shown. Runs
  `agentsession {"do":"undo","from":57}`. It uses Undo session's plan unchanged: when only the agent's steps
  lie on top it runs at once; when your steps lie among them the **Undo agent session** dialog names them and
  offers its choices. ECAD's undo is a stack, so taking back one change while keeping later ones would need a
  new op; this design does not do that (question 3).
- **Footer:** **Undo session (12)** (`agent.panel.undo_session`), as on the popup.
- At most `MAX_LISTED` (500) rows; past that a last row says `Older changes are in History` with a link that
  opens History at the session's first step.

Keyboard: Tab enters the list on the selected row (the newest when none); Up and Down move the selection and
the focus; Home and End go to the newest and oldest; Enter shows; Tab goes on to the selected row's **Undo to
here**, then out of the list. The list is a list box: each row exposes role list item, its full text as name,
`selected`, and `disabled` for undone rows.

### 5. Reserved: chat (not built)

A chat that calls a model through an API slots in as one more section at the **bottom** of the panel: a
message list above a message box docked to the panel's bottom edge, with a choice of agent in its header. The
four sections above stay as they are and scroll above it. Nothing is drawn for it now: no placeholder, no
disabled box. The roadmap has no line for this chat yet, and the decision log says the app has no built-in
chat (question 1).

### The last-write outline follows the selection

`agent/last_write.rs` keeps its painter, its update map and its zero-read idle frame. Only its key changes:

- the outlined agent change is the **change selected in the Changes list**;
- while the session is live and you have not selected a row, the newest change is the selected one, so the
  outline follows the agent as today;
- once you select a row, the selection stays on it (new changes do not move it) until you select the newest
  again or press End;
- when the session ends, the selection is cleared and the outline goes; selecting a row of the kept record
  outlines it again;
- **Dismiss** clears the record and the outline; an undone change is not outlined.

So the outline is always explained by a selected row in an open or closeable panel, never left after the agent
leaves. The History selection's outline is unchanged.

### Idle frames and the update map

The panel draws from a copy, `AgentView` (the facts, the state, the refusal and the rows), kept on `Agent`.
Drawing reads that copy only, never the project, as `last_write.rs` does now. The copy is rebuilt on the
banner's existing triggers: `ecad.hello`, an accepted or refused agent call, hold start and end, the busy
state ending (for busy refusals), Pause and Resume, Disconnect, `ecad.bye`, idle, access turned off, Undo
session, and an undo, redo or branch switch by anyone (the "undone" marks). A person's ordinary edit changes
nothing in it. A rebuild reads the session's own transactions from the ledger (at most `MAX_LISTED`), far
below the 5 ms bar on the large project, so the list is rebuilt whole on those triggers and needs no update
map of its own; no large-tier bench run is needed for it.

## Settings ▸ Agent access

A page in the same frame as the other Settings pages, three groups under `prim::caption` headings.

**Listening**

- **Status** (`agent.access.status`): a read value with the state's mark: `Listening on 127.0.0.1:47823`,
  `Off: nothing listens`, `Port 47823 is in use`, or `On for this run (--control 47823)`.
- **Port** (`agent.access.port`): `TextEntry::number("")`, applied on Enter or focus loss as today, with the
  same warning and restart note.
- **Remember this choice** (`agent.access.remember`): `control::Toggle`, on by default. On: the choice is
  saved and used at the next start. Off: it holds for this run, and ECAD starts with Off next time. This is
  done by what is written to the existing `agent-access.json` (`mode: off` when not remembered), so the file
  format stays `ecad-agent-access/1` (question 6).

**What an agent may do** (`agent.access.mode`): three choice cards side by side (stacked when the page is narrower
than 3 × 180 px), a radio group:

| Card | Title | One line |
| --- | --- | --- |
| `agent.access.mode.off` | Off | Nothing listens; no agent can connect. |
| `agent.access.mode.read` | Read only | An agent may read this project and its pages. It cannot change anything. |
| `agent.access.mode.write` | Read and change | An agent may also change the project. Every change is yours to undo. |

Each card: `ui_type::BODY_EMPHASIS` title, `prim::caption` line, `shell.raised` ground, `radius.card`; the
chosen card has the `line.selected` outline in `shell.accent` and a filled radio dot (shape as well as
colour). Choosing runs `agentaccess {"mode": …}`. Arrow keys move between the cards and choose (radio-group
pattern); each exposes role radio button, its title and line as name, and `checked`. While `--control` set
access for this run, the cards are disabled with the reason `Set by --control for this run`.
This needs a new `ecad_widgets::prim::ChoiceCard`, added to the gallery.

**Connected now**: one `prim::body` line, `claude-code, since 14:02` or `No agent connected`, and the link
`Open the Agent panel`. No per-agent list: ECAD has one writer and a count of readers, and a list of agents
seen belongs with the chat.

## What moves and what goes

| Piece | Becomes |
| --- | --- |
| `agent/banner.rs` (`AgentBanner`, `BannerState`, `BannerAction`, `show`, `show_line`, the hide toggle) | Split: the data and the state words go to `agent/status.rs` (`AgentView`, `AgentState`); the drawing goes to `agent/panel.rs` and `agent/popup.rs`; `show`, `show_line`, `hidden` and `toggle_hidden` are deleted |
| The banner slot (`Slots::agent_banner`, `size.agent_banner`, the `agent` argument of `layout`) | Deleted; the token's row leaves `tokens.md` |
| The Developer section's plain banner line (`developer::agent_row`'s `banner`) | Deleted |
| History's agent card (`AgentCard`, its Pause, Resume and disconnect) | Deleted; History keeps the author chips and Undo session on a live agent's group |
| The top-bar icon's hide/show and Text panel fallback | The popup |
| Toasts | None exist for agents today; none are added. Refusals and state changes are announced through the panel's live region and shown in the panel |

The busy rule, the gate, Undo session's plan and dialog, and `last_write.rs`'s painter stay as they are.

## Commands

Every control runs a registered command, so the command line, scripts and the control channel reach all of
it. Parameters text is made from the params structs (`commands::help_of`), as for every command.

| Command | Does | Who |
| --- | --- | --- |
| `agentsession` (new, `noundo`) | No fields: reads the window's agent session (state, agent, since, writes, others, the current refusal, the Changes rows). `{"do":"pause"\|"resume"\|"disconnect"\|"dismiss"}` acts on it. `{"do":"undo"}` is Undo session; `{"do":"undo","from":57}` undoes back to and including change 57 | The person only: in `policy`'s never-list beside `agentaccess`, refused with its words |
| `agentaccess` (exists) | Mode and port; gains nothing | The person only, as today |
| `ui.agentpanel` (new shell command, answered in the app like `ui.cadchrome`) | `on`, `off`, alone to flip; `{"show":57}` selects change 57 and goes to it | The person; window view state, never a transaction |

- `agentsession` follows `agentaccess`'s route: the command puts the request on `Project::asks`
  (`agent_session_request`), the window applies it at the top of the next frame, and reports back
  (`agent_session_status`) (question 4). The undo itself is the person's ordinary undos, as Undo session is
  today.
- `do` is an enum (`Pause`, `Resume`, `Disconnect`, `Dismiss`, `Undo`), so its words are listed by
  `help_of`. `from` without `undo` is refused: ``"`from` goes with `do: undo`"``. `from` naming a change
  that is not this session's, is undone, or is on another branch is refused in words.
- Selecting a row and dismissing the refusal box are view state of the panel (like a list's scroll), not
  commands; `ui.agentpanel {"show":…}` covers the selection for automation.
- `actions.rs` gets the rows `("agentsession", "the agent popup and the Agent panel")` and the
  `ui.agentpanel` action (`Params::App`), searchable as `Agent panel`.

## Accessibility

- **Patterns:** the icon and popup are a menu button with a non-modal popup; the Changes list is a list box;
  the permission cards are a radio group; the rest are buttons, links and read values from `ecad_widgets`.
- **Keyboard:** everything above has a keyboard path; no trap (Esc leaves the popup, Tab leaves the list).
  The right rail's Agent tab is reached like the other rail tabs; F6 moves between regions as the shell does.
- **Names:** every control's name starts with its visible label and is looked up through i18n; the icon's
  name is the state's words; marks are never the only carrier of a state.
- **Live region:** the panel announces (politely) a state change of the Now line, a refusal when it arrives,
  and the result of Undo session or Undo to here (`Undid 3 agent steps (#55–#57).`). When the panel is
  closed the same announcements come from the icon's region, so a person who never opens the panel still
  hears them. ECAD has no live-region helper today (question 7).
- **Contrast:** only existing status tokens; the new mark is a control indicator and meets 3:1 on
  `shell.panel` and the top bar in both themes (a test checks it).

## i18n

All shown words are English keys through `i18n::t` / `i18n::format`, including the state words, the card
lines and the refusal's past-tense wrapper. What the agent is told stays English and untranslated, as
`busy::Said` does today; the panel shows the looked-up form of the same `Busy` data, never the agent's text
read back.

## Tests

Behaviour, not pixels. In `apps/ecad-mcp/tests/all/window/` (the window harness the banner tests use today;
`banner.rs` becomes `agent_panel.rs`), in `crates/ecad-app/tests/all/agent/` for pure state tests, and in
`ecad-mcp`'s contract tests for the command.

1. **States:** each of the seven states from its conditions (`AgentState` from `AgentView`), its words and
   its mark; Changing lasts `ACTIVE_FOR` on the simulated `Clock` and falls back to Connected; a finished
   session gives Available.
2. **Icon:** its accessible name is the state's words; clicking opens the popup (`expanded`), Esc closes it
   and focus is back on the icon; it never opens the Text panel.
3. **Popup per state:** Off shows only the settings link; Available shows port and both links; Connected
   shows Pause, Undo session and Disconnect, and each runs its `agentsession` form (checked by the recorded
   echo or the session's state after the frame).
4. **Refusal lifetime:** a write held by a running COPYCLIP is refused after the hold; the refusal section
   shows it in the past tense; ending COPYCLIP clears the section and the Changes list keeps the refusal row.
   A policy refusal stays until the next accepted call; × clears it.
5. **Changes list:** three agent writes give three rows newest first with seq, label, page; an undo by the
   person marks the top row undone; Undo to here on the middle row with only agent steps above undoes two
   steps as the person; with a person's step between, the Undo agent session dialog opens naming it.
6. **Outline follows the selection:** live, the newest change is outlined; selecting an older row outlines
   it and a new write does not move it; End returns to the newest; `ecad.bye` clears the outline; Dismiss
   clears the record.
7. **Idle frames read nothing:** with the panel open and an agent connected, idle frames make no project
   reads (a `reads` counter as `last_write::reads`).
8. **No banner:** the layout has no banner slot whatever the agent state; the main view's top is the top
   bar's bottom.
9. **Settings:** each card runs `agentaccess` with its mode; arrow keys choose; `--control` disables the
   cards with the reason; Remember off writes `mode: off` to the preference file and keeps the chosen mode
   for this run.
10. **Keyboard and tree** (egui_kittest): Tab through the popup and back out with Esc; the list's Up, Down,
    Home, End and Enter move focus and selection; the cards' arrow keys; each check reads roles, names,
    states and where focus is.
11. **MCP contract** (`mcp_contracts.rs` style): `agentsession` in every form is refused to an agent through
    `execute`, with its words, with writes on or off, and records nothing; `list_commands` does not list it,
    as for `agentaccess`. Its row in `generic_commands_contracts.rs` is not needed: it is a session command.
12. **Gallery:** `Popover`, `ChoiceCard` and the status mark appear in `showcase::components` in every state.

## Docs to update in the same commits

- `docs/user/agent-access.md`: "The agent banner" becomes "The agent icon and its popup" and "The Agent
  panel"; "Its last write on the page" says the outline follows the selected change; a new "Settings" heading
  for the page; Limits keep "no chat".
- `docs/user/workspace.md`: the right rail's Agent tab; the banner line goes.
- `docs/user/history.md`: the agent card goes; Undo session on the agent's group stays.
- `docs/agents/mcp.md` and `docs/agents/control-protocol.md`: "the banner" becomes the Agent panel;
  `agentsession` is never run by agents.
- `docs/reference/tokens.md`: `size.agent_banner` leaves; `size.status_mark` joins.
- `docs/developer/ui-components.md`: `Popover`, `ChoiceCard`, the status mark.
- Crate and module docs: `agent/mod.rs`, `last_write.rs`, `shell/layout.rs`, `settings/agent.rs`,
  `history/panel.rs`.

## Slices for one worker

Each slice lands with its docs and tests.

1. **State model:** `agent/status.rs` with `AgentView`, `AgentState`, marks, words, `ACTIVE_FOR`, refusal
   kinds and their lifetime; the status mark in `ecad_widgets` and the gallery. The banner still draws from
   it, so nothing visible breaks yet.
2. **Commands:** `agentsession` (asks route, policy never-list, MCP contract test) and `ui.agentpanel`;
   the existing banner buttons switch to them.
3. **Icon and popup:** `Popover` in `ecad_widgets` and the gallery; the icon's new look and the popup.
4. **Agent panel:** the right-rail tab, its four sections, Undo to here, the outline following the
   selection; History's agent card deleted.
5. **Banner removed:** the slot, the token, `banner.rs`'s drawing, the Developer line; the layout test.
6. **Settings page:** `ChoiceCard` in `ecad_widgets` and the gallery; the page; Remember.

## Out of scope

The chat itself and its API key handling; an ask-first mode; several writing agents; undoing one change while
keeping later ones (a new op); notifications outside the window; any change to the gate, the busy rule or the
policy beyond adding `agentsession` to the never-list.

## Questions put to the overseer

1. **The chat has no roadmap line, and decision 17 says "no built-in chat".** I found no chat line in
   `docs/roadmap.md` or the release briefs to link; the only written trace is decision 17's "Agents connect
   over MCP only: the app has no built-in chat." and the archived banner brief's "a chat or Ask tab (owner
   answer 2)". *Recommendation:* the owner adds one line under the roadmap's "Later" (a chat in the Agent
   panel that calls a model through an API, MCP stays the way agents connect) and words decision 17 as "no
   built-in chat yet". This design only reserves the bottom of the panel and draws nothing.
2. **Decision 18: "A feature does not add a panel".** The Agent panel replaces the banner slot and the
   History agent card with one right-rail tab, so the shell ends with fewer agent surfaces. *Recommendation:*
   treat it as the shell's own slot (a right-rail tab, as Checks is), not a feature panel; if the owner reads
   18 otherwise, it goes to him.
3. **"Undo each change" is undo back to here.** ECAD's undo is a stack, so taking back change 57 also takes
   back what was recorded after it (with the existing dialog when your steps are among them). A true
   selective revert would need a new op. *Recommendation:* undo back to here now; a selective revert, if
   wanted, is its own brief.
4. **`agentsession` takes `agentaccess`'s route through `Project::asks`.** That needs a project open to run
   from the command line. *Recommendation:* same route for both; the worker checks what `agentaccess` does
   with no project open and, if it fails, gives both the same fix in this branch.
5. **Agents may not run `agentsession`, not even its read.** *Recommendation:* yes; an agent already gets its
   own results, and the controls are the person's.
6. **Remember off writes `mode: off` to the preference file.** No new field, format stays
   `ecad-agent-access/1`. *Recommendation:* accept; a field would be a format change for one flag.
7. **Live region.** ECAD has no live-region helper and the shared one is not out yet (storytold/craft-libs#437).
   *Recommendation:* the worker adds a small one in `ecad_widgets` if egui's AccessKit hooks allow it in a few
   lines; otherwise the PR says so in its Accessibility section, as the standard allows.
8. **Library and Publish have no right rail.** *Recommendation:* `ui.agentpanel on` draws the panel over
   their right column, as the Text panel is drawn over the inspector; the popup works everywhere.
9. **History's agent card goes.** Two places with Pause and Disconnect is the duplicated entry the owner
   dislikes. *Recommendation:* delete it; History keeps the author chips and Undo session on the agent's
   group.
10. **A finished session's record is kept** in the panel until Dismiss, a new session, or the app closing.
    *Recommendation:* accept; the outline shows only for a row you select in it.
11. **Changing lasts 3 s after the last accepted write** (`ACTIVE_FOR`, replacing the 1 s flash), so a burst
    of calls reads as one green spell. *Recommendation:* 3 s; the owner can tune it after trying it.
12. **Release brief.** `release-0.2.5.md` lists items 1–7 on this branch; item 8 is not in it yet.
    *Recommendation:* the overseer adds the item line when approving this design.

## Owner answers (2026-12-03)

All twelve recommendations are accepted.

1. The chat is wanted later, calling a model through an API, with MCP staying the way agents connect. The
   roadmap's "Later" has the line, and decision 17 now reads "no built-in chat yet". The panel reserves its
   bottom for it and draws nothing now.
2. The owner asked for this side panel himself: it is the shell's right-rail slot, noted against decision 18.
3. Undo back to here. A selective revert is its own brief.
4. `agentsession` takes `agentaccess`'s route; with no project open, both get the same fix if needed.
5. Agents may not run `agentsession`, not even its read.
6. Remember off writes `mode: off`; the preference format stays `ecad-agent-access/1`.
7. A small live-region helper in `ecad_widgets` if it is a few lines; otherwise the PR says so.
8. In Library and Publish the panel is drawn over their right column.
9. History's agent card goes.
10. A finished session's record is kept until Dismiss, a new session or the app closing.
11. Changing lasts 3 s after the last accepted write.
12. Item 8 is in `release-0.2.5.md`.
