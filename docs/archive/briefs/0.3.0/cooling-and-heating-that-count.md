Historical record (2026-12-27). Not current; see [user/power.md](../../../user/power.md), [user/panels.md](../../../user/panels.md).

# Cooling and heating devices that count

Roadmap rows: PAN-16.

PAN-13 has just been built (the Heat section in an enclosure's Properties; docs/user on heat; docs/archive/designs/power-and-potentials.md).

1. **A fan, a filter fan, a heater, an air conditioner, a heat exchanger** are devices with a device type, as any other: a tag, a part, a symbol the person places, a place on the panel. Look first at what the device types hold (a fan's airflow and a heater's power are there). Add only what is missing. **Custom** stays offered.
2. **What they do counts in the enclosure's heat**, from values a person typed off the datasheet: airflow; cooling power at its stated temperatures; W/K for an exchanger; heater power. Each blank value says "not counted: no ... typed" in the Heat section's result and holds nothing up. No guessed or usual figure is ever used.
3. **What the result says**: which devices were counted and with what, in the same line of words PAN-13 uses. A thermostat is not worked out: say which case is shown (cooling running).
4. **The diversity group on the device** stays there, with what is missing closed.
5. **Strip heat position by position**: only if it helps a person who builds a panel (a hot terminal in a row). If the values for it are not in the record, do not invent them: leave this part.
Every formula with its source named in words (no copied standard text) and a test with figures worked out by hand. Changed enclosures only, never n x n.
