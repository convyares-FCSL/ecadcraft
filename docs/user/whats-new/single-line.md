## Drawing

### Single-line drawings

- On a page of the type Single-line, [a device stands as its single-line symbol](../single-line.md): the same device as in the schematic, or a new one that is still to draw there.
- **Feed** draws one line for a whole cable, one of the project or a new one with its type. It shows the cable's tag, type and size, and a mark for its phases, N and PE.
- **Busbar** draws a bar with its name, supply and rated current that feeds start from, with a dot at each joint.
- **Other picture** goes from a device's single-line symbol to the schematic and back.
- A feed is never a wire: nets, the wire list, the checks and the simulation are the same with the page and without it.
- Beside a symbol stand the ratings of its device, one to a line. **Settings ▸ Panel and power ▸ Power and heat ▸ Lines on a single-line page** says which.
- A transformer takes voltages above 1000 V (`11 kV / 400 V`) and a **Vector group**, a current transformer and a meter a **Ratio**, and the supply a **Fault level**.
- **Incoming supply** takes kV, and shows a voltage above 1000 V in it: `11 kV 3~ 50 Hz`.
- A breaker rated `250 A 36 kA` is read without a trip curve.
- **Supply** draws the project's incoming supply, and **Way** an arrow to a load elsewhere or a spare way.
