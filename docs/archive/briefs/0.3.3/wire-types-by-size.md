Historical record (2026-12-30). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md), [reference/file-format.md](../../../reference/file-format.md).

# Wire types with a line for each size

Roadmap rows: WIR-109, WIR-108, WIR-110.

The owner's rule: size first, 0.5 to 50 mm², colours as options. The size holds every figure. Colour is for the person who wires only; no calculation reads it. Examples and tests use made-up round figures.

**The record version moves once, 17 to 18.** No project of an earlier version is opened: no compatibility code.

1. **WIR-109, what is stored.** Write it in `docs/design/wires.md` first. A wire type has sizes; each size its outside diameter, weight, copper, amps with what they are based on, resistance, data sheet link, and its colours, each with its part number and supplier part number. Each thing once: no size, colour or figure stored in two places; blank is left out of the file. What wire types and rating tables hold today moves there or goes. A cable type may have cores of two sizes (`4G2.5+2x1.5`), which it refuses today: stored here too. The file stays readable in the inspector's Raw and Readable views.
2. **WIR-109, brought in** from a maker's table as CSV or Excel, by the import and its column matching that the parts and lists have; no second importer.
3. **WIR-108, the tab** Wiring ▸ Wire types beside Potentials: types, sizes, colours as ticks, the ISO and US series offered and any other size typed. It leaves Settings ▸ Standards; what stands there leads here.
4. **WIR-110, one place** that every calculation and check reads a wire's figures from: amps against the breaker and the load, volt drop, terminal and ferrule against the size. For a cable's core its size comes from `styles::cable::core_size`. A figure that is missing is named, never guessed. Results on the demo stay as they are where the figures are the same: show it with a test.
- No new calculation: heat, fill, earth loop and weight totals are later releases.
- Edits store only what changed; no edit costs more with the size of the project.
