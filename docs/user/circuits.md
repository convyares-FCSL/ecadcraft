# Circuits: ratings, sizing and volt drop

ECAD checks that every panel wire and field cable with rating data is big enough for the device that
protects it, and that the volt drop of each is within its limit. The results are rows in the Checks list,
with the usual counter, go-to and fixes. There is no calculator screen.

Words used here are in the [glossary](../reference/glossary.md).

**ECAD ships no IEC or BS 7671 table values.** Current-carrying capacities, correction factors and
conductor resistances come from a **rating table** that you enter or import, from a source you are
licensed to use. Every number in the examples below is made up.

## The rule

For each rated wire or cable: **Ib ≤ In ≤ Iz**.

- **Ib**, the design current: the subject's own **Current drawn** (typed, in A), else the current from Power (see
  "Current from Power").
- **In**, the rated current of the protective device that feeds it, or the output current of a power supply with no
  protective device between (see below).
- **Iz**, what the conductor carries here: its rating times the correction factors.

Checks rows:

| Check | When |
| --- | --- |
| Wire or cable rated below its protective device (error) | Iz < In: `… carries 18.8 A; -Q01 is 20 A` |
| Current drawn above the protective device's rating | Ib > In; `current drawn at least …` when not every load's current is known |
| Current drawn not checked against the protective device's rating (note) | not every load's current is known, and those that are known are within In. One row for each device |
| Conductor at or above its maximum temperature (error) | the panel or ambient temperature reaches the insulation's limit |
| Volt drop over its limit | `… drops 6.0 % at 0.5 A; limit 5 % (1 mm² would drop 4.5 %)`; `drops at least …` or `would drop …` when not every load's current is known |
| Volt drop from the supply to the load over its limit | `-H91 is 12 % down from the supply; limit 5 %; -W91 drops the most, 4.0 %`; `at least …` when a length or a load on the way is missing |

Where ECAD can work out a larger size that passes, the error offers it as the fix. Other rows say what
data is missing: no protective device upstream, two devices feeding one subject, a device rating with
no readable current, no rating data, no rating table chosen, no table value for the subject, panel wires
with no bundling factor (× 1.00 used), cables with no cable type (Cu, 70 °C, class 5 assumed), cables
with no known current and no device (no volt drop), wires and cables with no volt drop (one row for each value missing, with
the number of wires or of cables), table rows not read or out of order.

A wire or cable with no rating data makes no rows, so a project that does not rate wires is not nagged. A
length typed on a wire is enough for its volt drop.

## Current from Power

A wire or cable with no current drawn typed carries the current drawn by the loads Power traced past it
(see "Current" in `power.md`): every load reached on its net or past it (through a contact, a terminal
block, a connector, its own pole of a breaker), with the source's diversity groups applied to just those loads, plus the input
current of any source fed from there. A cable carries its
most loaded core. The **Current drawn** row shows it as `from Power`; one you type wins (`typed`). A wire past which
no load gives a current (none typed, no power, no supply) reads `not known`, `no known load`:
that is not 0 A.

On a net of several wires each wire carries what is past it, seen from the source, by the wires as drawn. A feed looped
from terminal to terminal to loads of 4 A, 2 A and 1 A carries 7 A in its first wire, 3 A in the second and 1 A in the
last. Which way a wire is fed cannot always be known: it is in a ring, its net is fed by two sources, or
its source is found by the potential only. It then counts all the current of its net, never less than its own, and the
**Current drawn** row says whose: `all of L1-03`. In a ring that is the wires that run along it, whether the wires make the ring
or the lines are drawn in one. A ring can go on by an arrow and come back by another of its name, on this page or
another. A rail with an arrow of its own name at both ends is no ring by itself. A lamp's own lead from a terminal of the
ring still reads just the lamp. A net fed by two sources takes the larger. If you know what the wire carries, type its
**Current drawn**.

When there is more than one way to a load, such as two contacts in parallel, which of them carries it depends on which
are closed. Each way then reads all of the load, and so does each wire on it: with -K91 beside -K92 and -K93 in front
of a 4 A lamp, all their wires read 4 A. The device that feeds them counts the lamp once.

