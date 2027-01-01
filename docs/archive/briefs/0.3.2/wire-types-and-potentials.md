Historical record (2026-12-29). Not current; see [design/wires.md](../../../design/wires.md), [design/nets.md](../../../design/nets.md), [reference/file-format.md](../../../reference/file-format.md).

# Wire types and potentials: what is stored

Roadmap rows: WIR-106.

The answers below win over the page written before them. **The one move of the record version for 0.3.2 (17) is here**, with the fields DRW-55 needs. Screens come with WIR-96 and in 0.3.3.

1. A potential changed: all its wires follow but by-hand values, after one question (UI-40's) that counts: "24V: 40 wires on 6 pages change from 0.5 to 0.75 mm². 3 set by hand stay. Are you sure?" Yes / No. An agent's command makes no question.
2. A wire past a breaker, fuse or contact with no potential: that of the potential feeding it, shown `from L1, which feeds it`. Two: blank.
3. Phase, DC +, DC -, Control, Safety feed (AC or DC said by the supply); Neutral, DC 0 V return; Earth; Signal is in no load list and no volt drop, and never a source.
4. Peak amps shown, never used: "no continuous amps".
5. **The look of the line** (thickness, dashes, black or colour, label rule) starts on the WIRE TYPE; a potential may override each part. Start project: L1 and 24V look as they do now.
6. 14 AWG is a line of its own beside 2.5 mm².
7. **Test pulse** (new, owner): a Safety potential may have one, optional, by name, such as T1 or T2: None, picked from those of the project, or typed. Safety relays and safety inputs send a different pulse on each channel and they must never meet; it is where safety circuits fail at the first start, often crossed in a remote E-stop contact block. Stored here. The check is a row of its own, CHK-62: (a) two different pulses joined, also through closed contacts and terminals; (b) a pulse that comes back at an input that expects another. The input says which it expects (PLC channel, or the connection point of a relay), blank = no row. Names both ends and the contact block it passes.
8. From the simulation: DC - volts signed against the return, said in the type's doc; the stored order of potentials is the phase order, a sorted list never changes it; PEN tellable from PE; a potential with volts but no "fed by" is no source where something drawn leads to it (24 V behind a safety relay): load list and Checks, with a test.

**Point 7, as settled with the simulation (this wins over 7's wording):** a connection point and a PLC channel have one optional field, the test pulse: **Gives** or **Expects** (said, never guessed from the role), a name, and optionally the device it comes from. Blank device = its own device: T1 of -K3 and T1 of -K5 are two pulses. The potential's own pulse is for a net whose output is not drawn; where an output that gives one is drawn on the net, the potential shows that one ("T1 from -K3:S11") and stores nothing. If both are said and differ: a row in Checks. Blank everywhere = nothing said, no row.

It is large, so it was cut into parts, in this order:
 a. The types and the record version: potential, wire type with its sizes, test pulse on a point and a channel, the kinds, what a terminal type and a ferrule take, and the fields of DRW-55 (the ticks for manufacturer, location, function; Tag or Full tag; the side of the place; the text style of the small lines). The inspector's Raw and Readable views show them all, with their test. Commands for an agent to set each.
 b. Which wins: by hand, potential, blank; past a breaker; the look. Every reader moved over: wire list, labels, BOM, amps, volt drop. The old fields and the 12 built-in types gone, no second way left. The demo and the start project look as they do today.
 c. The question before a potential's wire changes; the rule for a control potential behind a contact.
 d. The today's screens still work with the new data: the wire type, potential and wire panels show and change what they did. New screens are later rows.
 WIR-112's missing lines and CHK-62 are not in this brief.
 `docs/design` gets the page as the rule; its example figures are made up: no maker's table goes in the repository.
