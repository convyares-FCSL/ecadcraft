Historical record (2026-12-27). Not current; see [user/power.md](../../user/power.md).

# Power and the potentials editor: design

Status: Approved 2026-12-02. The owner accepted every recommendation in section 16; the overseer approved
FP1–FP6 (section 1). Matched to the approved panel layout design.
Brief: [release-0.2.5.md](../plans/release-0.2.5.md) items 5 (Power) and 6 ([potentials editor](../briefs/075-potentials-editor.md)).
Sources: the rev 4 build spec ("Power: current", "Power: heat", boards 2.07 and 2.08, the Project tabs;
`docs/archive/discussions/ui-rev4-build-spec.md`), the rating checks design
(`docs/archive/designs/057-rating-checks.md`) and its user guide [circuits.md](../../user/circuits.md), the rating
reader and "Circuits and rating tables" in [decisions.md](../../design/decisions.md), [ui.md](../../design/ui.md),
[ui-components.md](../../developer/ui-components.md), [views.md](../../design/views.md), and the approved
panel layout design (`docs/briefs/panel-layout-design.md` on `feature/0.2.5-panel`: its `Enclosure` record, its
`Datasheet` struct and what Power reads, its sections 3.2, 5 and 9).

**Builds on the panel layout.** An enclosure is the panel layout's `Enclosure` record (one per location entry);
a device's datasheet values are its `Device.datasheet`. Power adds fields to both and makes no record of its own
for them.

**No built-in data for any calculation.** Nothing here ships a value from IEC 60890, IEC 60898, IEC 60364,
BS 7671, a maker's catalogue or any other table. A calculation's input is typed by the user: currents, losses,
airflows and heater powers on the device's datasheet values; heat-transfer coefficients in a Standards table the
user fills (empty by default, as rating tables are); diversity groups
in the project. Every calculation works from first principles on those. Every number in this document is made up
to exercise the arithmetic.

## 0. Goal and words

**Goal:** the designer sees, without a calculator, whether every supply in the panel is big enough for what it
feeds and whether every enclosure can lose the heat its devices make, with the numbers that led there and a way to
fix it.

- **Source**: a device that feeds others and has a capacity: a protective device (fuse, MCB, RCBO, a fuse of a
  fuse bank, a fuse position of a terminal strip), a power supply's output, a PLC station's backplane.
- **Load**: a device that draws current from a source: a load, motor, indicator, sensor, a switching device's
  coil, a PLC station, a power supply's input, or any device with a typed supply current.
- **Load tree**: each source and what it feeds, traced from the drawing. A source downstream of another (an MCB
  feeding a power supply) is a branch of it.
- **Capacity**: what a source may deliver continuously (its rated current, derated where typed).
- **Running**: the current its loads draw together, after diversity. **Peak**: running plus the largest start.
  **Spare**: capacity minus running.
- **Diversity group**: loads that are not all on at once (`4 of 6 valves`), named by the designer.
- **Warn level**: the share of capacity above which a source is reported (80 % unless the project says
  otherwise).
- **Enclosure**: the panel layout's word: the cabinet or box at one location (`+CP1`), with its outer size, plate
  and door. Heat sets its heat in (what its devices dissipate) against what it can lose (its surfaces and fans).
