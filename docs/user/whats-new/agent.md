## Agents and checks

- A terminal strip with only one terminal is a Checks warning (often each terminal given its own tag where one strip was meant).
- An agent's command that leaves new Checks errors or warnings names them in its reply; the agent is told to fix every one before finishing.
- `ecad-mcp` needs `--automation-read-root` and `--automation-write-root` and refuses a project outside them.
- A command an agent gives that is refused has its reason in a field of its own too, so other programs can read it. Thanks to Tonisn.
- A refusal has a kind as well as its sentence (not found, not allowed, needs a value, in use, read-only, busy, damaged file, failed), and every command an agent can run says what its reply holds.
- One at a time changes a project. While an agent works it has control and you look on: the title bar says what it is doing and has **Take back control** (F6). It stops at once, and **Let it go on** hands control back. Control comes back by itself when the agent is done, quiet for a minute or gone.
- `ecad-mcp --script` runs a list of commands from a file, with no agent and no window: one command a line, one line of JSON for each answer.
