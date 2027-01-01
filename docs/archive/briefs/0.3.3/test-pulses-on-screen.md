Historical record (2026-12-30). Not current; see [user/plc.md](../../../user/plc.md), [user/checks.md](../../../user/checks.md).

# Test pulses set on screen, two checks beside them, and network connections

Roadmap rows: PLC-55, CHK-63, PLC-47.

1. **PLC-55.** What the command `testpulse` sets is seen and set on screen: for a PLC channel in the slot's panel and as a column of the channels and of the I/O list (hidden to start with, unless the slot is safety-rated); for a point of a device such as a safety relay, where that point's own properties are shown in Device properties. Gives or expects, its name (T1, T2, offered from those in the project, or typed) and whose it is, with the device itself as the start. Several rows at once as the other columns allow. Blank is nothing, never a question or a mark. It goes through the command there is; nothing new is stored. The Help topics then say where it is set on screen, not the command.
2. **CHK-63.** Two checks, or messages of one, as the design of checks prefers: a safety input that expects a pulse and is fed from plain 24 V (a supply reaches it with no pulse between); and a pulse that ends at an input that is no safety input. What says that an input is one is the data (safety-rated, expects a pulse), never a tag or a label. Unknown gives no result. As CHK-62: off, ignored, Help topic, only what an edit reaches worked out again (test by counts). If the second cannot be said without guessing, build the first and say why.
3. **PLC-47.** A CPU, a coupler and a communication card come with their network connections, shown at the top of their panel: at the count and kind their type says, if a type says it today; else one, of the project's usual kind, that can be changed or taken away. Only for one that is added from now on. If this needs something new stored, stop on it and say what.

- Tests: PLC, checks and circuits of electrical and engine; PLC, checks and Device properties of the app; the word guards.