A start button and its sealing contact fed from two terminals of one feed are, when both are closed, a second way beside the
wire between those terminals. Part of what that wire carries on to other loads then comes by the contacts. How much depends
on the resistances of the wires and the contacts, which ECAD does not know. So **Current drawn** reads what the contacts' own loads
draw, and a row under it, **In parallel**, says the most it can be: `up to 5 A` for a 4 A lamp past the contacts and a 1 A lamp
on the second terminal. Size the wires of that way for it. It reads `4 A or more` when a load in it has no current. The volt
drop is worked out from **Current drawn**: both ways join the same two places, so the contacts' way drops no more than the wire beside
it. `ratings` gives it as `beside`.

A load fed through two or three poles of one device in series, the usual way to break DC or to load all the poles of a
motor breaker with one phase, counts once in each wire on the way: from the source to the first pole, from pole to
pole, and on to the load. A load tapped off between two poles counts up to there. It is the same for a breaker, a
contactor, an isolator and an overload relay. The way back through another pole reads no load, as any return does.

**Above the first breaker** the wires and cables carry what the breakers, fuses and power supplies below them draw, line by
line. The supply is taken to come in where the drawing ends: at a terminal, a plug or a device with one wire on it that is no
load. A feed looped to breakers whose loads draw 4, 2 and 1 A carries 7 A to the first, 3 A to the second and 1 A to the last. Where the
drawing ends at several such places, or at none, which one the supply comes in at is not known, and each wire between them counts
all the current of its net. It reads `at least` when part of what is fed is not told: a potential of the same name is drawn in
two places with no arrow between them, or the feed goes on through a device whose inside ECAD does not know (a meter wired in
series) to other breakers.

A lead to one pole of a breaker carries what that pole feeds. With poles 1 and 3 of -Q01 fed from one terminal, a lamp of 4 A
past the first and one of 1 A past the second, the lead to 1 reads 4 A, the lead to 3 reads 1 A and the wire before the
terminal 5 A.

