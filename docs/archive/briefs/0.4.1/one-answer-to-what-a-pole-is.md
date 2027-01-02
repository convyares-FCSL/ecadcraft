Historical record (2027-01-01). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md), [user/circuits.md](../../../user/circuits.md).

# One answer to what a pole and a contact is

Roadmap rows: TOOL-70.

1. **One place says which points of a device make a pole and which a contact** (a fact of the device: Equipment, e.g. `devices/poles.rs`), from what the symbol states first, then what it draws, then the numbers. Every one of the five asks it; none keeps a reading of its own. The simulation asks it too wherever it asks the same question.
2. **Decided by the owner:** the outputs of a safety relay and the "DC OK" contact of a supply behave as any other contact: the load behind them counts on to the breaker that feeds them. Say in the guide and in What's new (loose file in `docs/user/whats-new/`) that the load of an existing project can rise, and why.
3. Each known difference of the test goes, each to what is right for an electrician; the list in the test is empty at the end and goes. If two answers are both defensible, take the one that gives no wrong wiring and no wrong check. A device nobody can read for certain gives no answer, never a guess.
4. The tests of loads, references, checks and simulation pass; an expectation changes only where point 2 or 3 says so.
