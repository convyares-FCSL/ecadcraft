# Wires

Press **W**, click a connection point and click another: that is a wire. ECAD works out from the wires what is connected (the **nets**) and
gives every net a **wire number**. Grouping wires into cables is in [Cables](cables.md); going on to another page in
[References](references.md).

| To | Do this |
| --- | --- |
| Draw one wire | **Wire** (W): [Draw a wire](#draw-a-wire) |
| Draw three phases or a DC pair | **Multi-wire**: [Several wires at once](#several-wires-at-once) |
| Say what a wire carries, and which wire is used for it | [Potentials](#the-potentials-table) |
| Number the wires | **Number wires**: [Wire numbers](#wire-numbers) |
| Move a symbol along its wires | **Scoot**: [Scoot](#scoot) |
| Change many wires in a list | [Wiring ▸ Wires](#the-wires-table) |

## Draw a wire

1. Press **W** (or **Wire** on the ribbon).
2. Move onto a connection point. A ring and its name show; click.
3. Click where the wire bends. It is always drawn square, and goes round what is in its way.
4. Click another connection point. The wire is finished and the next one starts there.
5. Press Esc to drop that start, and Esc again to end the tool.

- **To end on another wire,** click it. The two are joined, with a dot. With **Join** off (type `J`) a click on a wire is a corner like any
  other.
- **To end in an empty place,** double-click, or press Enter or the right button. The line keeps an open end.
- **To take back a click,** press Esc or Ctrl+Z.
- **To draw a rung,** go device by device: after a coil's A1 click its A2, and a new wire starts there. The next wire never goes on across the
  symbol just reached.
- **To link two points of one symbol,** double-click the point reached to drop its start, then click the two points.
- **To choose what the wire is,** set **Potential**, **Wire type**, **Colour** and **Size** in the tool's [card](drawing.md#the-tool-card). They
  stay for the next wire. With **Potential** on **Auto** it is that of the net the wire lands on.

### A line and a wire

What you draw is a line. When both ends land on connection points it carries a wire. A line with a free end can be put in a cable, continued
or given terminal blocks, but it carries no wire yet, and Checks lists **Open end**, or **Loose wire** when neither end is on anything.

- **To finish it,** draw on from its free end, or place or move a symbol so that a connection point is on it.
- **Its potential** is kept until the wire forms. Select the line to see it in Properties and change it.

### A symbol on a wire

Place, move, copy or paste a symbol onto a straight piece of wire and it is wired into it: a contact gives two wires, a three-pole contactor on
three wires six. Drawing a wire straight through a symbol does the same. Both parts keep the type, size and potential, in one step to undo.

- Before you click, the wires that will be cut are marked, and the line by the pointer says how many.
- Where it can't be done the pointer says why. The symbol is placed all the same and the wire stays whole
  ([what Checks says](checks/nets.md#wire-runs-through-a-symbol-without-connecting-to-it)).
- The exact rules are under [What is cut and what is joined](#what-is-cut-and-what-is-joined).

### Join in line

Place a symbol with a free connection point straight across from a free one of another symbol, and the two are wired: a contactor placed under
a three-pole breaker gets three wires. They are shown dashed before you click.

- **Turn it on or off:** click **Join in line** in the bottom bar. It is on to start with.
- **How far apart:** set it at **Settings ▸ Drawing ▸ Up to**, 80 mm to start with.
- What is never joined is under [What is cut and what is joined](#what-is-cut-and-what-is-joined).

### A T

A line that ends on the middle of another joins that net. Crossing lines never join.

**Dot / Angle** (Draw ▸ Wire, or **Settings ▸ Wires and cables ▸ Wires ▸ A T is drawn as**) changes how every T of the project is drawn:

- **Dot**, as a new project has it: the lines join, and the page does not say which way the wire goes.
- **Angle**: the line turns with a slant to the side its wire goes to. The terminal at that end is the one with two wires in it.

### Across pages

**Add reference** (Draw ▸ Wire) puts an arrow that joins its net to the arrow it is linked with, or to every arrow of the same name, on any page:
a line from `-G01:-` to the `0V` arrow on page 1 and one from the `0V` arrow on page 2 to `-K01:A2` are one wire. An arrow with no partner
carries no wire. See [References](references.md).

## Several wires at once

1. Press **Multi-wire**, beside Wire.
2. In its card pick **Wires**: **3 phase** or **1 phase** with a tick for each line, N and PE, **DC** with +, 0 and −, or **Control** and how many
   (2 to 64).
3. Click as with Wire. The clicks are the first wire's way and the others run beside it.
4. Click a connection point or a wire to finish, or double-click in an empty place.

![Five wires drawn at once, and three of them taken down to a circuit breaker](../images/guides/wires-multi.png)

- **On a connection point** the wires take that point and the next ones of the device: the poles of a breaker, the channels of a PLC slot. The
  last piece goes to the points where their spacing is another.
- **On a wire** each starts from the line that has the same potential. Draw 3P+N+PE across the top of a page, then 3P from the first of them
  down to a breaker: the three land on its poles.
- They are ordinary wires, in one step to undo.

The rest of the card, which can be changed while you draw:

| Line | What it is |
| --- | --- |
| **Spacing** | How far apart they are in an empty place, 10 mm in a new project (**Settings ▸ Wires and cables ▸ Wires ▸ Spacing of several wires**) |
| **Corners** | **No crossings** turns the wires inside each other; **Keep order** keeps the first on the left or on top, and they cross at the turn. **F** changes over |
| **Potential** | One for each wire. It is filled in where one fits; where several do, pick one and the phases after it follow. **Add a new one…** adds it with the wires |
| **Wire type**, **Colour**, **Size** | They come from the potential. What you set here is by hand, and the line says so; empty the box to go back |

What is by hand is kept on a wire between two connection points. A line with a free end cannot keep it, and ECAD says so.

## Join, connect and disconnect

- **Go on from an open end:** start a wire on it. The two are one wire.
- **Join two open ends:** press **Join** in Draw ▸ Wire, and click where they meet. Checks offers **Join** too, on the row **Looks connected**.
- **Move an end to a connection point:** click **Connect** on the wheel of the wire's end, then click the point. **Disconnect** takes an end off.
- **Two potentials are never joined:** `That wire carries 0V and this one 24V; joining them would short them.` Nothing is drawn.

Which number is kept when nets are joined or cut is under [Which number stays](#which-number-stays).

## Scoot

**Scoot** slides a device, a terminal, a reference arrow, a cable's mark or a wire's number along its wires. The wires on both sides grow and
shrink; no connection, number or order changes and no wire bends.

1. Press **Scoot** on the ribbon and click the thing, or use the left slot of its wheel.
2. Move, and click to set it down; or type how far. Esc leaves it where it was.

- A device with several poles goes along all its wires, and several selected things go together.
- It stops before a corner, a junction, or the next symbol; a bar across the wires shows where.
- A device with wires leaving both up and sideways cannot slide: use **Grab** ([Move](drawing.md#move-turn-copy-delete)). One locked in place stays.

## Tidy wires

**Tidy wires** (Draw ▸ Wire) draws the selected wires again: off symbols and other wires, without jogs, and with few corners. With none
selected, click them one at a time and press Esc to stop. The ends, the junctions, the order and the numbers stay. No page is tidied unless
you ask.

## Draw a potential as a line

**Potential line** (Draw ▸ Wire) draws a potential as one straight line, to hang things from.

1. Pick the potential, or type a new name.
2. Click where the line starts and where it ends. **Potential** in the card asks for another; Esc ends.
3. End wires on it. Each joins the potential.

The line may stop where you drew it to: from the second wire on it Checks does not call its ends open.

## The order they are wired in

A wire runs from one terminal to one other. Points hung from one line are wired from one to the next along it, starting at what feeds them,
whatever order you drew them in.

![Four coils hung from a 24V line, with Wire order on: the breaker feeds the first coil, and each coil the next](../images/guides/wires-order.png)

- **See it:** press **Wire order** (Draw ▸ Wire). It numbers the devices of a net of three or more; `1>3` is the third, wired from the first. The
  numbers print only while it is on, and never in a release.
- **Change it in the list:** click a wire, and in **Device properties ▸ Wire order** drag a device up or down by its grip.
- **Change it at a T:** press **Turn** (Draw ▸ Wire) and click the T. Each click takes the next way.
- **Put it back:** press **Automatic** under the list.

Moving things never changes the order. An order you chose stays: a device that leaves the net is cut out of it, and one that joins is wired as
the lines have it. The rules are under [How the order is worked out](#how-the-order-is-worked-out).

## How many wires a point takes

A connection point takes two wires unless it is set otherwise. Open its row in **Symbol properties ▸ Connection points** and type it at **Takes**
(1 to 64). For every new copy of a symbol of your own, set it in the [symbol builder](library.md). More wires than that is an error in Checks.

**A point meant to stay empty:** press **Not used** (Draw ▸ Number) and click it, or switch **Not used** on in its row. The page prints a small cross,
and Checks no longer lists it. Click it again to take the mark off. A wire drawn to it later is a wire as any other.

## Which points are + and -

Some devices work one way round only: a power supply, a sensor, a coil with a diode or an LED.

- **Which point is +** belongs to the symbol, and is set in the [symbol builder](library.md#draw-a-new-symbol). Properties shows it: `A1 (+)`.
- **Has polarity** says whether it matters. Switch it for one device in **Symbol properties ▸ Connection points**; **Use the symbol's** goes back.

Checks reports a device with a polarity that is connected the wrong way round. A power supply, the PNP proximity switch, the solid-state relay's
input, a fuse bank, an electronic circuit protector and the supply points of PLC nodes, slots and IO-Link ports have one. The coil, the solenoid
valves and the lamp have the signs but no polarity: switch it on for one with a diode or an LED.

## The potentials table

A **potential** (`L1`, `N`, `PE`, `24V`, `0V`) is what a net carries. It gives the wire its number's prefix, type, colour and smallest size. A
**net** is everything electrically joined; **Show net** on a wire's wheel selects its wires on the page.

- **Give a wire its potential:** click **Set potential** on its wheel, or **Potential** in the Wire tool's card. It is the whole net's.
- **Add one:** in **Wiring ▸ Potentials** press **Add potential**, and type its name. What the name says is filled in: `24V` is DC + at 24 V. Change what does
  not fit.
- **Change one:** click a cell and type. What is a list opens; each cell is one step to undo. Properties has the same values.
- **Remove one:** press **Remove**. One that wires or lines carry stays until you rename it or change those.

| Column | What it is |
| --- | --- |
| **Potential**, **Description** | Its name, and what it is in your own words |
| **Prefix**, **Numbered** | How its wire numbers start, and whether its nets have numbers |
| **Supply** | What feeds it: `400/230 V 3~ 50 Hz`, `230 V 1~`, `24 V DC`, `-15 V DC`. Volt drop uses it ([Circuits](circuits.md#volt-drop)) |
| **Supply from** | **Incoming supply**, or its **Own** |
| **Protected at** | [What a supply is protected at](#what-a-supply-is-protected-at) |
| **Check** | Off: [Leaving a potential out](#leaving-a-potential-out) |
| **Current drawn** | What its loads draw, against what its source can give: `-G01: 6.2 A of 10 A`. `at least` when some are not known, a dash when none is |
| **Wire type**, **Colour**, **Smallest size**, **Line pattern** | [The wire a potential takes](#the-wire-a-potential-takes) |
| **Name at open ends** | On: its name is drawn past each open end of its lines |
| **Kind** | What it is in a circuit (below) |
| **Fed by** | The device that feeds it, when it has several supplies and no arrows lead to its source. Empty: ECAD finds the source from the wires |

### The kinds of potential

| Kind | What it is |
| --- | --- |
| **Phase** | Carries an AC supply out to loads: `L1` |
| **Neutral** | Carries an AC supply's current back: `N` |
| **DC +** | The positive side of a DC supply: `24V` |
| **DC −** | The negative side, with its minus against the 0 V: `-10V` |
| **DC 0 V** | Carries a DC supply's current back: `0V` |
| **Earth** | Protective or functional earth: `PE`. It carries no load current and follows no supply |
| **PEN (earth and neutral)** | Both in one conductor: `PEN`. It carries the neutral's current too |
| **Control** | Feeds a control circuit |
| **Signal** | Carries a signal: in no load list and no volt drop, and never a source |
| **Safety** | Feeds a safety circuit. It can say its [test pulse](#test-pulses) |
| **Custom** | None of these. It counts as one that feeds loads, as with no kind |

Whether a control or a safety potential is AC or DC is its **Supply**'s to say. [Power](power.md) follows only the kinds that feed (phase, DC +,
DC −, control and safety) and potentials with no kind.

### The incoming supply

**Incoming supply**, over the table, is what feeds the project. Pick one of the usual ones or type another. It goes to `L`, `L1`–`L3`, `N` and
`PEN` where they have no voltage.

- **A supply of its own:** type it in the potential's row; it then stays when the incoming supply changes. To go back, pick **Incoming supply** under
  **Supply from**.
- **Not chosen** is the start of every project. No voltage is assumed, and the figures that need one say so.
- **Split phase** has two voltages, a line to the neutral and between the lines: type both, `120/240 V 1~ 60 Hz`. With one typed, the other is not known.
- **Above 1000 V** it is written in kV, as a transformer's voltages are: `11 kV 3~ 50 Hz`. `11000 V 3~ 50 Hz` is read as the same.
- **For every project:** a company sets it in its standard, **Settings ▸ Standard** ([Styles](styles.md)).

### What a supply is protected at

**Protected at**, beside **Incoming supply**, is the rating of the breaker or fuse ahead of the panel, which is on no page: `32 A`. Every wire and
cable up to the first breaker or fuse drawn is then sized for it ([Checks](checks/ratings.md#wire-or-cable-rated-below-its-protective-device)).
Blank says nothing.

It counts for the potentials that follow the incoming supply, and for `L` and `L1`–`L3` while they have no supply. One with its own supply has its
own **Protected at**. One with a device under **Fed by** is fed by that device. A company's standard has it as **Incoming supply protected at**.

### The wire a potential takes

A potential says which wire is used for it: **wire type**, **colour**, **smallest size** and how its lines are drawn.

1. In **Wiring ▸ Potentials** pick the potential and open **Its wires** in Properties.
2. Pick the wire type, then the colour and the smallest size, or type a size: `0.75`, `18 AWG`, `250 kcmil`.
3. ECAD says what will change: `24V: 40 wires on 6 pages change from 0.5 to 0.75 mm². 3 set by hand stay.` **Yes** changes them in one step.

- **One wire that is another:** set its type, colour or size by hand, in Properties or Wiring ▸ Wires. The others still follow. **Take its potential's**
  gives it back. Each value says where it comes from: `Panel wire (from 24V)`, `1 mm² (by hand)`.
- **The smallest size** is what a wire has unless you type another. ECAD never makes a wire thicker by itself: a load that needs more has a row in Checks,
  and so has [a wire thinner than this](checks/nets.md#wire-smaller-than-the-minimum-size-of-its-potential).
- **A wire past a contact, a fuse or a breaker,** with no potential of its own, takes those of the potential that feeds it. Fed by two it takes none.
- **The line** (pattern, thickness, colour) and the **labels** left blank are as the wire type has them.
- **Cable cores** take none of it: a core has its cable's size and its own colour.

A new project has these, all of the type **Panel wire**. A potential you add has none until you say.

| Potential | Colour | Smallest size | Drawn |
| --- | --- | --- | --- |
| L, L1, L2, L3 | BN, BN, BK, GY | 2.5 | black, 0.35 mm |
| N | BU | 2.5 | black, 0.35 mm |
| PE | GN/YE | 2.5 | in its colour |
| 24V, 0V | BU | 0.5 | in its colour |

### Rename or merge potentials

Type the new name in its cell. Its wires, its arrows and the wire numbers that start with it follow (`24V-07` becomes `24VDC-07`); numbers typed by
hand stay. The line under it says how many numbers changed, as real wires may carry the old mark.

A name already in the table asks `24V is a potential already. Merge 24VDC into it?` **Merge** moves everything to the row that was there. When a rename or
a merge is refused is under [Rare cases and limits](#rare-cases-and-limits).

### Leaving a potential out

Clear its **Check** and Checks says nothing about its supply, its volt drops or its short circuits. A row about two potentials goes when either is
left out. Its volt drops are still shown. A release names the potentials left out.

**Neutral and earth bond**, above the table, is the one point where the project joins neutral to earth. It is marked from its row in Checks
([Neutral joined to earth](checks/nets.md#neutral-joined-to-earth)); **Clear** takes it away.

### Test pulses

A safety relay or a safety output sends a pulse down each channel of a safety circuit, so that it sees when two channels touch. A connection point or
a PLC channel can say that it **gives** a pulse or **expects** one. The pulse has a name (`T1`) and the device it comes from.

| For | Where to pick it |
| --- | --- |
| A relay's point (`S11`) | Its row in **Symbol properties ▸ Connection points**, **Test pulse** |
| A PLC channel | The channels' **Test pulse** column in the PLC workspace (tick it in **Columns**), or **Test pulses** in the slot's Properties |
| A safety potential, when its output is not drawn | **Its wires** in Wiring ▸ Potentials |

Pick **None**, `gives T1`, `expects T1` or `expects T1 of -K3`, or type your own under **Custom**: `expects T3 of -K5`. With no device named it is the
point's own: `T1` of `-K3` and `T1` of `-K5` are two pulses.

Where nothing is said, ECAD says nothing. Checks follows the pulses: [two joined](checks/wiring.md#two-test-pulses-joined), [one at the wrong
input](checks/wiring.md#test-pulse-at-the-wrong-input), [an input fed with none](checks/wiring.md#safety-input-fed-with-no-test-pulse), [one at a
standard input](checks/wiring.md#test-pulse-at-a-standard-input).

## Wire numbers

A wire number is the mark a technician puts on the real wire. The net carries it, so every wire of the net shows it.

- **Number what has none:** press **Number wires** (Draw ▸ Home). With wires picked it numbers those; with none, the whole project.
- **Number as you draw:** turn on **Settings ▸ Wires and cables ▸ Wire numbers ▸ Number wires as they are drawn**. A new project has it off.
- **Type a number:** right-click the wire, **Edit number**, type `24V-50`, Enter. It is then **fixed**: renumbering never changes it.
- **Fix or free one:** click **Fix number** or **Free number** beside it. The number stays as it is.
- **Number this page only, or everything again:** press **This page only** or **Renumber all** in Draw ▸ Number. Renumber all shows a preview first
  ([Numbering and renumbering](devices.md#numbering-and-renumbering)).
- **Take numbers off:** press **Take numbers off** in Draw ▸ Number: of the wires picked, the page or the project. It takes fixed ones only when you choose
  **Fixed ones too**.
- **A number another net has:** ECAD asks. Enter takes the next free one, **S** swaps the two, and **M** joins the nets with a pair of arrows where that
  makes sense.

Adding a wire never renumbers another net. A cable core has no wire number unless **A core has a wire number** is on: it is named by its cable and core.

### Move, copy and line up numbers

- **Move one:** drag it along its wire, or use **Scoot** on its wheel. **Reset** gives it back to the program.
- **Show it in more places:** press **Copy number** (Draw ▸ Number), then click the wire where it helps. Copies are blue; **Reset** on a copy's wheel takes
  it away.
- **Line several up:** press **Align** ([Line tags up](styles.md#line-tags-up)).

### Label form

![The same wire label above the wire, and inline](../images/guides/wires-number.png)

- **Above** the wire, all in one run, as a new project has it.
- **Inline:** the wire breaks and the number stands in the gap, with the size and colour in smaller text below. Only the drawing has the gap. With no
  room for it the number is written beside the wire.

Set it for the project at **Settings ▸ Wires and cables ▸ Wire labels ▸ Label stands**. For some wires, pick them and press **Above / Inline** in Draw ▸ Number, or use
the wheel; **As the setting** goes back. **Box round an inline number** is off, as a box in a wire reads as a resistor or a fuse.

### What a label shows

The number, the potential, the size and the colour: `11 24V 0.5 BU`. The potential is left out when the number says it: `24V-04 0.5 BU`. Turn each off
at **Settings ▸ Wires and cables ▸ Wire labels ▸ Label on the page**; the number is always there. A wire with no number shows its size and colour only, or `?` when
the project numbers as you draw.

### Wire colours on the page

A wire is drawn in its colour, one of two or three colours in the first with dashes of the others. Prints are black by default, with the colour in the
label ([Publish](publish.md)).

## Choosing a colour

One picker is used for wires, wire types, potentials and cable cores.

- **A usual colour:** click it.
- **A mix of up to three:** click **Other colour**, then the **First**, **Second** and **Third colour**, then **Use it**.
- **A code or a name:** type it in the field at the top (`GN/YE`, `WH/BU/RD`, `red`) and press Enter. Codes are those of IEC 60757.

The first choice in the list, where there is one, leaves the colour to the potential or the cable type.

## Busbars

A **busbar** is a bought bar (a comb busbar over a row of breakers, an N or PE bar) that joins terminals as one conductor. It is ordered as one part, and
nobody cuts a wire for it.

1. Draw the runs it stands for as wires between the terminals.
2. Select them and press **Make busbar** (Draw ▸ Wire). They become a device `-WB1`.
3. Give it its poles (1 to 4), rated current and part in Properties.

Its runs have no wire number, size or label and are not in the wire list. They are drawn heavy and dashed (**Busbar line weight** in Settings). A line that
a run shares with a wire is drawn so along its whole length; its colour and number stay the wire's. Where it lies on the panel is in
[Comb busbars](panel-layout.md#comb-busbars).

## The Wires table

**Wiring ▸ Wires** lists every wire. Wires are drawn on pages, so none is added here.

- **Find:** type in **Search**. It looks in every column, shown or not. **Grouping** beside it: **Potential**, **Page**, **Cable** or **None**.
- **Those with a value missing:** press **Marked ?**.
- **Choose what it shows:** press **Columns** ([Columns](workspace.md#columns)). The device and the location at each end, the cable and the core wait there for their tick.
- **Your own [user fields](properties.md#user-fields)** for a wire, once they have a name, are typed in the wire's Properties, and each has a column to tick.
- **Go to a wire on its page:** press **Its page**.
- **Number them:** press **Number wires** for those with none, or **Renumber**, which opens the dialog on the rows picked, or on all.
- **Take one out:** press **Delete**. It takes the picked wire, when that is one line between its two points. A line joined to it is left with a free end.
- **Hand it over:** press **Export** (CSV or Excel), or **Add to project** for a page of the book ([From a list to its page](reports.md#from-a-list-to-its-page)).

**Ferrules** shows the ferrule of the wire's size in its [wire type](styles.md#wire-types), **Rating** what the wire may carry, and
[Checks](workspace.md#the-checks-column) what was found on it.

### Change wires in the table

Double-click a cell, or press Enter or F2 on it: Number, Potential, Colour, Size, Wire type or Length.

- **Several at once:** pick their rows (Ctrl or Shift and click), then click the cell in one of them.
- **Wire type, colour and size** are then the wire's own: `(by hand)`. **Take its potential's**, at the top of the list, gives them back.
- **Potential** is the whole net's. When wires you did not pick change too, ECAD names them and asks.
- **Length**, in metres, is the run's: its [volt drop](circuits.md#volt-drop) uses it.
- **Number** is for every wire that shows it. A number of another net is refused. Empty the cell to let it go; it stays until the next numbering run.
- **A core of a cable** has its values from the cable: `Core 1 of -W1`. The arrow opens that cable. With cores among the rows picked, only the other wires
  change.

## Import a wire list

A wire list fills in the wires that are drawn. **Import** on the ribbon of **Wiring ▸ Wires**; you look at it first, as with a
[device list](devices.md#import-a-device-list). A list can have Wire number, From, To, Type, Size, Colour and Length.

- **Which wire:** the one between its **From** and **To** (`-K1:A1`, either way round), or else the one with its number. A row with no such wire is **Not read**:
  draw the wire.
- **A number** beside a From and To is given to the net, fixed as if typed. A number another net has is said and left.
- **Type** is a wire type of the project by its name. A blank cell changes nothing.

## The Wire types table

**Wiring ▸ Wire types** has the project's [wire types](styles.md#wire-types); under the one picked are its sizes with their figures.

- **A type:** press **Add type**, or **Copy** to start from the one picked. **Delete** asks which type takes its place when wires use it. **Panel wire** is
  built in and stays.
- **A size:** press **+ Size…**. It offers the **ISO** series (0.5 to 50 mm²) or the **US** one (22 to 4/0 AWG, then 250 to 1000 kcmil), and takes any other. **Remove size** takes one out.
- **Its figures:** outside diameter, weight, copper, amps and resistance at 20 °C. One that is not known stays blank: what needs it says so.
- **Its colours:** click one to tick it. **Other colour** has the rest.
- **Its part number:** with `*` for the colour's code one number does for every colour: `W-1-*` is `W-1-BK` for black. Otherwise type each
  colour's own in the table under the sizes.

How its wires are drawn, their labels and its reel lengths are in **Properties**. **Datasheet** opens its page, **Export** copies or saves the sizes shown, and
**Wires** counts the wires that use it. **Run length** adds up the lengths typed on the wires of a size that are cut from a reel, and says how many have none; **Estimate** is what the BOM
counts for them.

### Bring in a manufacturer's table

**Import table** on the ribbon there takes the sizes from CSV or Excel. **Wire type** says which type it is for; a **Type** column says it row by row. A table can
have Type, Size, Colour, Manufacturer Part No, Supplier Part No, Outside diameter, Weight, Copper, Amps, Resistance and Datasheet.

- **One row a size,** or one for each colour of a size with its part number.
- **Units** come from the heading (`Weight (lb/1000 ft)`) or the cell. With neither: mm, kg/km and Ω/km. A unit ECAD does not know is said and its figure left
  out.
- **A size** is in mm², AWG or kcmil: `18 AWG`, `250 kcmil` (or `250 MCM`), or a bare `18` under a heading of AWG, a bare `250` under one of kcmil.
- Two rows that give one size two figures: the first stands, and the second says so.

What the amps are for (the temperature, the way it is installed) is typed on the wire type.

## Wire settings

**Settings ▸ Wires and cables** has them for the project, on the tabs **Wires**, **Wire numbers** and **Wire labels**:

| Setting | Choices |
| --- | --- |
| **Wire colours** | `BN BU GN/YE`, `BRN BLU GRN/YEL` or `Brown Blue Green/Yellow` |
| **Which wires get a label** | **One per net per page** (as a new project has it) or **Every wire** |
| **Shortest wire with a label** | With Every wire: shorter ones get none |
| **Number wires** | **One per net**, or **One per wire**: each its own, in wire order. Changing it renumbers every net; fixed numbers stay |
| **Number wires as they are drawn** | Off or on |
| **A core has a wire number** | Off or on |
| **Numbers run** | **columns** (down each column, then the next) or **rows** |
| **Your own wire number** | The customer's pattern (below) |
| **Labels in one row at a PLC slot** | On or off |
| **Destination at each wire end** | Off or on |

The height of a label, 1.5 mm at first, is in **Settings ▸ Text and tags ▸ Texts**.

### The customer's own number

**Your own wire number** is text with fields in it: `{potential}.{page}-{n}` numbers the third net of 24V on page 105 `24V.105-03`.

| Field | Is |
| --- | --- |
| `{potential}` | The potential's name; a net with none leaves it out |
| `{page}`, `{column}` | Where the net starts: the page's number and the frame's column |
| `{n}` | The count, for each different text before it. It ends the pattern, after a mark that is no digit |

Numbers there already stay until the next numbering run; typed ones never change. Choosing one of the ready-made forms clears it.

### Wire labels at a PLC slot

The labels of the wires on a PLC slot stand in one row, each starting 5 mm from the slot. One you moved or lined up stays where you put it. A wire that leaves
the slot sideways, or by a bent line shorter than its label, has it in the middle; when it is the length that is missing, Checks
[says so](checks/plc.md#no-room-for-a-wires-number-at-a-plc-slot). Off, each stands in the middle of its wire.

### Point to point

**Destination at each wire end** shows at each end where the other end goes: `-X1:3` beside `-K1:A1`, and `-K1:A1` beside `-X1:3`. The wire keeps its number. A
wire that goes on through a reference names the device on the other page. An end at a T, a busbar, and a straight wire too short for both show none.

## The exact rules

### How a new wire runs

- It never lies along another wire, passes through another wire's corner or end, or goes through a symbol. It may cross a wire at right angles.
- It leaves a connection point straight out of its symbol. Where a wire already leaves that way, it joins it a short step out, with a dot.
- Of the clear ways it takes the one with the fewest corners, then the shortest; the mouse breaks a tie. It keeps 2.5 mm from a wire beside it.
- With nothing clear it draws the plain square run the mouse points at. It never refuses a wire.

**At a reference arrow:** a wire lands on its tail or on its tip, never on both; a second wire on the other place is refused. The first wire to land on an
arrow that points at it turns the arrow round, unless you turned it yourself or put the wire on its tip. Its texts stand past the free end, or beside it where they would
leave the frame. **Arrow head** on its wheel changes its symbol ([The arrow's symbol](references.md#the-arrows-symbol)).

### What is cut and what is joined

A symbol on a wire:

- Every pole that stands on a wire is wired in, or none is. A pole beside the wires stays open.
- A PE wire is never cut, unless by a terminal or a connector.
- A symbol with one connection point there has both parts of the wire on that point.
- The wire stays whole when another wire joins inside the symbol, two wires cross on one point, the wire has a point of the symbol on one side only, or it ends
  on another point of the symbol.
- A reference arrow is not wired into a straight piece: put it on the end of a line.

Join in line:

- The two points are exactly in line, face each other, and are no further apart than the setting (5 to 500 mm). Each pole joins by itself.
- A symbol, a wire or another connection point between them is in the way. A text or the edge of a box is not.
- Never joined: two terminals or two connectors; PE to anything but PE; two different potentials, or a plus to a minus; the outputs of two supplies or protective
  devices; the far side of a load, such as a coil's A2, to a contact, a protective device or another load. A terminal is wired at the two sides across its row only.
- Moving, copying or pasting a symbol draws no new wire, and neither does a reference arrow.

### How the order is worked out

- A run starts at what feeds it: an output of a power supply or a transformer, or the load side of a fuse or circuit breaker. With none of these, or several,
  it starts at one end of the lines.
- A branch with fewer points comes before the rest of the line.
- A line straight from one point to another is the wire between them. What else lands on that line is wired to the end it lands nearer to.
- An earth point that takes more than two wires, such as an earth bar, has the others wired to it one by one when it has room for all.
- A point that has all the wires it takes is passed over where the lines leave another way.
- Where the lines leave it open, what is on the earlier page, then higher, then further left comes first.

**It is kept** while the lines of a net end at the same points and meet in the same places in the same order, however you move things. **It is worked out
again**, for the whole net, when a line, a T or a connection point is added or taken away, or a T goes past another one. A wire that still joins the same two points keeps its
number, its length and what you typed. So after a move the order can be another than for the same lines drawn anew: **Automatic** gives that one.

With **Angle**, a slant to both sides says that the wire goes out to the T's end and back. A T keeps its dot where the lines leave it open.

### Which number stays

- **Two numbered wires joined** keep one: the one fixed by hand, else the lower. ECAD says so: `Joined: the net keeps wire number 12; 14 is dropped.`
- **Two different fixed numbers** are refused by the Wire tool and Join: change one first. Where a join does happen (a reference, a jumper bar) both stay, and
  Checks reports **One net, two fixed numbers**.
- **A net cut in two:** a fixed number stays on its part, else the part with more wires keeps it, else the part that comes first in the drawing.

**A numbering run** goes potential by potential in the table's order, wires with none last; then page by page; then down each column of the frame (or along each
row). Each potential has its own sequence. A net that goes on to another page is numbered there too.

### Where a number stands

The program puts a number at the middle of its wire's longest straight, clear of symbols, arrows, texts, cable slashes and box outlines: on the other side of the wire,
further along it, or on another straight. With no free place it takes the one that covers least. Of two as good as each other it takes the one further left, then the
higher, so that a drawing has its numbers in the same places every time. It starts at least 2.5 mm from a reference arrow's texts.

A number you moved stays where you put it, whatever is there, and keeps its distance along the line. When the wire gets too short for it, it goes back to the program.

## Rare cases and limits

- **A name fills in the rest:** `24V`, `+24` and `24V-2` are DC + at 24 V DC, `-10V` is DC −, `0V` DC 0 V, `N` a neutral, `L1` a phase, `PE` an earth, `PEN` a
  PEN. Above 60 V only a sign or `DC` makes it DC: `230V` is a phase with no supply.
- **A rename is refused** when arrows of another net have the new name already. **A merge is refused** when the nets carry different potentials or have different
  fixed numbers.
- **Current drawn** of a breaker on several lines is that of the most loaded one, which it names. A source fed from another of the same potential is part of
  what that one's loads draw.
- **A size in AWG or kcmil** is not compared with one in mm². Every AWG size is thinner than any in kcmil, which goes from 250 to 2000.
- **In a calculation** a size in kcmil counts by its area: 250 kcmil is 126.7 mm², so its volt drop is not worked out, as above 16 mm². A gauge has no area there, and what needs one stays blank.
- **A question about a potential's wire** does nothing when the project was changed by an agent or another window while it stood: make the change again.
- **A place a number can't be shown at** is refused with the reason: labels hidden, a wire type with no label, a wire with no number, a busbar.
- **No built-in symbol** takes more than two wires on a point until you type it.
- **What Checks says about wires** is in [Wires, nets and numbers](checks/nets.md).
- **Typed commands** are in [Commands and scripts](scripts.md#wires).
