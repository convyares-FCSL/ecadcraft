Historical record (2026-12-27). Not current; see [user/connectors.md](../../../user/connectors.md).

# The connector builder

Roadmap rows: SYM-3.

Think as the electrician who has a real connector in the hand: the drawing must say which pin, and the BOM must hold every piece to buy.

1. **It is called Connector builder** everywhere it says maker (three languages, guide, commands that name it).
2. **More families**: what panel and field wiring uses daily and is missing. Judge from use: M8, M12 with its codings, M23, circular push-pull, rectangular industrial (heavy duty, modular), terminal-block plugs, automotive sealed, power plugs (IEC 60309, IEC 60320, domestic), DIN rail bus, coaxial, fibre. A family is DATA in the one place where families are held: its name, the usual pin counts, its pin names, its halves' descriptions. No code for each family, no maker's names, no standard's text copied. **Custom** is always offered. The base program ships few symbols from 0.4.0 on, when they come from libraries: so put the list where it moves out easily, and draw no new pictures but where the pin symbol is wrong for it.
3. **Hoods, housings and contacts** are pieces to buy: the builder offers them for each half as lines under Parts (BOM) (hood, housing, crimp contacts x pins, coding pin, dust cap), by the accessories' one way (docs/user/connectors.md, "An accessory of a connector"). Nothing is added unless ticked.
4. **A description for each pin** (24 V, CAN H, Shield), typed in the builder's table and later in Properties; it prints in the connector plan and in the hover, and can be shown on the drawing (off by default). Look first at what the record holds for a pin; one field, in fields.md.
5. **Save as a type**: what was built, saved under a name in the project and offered next time first. Libraries across projects are 0.4.0 (SYM-4).
Blank stays blank, no nag. The greyed entry becomes live or goes.
