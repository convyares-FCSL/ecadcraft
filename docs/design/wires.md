# Wires: what a wire type and a potential each hold

The rule for what is stored of a wire, which value wins, and what reads which figure. How to use it is in the
[wires guide](../user/wires.md) and [Styles](../user/styles.md); the stored fields are in the
[field reference](../reference/fields.md).

## In five lines

- A **potential** is the net: L1, N, PE, 24V. It says what the wire is connected to, and which wire is normally used for it.
- A **wire type** is the wire on the reel: one insulation, in many sizes, each size in several colours.
- The **size** is where the figures are: amps, resistance, diameter, weight, copper. Each is kept once, whatever the colour.
- The **colour** is for the wireman. No calculation reads it. With the size it decides which part number is bought.
- A **wire** takes its type, colour and size from its potential, each on its own, unless one is changed by hand.

## What is stored, and where

Each thing is stored once, and what is not known is left out of the file.

| Where | What it holds |
| --- | --- |
| **The wire type**, for all its sizes | Name, insulation, conductor material and class, rated voltage; what its amps are based on (continuous or peak, the temperature they are for, the highest temperature of the conductor); manufacturer, supplier, description, data sheet, link, reel lengths, include in BOM, allowance; the look of its line |
| **Each size** of it | The size, mm² or AWG; amps, resistance at 20 °C, outside diameter, weight, copper; its own data sheet, only where it is not the type's; its ferrule |
| **Each colour** of a size | The colour; its manufacturer part number and supplier part number |
| **The potential** | Which wire type, colour and smallest size its wires take |
| **The wire** | Its type, colour or size, only where set by hand |
| **The cable type** | Its cores, of one size or of more (`4G2.5+2x1.5`): the parts as written. A core of a cable of that type stores a size only where set by hand |
| **The rating table** | Amps by installation method, resistance by conductor class, and the factors for grouping and temperature: for cables, and the factors for wires. No figure of a wire |

What the amps are based on stands on the type and not on each size: a maker's table is given for one temperature, and a figure on
another basis is another wire type.

## Which one wins

| | First | Then | Then |
| --- | --- | --- | --- |
| **Wire:** type, colour, size, each on its own | By hand on the wire | Its potential's | Blank |
| **Wire past a breaker, fuse or contact, with no potential** | By hand on the wire | That of the potential that feeds it, shown `from L1, which feeds it` | Blank; blank too where two feed it |
| **Cable core:** colour, size | By hand on the core | The cable's own cores (`4G2.5`), for the size | Its cable type's |
| **Look of the line:** thickness, dashes, black or colour, label rule | The potential's, each part on its own | The wire type's | The project's |
| **Number** | Typed by hand | The numbering run, with the potential's prefix | None |

- A core never takes a type, colour or size from a potential. It does take the potential's supply and kind.
- ECAD never makes a wire thicker by itself. If the load needs more, Checks says so and offers the size. A size by hand below
  the potential's smallest is kept, with a row in Checks.
- When a potential's type, colour or size changes, every wire of it follows but the values set by hand. The person is asked
  first, with how many wires change; a command asks nothing.
- `14 AWG` and `2.5 mm²` are different wires (14 AWG is 2.08 mm²). Each has a line and figures of its own.

## A line that two wires share

A line is drawn as the wire it stands for, and shows that wire's label. Where another wire goes along a part of it, as from a T
to a device, one look has to do for both:

- If one of them is a run of a busbar, the whole line is drawn as the busbar: its dashes and its weight. That is what a technician must not
  miss, since nobody cuts a wire there.
- Which wires go along a line is read from what is stored: the ends of the busbar's runs, and where the lines land on points and on each other.
  In a loop the lines do not say which way a run goes, and the wire the line stands for decides.
- The colour stays that of the wire the line stands for.

## The kinds of potential