When some of those loads have a known current and others not, the **Current drawn** row reads `at least 2 A`, `known loads only`.
Against the protective device's rating that finds one that is over already (`current drawn at least 5 A, by the loads whose
current is known; above -Q03's 4 A`). Within the rating it proves nothing, so the check is not made and Checks says so
in one note for the device, not one for each wire: Power's (`-Q03's loads draw at least 2 A, by those whose current is known;
not checked against its capacity of 4 A`), or the rating's own for a device Power gives no such row. Give the loads their
currents, or type the wire's or cable's **Current drawn**. What a volt drop does then is in "Volt drop" below.

## Where Iz comes from: the basis

Each subject uses one of three bases (**Basis** in its Rating section):

- **Datasheet**: the rated current and the temperature it is for: a panel wire's from its size in its
  [wire type](styles.md#wire-types), a cable's from its cable type. Built in for panel wires.
- **Table**: the project's rating table, looked up by installation method, insulation, loaded
  conductors and size. Built in for field cables.
- **Manual**: a rated current you type.

The project defaults are Settings ▸ Standards ▸ **Defaults ▸ Rating**: **Panel wire basis**, **Field
cable basis**, **Panel temperature (°C)** (40), **Field ambient (°C)** (30), **Rating table** (none),
**Bundling**, **Installation method** (E), **Volt-drop limit (%)** (5), **Volt-drop limit
from supply to load (%)** (5) and **Supply voltage tolerance (%)** (5).
Voltages are not among them: they are the potentials', in **Wiring ▸ Potentials** ([Wires](wires.md)).

**Loaded conductors** in the rating table are three on a three-phase supply and two on a single-phase or DC one, found
as for a volt drop ("The supply" below): what the cable's or wire's potentials give, else what its loads are connected
to. A return or an earth alone goes by the voltage in its own row, and an earth with none by the incoming supply. A
system typed on a cable wins. While it is not known there is no value from the table, and Checks says what is missing.

Correction factors:

- **Panel wires**: the panel temperature of the wire's location (each location box has a **Panel
  temperature (°C)** row; unset, the project's), or the temperature inside its enclosure by [Heat](power.md#heat) where that
  is higher (the Rating section then says what that temperature rests on), and **Bundled**: a factor from 0.30 to 1.00, or a
  circuit count (`3 bunched`) read from the table. Unset bundling counts as × 1.00, with a warning.
- **Field cables**: the **Ambient** temperature and **Grouping** (circuits grouped, 1 to 20). Without
  ambient rows in the table, the temperature factor is computed from the insulation's maximum
  temperature.

Factors are rounded to two decimals before multiplying; comparisons use the unrounded product. A current
is shown to 0.1 A, with an extra digit when it is within 0.05 A of the value it is compared with, so a
pass never reads the same as a fail.

## Where In comes from: protection

ECAD traces from the subject's net (each core's net, for a cable) through the connectivity until it
reaches the **load side** of a protective device: a fuse, MCB, RCD, RCBO, motor circuit breaker, a fuse of a fuse
bank, or a fuse position of a terminal strip. It passes through terminal blocks, connector pins, contacts (by their
pin pairs, `13`–`14`, `L1`–`T1`; a change-over between its common and either way out), and RCDs, overload relays and switches worked by hand (a main isolator) by pole;
any other device stops it. The load side is that of a device's poles only: its auxiliary contact (`13`–`14`, `95`–`96`) is a
contact like any other, and what is wired to it belongs to the breaker or fuse that feeds the contact. With no protective device between, a wire on the + of a power supply is judged by the supply's own
**Output current**: `24V-01 carries 3 A; -G01 is 20 A`, and a wire from a transformer by its rated secondary current.
One from the incoming supply is judged by what that is **Protected at**, when typed ([Wires](wires.md#what-a-supply-is-protected-at)). Wires from
a DC supply that feed breakers only count those breakers, and wires in parallel share the current: the rule and its exceptions
are in [checks.md](checks/ratings.md#wire-or-cable-rated-below-its-protective-device). A motor circuit breaker's In is the top of its setting range, or its rated current when no range is typed. Where several
devices feed a wire at once, in parallel or as two supplies joined, it is sized for their In added up and Checks names them
([the rule](checks/ratings.md#fed-by-two-protective-devices)). The trace stops after 64 nets; set
**Protected by** by hand then (`-Q01`, `-F01:3` for one fuse of a bank, or `-X01:F2` for one fuse terminal of a strip).
A power supply can be named too (`-G01`), once its **Output current** is typed, and a transformer once its secondary current is known.
A typed **Protected by** always wins. It stays with the terminal when that is numbered again or moved to another strip.

A protective device's rating is typed fields read from what you type: `B16` on an MCB reads as **curve
B, 16 A**. Ambiguous text is asked about, never guessed (a bare `16` on an MCB asks for the curve).
Text that is no rating (`see datasheet`) is kept as a note, and Checks warns **Device with no rating**.
More about device ratings: [Devices](devices.md).

## Volt drop

Worked out for each cable and each panel wire on its own, and added up along the circuit ("From the supply" below).

Nothing is assumed: the figure needs a length, a size with a resistance, the load's current and the
supply. A cable's resistance is in the rating table; a wire's is that of its size in its [wire type](styles.md#wire-types). It is checked against the limit (5 % unless the project or the cable says otherwise). The resistance is the
value at 20 °C corrected to the conductor's maximum temperature.

With resistance R in Ω/km, current I and length L in metres, the drop in volts is 2 × R × I × L / 1000 for
single-phase and DC (out and back) and √3 × R × I × L / 1000 for three-phase.

Type a cable's **Length** in its properties and a wire's in the Rating section. A wire's figure counts the way back as
a wire of the same length and size, and so does a cable's with no return core. What is on a return potential only (`N`,
`0V`) has no figure of its own and reads `counted with its line wire`; an earth has none. What the way back is sized for, and how a
load's total counts it, is in [the checks](checks/ratings.md#wire-or-cable-rated-below-its-protective-device).

With a value missing there is no figure: **Volt drop** shows a dash and what is missing, and Checks counts the wires
and the cables for each missing value:

| Shown | What to do |
| --- | --- |
| no length | type its **Length** |
| current drawn not known | give every load past it its current, or type its **Current drawn** |
| no wire size, no core size | give the wire, its type or the cable type a cross-section |
| no rating table, no resistance in the rating table (a cable) | choose a table with a resistance for the size |
| no resistance in the wire type, no highest conductor temperature in the wire type | give the size its resistance, and the wire type its **Max conductor temperature (°C)** |
| above 16 mm²: not worked out | the reactance counts too above that size |
| no potential, no supply typed for the potential, no line-to-neutral voltage typed, no voltage between two lines typed | pick the project's **Incoming supply**, or complete the potential, in **Wiring ▸ Potentials** |
| single- or three-phase not known | the loads past it say it, by what they are connected to (below). Loads of both kinds, or none found, give no figure, but for a cable on split phase. For a cable, type its voltage and system |
| no supply voltage | the cable has a system typed and no voltage: type both |
| cores on different supplies | split the cable, or type its voltage and system |

**Loads with no current.** A load whose current is not known is never counted as nothing:

- When the loads whose current is known are over the limit already, the figure reads `at least 9.6 %` and Checks warns:
  the other loads only add to it.
- Otherwise a cable is worked out at the rating of its protective device, which is more than its loads draw, so the
  figure reads high. It says so under it: **Worked out at** `4 A`, `-Q03 rating`. Give the loads their currents for the real figure.
- Otherwise, and always for a wire, there is no figure and `current drawn not known`.

**Over the limit.** The row in Checks names the next size that would be within it, with its figure: `(4 mm² would drop
3.1 %)`. Only sizes up to 16 mm² are worked out, so when none of those is within it the row says so, and offers none:
work the larger ones out with their reactance.

**The supply** is what the potentials give, from the supplies typed in the potentials table ([Wires](wires.md)).
Every voltage is one you typed: none is fixed in ECAD, and none is worked out from another. With `400/230 V 3~`
typed for `L1`, `L2` and `L3`, for example:

| The load is connected to | Worked out as |
| --- | --- |
| three lines | three-phase at the line-to-line voltage (400 V); by the worst line when they do not carry the same |
| a line and the neutral | single-phase at the line-to-neutral voltage (230 V) |
| two lines (a control transformer on `L1` and `L2`) | single-phase at the line-to-line voltage (400 V) |
| a line and the neutral of split phase (`120/240 V 1~`) | single-phase at the line-to-neutral voltage (120 V) |
| the two lines of split phase | single-phase at the line-to-line voltage (240 V) |
| a single-phase or DC potential | its own voltage |

**A cable on three lines** goes by its worst line, so single-phase loads shared unevenly between the lines never read
as if they were balanced:

- Each line carries the loads on it: those from it to the neutral, those between it and another line, and the
  three-phase ones. Past a three-pole breaker each pole carries its own loads only.
- The neutral carries the vector sum of the three lines' currents, 120° apart: √(a² + b² + c² − ab − bc − ca).
- The drop of a line is R × L / 1000 × (its current + the neutral's), against the line-to-neutral voltage. With 4, 10
  and 1 A on `L1`, `L2` and `L3` the neutral carries 7.94 A, and `L2` is the worst: 17.94 A × R × L / 1000 of 230 V.
- With the same current in every line nothing comes back, and it is the three-phase figure above.
- Two lines with a load between them drop both their currents, against the line-to-line voltage.

The Rating section names it: **Worst line** `L2`, `10 A, neutral 7.94 A`. A load typed on the cable, or its protective
device's rating, does not say which line it is in: when single-phase loads are fed it is counted with as much again in
the neutral, and reads high. `at least` leaves the neutral out, as another load can make its current smaller.

**A panel wire** is worked out by its own line in the same way when the wires of the other lines run beside it, from the same
device to the same device, and one of them feeds a single-phase load: with 4, 10 and 1 A on three wires from -X1 to -Q1, the one on
`L1` drops (4 + 7.94) A × R × L / 1000 of 230 V. The Rating section shows **Its line** `L1`. When the wires do not run together, a
wire that feeds loads of one kind goes by that kind, as in the table, and one that feeds both kinds has no figure.

**A cable on the two lines of split phase** (`120/240 V 1~`) goes by its worst line in the same way. The two lines are 180°
apart, so the neutral carries the difference of their currents. With 10 A from `L1` and 4 A from `L2` to the neutral and 6 A
between the lines, `L1` carries 16 A, `L2` 10 A and the neutral 10 − 4 = 6 A: `L1` is the worst, (16 + 6) A × R × L / 1000 of
120 V. The two lines together drop (16 + 10) A × R × L / 1000 of 240 V. With the same in both lines nothing comes back, and
each drops its own current of 120 V.

What this assumes: every load has the same power factor, the neutral is of the lines' size and length, and there are no
harmonics. Adding the neutral's current in full makes an uneven load read a little high. Third harmonics (LED drivers,
power supplies, drives) add up in the neutral and are not counted, so with many of them the figure can read low.

Three line cores, or one line and a neutral core, say it themselves. For anything else (one line with no neutral core,
two lines, a switched line) ECAD follows the wiring to the loads, and from each load's other side back through
terminals, plugs, contacts, fuses and breakers: from any way of a fuse bank, or channel of an electronic circuit
protector, to its own feed, and through a fuse
terminal to its own other side. The neutral does not have to run in the cable: the way back is then
counted as long as the cable and of its size, so type the length with that in mind when the return runs elsewhere.

On a split-phase supply type both voltages on each line, `120/240 V 1~`. With only `120 V 1~` typed, a load between the
two lines has no figure and says `no voltage between two lines typed`. A cable that feeds loads of both kinds, some to the
neutral and some between the lines, is worked out line by line, as above, and so is a panel wire beside the other line's. Lines on different supplies give nothing, and Checks notes **Cable cores on different supplies**.

A **Voltage** and a **System** (single-phase AC, three-phase AC or DC) typed in a cable's Rating section win; type both.
One alone counts only when the cores' potentials agree with it. Clear the voltage and pick **From the potentials** to go
back to what the potentials give.

The Rating section's **Supply** row shows the supply used and where it came from: `set here` or `from L1–L3`.

### From the supply

Under **Volt drop**, the row **From the supply** adds the figures of the wires and cables on the way, from the incoming supply
to the far end of the one selected, its own counted. For the wire or cable at a load it is the volt drop at the load. With
0.2 % in the incoming cable, 0.5 % in the cable past the first breaker and 1.0 % in the one to the lamp, the lamp's reads 1.7 %. An
agent gets it as `from_supply` in `ratings`, and for each load of one source in `power` with `source`.

At a load it is held against a limit of its own, **Volt-drop limit from supply to load (%)**, 5 % unless changed: Checks has one row
for each load above it ([the check](checks/ratings.md#volt-drop-from-the-supply-to-the-load-over-its-limit)).

- It starts again at 0 after a power supply or a transformer, which gives a voltage of its own.
- Percents are added, each of the voltage its own figure is of. A three-phase cable counts by its worst line, so a load on
  another line reads a little high.
- Where contacts give several ways, any of them can be the closed one: the worst way counts.
- A cable that goes out to a button and comes back in the same cable counts once: its two-wire figure already is there and
  back. If the line then goes out again in that cable to a load at its far end, the cable counts twice: once for the button and
  once for the load. A three-phase cable counts each time it is passed.
- A line that goes out in one cable and comes back in another counts one way of each, half of its two-wire figure. ECAD knows
  that it comes back when both cables end on the same device there, such as a terminal strip, or on devices with the same
  **Location**. Where neither says so each cable counts in full, and the figure reads high: give the devices their locations.
- Above the first protective device it follows the drawing back to where it ends: through a main switch to the incoming
  terminals or cable.
- A load that is not reached from a source has no figure. No check is made against it: the limit is for each cable and wire.

It reads `at least 1.2 %`, and says beside it what is not counted, when a cable or a wire on the way has no volt drop (no
length, size or current), when a figure rests on the known loads only, and when part of the way is not known: the supply can
come in at several places, or a circuit is reached by its potential's name only. It also says what is in it, so you see whether
a cable is missing or only panel wiring: `at least 3.4 %`, `2 cables counted, 5 panel wires have no length` has every cable on the
way, and `-W90 not counted` has not. Panel wires drop little, but they are never taken as nothing without saying so.

## The Rating section

**Wiring ▸ Wires** and **Wiring ▸ Cables** show a **Rating** section in the right panel for the
selected wire or cable: **Basis**, the rated or table value, the temperature and bundling or grouping
factors (an unset factor shows `not set: × 1.00 assumed`), **Carries** with the protective device and a
tick or a warning, **Supply**, **Volt drop** and **Current drawn**; for cables **Method**, **Voltage** and **System**, for wires **Length**. Each value you type there is one
step of undo. A Checks row's **Show rating** fix selects the subject.

## Rating tables

Settings ▸ Standards ▸ **Rating tables**: make a table, enter rows, **Apply rows**, then choose it in
**Defaults ▸ Rating ▸ Rating table**. **Import CSV…** and **Export CSV** take a file chosen with **Choose…**. The screen
reminds you: enter only values you are licensed to use.

One row per line, comma-separated; a header line starting `kind,` is skipped and `#` starts a comment:

