Historical record (2026-12-27). Not current; see [design/agent.md](../../../design/agent.md), [user/agent-access.md](../../../user/agent-access.md), [agents/control-protocol.md](../../../agents/control-protocol.md).

# One editor at a time, and a command line for scripts

Roadmap rows: AGT-1, AGT-7.

**AGT-1.** While an agent works in the window it has control and the person looks on, until they press **Take back control**.

- Control passes to the agent when its first write arrives, not when it connects or reads. It goes back by itself when the agent has written nothing for a while, says it is done, or its link ends. The person never waits for an agent that has gone away.
- While the agent has control: the person can pan, zoom, turn pages, open lists, pick and read. What would change the project does nothing, and the bar at the top says who is working, on what, and has the button **Take back control** (and a key). Greyed is wrong for a hundred buttons: refuse the edit in one place, with one short sentence that names the button.
- Take back control: at once. A write of the agent that is under way ends whole or not at all; the agent's next write is refused with a typed reason (AGT-2's kinds), so it knows to stop and not to try again until it is given control. **Let it go on** hands it back.
- A person in the middle of something (a tool running, a cell being typed) keeps it: the agent's write waits, as it does today, with the reason it gets today.
- The history says who did what, as today. Undo is as today.
- One place holds who has control, in the engine or below it, not in the window; agents without a window go by the same rule.
**AGT-7.** `ecad-mcp` runs a list of commands from a file or from stdin without an MCP client: one command a line, the same words as the command line in the app; its answers as JSON lines; it stops at the first refusal unless told to go on; the exit code says which. The same file lock and the same one-writer rule. No new program unless there is no other way. Read-only unless `--write`. Its help, a page in docs/user or docs/agents, and an example that draws a small page.