| Kind | In a circuit |
| --- | --- |
| Phase, DC +, DC −, Control, Safety | Feed loads. Whether one is AC or DC is its supply's to say |
| Neutral, DC 0 V | Carry the current back |
| Earth | Is earth: it carries no load current, and follows no supply |
| PEN | Is earth and carries the current back, as a neutral does |
| Signal | In no load list and no volt drop, never a source |
| Custom | None of these; its description says what it is. Read as one with no kind: it counts as one that feeds, and no check says more of it |

These are what the checks and the simulation tell apart. Within a row the difference is what goes with it:

- A **phase** and a **neutral** are a mains' two sides; **DC +**, **DC −** and **DC 0 V** are those of a DC supply, with the sign of the volts.
- **Control** and **safety** are fed from what is drawn, so the simulation never takes one for a line that comes in from outside. Only a safety
  potential has a test pulse.
- A **PEN** follows the incoming supply; an **earth** never does.
- A line behind a contact, and the functional earth, are no kinds of their own: nothing reads them another way.

- The kind is filled in from the name only when a potential is made, and it is told where that is done. A name that says nothing leaves
  the kind blank; it is never taken for a phase.

- The volts of a DC − are signed, against the return.
- A PEN is said by the person. A potential made with the name `PEN` starts as one; nothing else makes one of an earth.
- The stored order of the potentials is the phase order. A list sorted on screen never changes it.
- A potential with volts but no **Fed by** is no source where something drawn leads to it, such as 24 V behind a safety relay.
  A contact is followed: behind one it is on the supply that leads there, and its wires still take what the potential itself says.

## What reads which figure

| Figure | Read by |
| --- | --- |
| Amps of the size, the temperature they are for, highest temperature | The wire against its breaker and its load. Peak amps are shown and never used: the check says there are no continuous amps |
| Resistance of the size | Volt drop |
| Size | The smallest-size check; which ferrule is bought; whether the terminal and the ferrule take it |
| Colour with size | Wire list, labels, BOM: which part number |
| The potential's supply and kind | Volt drop, loads, shorts, motor and coil voltage |
| The potential's protected at | What the wires before the first breaker must stand |
| Diameter, weight, copper | Nothing yet: trunking fill and the purchase list will |

- One module reads them, `ecad-electrical/src/styles/figures.rs`: every calculation and check asks it, and a new one (fill, weight, earth
  loop) takes its figure from there. A cable's core has its size there, and no other figure: a cable's amps are its cable type's.
- A wire of a size its type has no line for has blank figures, and the missing one is named.
- A blank rating temperature, highest temperature or conductor class gives no result, and the blank is named. Nothing is
  assumed for a wire.
- The rating table is for cables, and for grouping and temperature factors.

*An example with made-up figures.* `24V` has a panel wire in dark blue, 0.5 mm², whose line says 10 A continuous at 30 °C and
40 Ω/km. In a panel at 40 °C, with a temperature factor of 0.9 and a bundling factor of 0.8, it carries 10 × 0.9 × 0.8 = 7.2 A. One
wire set to 0.75 mm² by hand still has its type and colour from `24V`, and its figures from the line of 0.75 mm².

## Test pulses

A safety relay or a safety output sends a pulse down each channel, so that it sees when two channels touch. A connection
point and a PLC channel have one optional field: **gives** or **expects**, the pulse's name, and the device it comes from (blank:
its own). `T1` of `-K3` and `T1` of `-K5` are two pulses. It is said by a person and never guessed from a label.

A safety potential may have a pulse of its own, for a net whose output is not drawn. Where an output that gives one is
drawn on the net, the net's pulse is that one and the potential's own is not read; the two differing is for Checks to say.
Blank is nothing said: no result, and no row.

## Why

- **One type for a wire in many sizes** is how a maker sells it, and a figure typed once is right in one place. A type for each size
  and colour repeated the insulation, the temperature and the maker, and a wire set to another size was checked with the
  wrong amps.
- **The potential names the wire, not the other way round.** A potential has one normal wire. Named from the wire type, two types
  could claim one potential, and one type could serve only one.
- **Wires follow their potential** and store only what was set by hand, so a change is made once and nothing is kept twice.
  An issued revision keeps what it had.