| Kind | Columns |
| --- | --- |
| `capacity` | method, insulation, loaded conductors, size (mm²), amps |
| `ambient` | insulation, °C, factor |
| `grouping` | method, circuits, factor |
| `resistance` | conductor class, size (mm²), Ω/km at 20 °C |

Methods are `A1 A2 B1 B2 C D1 D2 E F G`; insulation is `pvc`, `xlpe` or a maximum temperature from 50 to
250 °C. A table holds at most 4 000 rows and 256 KiB. Made-up example:

```
capacity,E,pvc,3,1.5,20
grouping,E,3,0.90
resistance,5,1.5,10.0
```

## Motors and their supply

A motor's rated voltage and frequency are checked against the supply of the potential on its nets
(a supply such as `400/230 V 3~ 50 Hz`, in **Wiring ▸ Potentials**; the earth's row is not read for this). Checks warns **Rating
differs from its supply** when the voltage is further off than the **Supply voltage tolerance** (5 %: a
motor is built to run within about ±5 % of its rated voltage), the motor is not rated for the supply's frequency (`50 Hz`; `50/60 Hz` is made for both, `47–63 Hz` for all between), or the phases do
not fit. An AC motor on a DC supply has the row, and so has a DC motor on an AC one. An empty **Rated voltage** on a supplied net offers **Use 400 V**; nothing is filled in until
you click it. The [motor's other figures](devices.md#a-motors-figures) are worked out at that voltage all the same.

The voltage of a coil, a lamp or other load, a power supply's input and a sensor is checked in the same way, within the same tolerance:
see [Rating differs from its supply](checks/ratings.md#rating-differs-from-its-supply).

## Command window

```
rating {"wire": "<conductor id or wire number>", "basis": "datasheet", "bundling": "0.8"}
rating {"cable": "-W01", "basis": "table", "method": "E", "ambient": 35, "grouped": 3, "current_drawn": 0.5}
rating {"cable": "-W01", "vd_limit": 7}
rating {"location": "+CAB1", "temperature": 40}
ratingtable {"name": "My table", "source": "<where the values come from>", "csv": "capacity,E,pvc,3,1.5,20"}
ratingtable {"import": "C:/tmp/table.csv"}
ratings {"cable": "-W01"}
setstyle {"catalogue": "wire", "id": "l", "fields": {"rated_current": "27", "rated_at": "30"}}
```

`rating` also takes `manual`, `protected_by`, `voltage`, `system`, `cable_type` and `many` (up to 500
subjects at once); each call is one transaction and `null` clears a value. It answers with the wires
and cables it set; `ratings`, which only reads, works out what they are rated at.
`ratingtable` with `import` or `export` works at the command window only; an agent passes `csv`.

## Limits

- No fault-protection check (earth fault loop impedance, adiabatic k²S²).
- The volt drop from the supply starts where the drawing does: what drops before it, in the installation, is not known.
- The `rating` command has no prompt sequence at the command window; its JSON form works.
