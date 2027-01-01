Historical record (2026-12-29). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md).

# A potential's wire picked on screen

Roadmap rows: WIR-106, CHK-61.

1. **Wiring ▸ Potentials and its Potential panel.** Pick, for a potential: its **wire type** (of the project's), its **colour** (of those the type has in that size; any other stays possible), its **size**, its **smallest size**, and its look (line pattern, thickness, black or colour, label), each blank or its own, saying where a blank one comes from (the wire type's or the project's). Today the table shows most of them and only the smallest size can be changed. A Safety potential's test pulse is picked there too: none, one of the project's, or typed; where the net's drawn output gives one, that is shown and nothing is stored. Every change runs its command through `run_line`, so the question of wires-3 comes by itself: test it for type, colour and look.
   Is "size" stored beside the smallest size? If the potential holds only one of the two, don't add a field: show the one there is under the name the design page gives it, and take a column that only repeats it away.
2. **A wire says where each value comes from:** in the wire's Properties and in Wiring ▸ Wires, type, colour and size each read **by hand**, `from 24V` or `from L1, which feeds it`; a value by hand can be given back to the potential, by mouse and by command. Build what is missing only.
3. **Not here:** the tab for wire types with their sizes and figures (WIR-108, WIR-109) and the one colour picker (WIR-111) are 0.3.3.
4. **CHK-61:** the reason a wire's rating gives for having no volt drop holds after the last edit. A wire drawn between other devices can change the supply a rated wire is traced to; its kept rating is then worked out again. By what the edit reaches, not by the whole project: find the kept rating's dependencies and add the missing one. `views/currents.rs` no longer leaves this reason out.

- **Cost:** the table draws its shown rows; an edit costs what it reaches. Counted tests on a small project, no clock.
- The record version stays 17; nothing new is stored.
