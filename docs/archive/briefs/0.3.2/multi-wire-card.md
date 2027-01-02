Historical record (2026-12-29). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md).

# Multi-wire in the card

Roadmap rows: WIR-96.

The look was agreed with the owner first. The cards made so far are the pattern: `shell/cable_card.rs`, `box_card.rs`, `reference_card.rs`, and their choice kept in the engine (`cables/next.rs`). The tool: `crates/ecad-engine/src/wires/multi.rs`, `interact.rs`. The rule for a wire's type, colour and size: `docs/design/wires.md`.

1. **Multi-wire**, a line for each setting:
   - **Wires:** three phase, one phase, DC or control. Three phase: a tick for each of L1, L2, L3, N, PE. One phase: L1, L2, N, PE. DC: +, 0, -. Control: only how many, typed.
   - **Spacing:** a slider, and a box to type in, in the project's unit.
   - **Corners,** as today.
   - **Potential:** for each wire ticked, the potential of the project it takes, or none. **A potential is never guessed from its name:** the kind and the order stored with the project's potentials say which are phases, neutral, earth, DC +, DC 0 V and DC -. Where one of that kind fits it is filled in, for the person to change; where several fit (24V and 48V), the person picks; where none is in the project the line offers to add it by its name, or to draw without one.
   - **Wire type,** with colour and size: what the potential brings, shown as such; another picked here is by hand on those wires, and says so. Blank stays blank.
2. **From the first click** the wires are shown in their own colours and spacing, in the order of the card. A change on the card shows at once. Esc takes back the last corner (DRW-44). The card holds the last choice for the project, as the others do.
3. **Wire** has the potential and the wire type in its card too, by the same lines and the same code. "Auto" there stays what it is today: the net it lands on says it; landing on a net with another potential says so by today's rule.
4. An agent can say it all in one call of today's command; contract test.

- Everything drawn in one go is one undo. A potential that is added is in that same step.
- The record version stays 17; nothing new is stored in a project's records. If you need to, stop and say why.
- **Cost:** the preview follows the pointer without going through the project; counted test, no clock.
- **A small commit of its own:** the words "cable slash" still in prompts and one check, where a person reads them, become "cable" or "cable line", as reads best.
