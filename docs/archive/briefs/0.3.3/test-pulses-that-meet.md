Historical record (2026-12-30). Not current; see [user/checks.md](../../../user/checks.md), [design/nets.md](../../../design/nets.md).

# Test pulses that meet or come back wrong

Roadmap rows: CHK-62.

The pulse is stored on a potential since WIR-106 (`docs/design/nets.md`; look for how a pulse is told there and in the potentials list).

Two faults, each a check of its own name or one with two messages, as the design of checks prefers:

1. Two different pulses joined anywhere: by a wire, a terminal, a jumper bar, a connector or a cable core. It names both sources and where they meet.
2. A pulse that comes back at an input that expects another, such as two channels crossed in a remote emergency stop. It names both ends, and the contact block between them.
A pulse is followed through a closed or open contact of an emergency stop, a gate switch or a contactor's feedback as the safety circuit does, by what the data says a contact is; never by its tag or its label. A pulse on a wire to a plain input, or a safety input fed from plain 24 V, is not this check.
Unknown gives no result, never a nag. It works like the other checks: off, ignored, only the circuits an edit reaches worked out again (test by counts), Help topic in `docs/user/checks/` with an example that is fine and one that is not.
Tests: at least a two-channel emergency stop wired right, crossed at the button, crossed at a terminal strip, both channels shorted together, one pulse used for two buttons (right), and a pulse through two contacts in series. The demo project stays without a new row in Checks unless it has the fault.
