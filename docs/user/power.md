# Power

Power shows whether every supply is big enough for what it feeds, and whether every enclosure can lose its devices' heat. It goes by the drawing and
by values you type from datasheets.

| To | Do this |
| --- | --- |
| See how loaded each supply, breaker and fuse is | [Is a supply big enough?](#is-a-supply-big-enough) |
| See how warm an enclosure gets | [Heat](#heat) |
| Add a fan, a heater or an air conditioner | [Coolers and heaters](#coolers-and-heaters) |
| Say that not all loads run at once | [Loads that never run together](#loads-that-never-run-together) |
| Know what is counted, and what is not | [Current](#current), [How the heat is worked out](#how-the-heat-is-worked-out) |

ECAD ships no table values from any standard or catalogue: every number on this page is made up to show the arithmetic. The words (capacity, current
drawn, load, inrush, boost) are in the [glossary](../reference/glossary.md#power).

## Is a supply big enough?

1. Open **Calculations ▸ Power**. It has a row for each source, under the source that feeds it: a supply, transformer, breaker, fuse or PLC backplane.
2. Read **Load (%)**, the current drawn against the capacity: the warning colour above the warn level, the error colour over 100 %. `no capacity`
   means that the source's rated current is not known.
3. Select a row. Properties lists what its **Checks** say, its **Capacity**, each load with its current and where that came from, and what is spare.
4. `at least 2 A` means that some loads have no known current. Type what is missing: **Current drawn (A)** or a rating on the load.

- **Show** on the ribbon has **Inrush** (its column), **Diversity** (off: every load at once) and **Above warn** (only the sources above the warn
  level). They change only what you see.
- **Its page** and **In Panels** go to the source. **Columns** and **Export** (CSV or Excel) are for the rows shown.
- A click on a heading sorts by it and lists every row flat; a third click, or one on **Source**, brings the tree back. The arrow of a row folds what
  is under it, as Left and Right do.
- The head counts the sources, those above the warn level and over, and the loads with no data. Over the table stand the loads that no source reaches.

## What Power reads

- **Potentials** ([the potentials table](wires.md#the-potentials-table)): the supply of each (`24 V DC`), its kind and, where it has more than one
  supply, the device that feeds it, **Fed by**.
- **Settings ▸ Panel and power ▸ Power and heat:** the warn level, the ambient and the inside limit of an enclosure without its own, and **Loads start**, one after
  another or all at once. **Set in Settings** in Properties goes there.
- **An enclosure's heat**, in its Properties ([Heat of an enclosure](#heat-of-an-enclosure)).

**A device's figures**, in Device properties: its heat under **On the panel**, the others under **Rating**. Each is empty until you type it, and only those that apply are shown:

| Value | On | Allowed |
| --- | --- | --- |
| **Heat loss (W)**, at rated load | every device, PLC slots too | 0–10 000 W |
| **Current drawn (A)** | a device with no current in its rating: a PLC slot, a general device. A breaker, fuse or power supply has its Rated, Output or Input current in its rating | 0.001–6 300 A |
| **Inrush (A)** | loads, motors and power supplies | 0.001–6 300 A |
| **Boost (A)** | sources | 0.001–6 300 A |
| **Derating**, `40C 2.5%/K`: from a temperature, % per kelvin | sources | −40–90 °C, 0–20 %/K |
| **Diversity group** | loads | one of the project's |
| **Cooling or heating** | [coolers and heaters](#coolers-and-heaters) | airflow 0.1–10 000 m³/h; heater and cooling power 0.1–10 000 W; cooling per kelvin 0.1–10 000 W/K; the temperatures it is stated at −60–120 °C |

### Loads that never run together

A **diversity group** is a group of loads that are not all on at once.

1. In **Settings ▸ Panel and power ▸ Power and heat ▸ Loads that never run together** type a name and a number on the blank line: how many are **On at once** (`4`, 1
   to 10 000), or a factor (`70 %`, more than 0 to 100).
2. On each load pick the group at **Diversity group** in Properties.

A group with a count takes its largest members (`4` of six 0.5 A valves: 2 A); a factor multiplies their sum. `Valves` and `valves` are one group. A
new name typed over the old one keeps the loads; the cross removes the group, and its loads leave it.

## Heat

1. Open **Calculations ▸ Heat**. It has a card for each enclosure.
2. Select a card and, in Properties under **Heat**, pick its **Heat transfer**. With none, nothing is worked out and nothing is said.
3. Type the **Heat loss (W)** of the devices. The table under the cards lists them, with `no heat loss typed` where it is missing.
4. Read the card: the heat loss against the capacity, and the temperature inside against its limit.

**Every device whose location is the enclosure's counts**, placed on the layout or not, so Heat works before the layout is drawn.

### Heat of an enclosure

What is typed of an enclosure's heat is in the section **Heat** of its Properties: in **Panels**, on its layout page with nothing selected, and beside
its card in **Calculations ▸ Heat**.

- **Mounting** (on a wall or free-standing), **Left side** and **Right side** (in free air, or against a wall or a neighbour).
- **Ambient (°C)** and **Inside limit (°C)**, the warmest its inside may be. Left blank they are the project's, shown faint.
- **Heat transfer**: an entry of the project's heat-transfer table, or a value for the whole enclosure such as `11.9 W/K`. The table starts empty: add
  entries from your enclosure manufacturer's data. **Surface heat transfer** under it is what the surface loses for each kelvin.
- **Minimum ambient (°C)** and **Minimum inside (°C)**, for a heated enclosure only. It needs both; with one cleared it is not heated.
- **Other loads**: heat in it that no device of the project gives off, each with a few words and its watts (0–10 000 W, up to 100 of them). Watts on
  the blank line add one; the cross, or its watts cleared, removes it.

Once the heat transfer is given, the section says:

- **the temperature inside** and what it rests on: `36.7 °C, from 20 W and +CAB1's surface; 3 devices have no heat loss typed`. A device with none
  typed counts as 0 W, so the enclosure may be warmer than that. With coolers it is the temperature with them running, and names each with what it
  counts for;
- **the Panel temperature** typed, on the location box or for the project, and which of the two the panel wires are rated at: the higher;
- when heated, the heating it needs and what its heaters give.

### Coolers and heaters

A fan, filter fan, heater, air conditioner or heat exchanger is a device like any other.

1. Place its symbol (a motor for a fan, the heater, or [one you make](devices.md)), give it its tag, its part and the enclosure's location, and put it
   on the panel.
2. In its Properties, under **On the panel ▸ Cooling or heating**, pick what it is.
3. Type its figures from the datasheet:

| Cooling or heating | Figures | What counts |
| --- | --- | --- |
| **Fan (no filter)** | **Airflow (m³/h)** | 0.335 W/K for each m³/h |
| **Filter fan** | **Airflow (m³/h)**, with the filters it is used with: less than the fan blows by itself | the same |
| **Heater** | **Heater power (W)** | against the heating needed, for a heated enclosure |
| **Air conditioner** | **Cooling power (W)**, and the temperatures it is **Stated at**: **inside** and **ambient** | the cooling power |
| **Heat exchanger** | **Cooling per kelvin (W/K)** | those W/K |
| **Custom** | a **Name** of your own, with **Cooling per kelvin**, or a **Cooling power** and its two temperatures, or both | what is typed |

- **A blank figure is not counted**, and the enclosure's Heat says so: `-E10 not counted: no airflow typed`. A heater left out is named beside the
  heating needed.
- **The cooling is taken as running all the time.** A thermostat is not worked out, so this is the warmest day with every cooler on. Heaters are taken
  as off then, and coolers as off for the heating needed.
- **A fan that only stirs the air inside** takes no heat out: leave its Cooling or heating blank.
- **What a cooler or fan gives off inside** is its **Heat loss (W)**, as for any device; type `0` where there is none.
- **An air conditioner's cooling power** holds at the two temperatures its datasheet states. It gives less in warmer surroundings and for a cooler
  inside, so:
  - with an ambient above the stated one it is not counted, and Heat says so. Type the power the datasheet gives for that ambient or a warmer one,
    with its temperatures;
  - with more cooling than heat, the inside reads the stated inside temperature `or below`: how far below is not known;
  - stated for a warmer inside than the limit, it is not in the capacity, and Heat says so.

### The Heat tab

- **A card** has the enclosure's location, size and mounting, its heat loss against its capacity (`Heat loss 120 W, capacity 227 W`, or
  `no heat transfer chosen`), its inside temperature against the limit (`Inside 38.2 °C of 40 °C`, or `not known`), and its cooling. Its edge is the
  warning colour above the warn level, the error colour when over.
- **The heat sources** under the cards are the devices of every enclosure, or of the card selected: whether each is placed, its heat loss at rated
  load, its load (%), how the heat goes with the load (Scaling), its heat loss now, and a note: `no heat loss typed`, or `rated` for a device counted
  at its rated heat loss because its load is not known.
- **Properties** of a card has the size and each face counted, the Heat section, each cooler with what of it is counted or why it is not, the heater
  needed and the result.
- **In Panels** on the ribbon opens the layout page. Tab reaches the cards; Enter or Space selects one.

## Current

The exact rules of what a source feeds. Each **source** is traced from the drawing: a fuse, MCB, RCBO or motor circuit breaker, each output of a fuse
bank, each channel of an electronic circuit protector, a fuse position of a terminal strip, a power supply, a transformer, a PLC node's backplane.

### What is followed

- From the source's outputs through terminal blocks, connector pins, [contacts](#which-points-are-a-contact), solid-state relay outputs, RCDs, overload
  relays and switches worked by hand (a main isolator), to every **load**: a load, motor, indicator, sensor, coil, PLC node, or any device with a
  current drawn typed.
- **A source under a source** (a breaker feeding a power supply) is a **branch**: its own loads are under it, and its input current is a load of the
  source above.
- **A fuse terminal** is a source by itself, not its whole strip. The other terminals of the strip lead on from it like any other device. One behind
  another is a branch of it.
- **Not followed:** neutral, DC 0 V, earth and signal potentials (`N`, `0V`, `PE`).
- **A potential on another page** with no reference arrow to its supply is fed by its **Fed by** device; with none, by the one source that feeds that
  potential elsewhere.
- **A load reached on more than one net** (on `L` and on an `N` that is not a return, or on `L1`–`L3` of a three-pole breaker) loads each of them.

### Supply side and outputs

Each connection point of a power supply, a transformer or a protective device is on its **supply side** or an **output**. It gets this from its
marking when the symbol is placed:

| Device | Supply side | Outputs |
| --- | --- | --- |
| Power supply | `L`, `L1`–`L3`, `N`, `PE` | its other points (`+`, `-`) |
| Transformer | its primary (`1…`) | the others |
| Breaker, fuse | `1`, `3`, `5`, `7`, `L1`–`L3`, `N1` | `2`, `4`, `6`, `8`, `T1`–`T3`, `N2` |

The numbers of a fuse bank and an electronic circuit protector go the same way. An auxiliary contact has none, whatever its number.

- **Change one** in **Symbol properties ▸ Connection points**, at **Side** in the point's opened row. A symbol of your own can say it for each point
  ([Draw a new symbol](library.md#draw-a-new-symbol)), and then every copy starts with it. A connector pin or a point added later has none.
- **A power supply with none** feeds nothing until you set them.
- **A breaker or a fuse with none** takes them from its symbol; when that says nothing either, Checks reports it ([Protective device with no poles
  marked](checks/ratings.md#protective-device-with-no-poles-marked)).
- **On any other device** a point set to the supply side says that it takes its supply there and gives none to a motor
  ([Checks](checks/ratings.md#rating-differs-from-its-supply)).

### Which points are a contact

Power, Circuits, Checks and Simulation all go by the same answer, which is the first of these that says it:

1. **The sides** of a breaker's or a fuse's points, as above. A neutral marked `N` on both sides is a pole too. Which of its two points is fed is not
   known, so a wire on it goes by no protective device.
2. **The symbol.** A built-in one says which of its points are a pair, and a copy of it says the same, whatever you mark the points with.
3. **A symbol drawn as a contact** with two points.
4. **The numbers:** `13` with `14`, `21` with `22`, and `11`, `12` and `14` of a change-over. On a symbol of your own that is a relay or a contactor they
   count only when its coil is marked `A1` and `A2`, as a small plug-in relay has its coil at 13 and 14.

Where none of them says it there is no contact: ECAD does not guess, and what is behind it is [not reached](#what-is-not-known-is-said).

### Contacts, sensors and slots

- **The outputs of a safety relay and the DC OK contact of a power supply** are contacts like any other. What is behind them counts in the breaker that
  feeds them, not in the relay's or the supply's own draw.

- **A contact round a fuse or a breaker** leads back to the net that feeds it. What is on that net is fed there, not through the fuse, so neither the
  fuse nor the wire that feeds it counts it. A contact that leads back further up, past another contact before the fuse, is not told apart: the fuse
  counts what is there too, and can read high.
- **A change-over contact** (11, 12 and 14) fed at its common leads to both ways out, and what is on each counts, as which is closed is not known: 4 A
  on 14 and 1 A on 12 count 5 A. Fed at 12 it leads to the common, and never on to 14.
- **What a PNP sensor or a PLC slot switches** comes by its supply point. A lamp of 4 A on the output of a sensor that draws 0.1 A counts 4.1 A in
  what feeds the sensor's `+`; a valve on a digital output channel counts in what feeds the slot's `L+`.
- **A relay output** is a contact of its own: what it switches comes by the common its slot's [terminals](plc.md#terminals-of-a-slot) name for it,
  once that common is drawn, and never by `L+`.
- **An NPN sensor** sinks its load's current, which counts where the load is fed.
- **Poles in series** (2 to 3, 4 to 5) lead on from one to the next. A load past them counts once in the breaker, and in every source above it.

### The current of a load

The first of these that is there:

1. its typed current;
2. its power over the supply of its potential (`2 W` at `24 V DC` is 0.083 A; power factor 1; three-phase loads `P / (√3 × U)`);
3. a coil's control power over its voltage;
4. a PLC node's power over its supply;
5. the current drawn in its datasheet values.

- **A motor's** power is mechanical, so with no rated current typed its current is [worked out](devices.md#a-motors-figures) from the power, the
  voltage, the power factor (a DC motor has none) and the efficiency. With one of those not known it counts as no current.
- **A power supply's** input current is scaled by how loaded its output is (1.1 A at 31 % load counts 0.34 A). With no input current it is its output
  power over its efficiency and the voltage of the net that feeds it. With neither input current nor efficiency it counts as no load data.
- **A downstream breaker** draws what its own loads draw.

### Several poles, and two fuses side by side

- **A breaker or fuse of several poles** counts its most loaded line. Each load counts on the poles that feed it, through the breakers between: lamps
  of 4, 10 and 1 A from L1, L2 and L3 to N draw 10 A, not 15 A, and Properties says `L2, the most loaded line`. A three-phase load counts its current
  in each line, a load between two lines in both. With one pole, or the same in every line, no line is named. Its inrush is the largest of its lines'.
- **A transformer typed as `3~`** goes by its lines in the same way. Under a power supply or any other transformer all of the breaker's loads count
  together.
- **Two fuses or breakers side by side** to one load each count all of it, as either may carry it alone. What feeds both counts it once, and so do the
  wires there.

### Inrush

The inrush of a source is the current drawn while its largest load switches on: the current drawn, plus the most any one load's inrush is above what
it draws when running. With **Loads start** set to all at once, every load switches on together. It is only compared with a typed **boost**. How long
a boost is held is not kept.

### Capacity

The capacity is the rated current: a protective device's or fuse position's, a power supply's output current, a PLC node's **Backplane capacity**, a
transformer's rated secondary current (its **Output current** when typed, else its power over its secondary voltage, or for `3~` over 1.732 times that
voltage).

**A source with a derating** gives less above its start temperature. The temperature is, in order: the **Panel temperature** typed on the location
box, taken as it is; the temperature inside the enclosure by [Heat](#heat), worked out from the loads before derating; with neither, there is no
derating. A source derated to nothing with a load on it is **over**. When the enclosure's temperature rests on the loads whose current is known only,
it is at least that warm, and the source may give less: its capacity reads `at most 4.8 A`. A current drawn over that is still found; within it the
check is not made, and Checks says so in one note for the source.

### What is not known is said

**A load with no current** is never counted as nothing. The sums of every source over it, through the breakers and power supplies between, are of the
loads whose current is known: **Current drawn** and **Inrush** read `at least 2 A`. What is over already is still found
(`-Q03's loads draw at least 5 A, by those whose current is known; its capacity is 4 A`). Within the capacity, or with no known load at all, the check
is not made, and Checks says so in one note for the source.

**A load that no source reaches** counts nowhere, so it is named over the table (`no source reaches -H91, -M02`) and in Checks, one row for each.

- It is a load with a wire on it: one just placed is not named, nor a contact that draws nothing.
- A load past a device that is not followed, or on a potential no one supply gives, is in the list; Checks names that device or potential instead.
- So is a breaker behind such a device: 24 V behind a safety relay that is drawn as a plain box is no supply, whatever volts its potential has, until
  you set its **Fed by**.
- A potential behind a contact that is drawn, such as a control potential that a relay switches, is on the supply that leads to the contact, and needs
  no **Fed by**.
- Nothing drawn leads to a potential that comes in from outside: a breaker on that is not named.

**Sources that feed each other in a loop** leave one draw out, as Checks says. So each of them, every source above and the wires between and above
read `at least` too. The wire that brings the draw left out has no load given. A lamp's own lead still reads the lamp.

**Where current goes on past what is followed**, to something that no source counts, the source reads `at least`, and so does everything above it:

- from a breaker fed from its load side, a PLC slot's analogue output, a relay output whose common is not drawn, a slot with two supply points of
  different names, or a device whose inside ECAD does not know. Checks names the device (`-Q94 leads on to loads that no source counts`);
- into a power supply whose points have no side;
- round a breaker whose poles feed each other in a ring, or where one is fed by the breaker's other poles and by another source: at which of them it
  comes in is not known;
- past the 4,096 nets a trace goes;
- on a potential that more than one supply gives, to loads or breakers that are joined to it by name only.

With one supply on a potential, what is joined to it by name only counts in that supply, a breaker elsewhere included. By which of the supply's own
wires it comes is not known, so those read `at least`.

The wires and cables on a traced net carry these currents in their ratings when no current drawn is typed on them ([Current from
Power](circuits.md#current-from-power)).

**Numbers next to a limit** get one more decimal at a time until the two differ: 10.004 A on a 10 A source reads
`loads draw 10.004 A; its capacity is 10 A`, and 80.3 % reads `80.3 %` next to an 80 % warn level.

## How the heat is worked out

A balance of heat in and heat out at a steady temperature, on the mean air inside.

**Heat in**

- **A device's heat loss** is the one typed, at rated load, scaled by how loaded it is: a power supply's **linear** (`× load`); a protective device's,
  a contact's or a terminal block's **square** (`× load²`); everything else **fixed**. A power supply with no heat loss and an efficiency typed loses
  `P_out × (1/η − 1)` at its present load. A device with neither gives 0 W and is counted as having no heat loss typed.
- The enclosure's **other loads** are added whole.

**Heat out**

- **The free surface** is every face, less the back when on a wall, less the floor when free-standing, less each side against a neighbour. An 800 ×
  1200 × 300 enclosure on a wall with both sides free has 2.16 m².
- **Heat transfer** is the table's W/m²K times the free surface, or the W/K typed for the whole enclosure. 5.5 W/m²K on 2.16 m² gives 11.88 W/K.
- **Each fan and filter fan** with an airflow typed removes 0.335 W/K per m³/h: 100 m³/h removes 33.5 W/K. A **heat exchanger** removes the W/K typed,
  an **air conditioner** its cooling power.

**The result**

- **Capacity:** its W/K together times (inside limit − ambient), and its cooling power: (11.88 + 33.5) × (40 − 35) = 226.9 W.
- **Inside:** ambient + (heat loss − cooling power) ÷ W/K. This is the mean; the top of a cabinet runs warmer.
- **Heater needed:** the surface's W/K times (minimum inside − minimum ambient), with devices and coolers off: 11.88 × (5 − (−10)) = 178.2 W, against
  the power of the heaters located there.
- **With an air conditioner:** 920 W in an enclosure of 11.88 W/K at 35 °C, with 800 W of cooling stated at 35 °C inside and 35 °C ambient: 35 + (920
  − 800) ÷ 11.88 = 45.1 °C inside, and a capacity at 40 °C of 11.88 × 5 + 800 = 859.4 W. With 500 W it reads `35 °C or below`.

The only constants in it are air's own: 1.2 kg/m³ and 1005 J/(kg·K), near 20 °C at sea level. Thinner air at a height above it takes less away.

**Loads whose current is not known.** A supply's or breaker's load may rest on the known loads only. Its load and heat loss, the enclosure's heat loss
and its inside temperature then read `at least 38 W`, with `known loads only`, wherever they are shown. What is over already is found
(`+CAB1's heat loss is at least 320 W, by the loads whose current is known; its capacity is 226.9 W at 40 °C`); below the warn level the check is not
made, it reads `no load data`, and Checks says so in one note for the enclosure. A device counted at its heat loss at rated load is counted in full.

**Where the temperature is used.** A **location box** at the enclosure's location shows it as **Computed inside** (`36.7 from Heat`), under its
**Panel temperature**. Panel wires are rated at the panel temperature (the box's own, else the project's), or at the computed one where that is
higher, so that none is rated for cooler air than it has; the box and the wire's **Rating** then say so. A supply's derating takes the box's as it is
typed.

## Checks

Supplies over or near their capacity or over their boost, loads fed twice, missing data, and enclosures over or near their capacity are rows of the
Checks list ([Checks: power and heat](checks/power.md)). A source's row offers **Show in Power**; an enclosure's **Show in Heat**, or **Choose heat
transfer** when it has none (**Open the heat table** while the table is empty); a potential's **Open potentials**.

## Limits

- No trip curves, selectivity or short-circuit currents.
- No thermostats, and no cooling curves: a cooling power counts as typed, at the temperatures it is stated at. No condensation.
- A return conductor (`0V`, or `N` set as a return) is not followed, so it carries no current from Power.
- Phases are modelled for breakers, fuses and three-phase transformers only: a three-phase power supply's input from its efficiency is worked out at
  the voltage of the net that feeds it, as for one phase.
- A value out of range in a file made elsewhere (a negative heat loss, a current over 6 300 A) is not used, and a Checks row names it.
- No built-in heat-transfer coefficients, fan curves or diversity defaults: you supply them.
- A terminal strip's heat loss is the one typed, scaled by the load² of its most-loaded fuse position, for the whole strip: it overstates a strip
  whose positions carry different currents, and does not find the one hot terminal in a row.
- Typed commands are in [Commands and scripts](scripts.md#power-and-heat).
