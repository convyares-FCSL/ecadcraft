Historical record (2027-01-01). Not current; see [user/library.md](../../../user/library.md), [user/simulation.md](../../../user/simulation.md).

# Timer symbols

Roadmap rows: SYM-70.

Why: the Basic lesson draws motor control with contactors and timers, and the library has no timer. The simulation already knows `TimerFunction` (on-delay, off-delay, pulse, flashing).

1. Symbols as files in `library/iso/symbols/`, in the groups where coils and contacts are: the coil of an on-delay and of an off-delay timer (A1, A2; letter K); contacts with a delay: make and break, each delayed when it operates and when it releases; the contact that gives a pulse, if the standard has one. Shapes as IEC 60617 draws them, never copied from another program's library or artwork, and no GPL/LGPL/AGPL source read. Same grid, line lengths, terminal places and text places as the coil and the contacts there now, so they swap and line up.
2. Terminal numbers by IEC 60947 practice for timed contacts (x5-x6 break, x7-x8 make, x5-x6-x8 change-over), if that is how the contact files give their defaults now.
3. They work in the simulation once placed: a timer coil has its function from its symbol, its contacts move after the device's time; the time is set where a device's figures are set today. A delayed contact and an instantaneous one on one device both right. Tests: on-delay and off-delay, a contact each way, on a small drawn circuit through the public commands; and a star-delta or two motors one after the other as an example that runs.
4. A coil and its contacts refer to each other as a contactor's do (contact table, references, device picker, next free contact). If a delayed contact can't be told from a plain one there, the simplest right way is proposed first.
5. Search words in en, names in en/de/fr as the other symbols; the counts of symbols in tests, guide and README follow. Guide: where circuits and the simulation's kinds are described. What's new: one loose file. Tick SYM-70.
At the end with `nice`: clippy all features and default, fmt, layers, licences; tests of ecad-library, ecad-iso, ecad-electrical, ecad-simulation, ecad-engine, xtask, and of ecad-app the areas you touch.