- **Installation**: how an enclosure stands: free-standing or on a wall, each side free or against a neighbour or
  a wall. (Not the panel layout's **mounting**, which is how a device is fixed: rail, plate, door.)
- **Heat transfer**: what one square metre of an enclosure's surface loses per kelvin (W/m²K), from the enclosure
  maker; or what the whole enclosure loses per kelvin (W/K).
- **Potentials editor**: the table of the project's potentials in Settings.

## 1. What touches the `.ecad` model (needs the overseer's yes)

Everything else in this design is derived (computed after each commit, never stored), drawn, or a command over
existing ops.

| # | Change | Kind | Why it is needed | Question |
| --- | --- | --- | --- | --- |
| FP1 | Additions to the panel layout's **`Datasheet`** (`Device.datasheet`, written by `ModifyDevice` through `setprop` keys): `dissipation` (W), `supply_current` (A, only for groups with no current field), `peak_current` (A), `peak_limit` (A), `derating` (from °C, %/K), `climate` (`Fan { airflow m³/h }` or `Heater { power W }`), `diversity_group` (a group name) | New fields on a struct the panel layout adds | Heat needs a loss on every kind of device; Peak needs inrush and boost; fans and heaters need their role typed, not guessed; diversity needs membership | Q5 |
| FP2 | Additions to the panel layout's **`Enclosure`**, in its reserved slot: `heat: Option<EnclosureHeat>` with `installation` (free-standing or wall; each side free or against something), `ambient` (°C), `inside_limit` (°C), `transfer` (a heat-transfer entry chosen from Standards, or a typed W/K), `heater` (minimum ambient and minimum inside, °C). Written by `ModifyEnclosure` | New fields on a record the panel layout adds | Heat needs the enclosure's conditions; the panel layout has no installation | Q6, Q7 |
| FP3 | A Standards catalogue **`heattransfer`**: entries of a name (`Sheet steel, painted`), W/m²K and a source text, with **no built-in entries**. On the model of the rating tables catalogue (`SetStyle`) | New catalogue word | Heat-transfer coefficients are table data the user supplies | — |
| FP4 | **Diversity groups**: a project table `power.groups`, each a name and either a count on at once (`4`) or a factor (`70 %`), empty by default. Written by `SetProjectSettings` | New field in `ProjectSettings` | "Set per group, 4 of 6 valves on" needs the group stored somewhere | Q3 |
| FP5 | Two optional columns on a **potential** (`PotentialDef`): **kind** (`line`, `return`, `earth`) and **fed by** (a device). Written by `SetProjectSettings` | New fields on an existing record | The trace must not walk a shared 0 V or N net into another supply's loads, and a potential drawn on several pages without continuation arrows needs to know its source | Q1, Q2 |
| FP6 | Registry area **`power`** (Standards ▸ Power): `power.warn_level` (80 %), `power.ambient` (35 °C), `power.inside_limit` (40 °C), `power.starts` (`one`). Values only, in `defaults/power.toml` | Registry keys (no new record) | The project's warn level and heat defaults | Q7 |
| — | **No new op.** Datasheet values go by `ModifyDevice`, heat fields by `ModifyEnclosure` (the panel layout's op), potentials by `SetProjectSettings`. Renaming a potential is `SetProjectSettings` plus `ModifyWire` on its wires plus `SetStyle` on the wire type that names it, in one transaction | Existing ops | | |

The PLC module's own `power_loss` field moves into `Datasheet::dissipation` (FP1), so a loss has one home. Before
v1 there is no compatibility to keep.

## 2. Project ▸ Power

A new Project tab, **Power**, between Cables and Reports (rev 4's order: Devices, Terminals, PLC | Wires, Cables,
Power | Reports). Its count is the number of sources. It is a column set on the one table, like every other tab; it
adds no panel and no dialog.

The head has the usual filter, Export (CSV of the rows shown) and Open beside the page, plus:

- a **Current | Heat** segmented switch (`prim::Segmented`) at the left of the head;
- in Current, two toggles (`control::Toggle`): **Peak** and **Diversity** (both on by default; the state is the
  window's, not the project's).

Import is greyed, as on the other tabs.

## 3. Power ▸ Current

### 3.1 The table

One row per source, nested under the source that feeds it, depth first, in tag order within a level. A source's
loads are not rows here; they are listed in its right panel (3.3). A source with no source above it is a top-level
row.

| Column | Cell | Shows |
| --- | --- | --- |
| Source | Tree cell (new, section 10): indent by depth, a fold chevron when it has branches, the tag in bold (go-to) | `-Q01`, `  -G01`, `    -F11:3` |
| Type | Read | `MCB`, `Fuse`, `Fuse bank output`, `Strip fuse`, `Power supply`, `PLC backplane` |
| Potential | Read | The potential of its output net (`24V`, `L1`), or `—` |
| Capacity | Number | `10 A` (`1 600 mA` for a backplane); a derated capacity in the warning tone with the reason in the tooltip |
| Running | Number | `3.08 A` (after diversity when Diversity is on) |
| Peak | Number, only while Peak is on | `3.78 A` |
| Used | Meter cell (new, section 10): a bar of running ÷ capacity, a tick at the warn level, the percent after it | `31 %` |
| Check | Badge | `ok` (muted), `above 80 %` (warning), `over` (error), `peak over` (warning), `no capacity`, `no load data` (muted) |

- The table sorts, filters and exports like every table. Sorting by any column other than Source flattens the
  tree (the indent goes, the order follows the column); sorting by Source again restores it.
- Selecting a row selects the device on the page and back, as every table does.
- **Footer:** `14 sources · 2 above 80 % · 1 over · 3 with loads that have no data`.

### 3.2 Toggles

- **Diversity** off: every load counts at its full running current, as if every group were all on.
- **Peak** off: the Peak column and the peak checks are hidden. Peak rows in Checks stay (checks do not follow a
  view toggle).

### 3.3 Right panel, a source selected

Sections, each folding (`panel::section_header`) with its summary at the right:

**Capacity** — summary `10 A`

| Row | Value | Hint |
| --- | --- | --- |
| Rated | `10 A` (ValueBox, edited in the Device tab) | `from the device's rating` |
| Derated | `× 0.88` (read) | `at 45 °C inside +CAB1; 2.5 %/K above 40 °C` (only when the device has a derating slope and its enclosure a temperature) |
| Peak limit | `15 A` (ValueBox) | `boost, from the datasheet`; `not typed` (muted) |
| **Capacity** | **`8.8 A`** | |

**Load** — summary `3.08 A · 35 %`

| Row | Value | Hint |
| --- | --- | --- |
| Running | `3.08 A` | `after diversity`; `all on` when Diversity is off |
| Peak | `3.78 A` | `largest start: -Y03 1.2 A` |
| Spare | `5.72 A` | `65 %` |
| Warn level | `80 %` (ValueBox) | `from the project`; click goes to Settings ▸ Standards ▸ Defaults ▸ Power |

**Feeds** — summary `9 loads, 1 branch`. A compact list (`prim::ListRow`), one row per load or branch reached:
tag (go-to), running current with where it came from (`0.5 A typed`, `0.083 A from 2 W at 24 V`, `no data`), its
diversity group if any, and the branch's own running for a branch. Multi-select rows, then **Group as…** sets
their diversity group (an `InPlace` name field; an existing name joins that group).

**Diversity** — summary `Valves 4 of 6`. One row per group with members under this source: name, `on at once`
(`TextEntry`: a count `4` or a factor `70 %`), members here (`6`), and the current it saves (`−1.0 A`). The count
is the project's group (FP4), so changing it here changes it everywhere; the hint says `project group, 2
sources`.

**Checks** — this source's rows, as every right panel shows them.

### 3.4 Right panel, nothing selected

The tab's totals: sources, how many above the warn level and over, loads with no data (with **Show** to filter
the Feeds lists), and the project warn level.

## 4. How the load tree is traced

All of this lives in `ecad-electrical`'s `circuits/` (decision 4: future circuit maths goes there and nowhere
else), beside 057's `trace`, `protection` and `load`.

### 4.1 Sources and their output points

| Source | Output points | Capacity |
| --- | --- | --- |
| Fuse, MCB, RCBO, fuse terminal | 057's load-side pins (`load_side`) | Its rated current, read by the rating reader |
| Fuse bank | Each numbered output is its own source (`-F11:3`) | `rating.<n>` |
| Strip fuse position | Its out point | The position's rating |
| Power supply | Its output connection points on `line` potentials (FP5), or all outputs when no kinds are set (Q1) | Output current (`current`, plate) |
| PLC station | Not traced: its modules are its loads | Backplane current supplied, against the sum of its modules' backplane current |
| RCD | Not a source: crossed by pole, as in 057 | — |

ECB channels, PoE switches, IO-Link ports and terminal blocks (rev 4's list) have no typed capacity yet and are
not sources in 0.2.5 (section 15).

### 4.2 Walking downstream

From each output point of a source, breadth first over the connectivity graph:

- a pass-through device is crossed exactly as 057 crosses it (terminal blocks of the same level, connector pins
  to the same pin on the other half, contacts by their pin pairs, RCDs by pole);
- a **load** reached (any connection point of it) is added to this source once, however many of its points are
  reached;
- another **source's line side** reached (an MCB's odd pins, a power supply's input) makes that source a
  **branch**: the walk stops there, and the branch's own walk gives its loads; the branch's input current is a load
  of this source (4.4);
- a net whose potential is a `return` or `earth` kind (FP5) is not walked (Q1);
- any other device stops that branch of the walk;
- bounded: at most 4 096 nets per source; reaching it gives the Info row `power-trace-bounded`. Each net is
  visited once.

A load reached from two sources is counted under both, and the Warning `power-two-sources` names them (a
ring or a changeover is drawn; the designer decides which feeds it, Q2).

### 4.3 Through potentials

A net that carries a potential but reaches no source on its own wires (24 V drawn as a rail on page 7 with no
continuation arrow to the supply on page 2) is attached to that potential's source:

1. the potential's **fed by** (FP5) when set;
2. else, when every traced net of that potential reaches the same one source, that source (shown `traced through
   24V`);
3. else nothing, and the Info row `power-potential-unfed` (`24V nets on 3 pages reach no supply; set Fed by in
   the potentials table`).

Each load's **voltage** for turning power into current is the supply typed on the potential of the net it was
reached on (`24 V DC`, `400/230 V 3~`); with none, the Info row `power-no-supply` and no current from power.

### 4.4 A load's running current

In this order; the first that gives a number wins, and the right panel says which:

1. the current typed on the device's group field (Load, Motor and Indicator `current`, Sensor `no_load_current`);
2. its power and its supply's voltage, from first principles: DC and single-phase `I = P / U` (power factor 1,
   said in the tooltip; right for resistive loads, low for others); three-phase `I = P / (√3 × U_LL)`. A motor's
   rated power is mechanical output, so a motor with power but no current gives no current from power and the Info
   row `power-motor-no-current` (`-M01 has 4 kW but no rated current; type the plate current`);
3. a switching device's coil: `control` power over its voltage (W for DC, VA for AC);
4. a PLC station: its `power` over the supply voltage;
5. a power supply's input: its typed input current, scaled by how loaded its output is (Q5);
6. its datasheet `supply_current` (FP1), for any group without a current field;
7. none: the load counts as 0 A and is counted by the Info row `power-no-load-data`.

### 4.5 Diversity

For each diversity group with members under a source (at any depth of its own walk, not its branches'):

- a count `k`: the group's running is the sum of the `k` largest members' running currents (the conservative
  choice: the largest ones are on). With fewer than `k` members here, all of them;
- a factor `f`: the members' sum × `f`.

A branch carries its own diversity up as one number: a parent never re-applies a group a branch already applied.
With Diversity off, every group counts all on.

### 4.6 Peak

A load's peak is its datasheet peak current (FP1); with none, its running current. A source's peak is its running
plus the largest single step (`peak − running`) among its loads and branches: one start at a time, the usual case.
With the project's `power.starts` set to `all` (Q4), it is the sum of every load's peak.

Peak is compared only with a typed **peak limit** (a power supply's boost, or a limit typed on any source). A
protective device's trip curve is not used: the multiples of In at which a curve trips come from the device
standards and from makers' curves, and none ships here (Q4).

### 4.7 Capacity and derating

Capacity is the source's rated current. When its datasheet values have a derating start and slope, and its
enclosure an inside temperature above the start: `capacity × (1 − slope × (T_inside − T_start))`, floored at 0,
with the factor rounded to 2 dp before multiplying (as 057 rounds). The enclosure is the one at the source's
location. The inside temperature is its location box's typed panel temperature, else the enclosure's computed one
(5.5), else none (no derating, said in the tooltip).

### 4.8 Loads for wire and cable ratings

057 left the `LoadSource` interface for this: `PowerLoads` gives each rated wire and cable the running current
through its net, the sum of the loads the walk reached through that net (with diversity), shown `from Power` in
the Rating section. A typed load still wins (`typed`). A net crossed by walks from two sources takes the larger.
Q8 asks whether 0.2.5 wires this in.

### 4.9 Rounding and display

Currents to 0.01 A below 10 A, 0.1 A above; mA for backplanes; percent to whole numbers. Comparisons use
unrounded values; a result within 0.5 % of the warn level or of 100 % shows one more digit, so a pass never reads
the same as a fail.

## 5. Power ▸ Heat

### 5.1 What Heat reads from the panel layout

Through `ecad-electrical`'s `panel` module, never a copy:

- `panel::enclosures(doc)`: each `Enclosure`, its location (`+CP1`), outer size W × H × D, and the heat fields
  Heat adds (FP2);
- `panel::placed(doc, enclosure)`: devices with a footprint in it, and on which face;
- `panel::unplaced(doc, enclosure)`: devices whose location is its location but with no footprint yet.

**Every device of the enclosure's location counts for heat, placed or not**, so Heat works before the layout is
drawn and a device added in the schematic counts at once. The heat sources table says which are not placed yet
(5.3). A device whose datasheet mounting is `Elsewhere` (a roof fan, or a field device given the cabinet's location)
still counts if it has a dissipation; a fan counts as cooling (5.4).

A location with no enclosure has no card: Heat is per enclosure. Wires at a location box with a typed panel
temperature and no enclosure are rated by the wire rating checks as today.

### 5.2 Cards

Above the table, one card per enclosure (the PLC rack overview's tile, `ecad.plc.tile_width`), in location order:

```
+CAB1  Main panel                  800 × 1200 × 300, wall
Heat in      186 W  of  227 W it can lose  (with fan -E10)     [meter]
Inside       39.1 °C  of  40 °C                                 [meter]
```

- Heat in against what it can lose at its limit, as a meter cell with the 100 % mark; inside temperature against
  the limit as a second meter.
- The card's tone: none when within, warning above the warn level of either, error when over.
- Selecting a card selects the enclosure (right panel, 5.4) and filters the table to its heat sources.
- An enclosure always has a size (the panel layout makes it with the standard's). With no heat transfer chosen
  the card shows `no heat transfer: choose one` and a go-to to its Conditions.

### 5.3 Heat sources table

One row per device located in the selected enclosure (all enclosures when none is selected, grouped by
enclosure):

| Column | Cell | Shows |
| --- | --- | --- |
| Device | Read, bold, go-to | `-G01` |
| Description | Read | `24 V power supply` |
| Placed | Read | `plate`, `door`, `not placed` (from `placed` / `unplaced`; a click goes to the footprint) |
| Loss at rated | Number (its datasheet `dissipation`; edited in the Device tab) | `12 W`, or `—` |
| Load | Number | `31 %` (its running ÷ its rating, from Current) |
| Scaling | Read | `× load` (linear), `× load²` (square), `fixed` |
| Heat | Number | `3.7 W` |
| Check | Badge | `no loss typed` (muted) |

How a device's heat is worked out (Q5):

- **fixed**: PLC modules and stations, indicators, coils, devices with no rating to scale by: the typed loss;
- **square** (`loss × (I / I_rated)²`): devices whose loss is in their conducting path: protective devices, main
  contacts, terminal blocks with a typed loss;
- **linear** (`loss × I_out / I_rated`): power supplies. With no loss typed and an efficiency typed, the loss is
  `P_out × (1/η − 1)` at the present load;
- a device with no loss and no efficiency gives 0 W and is counted by the Info row `heat-no-loss` (only in
  enclosures that have heat data, so a project that does not do heat is not nagged).

Footer: `+CAB1: 23 devices (4 not placed) · 186 W · 7 with no dissipation typed`.

### 5.4 Right panel, an enclosure selected

**Enclosure** — summary `800 × 1200 × 300, wall`: the outer size as a ValueBox (set on the panel layout page;
a click goes there), **Installation** (`control::Select`: Free-standing, Wall; then a `prim::Segmented` per side,
Free or Against, for left and right), and the exposed surface (read: `2.16 m²`, tooltip lists the faces
counted).

**Conditions** — summary `35 °C outside, limit 40 °C`

| Row | Value | Hint |
| --- | --- | --- |
| Ambient | `35 °C` (TextEntry number) | `project default` when not set |
| Inside limit | `40 °C` | `project default`; the tooltip says it is the lowest rated temperature of the devices inside, which the designer chooses |
| Heat transfer | `control::Select` of the Standards ▸ Power ▸ **Heat transfer** entries (`Sheet steel, painted · 5.5 W/m²K`), or **Typed W/K** with a `TextEntry::number("W/K")` | the entry's source text in the tooltip; `none chosen` in the warning tone. With no entries: `No heat-transfer entries. Add them in Standards ▸ Power from your enclosure maker's data.` |

**Cooling** — summary `fan -E10, 100 m³/h`. One row per device in the enclosure whose datasheet values say fan:
tag (go-to), airflow (ValueBox), what it removes (`33.5 W/K`). None: `No fan. A device with a fan's airflow
typed in its datasheet values counts here.`

**Heater** — a `control::Toggle` in the section header. On: rows Minimum ambient (`−10 °C`), Minimum inside
(`5 °C`), Needed (read, `178 W`), Heaters (read: the heaters located here and their power, `-E11 200 W ✓`).

**Result** — Heat in, can lose, inside temperature, each with the arithmetic in the tooltip.

### 5.5 Calculations (first principles)

```
A      = sum of the faces in free air (m²): every face, less the back when wall-mounted, less the floor when
         free-standing, less each side against a neighbour or wall
UA     = typed W/K, else the chosen heat-transfer entry's k (W/m²K) × A
fan    = 1.2 kg/m³ × 1005 J/(kg·K) × airflow (m³/h) / 3600   ≈ 0.335 W/K per m³/h, per fan
G      = UA + Σ fan                                         (W/K)
P_in   = Σ heat of the devices inside                        (W)
T_in   = T_ambient + P_in / G                                (°C)
can lose at the limit = G × (T_limit − T_ambient)            (W)
heater needed = UA × (T_min_inside − T_min_ambient)          (W; devices and fans off: the worst case)
```

- Faces are counted whole: no factor for how well a face loses heat by its position. Standards that weight faces
  are not used (section 15); the tooltip says the result is the mean air temperature, not the top of the cabinet,
  which runs warmer.
- The air density and heat capacity are physical constants of air near 20 °C, not a standard's values.
- `T_limit ≤ T_ambient`: no budget; the Error `heat-limit-below-ambient`.
- No `UA` (no entry chosen and no W/K typed): no result, the Info row `heat-no-transfer`.

**Standards ▸ Power ▸ Heat transfer** (FP3): a catalogue tab like Rating tables: New, Rename, Delete, and rows
Name, W/m²K (0.1–100) and Source (`maker's catalogue, range X`). Under the tab, in muted text: `Enter values from
your enclosure maker. ECAD ships none.` It lives in the project or a company standard, so a company types its usual
enclosures once. The same Standards ▸ Power page holds the `power` defaults (FP6).

### 5.6 Inside temperature for ratings

057 left `panel_temperature(doc, subject) -> (°C, From)` with `From::Heat` for this. A typed panel temperature on
the location box still wins; with none, the computed inside temperature would replace the project default. Q6
asks whether to turn this on in 0.2.5.

## 6. The potentials editor

### 6.1 Where

Settings ▸ Pages and sheets ▸ Project sheet and numbering, in the **Wires** section, a sub-heading **Potentials**
with a table (the one table component) under the existing wire rows. It is the project's own table, not a
Standards catalogue: a standard does not carry potentials today, and this design does not change that.

Edits write at once, one undo step per cell, as in every table; they are not part of a section's Save or Cancel.

### 6.2 Columns

| Column | Cell | Notes |
| --- | --- | --- |
| Name | Input, bold | `24V`, `L1`, `PE`. Editing it renames (6.3) |
| Prefix | Input | `24V-`; empty numbers with no prefix |
| Numbered | Toggle cell | Off: every net of it shares the prefix alone (`PE`) |
| Supply | Input | Typed as people write it: `400/230 V 3~ 50 Hz`, `230 V 1~`, `24 V DC`; empty is not known. A refusal shows under the cell in the reader's words |
| Kind | Select: Line, Return, Earth | FP5, Q1. Empty is not known (walked, as today) |
| Fed by | Input, a device tag | FP5, Q2. Empty shows the traced source as a hint, faint: `traced: -G01`, or `—` |
| Wire type | Read, go-to | The wire type that names this potential (Standards ▸ Wire types), or `—` |
| Wires | Read number, go-to | How many wires carry it; the go-to opens Project ▸ Wires filtered to it |

Above the table: **Add potential** (secondary button) and, with a row selected, **Remove** (quiet). Rows keep the
table's order; dragging is not offered (the order has no meaning).

### 6.3 Add, rename, remove

- **Add potential**: a new row at the end with an in-place name field (`control::InPlace`). Enter writes the row
  (`wiresettings`, the table with the row added; prefix empty, numbered on). Esc writes nothing. A name already in
  the table is refused under the field: `24V is already a potential`.
- **Rename** (edit Name): one transaction, `renamepotential {"from": "24V", "to": "24VDC"}`: the table row, every
  wire carrying it, and the wire type that names it. The reply says how many wires changed. Renaming to a name
  already in the table is a **merge**: refused unless `merge: true`, which the cell offers as
  `24V is a potential already. Merge 24VDC into it?` with **Merge** and **Cancel** under the cell. Merging keeps
  the target row and drops the renamed one.
- **Remove**: a potential no wire carries goes at once. One that wires carry is refused under the row:
  `L1 is on 38 wires. Rename it into another potential, or set those wires first.` A wire type naming it is
  cleared in the same step, and the reply says so.

### 6.4 The supply a volt drop uses

The brief asks whether volt drop should read the circuit's potential rather than the project's `rating.voltage`
and `rating.system`. Recommended, Q9: a cable's supply is, in order,

1. its own `rating.voltage` and `rating.system` (typed on the cable wins, as everywhere);
2. from the potentials of its cores' nets: the distinct `line` potentials among its cores (FP5; without kinds,
   the ones with a supply typed) that share one supply. Three of a three-phase supply: `ac3` at the line-to-line
   voltage. One of a three-phase supply with a neutral core: `ac1` at its line-to-neutral voltage (not typed: no
   volt drop, the Info row says to type it). One of a single-phase supply: `ac1`. A DC supply: `dc` at its
   voltage;
3. the project defaults, relabelled **Supply when the potentials give none**.

The Rating section's Supply row gains the hint `from L1–L3` or `project default`. Cores whose potentials have
different supplies give the Info row `rating-supply-mixed`.

## 7. Datasheet values on the device

The panel layout adds a fold **Datasheet values** (`ecad.inspector.datasheet`) to the Device tab's Parts section,
with Size, Mounting and Cut-out. Power adds its rows to the same fold, after the panel layout's, showing only those
that apply to the device's group:

| Row | `setprop` key | Unit | Shown for |
| --- | --- | --- | --- |
| Dissipation | `dissipation` | W | every group |
| Supply current | `supply_current` | A | groups with no current field of their own (General, PLC module, Switching without a coil) |
| Peak current | `peak_current` | A | loads, motors, power supplies |
| Peak limit | `peak_limit` | A | sources |
| Efficiency | `rating.efficiency` (a power supply's own rating field, not a datasheet value) | % | power supplies |
| Derating | `derating` (`40C 2.5%/K`) | from °C, %/K | sources |
| Cooling or heating | `climate` (`fan 100`, `heater 150`) | m³/h or W | every group (`control::Select`: none, fan, heater; then the number) |
| Diversity group | `diversity_group` | a group name | loads (`control::Select` of the project's groups, or a new name) |

- Each number is `TextEntry::number(unit)`; empty is not typed. The fold's summary gains `12 W` after the panel
  layout's size.
- Bounds (refused on write, in words, as the panel layout's keys are; ignored with an Info row in a file made
  elsewhere): dissipation 0–10 000 W; currents 0.001–6 300 A; efficiency 1–100 %; derating start −40–90 °C, slope
  0–20 %/K; airflow 0.1–10 000 m³/h; heater 0.1–10 000 W. Read through the model's one reader, at most 32
  characters.
- Project ▸ Devices gets optional columns Dissipation, Peak and Group (hidden by default), editable inline.
- The parts catalogue (0.4.0) later fills these from the part, as for the panel layout's sizes.

## 8. Checks

All rows go into the existing Checks list, so they reach the right panel's Checks tab, the Project items and the
bottom-bar counter, with a go-to and a fix where one is safe. A project with no sources that have a capacity and
no enclosure with heat data makes no rows.

| Kind | Severity | Says | Go to | Fix |
| --- | --- | --- | --- | --- |
| `power-over` | Error | `-G01 runs 10.6 A; it gives 10 A` | the source | **Show in Power** |
| `power-above-warn` | Warning | `-Q03 runs 13.1 A, 82 % of 16 A (warn at 80 %)` | the source | **Show in Power** |
| `power-peak-over` | Warning | `-G01 peaks at 16.2 A; its limit is 15 A` | the source | **Show in Power** |
| `power-two-sources` | Warning | `-K07 is fed by -Q01 and -Q02` | the load | **Show in Power** |
| `power-no-capacity` | Info | `-Q05 has loads but no rated current` | the source | **Show rating** |
| `power-no-load-data` | Info, count | `7 loads under sources have no current, power or supply current` | each in the list | **Show** (Devices filtered) |
| `power-motor-no-current` | Info | `-M01 has 4 kW but no rated current; type the plate current` | the motor | |
| `power-no-supply` | Info | `24V has no supply typed; power on its nets gives no current` | | **Open potentials** |
| `power-potential-unfed` | Info | `24V nets on 3 pages reach no supply; set Fed by` | | **Open potentials** |
| `power-trace-bounded` | Info | `-Q01's trace stopped after 4 096 nets` | the source | |
| `heat-over` | Error | `+CAB1 makes 186 W; it can lose 154 W at 40 °C` | the enclosure | **Show in Heat** |
| `heat-above-warn` | Warning | `+CAB1 at 84 % of what it can lose` | the enclosure | **Show in Heat** |
| `heat-heater-short` | Warning | `+CAB1 needs 178 W of heating; -E11 gives 150 W` | the enclosure | **Show in Heat** |
| `heat-limit-below-ambient` | Error | `+CAB1's limit 35 °C is not above its 35 °C ambient` | the enclosure | **Show in Heat** |
| `heat-no-transfer` | Info | `+CAB1 has no heat transfer chosen` | the enclosure | **Choose heat transfer** (its Conditions); **Open Standards ▸ Power** when the catalogue is empty |
| `heat-no-loss` | Info, count | `+CAB1: 7 devices have no dissipation typed` | | **Show** (Heat filtered) |
| `rating-supply-mixed` | Info | `-W03's cores carry L1 (400/230 V 3~) and 24V (24 V DC)` | the cable | |

New fixes: `ShowPower(DeviceId)` (Project ▸ Power ▸ Current, row selected), `ShowHeat(EnclosureId)`,
`ChooseHeatTransfer(EnclosureId)`, `OpenPowerStandards`, `OpenPotentials` (Settings ▸ Pages and sheets at the
Potentials table).

## 9. Commands, JSON forms and MCP

Every value has a command; the table and panels run the same ones. JSON calls never prompt.

| Command | Access | Form | Ops |
| --- | --- | --- | --- |
| `power` | Reads | `{}`: every source, paged 200; `{"source": "-G01"}`: one source with its loads, each load's current and where it came from, diversity applied, peak, capacity with its derating; `{"diversity": false}` and `{"peak": false}` answer as the toggles | none |
| `heat` | Reads | `{}`: every enclosure; `{"enclosure": "+CAB1"}`: its sources table, surfaces, fans, heater result | none |
| `powergroup` | Writes | `{"name": "Valves", "on_at_once": 4}`, `{"name": "Valves", "factor": 70}`, `{"rename": "Valves", "to": "Solenoids"}`, `{"remove": "Valves"}`, `{"devices": ["-Y01", "-Y02"], "group": "Valves"}` | `SetProjectSettings`; renaming or setting members also `ModifyDevice` on the members; one transaction each |
| `renamepotential` | Writes | `{"from": "24V", "to": "24VDC"}`, `merge: true` to fold into an existing one | `SetProjectSettings`, `ModifyWire` on its wires, `SetStyle` on its wire type |
| `wiresettings` | Writes (exists) | `potentials` rows gain `kind` and `fed_by` (FP5) | `SetProjectSettings` |
| `setprop` | Writes (exists) | The datasheet keys of section 7, as the panel layout's `size` and `mounting` are set | `ModifyDevice` |
| `enclosure` | Writes (the panel layout's) | Gains `installation` (`wall` or `free`, with `left` / `right`: `free` or `against`), `ambient`, `inside_limit`, `transfer` (an entry name, `"11.9 W/K"`, or null), `heater` (`{"min_ambient": -10, "min_inside": 5}` or null) | `ModifyEnclosure` |
| `setstyle` | Writes (exists) | Catalogue `heattransfer`: `{"catalogue": "heattransfer", "id": "steel", "fields": {"name": "Sheet steel, painted", "k": "5.5", "source": "…"}}` | `SetStyle` |

**MCP contract tests** (the house rule): `powergroup`, `renamepotential`, the new `wiresettings` fields, the
datasheet keys, the enclosure heat keys and a `heattransfer` entry each record one transaction by `Author::Agent`, are refused with writes
off and are undone by one undo. `power` and `heat` are allowed with writes off. `powergroup` and
`renamepotential` get rows in `generic_commands_contracts.rs`. Their parameter help comes from their params
structs, so `on_at_once` and `factor` are documented there.

## 10. New components (in `ecad-widgets` and its gallery)

- **Tree cell** (`Cell::Tree { depth, open, text }`): indent by `depth × size.indent`, a chevron that reports
  `TableEvent::Button` to fold or unfold. The table keeps no tree of its own; the source gives rows in order and
  leaves out folded children.
- **Meter cell** (`Cell::Meter { value, mark, tone }`): a thin bar filled to `value` (0–1, capped at 1 with an
  over-end cap in the error tone), a tick at `mark`, the percent after it. Fill in `shell.accent`, `shell.warning`
  above the mark, `shell.error` over 1. The same meter, larger, on the heat cards.
- No new tokens beyond `size.indent` if it does not exist; colours come from `shell.ok`, `shell.warning`,
  `shell.error`, `shell.accent` and the muted text tone.

## 11. States and element names

| State | Power ▸ Current | Power ▸ Heat |
| --- | --- | --- |
| Empty: no sources | `No sources yet. A fuse, MCB or power supply with a rated current, drawn with loads, appears here.` | `No enclosures yet. Add a Panel layout page for a location (+ Page ▸ Panel layout) to make one.` |
| Normal | Tree, toggles, footer | Cards, table, footer |
| A source or enclosure without data | Row with `no capacity` / card with `no heat transfer typed`, muted, with the fix in the right panel | as left |
| Read-only (a release, writes off) | Inputs grey; Group as… and on-at-once disabled with the read-only tooltip | Inputs grey |

Potentials table states: empty (`No potentials. Add one, or set one on a wire.`), normal, a refused cell (reason
under it), read-only (cells grey, buttons disabled).

Element names:

- `ecad.project.power` (the tab), `.power.mode.current`, `.power.mode.heat`, `.power.toggle.peak`,
  `.power.toggle.diversity`, `.power.table`, `.power.footer`;
- right panel: `ecad.project.detail.power.capacity`, `.power.load`, `.power.feeds`, `.power.feeds.group_as`,
  `.power.diversity.<group>`, `.power.warn_level`;
- heat: `ecad.project.power.heat.card.<location>`, `.heat.sources`, `ecad.project.detail.heat.enclosure`,
  `.heat.conditions.ambient`, `.heat.conditions.limit`, `.heat.conditions.transfer`, `.heat.cooling`,
  `.heat.heater.toggle`, `.heat.heater.min_ambient`, `.heat.heater.min_inside`, `.heat.result`;
- Device tab: the panel layout's fold `ecad.inspector.datasheet`, Power's rows `.datasheet.<key>`
  (`dissipation`, …);
- Standards: `ecad.standards.catalogue.heattransfer`, defaults rows `ecad.standards.default.power.<key>`;
- potentials: `ecad.projectsettings.potentials` (table), `.potentials.add`, `.potentials.remove`,
  `.potentials.merge`.

## 12. Update maps

The rule: a derived view keeps an update map only where a full rebuild costs more than about 5 ms per edit on the
large bench project; otherwise it rebuilds after each commit. Power has three derived pieces. The worker measures
each full build on the **large** project first and keeps a map only for the ones over the bar.

| Piece | Full build | Expected on large | Map if over the bar |
| --- | --- | --- | --- |
| **Load tree** (walks, per-source loads, per-net currents for ratings) | Walk every source's output nets | Likely over: it walks most power nets, like 057's trace | Below |
| **Sums** (running, peak, diversity, capacity, checks) | Sum over the kept tree | Under: arithmetic over loads | None: recompute after each commit from the kept tree |
| **Heat** (per enclosure) | For each enclosure, its location's devices, sum | Under: a few hundred devices per enclosure | None |

**Load tree update map** (kept per source: the nets it walked, the loads and branches it found; an index from
net to the sources that walked it, and from device to the sources that have it as a load or branch):

| Effect | What the tree does |
| --- | --- |
| A wire, route or connection point added, moved or removed (nets change) | Re-walk the sources whose walked nets include a touched net. A touched net no source walked: find its source by walking upstream (057's trace) and re-walk that one only |
| A device added or removed, or its group or type changed | Re-walk the sources that reached its nets; a new source walks its own outputs |
| A device's rating, datasheet values or rating note changed | No re-walk; its sources' sums are recomputed (the sums rebuild anyway) |
| A device's location changed; an enclosure made, changed or deleted; a footprint linked or unlinked; a `heattransfer` entry changed | No re-walk; heat rebuilds anyway |
| A potential's kind, fed by or supply changed (`SetProjectSettings`), or a rename | Re-walk the sources that walked a net of that potential, and the nets attached through it (4.3) |
| A wire's potential changed | As a net change on that net |
| `power.groups` or a registry key in area `power` | No re-walk; sums only |
| Anything else (text, styles, pages, title blocks, references, layout geometry that moves no device between locations) | Nothing |

The table patches the rows whose sums changed and tints those cells; other rows are untouched. Only the page on
screen redraws.

**Bench** (medium while building, large once at the end): with every power device typed, time to change one load's
current, to draw one wire on a 24 V net, to set a potential's fed by, and to switch a device's location. Targets:
each within 5 ms on the large project, or the full rebuild if that is already under it.

## 13. Acceptance checks (made-up values)

Run from outside (MCP and the command line). None of these values is from a standard or a real datasheet.

1. **A budget.** `-Q01` MCB 6 A feeds `-G01` (power supply, output 10 A, peak limit 15 A, input current 1.1 A).
   `-G01`'s `+` output feeds, on a `24V` potential (`24 V DC`, kind line; `0V` kind return), six valves `-Y01`…`-Y06`
   (Load, 0.5 A each, peak 1.2 A), a lamp `-P01` (Indicator, 2 W) and a PLC station `-A01` (power 24 W).
   `power {"source": "-G01"}` gives loads 8, running 4.08 A without diversity (6 × 0.5 + 0.083 + 1), used 41 %.
2. **Diversity.** `powergroup {"devices": ["-Y01", …, "-Y06"], "group": "Valves"}`, then `{"name": "Valves",
   "on_at_once": 4}`: running 4.08 → 3.08 A. With `"factor": 70`: 6 × 0.5 × 0.7 + 1.083 = 3.18 A. One undo each.
3. **Peak.** Peak = running + (1.2 − 0.5) = 3.78 A with diversity. Set `-G01`'s peak limit to 3.5 A: a
   `power-peak-over` Warning; back to 15 A: gone.
4. **Branch.** `-Q01`'s loads include `-G01`'s input: with Q5 (a), 1.1 A × 31 % = 0.34 A, used 6 % of 6 A; with
   Q5 (b), 1.1 A, used 18 %.
5. **Return not walked.** Join `-G02`'s `0V` to `-G01`'s `0V`: no load of `-G02` appears under `-G01`.
6. **Through a potential.** A `24V` net on another page with a lamp and no wire to `-G01`: the lamp is under
   `-G01` (`traced through 24V`). Add a second supply on `24V` elsewhere: `power-potential-unfed`; set fed by
   `-G01`: gone.
7. **Over.** Raise the lamp to 300 W: `power-over` Error on `-G01` and the counter ticks.
8. **Heat.** In Standards ▸ Power, a heat-transfer entry `Test steel (made up)` of 5.5 W/m²K. `+CAB1`'s
   enclosure 800 × 1200 × 300, installed on a wall, with that entry: A = 2.16 m², UA 11.88 W/K. Fan `-E10` 100 m³/h →
   33.5 W/K. Ambient 35 °C, limit 40 °C: can lose (11.88 + 33.5) × 5 = 226.9 W. `-G01` loss 12 W linear at 31 %
   → 3.7 W; `-A01` loss 20 W fixed; `-Q01` loss 2 W square at 6 % → 0.007 W. Without the fan the limit gives
   59.4 W.
9. **Heater.** Heater on, minimum ambient −10 °C, minimum inside 5 °C: needed 11.88 × 15 = 178.2 W; `-E11`
   heater 150 W: `heat-heater-short`.
10. **Potentials editor.** Add `48V`; type supply `48 V DC`; type `48 V` with no system: refused under the cell.
    Rename `24V` to `24VDC`: every 24 V wire and the 24 V wire type follow, one undo. Remove `24VDC`: refused with
    the wire count. Remove an unused one: gone.
11. **Volt drop's supply.** A cable with cores on `L1`, `L2`, `L3` of `400/230 V 3~` and no `rating.voltage`:
    `ratings` shows `ac3 400 V from L1–L3`. A cable on `L1` and `N`: `ac1 230 V`.
12. **Agents.** Every write command of section 9 through MCP's `execute`: one transaction by the agent, refused
    with writes off.
13. **Inspector.** The new datasheet fields, the enclosure's heat fields, the `heattransfer` entries,
    `power.groups` and the new potential columns show in the inspector's Raw
    and Readable views (the "never a black box" rule).

## 14. User guide

A new guide `docs/user/power.md` (current, heat, the datasheet section, made-up examples, limits), a line for it
in `docs/README.md`, the potentials editor in `docs/user/wires.md` ("Nets and potentials") and in
`docs/user/projects.md`'s Settings list, the volt-drop supply in `docs/user/circuits.md`, and the Power tab in
`docs/user/workspace.md`; Standards ▸ Power (heat transfer, defaults) in `docs/user/styles.md` beside rating
tables. Glossary rows for source, load tree, running, peak, spare, diversity group, warn level,
installation, heat transfer, dissipation (enclosure comes from the panel layout).

## 15. Out of scope

- ECB channels, PoE switches, IO-Link ports and terminal blocks as sources (no typed capacity until the parts
  catalogue).
- Trip curves as peak limits, selectivity, short-circuit currents, fault protection.
- Air conditioners and heat exchangers as cooling (fans and heaters only); solar gain; humidity and dew point.
- Weighting enclosure faces by position, or the temperature at the top of an enclosure, which standards and
  makers give in their own tables.
- Built-in heat-transfer coefficients, fan curves or diversity defaults: the user supplies them.
- Losses in wires inside the enclosure (I²R of the panel wiring).
- Power factor and efficiency of loads other than as typed currents; harmonics; phase balance (later: per phase
  sums are a small step once potentials have kinds).
- Filling datasheet values from parts (0.4.0, [ratings from parts](../../briefs/090-ratings-from-parts.md)).
- 3D, airflow inside the enclosure.

## 16. Owner questions

What an enclosure is and where datasheet values live are settled by the approved panel layout design (its
`Enclosure` record and `Datasheet` struct), and the owner's rule there applies here: no built-in table data for any
calculation; the user supplies it in Standards. These are the questions left.

**Q1. How the trace knows a return from a supply.**
Background: walking from a power supply's outputs would also walk its `0V`, and a `0V` shared by several supplies
would put every supply's loads under each. Options: (a) a **kind** column on potentials (line, return, earth;
FP5); the trace walks only line and unset nets. Cost: one field; the designer sets `0V`, `N` and `PE` once
(new projects could start with them set). (b) treat a potential with a typed supply as line and every other one
as a return. Cost: no format change, but a line potential whose supply is not typed yet is silently not walked.
(c) walk everything and flag doubles. Cost: wrong totals on any panel with a shared 0 V.
Recommendation: (a). It also gives volt drop its line cores (6.4).

**Q2. A "fed by" column on potentials.**
Background: the same potential drawn on several pages is several nets unless continuation arrows join them. With
one supply on that potential, the trace can attach the loose nets to it on its own (4.3); with two, it cannot
know. Options: (a) an optional **fed by** device per potential (FP5). Cost: one field; only needed where a
potential has more than one supply. (b) no field; such loads stay unfed with an Info row until the designer draws
continuations. Cost: none in the model; the designer must draw what a label already says.
Recommendation: (a), optional, with the traced source shown faint when it is not set.

**Q3. Where diversity groups are stored.**
Background: rev 4 sets diversity per group ("4 of 6 valves on"). Options: (a) a project table of groups (name and
a count or a factor; FP4) and a group name in each load's datasheet values. Cost: one project field; groups apply
under every source that has members. (b) groups stored on the source device, listing their member devices. Cost:
a source refers to other devices by ID, so deleting a valve would be refused until it leaves the group (the linked
device rule). (c) one diversity factor per source, no groups. Cost: simplest; cannot say "4 of 6".
Recommendation: (a). The table starts empty: no groups or factors are built in. The count takes the largest
members, which is the safe side.

**Q4. Peak: one start at a time, and trip curves.**
Background: rev 4's Peak compares inrush and start currents with a device's short-time limit. Two calls:
whether starts add up, and what a breaker's limit is. Options for starts: (a) one start at a time (running plus
the largest step), with a project switch `power.starts = all` for panels that start everything together. (b)
always all together. Cost of (b): a large overstatement on most panels. Options for breakers: (a) compare only
with a typed peak limit (boost on a power supply, or typed on any source). (b) use trip-curve multiples (B, C,
D). Cost of (b): those multiples come from the device standard and makers' curves, which this repository does not
ship.
Recommendation: one at a time with the switch; peak limits only where typed.

**Q5. How a device's loss and a power supply's input follow its load.**
Background: a datasheet gives a loss at full rating, but a device at a third of its rating makes less heat, and
a power supply at a third of its output draws less from its MCB. Options: (a) scale: square law for devices whose
loss is in their conducting path (breakers, contacts), linear for power supplies and their input current, fixed
for electronics; the rule shows in each row. Cost: three rules to explain; closer to real heat. (b) always the
full-rating loss and input current. Cost: simplest and on the safe side, but a lightly loaded panel looks full and
cooling gets oversized.
Recommendation: (a), with the scaling column visible so it is never hidden.

**Q6. Heat feeding wire ratings, and two temperatures for one cabinet.**
Background: wire ratings take a wire's panel temperature from its location box, else the project's 40 °C, and
leave a hook for a computed inside temperature. The enclosure now also has an inside limit (what its devices
tolerate) and a computed inside temperature. The panel layout design left this to Power to reconcile. Options: (a) where an enclosure has heat data and its box no
typed temperature, ratings use the computed inside temperature (`from Heat`). Cost: wire ratings then change when
a load changes; their update map follows Power's. (b) keep ratings on typed and project values only in 0.2.5.
Cost: two temperatures for one cabinet can disagree.
Recommendation: (b) for 0.2.5, with the enclosure's computed temperature shown beside the box's typed one in the
location box's section (and a Warning when the computed one is above the typed one), so the designer can copy it;
(a) once Heat has been used on real panels. The inside limit stays the enclosure's own: it is a limit, not a
temperature, and ratings do not read it.

**Q7. The project defaults.**
Background: Power needs a warn level and Heat an ambient and an inside limit when an enclosure has none.
Proposed built-ins: warn level 80 % (rev 4), ambient 35 °C (a warm plant room), inside limit 40 °C (the
temperature many panel devices are rated at, and the rating checks' panel default), starts one at a time. These
are single engineering choices, not table data from a standard or a maker. Heat-transfer coefficients, by contrast, ship empty (FP3). Options: (a) as proposed. (b) no built-in for ambient and limit,
so Heat says "not set" until the designer chooses. Cost of (b): every project must set two values before Heat
shows anything.
Recommendation: (a), each shown as `project default` where used.

**Q8. Power's currents in the wire and cable ratings.**
Background: 057's Ib ≤ In check runs only with a typed load; its `LoadSource` interface was left for Power to give
each wire the current through it. Options: (a) wire it in 0.2.5: every rated wire and cable on a traced path gets
`from Power`, and a typed load still wins. Cost: the overload warning appears on wires that had none; rating
checks follow Power's update map. (b) leave it for a later release. Cost: the designer types loads twice.
Recommendation: (a). It is the reason the interface exists, and the trace already knows the path.

**Q9. The supply a volt drop uses.**
Background: the potentials editor brief asks whether volt drop should read the circuit's potential rather than
the project's `rating.voltage` and `rating.system`. Options: (a) the cable's own values, then its cores'
potentials (6.4), then the project defaults, relabelled as the fallback. Cost: one more step in the rating
reader, and an Info row for mixed cores. (b) potentials only, and the project defaults removed. Cost: cables on
untyped potentials lose volt drop. (c) unchanged.
Recommendation: (a).

**Q10. Where the potentials editor sits.**
Background: potentials are the project's own (`ProjectSettings`), set today only by `wiresettings`. Options: (a)
Settings ▸ Pages and sheets ▸ Project sheet and numbering, under Wires, beside the numbering it drives. Cost: a
long section grows a table. (b) a Standards catalogue, so a company standard could carry potentials. Cost: a
standard does not carry potentials today, and resolving them by level is a model change. (c) a Project tab. Cost:
Project's tabs are lists of drawn things; potentials are settings.
Recommendation: (a) now; (b) is a separate question for the company standard work.
