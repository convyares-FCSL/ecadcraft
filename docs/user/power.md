# Power

Power shows whether every supply in the panel is big enough for what it feeds, and whether every
enclosure can lose its devices' heat loss. It works from values you type from datasheets and from
your enclosure manufacturer's data: ECAD ships no table values from any standard or catalogue. Every number
on this page is made up to show the arithmetic. What each word means
(capacity, current drawn, load, heat loss, inrush, boost) is in the [glossary](../reference/glossary.md#power).

The **Calculations** workspace has two tabs in the ribbon, **Power** and **Heat**: they choose what the
table shows. Power's ribbon has **Its page** (the page the picked source is drawn on) and **In Panels** (the source on its panel page) in **Go to**, **Inrush** (its column), **Diversity** and **Above warn** (only the sources above the warn
level) in **Show**, and **Columns** and
**Export** (the rows shown, as CSV or Excel) in **Data**. The table's head has the filter and the counts.

## What Power reads

- **Potentials** ([Wires](wires.md), "The potentials table"): each potential's supply (`24 V DC`), its
  kind ([one of nine](wires.md#the-potentials-table)) and, where a potential has more than one supply, the device that feeds
  it.
- **A device's power values**, part of its datasheet values: heat loss (W, at rated load), current drawn (A, for
  a device that draws from a supply and has no current in its rating: a PLC slot, a general device; a
  breaker's, fuse's or power supply's current is its rating's Rated, Output or Input current),
  inrush (A), boost (A), derating (from a temperature, % per kelvin), what it is of a cooler or heater with its figures
  ([Coolers and heaters](#coolers-and-heaters)), and its diversity group. Each is left empty until typed. Allowed: heat loss
  0–10 000 W; currents 0.001–6 300 A; derating from −40–90 °C at 0–20 %/K;
  airflow 0.1–10 000 m³/h; heater and cooling power 0.1–10 000 W; cooling per kelvin 0.1–10 000 W/K; the temperatures a cooling
  power is stated at −60–120 °C. Select one device: Device properties' **Datasheet values**
  fold shows the rows that apply to its group (current drawn only where it has no current in its rating,
  inrush on loads, motors and power supplies, boost and derating on sources, the diversity
  group on loads) and its summary adds the heat loss (`45 × 90 × 75 · 12 W`). Each row is typed as
  `setprop` takes it (`40C 2.5%/K`). **Cooling or heating** is picked from its list, and the figures of what was picked are the
  rows under it; another pick keeps the figures it has too.
- **Diversity groups**: the project's table of groups of loads that are not all on at once, each with
  a count on at once (`4`, 1 to 10 000) or a factor (`70 %`, more than 0 to 100). It starts empty. Set them in
  **Settings ▸ Panel, power and ratings ▸ Diversity groups**: a line per group with its name, **On at once** and how many
  loads it has. A name and a number on the blank line add one; a name typed over renames it and its loads follow; the cross
  removes it and its loads leave it. A load joins its group in its Properties, under **Diversity group**, and **On at once** under
  it says how many of the group count. Typed:
  `powergroup {"name": "Valves", "on_at_once": 4}` (or `"factor": 70`) makes or changes one;
  `powergroup {"devices": ["-Y01", "-Y02"], "group": "Valves"}` puts devices in it (`"group": null` takes
  them out); `{"rename": "Valves", "to": "Solenoids"}` renames it and its members follow;
  `{"remove": "Valves"}` removes it and its members leave it. Each is one step to undo.
- **The warn level**, the ambient and the inside limit an enclosure without its own takes, and the project's starts, in **Settings ▸
  Panel, power and ratings**. **Set in Settings** under a source's **Warn level** and **Diversity** goes there.
- **An enclosure's heat conditions**, typed in one place, its Properties ([Heat of an enclosure](#heat-of-an-enclosure)).

A PLC slot's heat loss is typed like every other device's.

## Current

Each **source** (a fuse, MCB, RCBO or motor circuit breaker, each output of a fuse bank, each channel of an electronic circuit protector, a fuse position of a
terminal strip, a power supply, a transformer, a PLC node's backplane) is traced from the drawing to what it feeds:

- From its outputs, through terminal blocks, connector pins, contacts, solid-state relay outputs, RCDs, overload
  relays and switches worked by hand (a main isolator), to every **load** it
  reaches (a load, motor, indicator, sensor, coil, PLC node, or any device with a current drawn
  typed). A source it reaches on its supply side (an MCB feeding a power supply) is a **branch**: its
  own loads are under it, and its input current is a load of the source above.
- A fuse terminal is a source by itself, not its whole strip: the other fuse, disconnect and feed-through terminals of
  the strip lead on from it like any other device. A fuse terminal behind another one is a branch of it.
- The **supply side** and **outputs** of a power supply, a transformer or a protective device are its connection points' roles. Each
  point gets one from its marking when the symbol is placed: a power supply's `L`, `L1`–`L3`, `N` and `PE`
  are its supply side, its other points (`+`, `-`) its outputs; a transformer's primary (`1…`) is its supply
  side; a breaker's or fuse's `1`, `3`, `5`, `7`, `L1`–`L3` and `N1` are its supply side, its `2`, `4`, `6`, `8`, `T1`–`T3` and
  `N2` its outputs, as are the numbers of a fuse bank and an electronic circuit protector. An auxiliary contact has none, whatever
  its number. A symbol of your own can say it for each point in the symbol builder ([Draw a new symbol](library.md#draw-a-new-symbol)),
  and then every copy starts with it. Change one in **Symbol properties ▸ Connection points**, at **Side** in the point's opened row, or with
  `pointrole {"device": "-G01", "point": "L1", "role": "supply"}` (`output`, or leave `role` out to clear it). Power reads the roles of these devices only; on another
  device a point set to the supply side says that it takes its supply there and gives none to a motor
  ([Checks](checks/ratings.md#rating-differs-from-its-supply)). A connector pin or a point added later has none. A breaker or a fuse with no role on
  any of its points takes them from its symbol; when that says nothing either, Checks reports it
  ([Protective device with no poles marked](checks/ratings.md#protective-device-with-no-poles-marked)). A power supply with none feeds
  nothing until you set them.
- A contact round a fuse or a breaker leads back to the net that feeds it. What is on that net is fed there, not through the
  fuse, so neither the fuse nor the wire that feeds it counts it. A contact that leads back further up, past another contact
  before the fuse, is not told apart: the fuse counts what is there too, and can read high.
- A change-over contact (11, 12 and 14) fed at its common leads to both ways out, and what is on each counts, as which is
  closed is not known: 4 A on 14 and 1 A on 12 count 5 A. Fed at 12 it leads to the common, and never on to 14.
- What a PNP sensor or a PLC slot switches comes by its supply point. A lamp of 4 A on the output of a sensor that draws
  0.1 A counts 4.1 A in what feeds the sensor's `+`; a valve on a digital output channel counts in what feeds the slot's
  `L+`. A relay output is a contact of its own: what it switches comes by the common its slot's [terminals](plc.md#terminals-of-a-slot)
  name for it, once that common is drawn, and never by `L+`. An NPN sensor sinks its load's current, which counts where the load is fed.
- The poles of a breaker wired in series (2 to 3, 4 to 5) lead on from one to the next. A load past them counts once in
  the breaker, and in every source above it.
- Neutral, DC 0 V, earth and signal potentials (`N`, `0V`, `PE`) are never walked.
- A load reached on more than one net (on `L` and on an `N` that is not a return, or on `L1`–`L3` of a
  three-pole breaker) loads each of them.
- A potential drawn on another page with no reference arrow to its supply is fed by the potential's
  **Fed by** device; with none, by the one source that feeds that potential elsewhere.

The current a load draws is, in order: its typed current; its power over the supply of its potential
(`2 W` at `24 V DC` is 0.083 A; power factor 1; three-phase loads `P / (√3 × U)`); a coil's control power
over its voltage; a PLC node's power over its supply; the current drawn in its datasheet values. A motor's power
is mechanical, so with no rated current typed its current is
[worked out](devices.md#a-motors-figures) from the power, the voltage, the power factor (a DC motor has none) and the efficiency; with one of
those not known it counts as no current. A power supply's input current is scaled by
how loaded its output is (1.1 A at 31 % load counts 0.34 A); with no input current, its output power over
its efficiency and the voltage of the net that feeds it. A downstream breaker's draw is what its own loads draw
(`its loads`); a power supply under a source with neither input current nor efficiency counts as no
load data.

**A breaker or fuse of several poles** counts its most loaded line. Each load counts on the poles that feed it,
through the breakers between, and the line with the most is what is held against the capacity: lamps of 4, 10 and 1 A from
L1, L2 and L3 to N draw 10 A, not 15 A, and Properties says `L2, the most loaded line`. A three-phase load counts its
current in each line, a load between two lines in both. With one pole, or the same in every line, no line is named. Its
inrush is the largest of its lines'. A transformer typed as `3~` is held by its lines in the same way.
Under a power supply or any other transformer all of the breaker's loads count together.

**Two fuses or breakers side by side** to one load each count all of it, as either may carry it alone. What feeds both
counts it once, and so do the wires there.

**Diversity:** a group with a count takes its largest members (`4` of six 0.5 A valves: 2 A); a factor
multiplies their sum. A group is one group whatever the case it is typed in (`Valves`, `valves`).
The **inrush** of a source is the current drawn while its largest load switches on: the current drawn, plus the most any one
load's inrush is above what it draws when running. With the project's starts set to `all`, every load switches on at once.
It is only compared with a typed **boost**.

The wires and cables on a traced net carry these currents in their ratings when no current drawn is typed on
them (see "Current from Power" in `circuits.md`).

**Capacity** is the rated current: a protective device's or fuse position's, a power supply's output
current, a transformer's rated secondary current (its **Output current** when typed, else its power over its secondary
voltage, or for `3~` over 1.732 times that voltage), a PLC node's **Backplane capacity**.
A source with a datasheet derating gives less above its start temperature, at the inside temperature
of its location: the location box's typed **panel temperature**, else the enclosure's computed inside
temperature (see Heat; worked out from the loads before derating), else none (no derating). A source
derated to nothing with a load on it is **over**. When the enclosure's temperature rests on the loads whose current is
known only, it is at least that warm, and the source may give less: its capacity reads `at most 4.8 A`. A current drawn over that is
still found; within it the check is not made, **Check** reads `no load data`, and Checks says so in one note for the source.
A panel temperature you type is taken as it is.

**A load with no current** is never counted as nothing. The sums of every source over it, through the breakers and
power supplies between, are of the loads whose current is known: **Current drawn** and **Inrush** read `at least 2 A`, and **Check**
`no load data`. What is over already is still found (`-Q03's loads draw at least 5 A, by those whose current is known; its
capacity is 4 A`). Within the capacity, or with no known load at all, the check is not made, and Checks says so in
one note for the source.

**A load that no source reaches** counts nowhere, so it is named: over the table (`no source reaches -H91, -M02`), in
`power {}` under `unreached`, and in Checks, one row for each (`-H91 is reached by no source: its current counts in no supply
or breaker`). It is a load with a wire on it: one just placed is not named, nor a contact that draws nothing. A load past a
device that is not followed, or on a potential no one supply gives, is in the list with that as its `why`; Checks names that
device or potential instead. So is a breaker behind such a device: 24 V behind a safety relay that is drawn as a plain box is no
supply, whatever volts its potential has, until you set its **Fed by**. A potential behind a contact that is drawn, such as a control
potential that a relay switches, is on the supply that leads to the contact, and needs no **Fed by**. Nothing drawn leads to a potential that comes in from outside: a
breaker on that is not named.

**Sources that feed each other in a loop** leave one draw out, as `power-loop` in Checks says. So each of them, every
source above and the wires between and above read `at least` too. The wire that brings the draw left
out has no load given. A lamp's own lead still reads the lamp.

**What is not followed is said.** A source reads `at least` (Check: `no load data`), and so does everything above it, where
current goes on past it to something that no source counts:

- from a breaker fed from its load side, a PLC slot's analogue output, a relay output whose common is not drawn, a slot with two supply points of different
  names, or a device whose inside ECAD does not know. Checks names the device (`-Q94 leads on to loads that no source
  counts`);
- into a power supply whose points have no side;
- round a breaker whose poles feed each other in a ring, or where one is fed by the breaker's other poles and by another
  source: at which of them it comes in is not known;
- past the 4,096 nets a trace goes;
- on a potential that more than one supply gives, to loads or breakers that are joined to it by name only.

With one supply on a potential, what is joined to it by name only counts in that supply, a breaker elsewhere included. By
which of the supply's own wires it comes is not known, so those read `at least`.

Numbers next to a limit get one more decimal at a time until the two differ: 10.004 A on a 10 A source
reads `loads draw 10.004 A; its capacity is 10 A`, and 80.3 % reads `80.3 %` next to an 80 % warn level.

**Power** shows one row per source, each under the source that feeds it (a chevron folds a
source's branches; with the row's cursor on it, Left folds and Right unfolds): Source, Type, Potential, Capacity, Current drawn, Inrush, **Load (%)** (a bar of the current drawn against
the capacity with a tick at the warn level, then the percent; it turns the warning colour above the warn level
and the error colour over 100 %) and Check (a tick when fine, else `above 80 %`, `over`, `inrush over`, `no capacity`,
`no load data`). **Inrush** off hides the Inrush column; **Diversity** off counts every group all on.
Both are the window's, not the project's. Clicking a column sorts by it and lists every row flat; a third
click on it, or a click on Source, brings the tree back. The head counts the sources, those above the warn
level and over (`none above 80 %` when there are none), and the loads that have no data. A selected row stays selected as the project changes, as
long as its source is there. Select a row: Properties names it (`Source · Power supply · feeds 24V`), lists its rows from the Checks list, then its
**Capacity** (rated, derated with the
temperature it was taken at, capacity; **Boost (A)** and **Derating**, typed as `40C 2%/K`, are set here for a
device; how long a boost is held is not kept yet), **Current drawn** (the current drawn, the inrush with the largest at switch-on, spare, then
each load by tag with its current and where it came from, its diversity group, and
each branch), **Warn level** and **Diversity** (each group under it, how many are on at once, and the current it saves).

Typed: `power {}` lists every source in tree order with its `capacity`, `current_drawn`, `inrush`, `load` (%) and
check; `power {"source": "-G01"}` adds its loads (each with where its current came from), its branches
and its diversity groups. `capacity_at_most` is true where the source may give less than its `capacity`. `"diversity": false` counts every group all on; `"inrush": false` leaves the
inrush out.

## Heat

Each enclosure's heat loss is weighed against its capacity: what it can lose at its inside limit. **Every device whose
location is the enclosure's location counts**, placed on the layout or not, so Heat works before the
layout is drawn.

- A device's heat loss is the one typed, at rated load, scaled by how loaded it is: a power supply's
  **linear** (`× load`); a protective device's, a contact's or a terminal block's **square**
  (`× load²`); everything else **fixed**. A power supply with no heat loss and an efficiency typed
  loses `P_out × (1/η − 1)` at its present load. A device with neither gives 0 W and is counted as
  having no heat loss typed.
- The enclosure's **other loads** are added whole: heat of what is not a device of the project.
- A supply's or breaker's load may rest on the loads whose current is known only ("A load with no current" above). Its
  load and heat loss, the enclosure's heat loss and its inside temperature then read `at least 38 W`, with `known loads only`,
  on the card, in the table and its CSV, in Properties, in Panels and on a location box. What is over already is found
  (`+CAB1's heat loss is at least 320 W, by the loads whose current is known; its capacity is 226.9 W at 40 °C`); below the warn
  level the check is not made, the check reads `no load data` and Checks says so in one note for the enclosure. A device
  counted at its heat loss at rated load is counted in full.
- The **free surface** is the faces in free air: every face, less the back when on a wall, less the
  floor when free-standing, less each side against a neighbour. An 800 × 1200 × 300 enclosure on a wall
  with both sides free has 2.16 m².
- **Heat transfer** is an entry of the **heat-transfer** table (W/m²K times the free surface) or W/K
  typed for the whole enclosure. The table starts empty: add entries from your enclosure manufacturer's data,
  `setstyle {"catalogue": "heattransfer", "id": "steel", "fields": {"name": "Test steel (made up)", "k":
  "5.5", "source": "made up"}}`. A 5.5 W/m²K entry on 2.16 m² gives 11.88 W/K.
- Each **fan** and **filter fan** with an airflow typed removes 0.335 W/K per m³/h, the heat capacity of air near
  20 °C: 100 m³/h removes 33.5 W/K. A **heat exchanger** removes the W/K typed, and an **air conditioner** its cooling power
  ([Coolers and heaters](#coolers-and-heaters)).
- The enclosure's **capacity** is its W/K together times (inside limit − ambient), and its cooling power: (11.88 + 33.5) × (40 − 35)
  = 226.9 W. Its mean inside air is ambient + (heat loss − cooling power) ÷ W/K; the top of a cabinet runs warmer.
- A **location box** at the enclosure's location shows that inside temperature read only, as **Computed
  inside** (`36.7 from Heat`), under its **Panel temperature**. Panel wires are rated
  at the panel temperature (the box's own, else the project's), or at the computed one where that is higher; the box's
  section then says so in a warning.
- What is typed on the box wins over the project's. For the wires the higher of that and the computed one is used, so that none is
  rated for cooler air than it has; a supply's derating takes the box's as it is typed.
- When heated, the **heater needed** is its surface's W/K times (minimum inside − minimum ambient), with
  devices and coolers off: 11.88 × (5 − (−10)) = 178.2 W, against the power of the heaters located there.

### Coolers and heaters

A fan, a filter fan, a heater, an air conditioner or a heat exchanger is a device like any other: place its symbol (a motor for a
fan, the heater, or [one you make](devices.md) for the rest), give it its tag, its part and the enclosure's location, and put it on the
panel. Then say what it is in its Properties, under **On the panel ▸ Cooling or heating**, and type its figures from the datasheet:

| Cooling or heating | Figures | What counts |
| --- | --- | --- |
| **Fan (no filter)** | **Airflow (m³/h)** | 0.335 W/K for each m³/h |
| **Filter fan** | **Airflow (m³/h)**, with the filters it is used with: less than the fan blows by itself | the same |
| **Heater** | **Heater power (W)** | against the heating needed, for a heated enclosure |
| **Air conditioner** | **Cooling power (W)**, and the temperatures it is **Stated at**: **inside** and **ambient** | the cooling power |
| **Heat exchanger** | **Cooling per kelvin (W/K)** | those W/K |
| **Custom** | a **Name** of your own, with **Cooling per kelvin**, or a **Cooling power** and its two temperatures, or both | what is typed |

- **A blank figure is not counted**, and the enclosure's Heat says so: `-E10 not counted: no airflow typed`. Nothing usual is put in its
  place, and nothing waits for it. A heater left out is named beside the heating needed.
- **The cooling is taken as running all the time.** A thermostat is not worked out, so this is the warmest day with every cooler on.
  Heaters are taken as off then, and coolers as off for the heating needed.
- **A fan that only stirs the air inside** takes no heat out: leave its Cooling or heating blank.
- **What a cooler or fan gives off inside** is its **Heat loss (W)**, as for any device; type `0` where there is none.
- **An air conditioner's cooling power** holds at the two temperatures its datasheet states. It gives less in warmer surroundings and
  for a cooler inside, so:
  - with an ambient above the stated one it is not counted, and Heat says so. Type the power the datasheet gives for that ambient or a
    warmer one, with its temperatures;
  - with more cooling than heat, the inside reads the stated inside temperature `or below`: how far below is not known;
  - stated for a warmer inside than the limit, it is not in the capacity, and Heat says so.

For example, 920 W in an enclosure of 11.88 W/K at 35 °C, with 800 W of cooling stated at 35 °C inside and 35 °C ambient:
35 + (920 − 800) ÷ 11.88 = 45.1 °C inside, and a capacity at 40 °C of 11.88 × 5 + 800 = 859.4 W. With 500 W it reads
`35 °C or below`.

The arithmetic is a balance of heat in and heat out at a steady temperature, on the mean air inside. The only constants in it are
air's own: 1.2 kg/m³ and 1005 J/(kg·K), near 20 °C at sea level. Thinner air at a height above it takes less away.

### Heat of an enclosure

What is typed of an enclosure's heat is in its Properties, in the section **Heat**. It is the same section wherever Properties shows
the enclosure: in **Panels**, on its layout page with nothing selected, and beside its card in **Calculations ▸ Heat**.

- **Mounting** (on a wall or free-standing), **Left side** and **Right side** (in free air, or against a wall or a neighbour).
- **Ambient (°C)** and **Inside limit (°C)**, the warmest its inside may be. Left blank they are the project's, shown faint.
- **Heat transfer**: an entry of the heat-transfer table, picked or typed, or a value for the whole enclosure such as
  `11.9 W/K`. **Surface heat transfer** under it is what its surface loses for each kelvin.
- **Minimum ambient (°C)** and **Minimum inside (°C)**, for a heated enclosure only. It needs both; with one cleared it is not heated.
- **Other loads**: heat in it that no device of the project gives off, each with a few words of what it is and its watts
  (0–10 000 W, up to 100 of them). Watts on the blank line add one; the cross, or its watts cleared, removes it.

Each is one step to undo. Once the heat transfer is given, the section says what comes of it:

- the temperature inside and what it rests on: `36.7 °C, from 20 W and +CAB1's surface; 3 devices have no heat loss typed`. A device
  with none typed counts as 0 W, so the enclosure may be warmer than that. With coolers it is the temperature with them running, and names
  each with what it counts for: `45.1 °C with the cooling running all the time, from 920 W, +CAB1's surface and -E11 (800 W at 35 °C
  inside and 35 °C ambient); -E10 not counted: no airflow typed`;
- the **Panel temperature** typed, on the location box or for the project, and which of the two the panel wires are rated at: the higher.
  A wire rated at the computed one says so in its **Rating**, with what it rests on;
- when heated, the heating it needs and what its heaters give.

With no heat transfer nothing is worked out and nothing is said.

### The Heat tab

**Power ▸ Heat** shows one card per enclosure: its location, size and installation; its heat loss against
its capacity (`Heat loss 120 W, capacity 227 W`, or `Heat loss 120 W; no heat transfer chosen`),
and its inside temperature against its limit (`Inside 38.2 °C of 40 °C`, or `Inside not known; limit
40 °C`), each with a bar. A card is as wide as its words need, so no line is cut. Headings and words
follow the interface language when it changes. A card's edge is the
warning colour above the warn level and the error colour when over. Under the cards, the **heat sources**
table lists every device of every enclosure (Enclosure column) or, with a card selected, of that one:
Placed (`plate`, `door`, `not placed`), Heat loss at rated load, Load (%), Scaling, Heat loss and Check (`no heat loss typed`).
With no enclosure it says how to make one; with cards but no row (a filter, or an enclosure with no
device) it says `No heat sources yet`.
Tab reaches the cards; Enter or Space selects one. The foot counts the selected card's devices, those not
placed, its heat loss and the devices with no heat loss typed (only where the enclosure has heat data, as
Checks counts them), or every card's with none selected. The right panel on a selected card lists its rows
from the Checks list, then its **Enclosure** (size, free surface, and each face counted on a line of
its own), **Heat** ([above](#heat-of-an-enclosure)),
**Cooling** (each cooler and what of it is counted, or why it is not), **Heater** (when heated: needed and what the heaters give) and
**Result** (heat loss, capacity, inside). The size (**W x H x D**, typed as `600x800x250`), the plate, the door and the part are typed there too.

A card shows the enclosure's size and how it stands, a bar of its heat loss against its capacity with the
watts after it (`20 W of 45 W`), and its inside temperature against the limit with its cooling (`no cooling`, or `2 cooling devices` for those that count).
While the heat transfer is not chosen the lines say so in words. In the table, **Check** says `rated` for a
device counted at its heat loss at rated load because its load is not known. Heat's ribbon has **In Panels** (the picked
enclosure's panel layout page), **Columns** and **Export**.

Typed: a device's values are `setprop` keys (`heat_loss`, `climate` with its figures, and the
others in [properties](properties.md)). The enclosure's conditions are keys of `enclosure`:
`enclosure {"location": "+CAB1", "installation": "wall", "left": "against", "ambient": 35, "inside_limit": 40,
"transfer": "Test steel (made up)"}` (`installation` is `wall` or `free_standing`, each side `free` or
`against`; `transfer` is an entry's name or ID, or `"11.9 W/K"` for the whole enclosure), and
`"heater": {"min_ambient": -10, "min_inside": 5}` when it is heated. `"other_loads": [{"what": "Modem", "heat_loss": 40}]` is all of
its other loads: the list replaces the one it has. Null clears a value; an enclosure with
none follows the project's defaults. `heat {}` lists every enclosure with its `heat_loss`, its `capacity`, its `load` (%), its inside
temperature and its check (`ok`, `above 80 %`, `over`, `no heat transfer`, `limit not above ambient`,
`heater short`, `no load data`), `at_least` when a load's current is not known; `heat {"enclosure": "+CAB1"}` adds its heat sources (placed, `rated_heat_loss`, `load`, scaling,
`heat_loss`), the faces counted, its other loads, and as `climate` each cooler and heater with what of it is counted (`per_kelvin`,
`cooling`, `heating`) and, when it is not, why (`not_counted`). `inside_or_below` says that it may be cooler than `inside`.

## Checks

Supplies over or near their capacity or over their boost, loads fed twice, missing data, potentials no supply
reaches, sources that feed each other in a loop (the looping draw is left out), a power supply with no
supply side, and enclosures over or near their capacity are rows of the
Checks list, each in its own words ([checks](checks.md), "Power and heat"). A source's row offers **Show in
Power** (Current, its row selected); an enclosure's **Show in Heat** (its card selected), or **Choose heat
transfer** when it has none (**Open Standards ▸ Power** while the heat-transfer table is empty); a
potential's **Open potentials** (Wiring ▸ Potentials).

## Limits

- No trip curves, selectivity or short-circuit currents.
- No thermostats, and no cooling curves: a cooling power counts as typed, at the temperatures it is stated at. No condensation.
- A return conductor (`0V`, or `N` set as a return) is never walked, so it carries no current from Power.
- Phases are modelled for breakers, fuses and three-phase transformers only: a three-phase power supply's input from its
  efficiency is worked out at the voltage of the net that feeds it, as for one phase.
- A value out of range in a file made elsewhere (a negative heat loss, a current over 6 300 A) is not
  used, and a Checks row names it.
- No built-in heat-transfer coefficients, fan curves or diversity defaults: you supply them.
- A terminal strip's heat loss is the one typed, scaled by the load² of its most-loaded fuse position, for the
  whole strip: it overstates a strip whose positions carry different currents, and does not find the one hot terminal in a row.
