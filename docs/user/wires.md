# Wires

Press **W**, click a connection point and click another: that is a wire. ECAD works out from the wires what is connected
(the **nets**) and gives every net a **wire number**. Grouping wires into cables is in [Cables](cables.md);
reference arrows and references across pages are in [References](references.md).

## Draw a wire

Press **W** (or **Wire** on the ribbon). W always starts Wire. The tool stays on for the next wire until you leave it with Esc.

1. Move onto a connection point: a ring and the point's name show before you click ("joins A1 of
   -K01" in the intent line). Click.
2. Click where the wire bends. A wire is always drawn square: between two clicks it runs in a horizontal and a
   vertical leg, and the mouse picks the corner (further across than up: the horizontal leg first; further up:
   the vertical leg first) when the run is clear; otherwise it goes round what is in its way (see
   [How a new wire runs](#how-a-new-wire-runs)). The preview shows the run before you click. Esc takes back
   the last click and its corners, one press at a time, and so do **Undo** at the prompt and Ctrl+Z.
3. Click another connection point: the wire is finished, and the next wire starts there; carry on clicking, or
   double-click that point (or press Esc) to drop that start. Click another wire: the wire is finished there, joined to it, and the
   tool waits for the next one. With **Join** off, a click on a wire is a corner like any other. A double-click, Enter or a right-click
   finishes the wire where you are: the line keeps an open end there. Once a segment is drawn the prompt says so: `Specify next point
   (double-click or Enter: end the line here; Esc: one corner back)`. With no point left, Esc ends the tool; Enter with no
   line begun does too. The next wire never goes on across the symbol just reached: click its other point (A2 after A1, the far
   side of a contact) and a new wire starts there, so a rung is drawn device by device. To link two points of one
   symbol, start a wire on the first: double-click the point reached to drop its start, then click the two points.

**Its potential and wire type.** The tool's [card](drawing.md#the-tool-card) has **Potential**, with the colour and size it brings
beside it. **Auto** leaves it to the net the wire lands on. **Wire type**, **Colour** and **Size** are by hand when you set them there, as for
[several wires](#several-wires-at-once), and stay for the next wire until you change them.

**A line and a wire.** What you draw is a line. When both ends land on connection points it
carries a wire. A line with a free end is drawn and can be slashed into a cable, continued or
given terminal blocks, but carries no wire yet: Checks lists **Open end**, or **Loose wire** when neither end is
on anything, with its page and place. Draw on from its free end to a connection point, or place or move a
symbol so that one of its connection points is on the free end, and the wire forms. A connection point put on a T or on
a corner of a line is joined to every line that meets there.

**A symbol on a wire.** Place, move, copy or paste a symbol onto the straight piece of a wire and it is wired into it: a contact on
a wire gives two wires, one to each side, and a three-pole contactor on three wires gives six. It works from the other side too:
draw a wire, or several with Multi-wire, straight through a symbol, and it is wired to both sides. Both parts keep the wire's
type, size and potential, and it is one step to undo.

- Before you click, the wires that will be cut are marked, with a ring at each connection point, and the line beside the pointer says
  how many.
- Every pole that stands on a wire is wired in, or none is. A pole beside the wires stays open.
- A symbol with one connection point there has both parts of the wire on that point.
- A PE wire is never cut, unless by a terminal or a connector.
- Where it can't be done the pointer says why, the symbol is placed all the same, and the wire stays whole: it is a PE wire, another
  wire joins inside the symbol, two wires cross on one point, the wire has a point of the symbol on one side only, or the wire ends on another point of the symbol, which stays
  where you put it. Checks then
  has the row [Wire runs through a symbol without connecting to it](checks/nets.md#wire-runs-through-a-symbol-without-connecting-to-it).
- A reference arrow is not wired into a straight piece: put it on the end of a line.

An agent gets the same: the reply to `place` has the wires cut in `cut`, or the reason in `not_cut`; that of `wire` and `multiwire`
has the symbols in `through` and `not_through`.

**Join in line.** Place a symbol so that a free connection point of it is straight across from a free one of another symbol, level or
upright, and the two are wired: a contactor placed under a three-pole breaker gets three wires. The wires are shown dashed before you
click, and the line beside the pointer says how many; after the click the line at the top counts them. The symbol and its wires are one step to
undo, and the wires get their number, type and potential as any you draw.

- The two points have to be exactly in line, face each other and be no further apart than the distance in
  **Settings ▸ Drawing ▸ Up to**: 80 mm to start with, typed in the project's length unit, from 5 to 500 mm.
- Each pole joins by itself: one with something in its way stays open, and the others are wired.
- A symbol, a wire or another connection point between the two is in the way. A text is not, and neither is the edge of a location box or
  an outline.
- Never joined: two terminals or two connectors; PE to anything but PE; two different potentials, or a plus to a minus; the outputs of two
  supplies or protective devices; the far side of a load, such as a coil's A2, to a contact, a protective device or another load. A
  terminal is wired at the two sides across its row only.
- Moving, copying or pasting a symbol draws no new wire, and neither does a reference arrow.
- **Join in line** in the bottom bar turns it on and off. It is on to start with, and both the switch and the distance are kept for you, not in
  the project.

An agent's `place` joins nothing unless it gives `join_in_line`, the distance in millimetres; `joined_in_line` in the reply has each
wire, its two connection points and their names.

**A T.** A line that ends on the middle of another line joins that net. A dot is drawn there, on
screen and in print, or an angle (below). It is drawn from the lines, never stored: it moves and goes with its
line, and cannot be erased or moved on its own. Hovering the line says which wire its end joins
(`End B joins wire 3 (a T).`). Crossing lines never join. Lines that leave one point along each other have a dot too, where they part.

**The order they are wired in.** The wires follow the lines as they stand, whatever order you drew them in:

![Four coils hung from a 24V line, with Wire order on: the breaker feeds the first coil, and each coil the next](../images/guides/wires-order.png)

- Points hung from one line are wired from one to the next along it. A branch with fewer points comes before the rest of the line.
- A run starts at what feeds it: an output of a power supply or a transformer, or the load side of a fuse or circuit
  breaker. With none of these on it, or several, it starts at one end of the lines.
- A line straight from one point to another is the wire between them. What else lands on that line is wired to the end it lands
  nearer to, one after the other.
- An earth point that takes more than two wires, such as an earth bar, has the others wired to it one by one when it has room
  for all of them.
- A point that has all the wires it takes is passed over where the lines leave another way.

**When the order is kept, and when it is worked out again.** Moving something never changes the wires. While the lines of a net end
at the same points and meet each other in the same places in the same order, its wires stay as they are: their order, their numbers
and what you typed. That holds however you move it (**Scoot**, **Grab**, **Move**, **Align**, **Tidy wires**, turning or mirroring a
symbol) and wherever its page goes in the book. Reference arrows that are joined count as one place, wherever each one stands.

The order is worked out again, for the whole net, when what the lines meet changes: a line, a T or a connection point is added or
taken away, or a T goes past another one on its line. Where the lines alone leave it open, as with two ends equally far out, what
stands on the earlier page, then higher, then further left comes first. A wire that still joins the same two points keeps its number, its length and what
you typed. So after a move the order can be another than for the same lines drawn anew; **Automatic**, below, gives the one the
lines give as they stand now.

**Seeing the order, and choosing another.** **Wire order** (Draw ▸ Wire) numbers each device of a net of
three or more in the order it is wired in, as in the picture; `1>3` is the third, wired from the first. It is a view: nothing is
recorded, and the numbers print and go into a DXF only while it is on (never into a release).

Click a wire and **Device properties ▸ Wire order** lists the same run. To wire it another way:

- drag a device up or down the list by its grip, or click the grip and use the up and down arrow keys. It is cut out, its
  neighbours are joined, and it is wired after the device it now stands under;
- or press **Turn** (Draw ▸ Wire) and click a T. Each click takes the next of its ways: to one side, to the other, or out to its
  end and back. Enter ends it.

An order you chose stays when things move. A device that leaves the net is cut out of it, and one that joins is wired as the lines
have it. **Automatic** under the list puts back the order the lines give. Each change is one step of undo. Nothing is refused
for the wires a terminal then has: Checks says when it has too many.

**A T as a dot or as an angle.** Three ends meet at a T, but a wire runs from one terminal to one other. **Dot / Angle**, in
Draw ▸ Wire, changes how every T of the project is drawn, on screen, in print and in a DXF. A new project has dots.

- **Dot**: the lines join, and the page does not say which way the wire goes; **Wire order** and the wire list do.
- **Angle**: the line turns at the T, with a slant to the side its wire goes to and no dot. The terminal at that end is the one with two
  wires in it. With a slant to both sides, the wire goes out to the T's end and back. Where the lines leave it open (lines in a loop, two
  T's in one place, a line with a free end) the T keeps its dot.

It is also in **Settings ▸ Wires and cables**, **A T is drawn as**.

**Across pages.** A reference arrow (**Wire ▸ Add reference**) joins its net to the arrow it is linked with, or to every arrow with
the same name, on any page. A line from `-G01:-` to the `0V` arrow on page 1 and a line from the
`0V` arrow on page 2 to `-K01:A2` make one wire from `-G01:-` to `-K01:A2`. An arrow with no
partner carries no wire. See [References](references.md).

**How many wires a point takes.** A connection point takes two wires unless it is set otherwise. Set one device's point
in **Symbol properties ▸ Connection points**: open the point's row and type it at **Takes** (1 to 64); set every new copy of a symbol of your own in the
[symbol builder](library.md). The wires already on the point stay. A point with more wires than it takes is an error in
Checks: **Connection point has more wires than it accepts**.

**A point nothing goes to.** Checks notes every connection point with no wire on it. Mark the ones meant to stay empty: **Not
used** (Draw ▸ Number), then click each point (click a marked one to take the mark off; Enter ends), or open the point's row in
**Symbol properties ▸ Connection points** and switch **Not used** on, and off again to take the mark off. The page prints a small cross on it, so whoever wires the panel sees it was left empty on purpose, and Checks no longer
lists it. A point with a wire on it cannot be marked; a wire drawn to a marked point is a wire as any other, and the cross
comes back when the wire goes.

### Several wires at once

**Multi-wire**, beside Wire in Draw ▸ Home, draws several parallel wires in one go. Search finds it by "three phase",
"bus" or "parallel" too. Its [card](drawing.md#the-tool-card) has what to draw, a line for each setting, and each can be changed while you draw:

- **Wires**: **3 phase** with a tick for each of L1, L2, L3, N and PE; **1 phase** with L1, L2, N and PE; **DC** with +, 0 and −; or
  **Control**, where you type how many, from 2 to 64. At least two stay ticked.
- **Spacing**: how far apart they are in an empty place. Type any distance, or slide it in steps of 2.5 mm. A new project starts
  at 10 mm: the setting **Spacing of several wires** (`wire.set_spacing`).
- **Corners**: **No crossings** turns the wires inside each other; **Keep order** keeps the first wire on the left or on top, and the wires
  cross at the turn. **F** changes over while you draw, for the corners from there on.
- **Potential**: a line for each wire ticked, with the colour and size its potential brings beside it. ECAD goes by the kind of each
  potential and the order of the list in **Settings ▸ Potentials**, never by its name. Where one fits it is filled in. Where several
  fit, the line says how many: pick one, and the phases after it are filled in from there, in their order. Where the project has none, take
  **Add a new one…** and type its name: it is added with the wires, in the same step of undo. **None**, or a line you leave open, draws
  that wire without one. Control wires take the potential of what they meet.
- **Wire type**, **Colour** and **Size**: they come from the potential. What you set here instead is by hand on every wire of the set, and
  the line says **by hand**; empty a box to go back. What neither gives stays blank.

The wires show in their own colours and at their spacing from the first click, in the order of the card, and a change on the card shows
at once. A wire that starts or ends on one that has a potential already shows that one's colour.

What is by hand is kept on a wire between two connection points. A line with a free end has no wire yet, so it cannot keep it, and the line
at the top says so.

Click as with Wire: the clicks are the first wire's way, and the others run beside it, round what is in the way as one. A click
on a connection point or on another wire finishes them there, and a double-click or Enter where you are, level. Esc takes back the last
click, and ends the tool once none is left. The project's choices are there again the next time you take the tool.

- **On a connection point**, the wires take that point and the next ones of the device in order, at their own spacing: the poles of a
  breaker, or the channels of a PLC slot. With more wires than points the rest are free beside them, and the line says so before you click.
- **On a wire**, each has a T on it and on the next ones beside it; a wire with a potential starts from the line that has the same. Draw 3P+N+PE
  across the top of a page, then 3P from the first of them down to a breaker: the three land on its poles with no step.
- **At the end**, each wire lands on its own point in order. Where the points there are closer together or further apart, the last leg
  goes to them, without crossing where that can be.

![Five wires drawn at once, and three of them taken down to a circuit breaker](../images/guides/wires-multi.png)

They are ordinary wires, in one step of undo, numbered in order from the first.

### Which points are + and -

Some devices work one way round only: a power supply, a sensor, a coil with a diode or an LED. Two things say so:

- **Which point is + and which is -** belongs to the symbol. Set it beside each point in the
  [symbol builder](library.md#draw-a-new-symbol); Properties shows the sign beside the point's name: `A1 (+)`.
- **Has polarity** says whether it matters. The symbol has it, switched on in the symbol builder, and a device may
  say otherwise for itself: switch **Has polarity** in **Symbol properties ▸ Connection points**; **Use the symbol's**
  goes back.

Checks reports a device that has a polarity and is connected the wrong way round: **DC device connected the wrong way
round**. A power supply, the PNP proximity switch, the solid-state relay's input, a fuse bank, an electronic circuit protector and the supply points of
PLC nodes, slots and IO-Link ports have a polarity. The coil, the solenoid valves and the lamp have their signs (`A1` and `X1`
+, `A2` and `X2` -) but no polarity, as a plain one works either way round: switch it on for one with a diode or an LED.

## How a new wire runs

A new wire's run, from the Wire tool or `connectpoints`, keeps clear of what is already on the page:

- It never lies along another wire, never passes through another wire's corner or end, and never goes through a
  symbol. It may cross a wire at right angles (no dot: not joined).
- It leaves a connection point straight out of its symbol, the way the point's lead points. When a wire already
  leaves the point that way, the new one joins that wire a short step out, with a junction dot, and runs on from
  there.
- `connectpoints` reaches a terminal across the row it sits on: on its top or bottom (in its own frame), whichever
  faces the other end, never along the row between the terminals, whichever of the terminal's sides is named. (The
  Wire tool lands on the side you click.)
- Of the runs that are clear it takes the one with the fewest corners, then the shortest; the mouse breaks a tie.
  A clear straight run stays straight.
- It keeps 2.5 mm from a wire that runs beside it, and has no jog shorter than that, wherever there is another way. A wire drawn
  again because a symbol moved follows the same rules when its old shape no longer fits.
- With nothing clear it draws the plain square run the mouse points at; it never refuses a wire. Clicks where the
  wire bends, or `via` points for `connectpoints`, set the run yourself.
- The first wire to land on a reference arrow that points at it turns the arrow half a turn to face away, in the
  same step (one undo puts both back), so the wire comes straight onto its point. An arrow that already has a wire,
  or that you turned yourself, keeps its direction.
- An arrow has two places to land one point: its tail (the arrow points away from the wire) and its tip (it points onto the
  wire, as at the top of a wire that runs down). Put the wire's end on the tip and it lands there, the arrow is not turned.
  A wire lands on one of the two, never both: a second wire on the other place is refused, and Checks lists an arrow
  that a file holds with wires on both (`arrow-landed-twice`).
  An arrow's other-end reference text and its group's caption go past the arrow's free end, never onto the wire: past the
  tip normally, past the tail when the wire runs on the way the arrow points (it lands on the tip, or the arrow lies
  along its wire). Where the reference would leave the sheet's frame there, it stands beside the arrow and its wire, on the side
  that is freer.
  An arrow is drawn with a symbol: the built-in `continuation` (open), `continuation_filled` or `continuation_hexagon`, or a
  project symbol of the type References with the arrow's two points (`1`, the tail, at the origin; `2`, the tip, straight below it;
  [References](references.md#the-arrows-symbol)). The
  project setting `continuation.symbol` names the one new arrows use (default `continuation`).
  Right-click the arrow or its reference and choose **Arrow head** to change that one; it keeps its pairing, name and landing.
  The tip is where the symbol's pin `2` is, so a longer arrow made as a project symbol ends further on.
  A caption can hold line breaks: type `\n` in the command or the prompt (a real new line in JSON works too), and the
  caption prints as separate lines, each wrapped on its own.
  Two arrows with one caption on one line, one pointing each way (in and out of a box), print it once for the pair: beside
  the line, between the arrows, turned to run along it.

## Scoot

**Scoot** slides what stands on wires along them, up and down or left and right: a device, a terminal, a reference arrow, a
cable's mark or a wire's number. The wires on both sides grow and shrink with it. No connection, wire number or wire order
changes, however far it goes, and no wire bends.

- Click **Scoot** on the ribbon, beside **Move**, or type `scoot` in the search, and click the thing. With it selected, or from its
  right-click, it is held at once. Scoot is the left slot of the wheel of a device, a cable, a terminal, a tag and a wire's number; on that of
  several objects it is in the list beside **Move**.
- It follows the pointer on the 5 mm grid, with how far it has gone. A click sets it, as one step to undo. A length typed slides it
  that far, the way the pointer is, in the project's length unit. Scoot stays on for the next pick until **Esc**, which also leaves
  what is held where it was.
- A device with several poles goes along all its wires together, and several selected things go together too.
- It stops before a corner, a junction, or the next symbol, connection point or cable's mark; a bar across the wires shows where on
  each side. It does not come to rest on a wire that is not its own.
- A device with wires leaving both up and sideways cannot slide. Use **Grab**, which draws its wires again. A symbol locked in
  place stays.
- A number placed by hand keeps its place where its wire still reaches there, and else goes to the nearest place on it. A number the
  program places finds its place again.

## Tidy wires

**Tidy wires** draws wires again: off symbols and other wires, 2.5 mm from the wires beside them, without jogs, and with as few
corners as that takes. No page is tidied unless you ask.

- Select the wires, then **Tidy wires** in Draw ▸ Wire; or type `tidy` in the search. With none selected, click the
  wires one at a time, and press **Esc** to stop.
- It says what it did: `Tidied 5 wires; 2 were tidy already.` All the wires selected are one step to undo.
- The ends of a wire and the junctions on it stay where they are. So do the connections, the order of the wires on each terminal, and
  the numbers.
- A wire number placed by hand keeps its place on its piece of the wire.

## Join, connect and disconnect

- **Draw on from an open end.** Starting a wire on another line's open end makes them one wire
  (`end A joins wire … (now one wire)`); the Wire tool shows `join` while you point at the end.
- **Join off.** Type `J` while drawing: ends that meet another wire stay open. Checks then shows
  **Looks connected** with **Join**.
- **Join Wires** (Ctrl+Space **Join wires**, or **Join** in Draw ▸ Wire): click where two open ends
  meet.
- **Different potentials are never joined:** `That wire carries 0V and this one 24V; joining them
  would short them.` Nothing is drawn. This holds for lines with a free end too, by the potential chosen for them.
- **Two numbered wires joined** keep one number, the same whichever was drawn first: the one fixed by hand, else the
  lower. The command line and the command's reply (`kept_number`) say so: `Joined: the net keeps wire number 12; 14 is
  dropped.` The Wire tool's joins, Join Wires and `connectpoints` refuse two different numbers both fixed by hand: change
  one first. Where a join does happen (a line drawn from point to point, a reference, a jumper bar), both fixed
  numbers stay on their wires, the net shows the lower, and Checks reports **One net, two fixed numbers**.
- **A net cut in two**: a number fixed by hand stays on its part, else the part with more wires keeps the number. With as
  many wires on each, the part that comes first in the drawing order keeps it, every time.
- **Connect** (the wire end's wheel, or Ctrl+Space **Connect**): click a wire near its end, then a
  connection point. **Disconnect** detaches an end.

## Nets and potentials

A net is everything electrically joined: connection points linked by wires, reference arrows
linked or with one name, jumper bars and bridges inside a device. The wire wheel's **Show net** selects every
wire of the net on this page.

A **potential** (`L1`, `N`, `PE`, `24V`, `0V`) is what a net carries. It sets the wire number's
prefix and the default colour and cross-section. Set it on a wire with the wheel's **Set
potential** (a short list of the project's potentials), or while drawing: click **Potential** in the
tool's card (or type `P`), before the first point or during a line, and click one of the project's potentials
offered there (or type it); it stays for new wires in this session (`auto` clears it). `C` at the same prompt picks a wire type for new wires ([Styles](styles.md)).

A line with a free end keeps the potential chosen for it while it carries no wire. When the wire forms (you
draw on from the free end to a connection point, or place a symbol on it), the wire takes that potential. Two
lines carrying different potentials are not joined, as for wires. Select such a line and Properties shows it as a
**Line**: its potential, which you can change there, and what each end lands on.

### Draw a potential as a line

**Potential line** (Draw ▸ Wire) draws a potential as one line across the page (or up it), to hang things from:

1. Pick the potential, or type a new name.
2. Click where the line starts and where it ends. It is always straight. The next line is of the same potential;
   **Potential** at the prompt (or `P`) asks again, and Enter or Esc ends.
3. End wires on it, or on its end, as on any line: each is a [T](#draw-a-wire), and joins the potential.

What hangs from it is wired terminal to terminal in the net's wire order, as at any T, and the strokes there show which way
each wire goes. The line may
stop where you drew it to: from the second wire on it Checks does not call its ends open.

### The potentials table

The project keeps one table of potentials. Each row has a name, a wire-number prefix, whether its
nets are numbered, and, when typed:

- **Supply**: what feeds it, as people write it (`400/230 V 3~ 50 Hz`, `230 V 1~`, `24 V DC`, or `120/240 V 1~` for split phase). A
  negative line has its minus: `-15 V DC`. Typing `0 V DC` makes the row a DC 0 V. A volt drop uses the supply of the potentials of the wire or the cable's cores ([Circuits](circuits.md), "Volt drop").
- **Kind**: what it is in a circuit. It is filled in from the name where that says it, and you pick it where not.

  | Kind | What it is |
  | --- | --- |
  | **Phase** | Carries an AC supply out to loads: `L1` |
  | **Neutral** | Carries an AC supply's current back: `N` |
  | **DC +** | The positive side of a DC supply: `24V` |
  | **DC −** | The negative side of a DC supply: `-10V`. Its volts have their minus, against the 0 V |
  | **DC 0 V** | Carries a DC supply's current back: `0V` |
  | **Earth** | Protective or functional earth: `PE`. It carries no load current and follows no supply |
  | **PEN (earth and neutral)** | Earth and neutral in one conductor: `PEN`. It carries the neutral's current too |
  | **Control** | Feeds a control circuit |
  | **Signal** | Carries a signal: in no load list and no volt drop, and never a source |
  | **Safety** | Feeds a safety circuit. It can say its [test pulse](#test-pulses) |
  | **Custom** | None of these: say what it is under **Description**. It counts as one that feeds loads, as with no kind |

  Whether a control or a safety potential is AC or DC is its **Supply**'s to say. Left blank, a potential counts as one that
  feeds loads. [Power](power.md) walks only the kinds that feed (phase, DC +, DC −, control and safety) and potentials with
  no kind, so a `0V` shared by two power supplies never puts one supply's loads under the other. A new project's table has
  `L`, `L1`–`L3` as phase, `24V` as DC +, `N` as neutral, `0V` as DC 0 V and `PE` as earth.
  A new potential takes what its name says, here or typed on a wire: `24V`, `+24` and `24V-2` are DC + at 24 V DC, `-10V` is DC − at
  -10 V DC, `0V` a DC 0 V, `N` a neutral, `L1` a phase, `PE` an earth, `PEN` a PEN. Above 60 V only a sign or `DC` makes it DC, so `230V` is a phase
  with no supply. It is only filled in: change the kind and the supply as you like, or clear them. Another name says nothing.
- **Description**: what it is, in your own words (`55-0-55, centre tapped`). Nothing reads it.
- **Fed by**: the device that feeds it, for a potential drawn on several pages without reference
  arrows to its source and with more than one supply. Empty: Power finds the source from the wires.
- **Name at open ends**: on, its name is drawn past each open end of its lines, so a line that stops on the page says
  what it carries. An end on a connection point or another line has none, nor has a cable that stops at its reference.
  It is drawn in the wire labels' style and prints.

The table also reads, from the drawing and from [Power](power.md):

- **Current drawn**: what the loads of the potential's source draw, against its capacity (`-G01: 6.2 A of 10 A`), one after the other when
  it has several. A source fed from another of the same potential is part of what that one's loads draw. Of a breaker on several
  lines it is the most loaded one, which it names. It says `at least` when some loads have no known current, and `over`
  or `above 80 %` as Power does; a dash when no source is drawn
  or none of its loads has a known current.
- **Line pattern**: how its wires are drawn (continuous, dashed, dash-dot). It is the potential's own, else its [wire type's](styles.md#wire-types).

**Incoming supply**, over the table, is what feeds the project. Pick one of the usual ones (`400/230 V 3~ 50 Hz`,
`415/240 V 3~ 50 Hz`, `480/277 V 3~ 60 Hz`, `208/120 V 3~ 60 Hz`, `230 V 1~ 50 Hz`, and the split-phase ones below) or type another and press Enter. It
goes to `L`, `L1`–`L3`, `N` and `PEN` where they have no voltage, in one undo step, and to every potential that had
the supply before. An earth (`PE`) is at 0 V, so it is given none; one you type on it stays. **Supply from** says which follow it (**Incoming supply**) and which have a voltage of their **Own**:
those keep it when the incoming supply changes. To put a potential on a supply of its own, type it in its row: it is its
own from then on, the same as the incoming supply or not. To put it back, pick **Incoming supply** under **Supply from** (with none chosen it is refused: a typed voltage goes only when you clear it in its row). **Not chosen**, the start of every project, takes the voltage off the rows
that follow, until another is picked: no voltage is assumed, and the figures that need one say so.

A company sets its usual supply in its standard ([Styles](styles.md)): **Incoming supply** in Settings ▸
Standard, at the Standard level. A project that takes that standard has it at once, until it picks its own.

**Split phase**: a single-phase supply with two lines has two voltages, a line to the neutral and between the two lines.
Type both, `120/240 V 1~ 60 Hz`, on both lines, or pick one of the usual ones: `120/240 V 1~ 60 Hz`, Japan's
`100/200 V 1~` at 50 or 60 Hz, and `55/110 V 1~ 50 Hz`, the 110 V site supply with its midpoint earthed. A load from a
line to the neutral is then at the lower voltage and one between the two lines at the higher ([Circuits](circuits.md),
"Volt drop"). With one voltage typed, the other is not known and never worked out from it.

### What a supply is protected at

**Protected at**, beside **Incoming supply**, is the rating of the breaker or fuse ahead of the panel, which is on no page:
`32 A`. Every wire and cable from the incoming supply, up to the first breaker or fuse drawn, is then sized for it in full
([Checks](checks/ratings.md#wire-or-cable-rated-below-its-protective-device)). It is blank until you type it, and blank says nothing.
Clear it to go back to that. A company can set it in its standard: **Incoming supply protected at** under **Wires**.

It counts for the potentials that follow the incoming supply, and for `L` and `L1`–`L3` while they have no supply. A potential with a
supply of its own has a **Protected at** of its own in its row; it goes when that supply does. One with a device under **Fed
by** is fed by that device, not by the incoming supply.

### The wire a potential takes

A potential says which wire is normally used for it: its **wire type**, its **colour** and its **smallest size**, and how its
lines are drawn. Each wire of the potential takes them.

- **Type, colour and size are each on their own.** One you set on a wire by hand stays; the others still come from the
  potential. Blank at both is blank: nothing is assumed.
- Properties and Wiring ▸ Wires say for each where it comes from: `Panel wire (from 24V)`, or `1 mm² (by hand)` for one of the
  wire's own.
- **To give one back to the potential:** in Properties, **Take its potential's** under the value; in Wiring ▸ Wires, open the cell
  (Enter, F2 or a double-click) and pick it at the top of the list. The same lists set another by hand. From the command line:
  `setprop` with `"value": null` for `size` and `colours`, and `wiretype` with `"value": null`.
- **A wire past a contact, a fuse or a breaker**, with no potential of its own, takes those of the potential that feeds it:
  `Panel wire (from L1, which feeds it)`. Fed by two potentials it takes none.
- Change the potential's and every wire of it follows, drawn and listed, but for what is set by hand. ECAD asks first and says how
  many: `24V: 40 wires on 6 pages change from 0.5 to 0.75 mm². 3 set by hand stay.` The wires past a contact, a fuse or a breaker are
  counted too. **Yes** changes them, in one step to undo; **No** leaves everything as it was. Where no wire would change it asks nothing.
- It asks when you pick a wire type, a colour, a size or a line, when you merge a potential into one with another wire, and when you delete a wire type a
  potential takes and pick another in its place. If the project is changed by an agent or another window while it asks, **Yes** does
  nothing and says so: make the change again.
- A command, also an agent's, asks nothing and answers with the same numbers, as `rewired`.
- Cable cores take none of it: a core has its cable's size and its own colour.

**Smallest size** in a potential's row is in mm² or AWG: `0.75`, `18 AWG`. It is the size a wire has unless you type another, and the
smallest it may have. ECAD never makes a wire thicker by itself: a load that needs more has a row in Checks. A smaller
size you type is kept, with a row in [Checks](checks/nets.md#wire-smaller-than-the-minimum-size-of-its-potential) that offers
the potential's. A size in AWG is not compared with one in mm².

A new project has a wire for each potential it starts with, all of the type **Panel wire**:

| Potential | Colour | Smallest size | Drawn |
| --- | --- | --- | --- |
| L, L1, L2, L3 | BN, BN, BK, GY | 2.5 | ink, 0.35 mm |
| N | BU | 2.5 | ink, 0.35 mm |
| PE | GN/YE | 2.5 | in its colour |
| 24V, 0V | BU | 0.5 | in its colour |

A potential you add has none until you say.

**To say which wire it takes:** Wiring ▸ Potentials, pick the potential, and in Properties open **Its wires**. The wire type, the
colour and the line are picked in the table's own cells too.

| | What you pick from |
| --- | --- |
| **Wire type** | The project's wire types, or none |
| **Colour** | The colours the wire type has in that size first, then the usual ones and **Other colour** ([Choosing a colour](#choosing-a-colour)) |
| **Smallest size** | The sizes of the wire type, or any you type |
| **Line pattern** | Continuous, dashed or dash-dot |
| **Line thickness** | From 0.13 to 2 mm, or any you type |
| **Line colour** | Black, the wire's own colour, or one colour |
| **Labels**, **Label place** | One per net, every wire or none; above the line or in it |

A part of the line left blank is as the wire type has it, and the row says so: `from Panel wire`, `from the project`, or `built-in`
where neither says one. The first item of each list makes it blank again.

### Test pulses

A safety relay or a safety output sends a pulse down each channel of a safety circuit, so that it sees when two channels
touch. A connection point (a relay's `S11`) and a PLC channel can each say one thing of it: that it **gives** a pulse, or
that it **expects** one. The pulse has a name (`T1`) and the device it comes from; with none named it is the point's own
device. `T1` of `-K3` and `T1` of `-K5` are two pulses. A safety potential can say its pulse too, for a circuit whose output is
not drawn.

**A safety potential's pulse** is picked in Wiring ▸ Potentials, in Properties under **Its wires**: none, one the project already has,
or one you type (`T1`, or `T1, -K3` with the device that sends it). Where an output drawn on the potential gives the pulse, that one is
shown as from the drawing, and nothing is stored.

**A point's pulse** is picked where its other settings are: select the device's symbol, open the point's row in **Symbol properties ▸
Connection points**, then **Test pulse**. A terminal's point and a connector's have none: they only pass a wire on.

**A PLC channel's pulse** is picked in the PLC workspace, in the channels' **Test pulse** column, for every channel picked at once. The
column is there from the start for a slot with a safety channel; for any other, tick it in **Columns**. A slot's Properties has
the same under **Test pulses**, with a row for each safety channel. The I/O list shows it in its **Test pulse** column.

Each opens one list: **None**, `gives T1`, `expects T1`, and what another device gives, `expects T1 of -K3`. `T1`, `T2` and every
name in the project are offered. **Custom** takes one you type the same way, `gives T3` or `expects T3 of -K5`; with no device it is the
point's or the slot's own. A name alone changes the name and keeps the rest of what is there.

Nobody guesses a pulse from a label. Where nothing is said, ECAD says nothing. Checks follows the pulses through the circuit: [two that
are joined](checks/wiring.md#two-test-pulses-joined) are a row, and so is [one at an input that expects
another](checks/wiring.md#test-pulse-at-the-wrong-input), [an input that expects one and is fed from plain
24 V](checks/wiring.md#safety-input-fed-with-no-test-pulse), and [a pulse at a PLC input stated to be a standard
one](checks/wiring.md#test-pulse-at-a-standard-input).

### Leaving a potential out

Clear a potential's **Check** and Checks says nothing about its supply, its volt drops or its short circuits. It is on
unless you clear it, and the table shows which are cleared. A row about two potentials goes when either is left out; two
others joined through it are still reported. Its volt drops are still worked out and shown. A release names the potentials
left out, beside the checks that are off ([Checks](checks.md)).

**Properties** has the same values for the row picked, and you can type and pick them there too.

**Wiring ▸ Potentials** shows the table as **Potentials**: Potential (its name), Description, Prefix, Numbered (a toggle), Supply, Supply from (`none`, `Incoming supply` or `Own`), Protected at, Check (a tick), Current drawn, Wire type, Colour, Smallest size, Line pattern, Name at open ends (a toggle), Kind (picked from the list above or
`none`, which is not known: Up and Down step through them, Enter sets one) and Fed by (a tag). Each cell writes at once, one undo step each: select
a cell and type (or Enter, F2 or a double-click first), then Enter. A refusal shows under the cell. Editing a name renames the
potential (below); a name already in the table asks `24V is a potential already. Merge 24VDC into it?` with
**Merge** and **Cancel**, and says that arrows of the two names become one net. The ribbon's **Add potential** adds a row
at once, its name ready to type. Enter names it and fills in what the name says: the kind, the supply and the prefix (`48V-`). A line over the
table tells you what was filled in; change what does not fit. A name that says nothing leaves the kind blank. Esc leaves the row as `New`. **Remove** drops the selected row and leaves nothing selected. When the
project cannot be changed here (a release, or writes off), the table is read only and the ribbon's Add
potential and Remove say why. A Checks row about a potential's supply offers **Open
potentials**, which opens this table.

**Neutral and earth bond**, above the table, is the one connection point where the project joins neutral to earth ([Neutral joined to
earth](checks/nets.md#neutral-joined-to-earth)). It is marked from its row in Checks; **Clear** takes the mark away.

A row that wires, or lines with a free end, carry cannot be deleted: `L1 is on 38 wires. Rename it into another
potential, or set those wires first.`

**Renaming a potential** is one undo step. Wires and lines
name a row by its id, so they read the new name. A wire number that starts with the old name follows it: `24V-07`
becomes `24VDC-07`, or the next free number where that one is taken. A number typed by hand stays as typed. The command
line says how many wires have a new number, as real ones may carry the old mark. Reference arrows named after the
potential take the new name in the same step, on every page; an arrow with another name (a signal) keeps it. When
arrows of another net have the new name already, the rename is refused, as it would join the two nets: rename those
arrows first. Renaming to a name already in the table merges the two when you say so: the
existing row stays, and the wires, lines with a free end and arrows of the other move to it (the reply says how
many wires and arrows). A wire type, colour or smallest size it has none of comes with them. Arrows of the two names are one net from then on; the command line says so. The merge is refused when those
nets carry different potentials or have different wire numbers fixed by hand. A potential typed that the table has no row for gets its row in
the same step.

## Wire numbers

A wire number is the mark a technician puts on a real wire; the net carries it. Numbers come from a **numbering run**,
which you start, or from a number you type (fixed). A new project does not number wires as they are drawn: turn
**Number wires as they are drawn** on (below) to have every new wire numbered at once, as the demo project does.

**Number wires** (Draw ▸ Home, and Wiring ▸ Wires ▸ Number) numbers the wires you picked that have no number,
or with none picked every wire of the project that has none. The bottom bar says what it did: `Numbered 14 wires. 3 fixed
numbers kept.` The rest is in Draw ▸ Number, and in the list a right-click on the button opens:

- **This page only**: the wires on the page shown that have no number. A net that goes on to another page is numbered there too.
- **Renumber all**: every automatic number again, in order. It opens the Renumber dialog with its preview first, as it
  changes numbers already on drawings.
- **Edit number**: pick a wire and type its number, which becomes fixed. It is for every wire that shows one number with it: the
  whole net, or that wire alone where each wire has a number of its own. A number can also be typed in
  [Wiring ▸ Wires](#change-wires-in-the-table).
- **Fix number**, **Free number**: on the wires picked. A fixed number stays as it is through a renumber; a freed one keeps
  its number until the next.
- **Take numbers off**: of the wires picked, this page or the whole project. It says how many are automatic and how many
  fixed, and takes the fixed ones only when you choose **Fixed ones too**. While the project numbers wires as they are drawn
  it is refused, as they would be numbered again at once.

In Wiring ▸ Wires the wires picked are the rows picked, and **Renumber** opens the dialog on them.

In the Renumber dialog with **Wires**, **Which** ▸ **Unnumbered** numbers only the wires
with none, **All** renumbers every automatic number, and **Clear fixed numbers too** takes the typed ones off as well. Its **Order** row
says the order the run takes (`potential · page · down each column`, or `… along each row`).

A run goes potential by potential (in the Potentials table's order, wires with none last), then page by page in book
order, then down each column of the page's frame grid and top to bottom (or along each row, left to right:
**Numbering order**). Each potential keeps its own sequence and prefix, and the number's form follows the settings
below. One run is one undo step.

**Cable cores** carry no wire number unless **Number cable cores** is on: a core is named by its cable and core
(see [Cables](cables.md)). Off, a core shows no number on its line, on a label or in a list, and a numbering run passes it over. A number
typed on it stays stored (a message can still name the core by it) and is back when the setting is on again. A net that runs on through a core is numbered for its other wires.

Every wire shows a label made the same way everywhere: its net's number (never left out; `?` until it has
one) (hovering a wire with no number says `Unnumbered` while numbering as you draw is off), its potential, its cross-section and colour. The number, the cross-section and the colour stand apart by nearly a figure's width, on screen, in the PDF and in print, so that `24V-01` and `0.5` are never read as one number. With numbering as you draw off, a wire with no number shows only
its cross-section and colour (no `?`), and a core with no number shows no label. The potential is left out when the number already comes from its sequence or begins with its name: a wire numbered in 24V's sequence reads `24V-04 0.5 BU`, a fixed `24V-00` reads `24V-00 0.5 BU`, a fixed `11` on 24V reads `11 24V 0.5 BU`. Setting a
potential on a wire with an automatic number numbers it in that potential's sequence and says so (`Wire 02 is now
24V-01: …`), in the command line and under Properties' Potential field; vertical labels read bottom to top. A label sits where the program puts it until you move it: drag it, or select it and press **M**, or use **Scoot** on its wheel. It follows the pointer along the straight of the wire it is on, shown where it will go, until you let go or click; it stops short of the corners, and **Esc** leaves it. **Reset**, beside **Scoot** or in the prompt, gives it back to the program. It keeps that distance along the line while the line is drawn again. If the wire is shortened so the place is no longer on it, the label goes back to the automatic place. Colours are IEC 60757 codes (`BN`, `BU`,
`BK`, `GY`, `GNYE`). Numbers are stored on the wires once issued, so adding a wire never
renumbers another net.

**Where a number stands.** The program puts a number at the middle of its wire's longest straight, and never on a symbol, a
reference arrow, another text or the outline of a location box while the wire has a free place: it goes to the other side of the wire, further along it, or to
another straight of the same line. It starts at least 2.5 mm from the end of a reference arrow's texts, which stand in the same line. When a number put inline has no room, the number beside it moves along its own wire.
Where no place is free it takes the one that covers least, texts first. A number you moved by hand stays where you put
it, whatever is there.
Of two places as good as each other it takes the one further left on the page, then the higher: a connector across a wire cuts it in two
halves, and the number is on the left or the upper one. The same drawing has its numbers, and the labels of its terminals, in the same
places every time it is drawn.

**Numbers in a row.** **Align** slides wire numbers along their wires until they are level with one you click
([Line tags up](styles.md#line-tags-up)).

**The number at more than one place.** On a long wire, or one that turns away, click **Copy number**
(Draw ▸ Number) and click the wire wherever the number helps: it is shown there too, and stays where it was.
Enter ends it. On the wire's wheel, **Copy number** beside **Edit number** puts the copy where you right-clicked. A copy is
drawn in blue, so the number itself is told from its copies: Settings ▸ Wires and cables ▸ **Colour of a repeated
number**, under **More** (`wiring.label_copy_colour`) takes another colour code, `#rrggbb`, or `none` to draw it as the number is. A wire you place a number on
shows it whichever wire of its net the program picked. Drag each one along the wire as above; to take one away, click
**Reset**, beside **Scoot** on its wheel. On the number's own wheel **Copy number** is beside **Inline** or **Above**, and asks where. A place the number can't be shown at is refused with the reason (wire
labels hidden, a wire type with no label, a wire with no number, a busbar), and nothing is changed.

- **Type a number:** right-click the wire or its number, **Edit number**, type
  `24V-50`, Enter. Every wire of the net shows it, fixed. Renumbering never changes a fixed number.
- **Fix or free a number:** beside **Edit number** on the same wheel, whichever the number is not. The number stays as it is.
- **A number another net has** asks `24V-50 is used by another net. Swap, use another or merge?`:
  Enter takes the next free number, **S** swaps the two numbers, **M** joins the nets with a pair
  of reference arrows when that is electrically sensible, and says why not otherwise.
- **Renumber wires:** the runs above, or the Renumber dialog with **Wires** for a folder, pages or a potential
  ([Devices](devices.md#numbering-and-renumbering)); fixed numbers stay.
- **Size** (the cross-section, in mm²) and **Colour** are set per wire in Device properties; empty returns to the potential's
  default, shown faint. The colour is typed, or picked at the arrow in its box ([Choosing a colour](#choosing-a-colour)).
- **Length** (the run's, in metres) is typed in the wire's Rating section, and is used for its [volt drop](circuits.md#volt-drop).

![The same wire label above the wire, and inline](../images/guides/wires-number.png)

**Label form.** A label is drawn **above** the wire, all of it in one run (the default), or **inline**: the wire breaks and
the number stands in the gap, about 1 mm clear at each end, with the cross-section and colour in smaller text just below it
(right of an upward-reading wire), the size towards its start and the colour towards its end. A wire of two colours has the gap in
both, on screen, in print, in a PDF and in a DXF. Only the drawing has the gap:
the wire is still one wire. Where there is no room for the gap on any straight of the wire, the number is written beside the wire. Settings ▸ Wires and cables ▸ **Label stands** sets the project's; a wire type may set its own, which wins over
the project's. **Box round an inline number**, beside it, draws a box round every inline number of the project, at least 10 mm
long. It is off by default, because a box in a wire reads as a resistor or a fuse.

One wire can differ from both: right-click it and click **Inline** on the left of the wheel, or **Above** where its number is
inline now. The number's own wheel has it at the top right. With several wires picked, one click changes them all, in one step
of undo; **Above / Inline** in Draw ▸ Number does the same. **As the setting**, beside the slot,
lets the wire follow its type and the project again. Where a wire's number is shown on another wire of its net, that number
changes.

**What a label shows.** The number is always there; the rest is the project's choice: Settings ▸ Wires and cables ▸ **Label on the page**:
**Potential on the wire label** (`wiring.label_potential`), **Size on the wire label** (`wiring.label_size`) and
**Colour on the wire label** (`wiring.label_colour`), each on until you turn it off. A wire with no number whose size and
colour are off shows no label. The Wires table and the lists show them all the same. What a cable's tag shows is under [Cables](cables.md#screen-pairs-and-length).

**Wire colours on the page.** A wire with a colour is drawn in it. A wire of two colours (`GN/YE`) is drawn in the first with
dashes of the second; one of three (`WH/BU/RD`) in the first with a dash of the second and one of the third by turns. Prints
are black by default, with the colour in the label; Publish can print in colour, with all three in the PDF and on paper
([Publish](publish.md)).

## Choosing a colour

The colour of a wire, of a wire type and of a cable core is chosen in one and the same picker:

- **The usual colours**, a click each: a small picture of the wire, with its name. Black, brown, grey, blue, red, orange, white
  and violet, and green/yellow. In a potential, the colours its wire type has in that size stand above them.
- **Other colour** makes a mix of up to three, in order: click the **First colour**, then the **Second colour** and the **Third colour** if it has
  them. **none** beside one takes it out again, and the one after it. The picture shows what they make, and **Use it** takes it.
- **A code or a name typed** in the field at the top, such as `GN/YE`, `WH/BU/RD` or `red`, and Enter.

The first choice, where there is one, leaves the colour to where it comes from: the potential, or the cable type.

It opens in the **Colour** box of the cards of **Wire** and **Multi-wire** (at the arrow; the box takes a typed code as well), in a wire's
Properties and its cell in **Wiring ▸ Wires**, in a potential, on the [card of a cable](cables.md#make-a-cable-with-a-slash) and in the **Cores** table for one
core, and for a cable type in **Settings ▸ Wires and cables ▸ Cable types**. A wire type's **Line colour** has it too, for one colour.

## Busbars

A **busbar** is a bought bar (a comb busbar over a row of breakers, an N or PE bar) that joins device
terminals as **one conductor**. Nobody cuts a wire for it: it is ordered as one part and fitted.

- **What it is:** a device of type *busbar*, with a tag (`-WB1`; the prefix `WB` is a tag setting like the
  others), a pole count (1 to 4), a rated current and its part, as any device has.
- **What goes in it:** the drawn runs it stands for. Each run is a line between terminals whose wire is
  linked to the busbar; the terminals it joins are one net, as wires make them.
- **What doesn't:** wire values. A busbar run has no wire number, size, colours or cut length, is not in the
  wire list as a wire to cut and gets no wire label. The bar has no symbol of its own (a comb).
- **How it is drawn:** heavy and dashed (**Busbar line weight** in Settings), on screen and printed. A line that a run shares with a
  wire, as past a T, is drawn so along its whole length; its colour and number stay those of the wire.
- **Where it lies:** a comb busbar lies across devices on a rail of the panel, where its length is worked out ([Comb busbars](panel-layout.md#comb-busbars)).

## Wire settings

**Settings ▸ Wires and cables** holds the project's wire settings (a wire's own, its number, potential, size and
colour, are in Properties: the bottom slot of the wire's wheel, **Properties**, opens them):

| Setting | Choices |
| --- | --- |
| **Wire colours** | `BN BU GN/YE`, `BRN BLU GRN/YEL` or `Brown Blue Green/Yellow` |
| **Which wires get a label** | **One per net per page** (default) or **Every wire** |
| **Shortest wire with a label** | with Every wire: wires shorter than this get no label |
| **Number wires** | **One per net** (every wire shows the net's number) or **One per wire** (each its own, in the net's wire order; the first keeps the net's number) |
| **Number wires as they are drawn** | off (default): only a numbering run or a typed number numbers a wire; on: every new net is numbered as it is drawn |
| **A core has a wire number** | off (default) or on |
| **Numbers run** | **columns** (default: down each column, then the next to the right) or **rows** (along each row, then the next down) |

The height of a wire label, 1.5 mm unless changed, stands with the other texts in **Settings ▸ Text and tags ▸ Texts**.

Switching wire numbers renumbers every net in the same undo step; fixed numbers stay.

### The customer's own number

**Your own wire number** (Settings ▸ Wires and cables, `wiring.number_pattern`) is text with fields in it, used instead of
the scheme:

| Field | Is |
| --- | --- |
| `{potential}` | the potential's name; a net with none leaves it out, with the mark after it where nothing stands before |
| `{page}`, `{column}` | where the net starts: the page's number and the frame's column |
| `{n}` | the count, from 1 for each different text before it; it ends the pattern, after a mark that is no digit |

`{potential}.{page}-{n}` numbers the third net of 24V on page 105 `24V.105-03`. Numbers there already stay until the next
numbering run, and numbers a person typed or fixed never change. Choosing a scheme clears it.

### Wire labels at a PLC slot

The labels of the wires on a PLC slot stand in one row, each starting 5 mm from the slot, however long the wires are. Turn it off
in Settings ▸ Wires and cables ▸ **Labels in one row at a PLC slot** (`wiring.label_row`, on by default) and each
stands in the middle of its wire, as on any other line.

- A label you moved, or lined up with **Align**, stays where you put it.
- A wire that leaves the slot sideways, or by a bent line shorter than its label, has its label in the middle of the wire. Where
  it is the length that is missing, Checks says [No room for a wire's number at a PLC slot](checks/plc.md#no-room-for-a-wires-number-at-a-plc-slot).
- Where a net shows one number for several lines, the line on the slot has it.

### Point to point

**Destination at each wire end** (Settings ▸ Wires and cables, `wiring.label_ends`, off by default) shows at each end of a wire
where the other end goes: `-X1:3` beside `-K1:A1`, and `-K1:A1` beside `-X1:3`. It is read from the drawing each time, so it
follows a changed tag or terminal; nothing is stored, and the wire keeps its number beside it. A wire that goes on through a
reference names the device on the other page; an arrow with nothing at its other end is named itself, `→24V`. An end at a T and a busbar
show none, nor does a straight wire too short for both, whose ends are beside each other on the page. It stays at the end
of its wire.

## Import a wire list

A wire list fills in the wires that are drawn: **Import** on the ribbon of **Wiring ▸ Wires**. It is looked at first and imported in one step to undo, as a
[device list](devices.md#import-a-device-list) is.

What a list can have: Wire number, From, To, Type, Size, Colour and Length.

- **Which wire:** the one drawn between its **From** and **To** (`-K1:A1`, either way round), or, where the list has not both,
  the one with its number. A wire runs between two connection points, so a row with no such wire makes none: it is **Not
  read**, and says to draw it.
- **A number** beside a From and To is given to that wire's net, fixed as if typed. A number another net has is said and left.
- **Type** is a wire type of the project by its name. A blank cell changes nothing.

## The Wire types table

**Wiring ▸ Wire types** has the project's [wire types](styles.md#wire-types) at the top. Pick one, and its sizes are under it. The size
holds every figure; the colour is for the wireman, and no calculation reads it.

- **A type:** **Add type** asks for its name, **Copy** starts from the one picked, sizes and all. Its cells are typed in the table; how its
  wires are drawn, their labels, its reel lengths and what comes from the standard are in **Properties** beside it. **Delete** takes it out
  at once when no wire is of it, and otherwise asks which type takes its place. **Panel wire** is built in and stays.
- **A size:** **+ Size…** offers those the type has not yet, of the **ISO** series (0.5 to 50 mm²) or the **US** series (22 to 3/0 AWG),
  and any other can be typed: `1.25`, `18 AWG`. The switch beside it says which of the two is shown. **Remove size** takes out the one
  picked, and its figures with it.
- **Its figures:** outside diameter, weight, copper, amps and resistance at 20 °C. One that is not known stays blank: what needs it says
  so, and nothing is guessed. What the amps are for (all the time or a short time, and the temperature) is the type's.
- **Its colours:** a click on a colour ticks it, or takes the tick off. The nine usual ones are there; **Other colour** has the rest, and
  mixes of up to three.
- **Its part number:** with `*` where the colour's code stands, one number is typed for every colour: `W-1-*` is `W-1-BK` for black and
  `W-1-GN/YE` for green/yellow. Where the manufacturer's numbers follow no such rule, each colour has its own in the table under the sizes, with
  the supplier's.
- **Datasheet** on the ribbon opens the page of the size picked, else the type's.
- **Wires** counts the wires of the project that are of the type, and of the size.

Each cell is one step to undo. **Export** copies the sizes shown, or saves them as Excel; **Columns** chooses which are listed.

## Bring in a manufacturer's table

The sizes of a [wire type](styles.md#wire-types) come in from a table as CSV or Excel: **Import table** on the ribbon of **Wiring ▸ Wire
types**. **Wire type** says which type the table is of; a table with a **Type** column says it row by row, and a type the project has
not is made. It is looked at first and imported in one step to undo, as a [device list](devices.md#import-a-device-list) is.

What a table can have: Type, Size, Colour, Manufacturer Part No, Supplier Part No, Outside diameter, Weight, Copper, Amps, Resistance and
Datasheet.

- **One row a size,** or one row for each colour of a size with its part number. Several colours in one cell stand with a comma
  between them; a part number then needs a row for each colour.
- **Units** are read from the heading, `Weight (lb/1000 ft)` or `Weight kg/km`, else from the cell. With neither, a diameter is in mm, a
  weight in kg/km and a resistance in Ω/km. A unit ECAD does not know is said, and its figure left out.
- **A size** is in mm² or a gauge: `18 AWG`, or a bare `18` under a heading of AWG.
- Two rows that give one size two figures: the first stands, and the second says so. A blank cell changes nothing.
- What the amps are for (the temperature and the way it is installed) is the wire type's, and is typed there.

## Checks about wires

Among the rows Checks lists ([Checks](checks.md)): **Open end**, **Loose wire**, **Looks connected**
(with **Join**), **End drawn away from its connection point**, **Net with a single connection
point**, **Connection point not connected**, **Net joins two potentials**, **Two nets share a
number**, **Reference without partner**, **Reference name not a potential** and **Unnumbered
nets**.

## Limits

- A label sits on its wire's longest segment, clear of other labels, wires, the symbols' tags, labels and
  references, and cable slashes with their core numbers. Where no place is clear (a short segment between busy
  symbols) it takes the place that covers the least.
- No built-in symbol accepts more than two wires on a point yet.

## The Wires table

**Wiring ▸ Wires** lists every wire. Wires are drawn on pages, so nothing is added or deleted here.

- **Grouping** (beside **Search**): **Potential**, **Page**, **Cable** or **None**. A group's line reads
  `24V · 9` (its name and how many wires); its arrow folds it. The wires with none come last.
- **Search** looks in all the wire list's columns, shown or not (a cable's name finds its cores), and in Rating and Checks. The
  count then reads `15 of 37 wires`.
- **Columns**: Wire number, Potential, From, To, Colour (its bar, then its code), Size and
  Wire type (each with [where it comes from](#the-wire-a-potential-takes)), Rating (what the wire may carry, when it has been rated), Ferrules (the ferrule of its size in its
  [wire type](styles.md#wire-types), by its part number, blank when there is none and `- - -` for a cable's core), Length (in metres; blank when
  not known),
  [Checks](workspace.md#the-checks-column) (what its rating found too) and Page. A provisional number is marked in its own cell.
- **Ribbon**: **Columns**; **Export** (the rows shown, as CSV or Excel) and **Add to project** (the wire list as a page
  of the book, with the search, sort, group and columns you keep; **Update page** once there is one: see
  [From a list to its page](reports.md#from-a-list-to-its-page)); **Its page** goes to where the picked wire is drawn. **Delete**
  deletes the picked wire when it is drawn as one line between its two points; a line joined to it is left with a free
  end. **Number wires** numbers the wires that have no number. **Renumber**
  opens the Renumber dialog on the picked rows' wires (Ctrl-click or Shift-click for several), or on every wire with no
  row picked: see [Wire numbers](#wire-numbers). A number fixed by hand is kept, and the preview marks it `F`.
- **Properties** of the picked wire: Identity (its number and potential), Made as (its wire type, colour and size), Rating when
  it has one, Ends, and your own [user fields](properties.md#user-fields) for a wire once they have a name. Each of those has a
  column to tick too.

### Change wires in the table

Number, Potential, Colour, Size, Wire type and Length are set in the wire's row: double-click the cell, or press Enter or F2 on it.

- **For several wires at once**, pick their rows (Ctrl-click or Shift-click), then click the cell in one of them. What you pick or
  type is for all of them, in one step to undo.
- **Wire type, colour and size** you set are the wire's own, and the cell says `(by hand)`. **Take its potential's**, at the top of
  the list, gives them back.
- **Potential** is the whole net's. When wires you did not pick change with it, ECAD asks first and names them: `2 more wires on 1
  page change potential too, since they are of the same net: …`. **Yes** changes them; **No** leaves everything as it was. What is
  set by hand on a wire stays. A page's Properties and **Set potential** on a wire's
  wheel ask the same; the `potential` command changes them at once and answers which they were (`follow`).
- **Number** is for every wire that shows one number with it, and the line over the list says how many: `24V-02 is on 3 wires`. The number of another
  net is refused, so no number is there twice, and so is one number for wires that have a number each. Empty the cell to let
  the number go: it stays until the next [numbering run](#wire-numbers).
- **A core of a cable** has its type, colour and size from the cable: its cells say `Core 1 of -W1` and `BK (-W1)`, and
  the arrow opens Wiring ▸ Cables on that cable. With cores among the rows picked, the other wires change and the cores stay.
- **Properties** beside the table takes the same for the one wire it names.

## Command window

For a script or an agent, or typed in the [command window](drawing.md#the-command-window).

- **Draw a wire:** `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`; an end exactly on a connection point attaches to it. A
  point given twice in a row counts once, and points all in one place are refused.
- `showwireorder`.
- `net {"wire": …}` reads the order (`runs`), and `wireorder` changes it: `{"connection_point": …, "after": …}` (null: first),
  `{"line": …, "end": "B"}` turns the T there, `{"wire": …, "automatic": true}`.
- `setdefault {"key": "wiring.tee_form", "value": "angle"}` (`dot`).
- `pointwires {"device": "-X01", "point": "PE", "wires": 6}` says how many wires a point takes, and
  `pointnotused {"device": "-K01", "point": "14"}` marks one that stays empty (`"not_used": false` takes the mark off).

- **Several wires at once:** `multiwire {"points":[[30,250],[230,250]],"kind":"DC","conductors":["+","0","-"]}`. `kind` is `3P` (L1, L2, L3
  and PE unless `conductors` says otherwise), `1P` (L1, N and PE), `DC` (+ and 0) or `control` with `wires`. Where several potentials
  fit, the call is refused with their names: give `potentials`, one for each wire (null: none). `add_potentials`
  (`[{"name":"-15V","kind":"dc_minus"}]`) adds them in the same step. `wire_type`, `colour` and `size` are by hand; `spacing` and `turn`
  (`lanes` or `first_stays`) say the rest. `wire` takes `potential`, `wire_type`, `colour` and `size`.

- **Which points are + and -:** `setprop {"device": "-K01", "key": "has_polarity", "value": "yes"}` (`no`, or `as_symbol` to go
  back).

- **How a new wire runs:** `connectpoints` with `via` points sets the run itself.
  `place {"symbol": "continuation", "at": [x, y], "tip": true}` puts an arrow's tip, not its tail, at `at`: place it where the
  wire starts and draw the wire from there.
- `place {"symbol": "continuation"}` draws the project's arrow; `continuation_open`, `continuation_filled`, `continuation_hexagon` or a project symbol's
  key override it. `setprop {"aids": ["<aid>"], "key": "symbol", "value": "continuation_filled"}` switches a placed one.
- `textplace {"representation":"<arrow>","kind":"tag","anchor":"e"}` places an arrow's reference text, with `at`, `rotation`,
  `shown` and `reset` as for a tag.

- **Scoot:** `scoot {"representations": ["<id>"], "by": 10}`: to the right or up, or below 0 to the left or down. A wire's
  number: `textplace` with `at` (below, "Wire numbers").

- **Tidy wires:** `tidywires {"routes": ["<id>", "<id>"]}`, the wires' lines on the active page.

- **Join, connect and disconnect:** `joinwires {"at":[50,0]}`.

- **Nets and potentials:** `potential {"wire":"<id>","value":"24V"}` sets the whole net; `"wires": ["<id>", "<id>"]` sets the net of
  each in one step. The answer's `follow` says which wires you did not name changed with them.
- **Several wires in one step:** `setprop {"wires": ["<id>", "<id>"], "key": "colours", "value": "BU"}` (`size`, `length`, `user.1`; null gives
  back), and `wiretype {"wires": ["<id>", "<id>"], "value": "Panel wire"}`.
- `potential {"line":"<id>","value":"24V"}`.

- **Draw a potential as a line:** `potentialline {"potential": "24V", "from": [50, 260], "to": [250, 260]}`.

- **The potentials table:** `renamepotential {"from": "24V", "to": "24VDC"}` renames a row; `"merge": true` lets it take the
  name of another.

- **Leaving a potential out:** `setdefault {"key":"wiring.incoming_supply","value":"480/277 V 3~ 60 Hz"}` picks the incoming
  supply (`"none"` for not chosen, `"level":"standard"` for the company's), and `wiring.incoming_protected_at` with `"32 A"`
  what it is protected at.
  `wiresettings {}` shows it, the usual ones and which rows follow it. `wiresettings {"potentials": [...]}` writes the whole
  table; each row is
  `{"name", "prefix", "numbered"?, "supply"?, "follows_incoming"?, "checked"?, "name_at_ends"?, "kind"?, "fed_by"?, "protected_at"?, "wire_type"?, "colour"?, "smallest_size"?, "look"?, "test_pulse"?, "description"?}`
  (`fed_by` is a tag such as `-G01`). `"follows_incoming": true` takes the incoming supply, with `supply` left out;
  `"checked": false` leaves the potential out of the checks. `kind` is `phase`, `neutral`, `dc_plus`, `dc_minus`, `dc_0v`, `earth`, `pen`,
  `control`, `signal`, `safety` or `custom`. `look` is `{"line_colour"?, "line_type"?, "line_weight"?, "label_rule"?, "label_form"?}`, and
  `test_pulse` is `{"name": "T1", "from"?: "-K3"}`, on a safety potential only.
- **Test pulses:** `testpulse {"device":"-K3","point":"S11","use":"gives","name":"T1"}`,
  `testpulse {"device":"-N01S02","channel":3,"use":"expects","name":"T1","from":"-K3"}` (`"channels":[3,4]` for several); without `use` it takes what was said off.

- **Wire numbers:** `textplace {"wire":"<id>","kind":"wire_label","at":[x,y],"another":true}`; `"place":1` names the first copy
  (0 is the number itself, then its copies in the order they were made), to move it with `at` or take it away with
  `"reset":true`.
- `wirenumber {"number":"24V-04","value":"24V-10"}`, `renumberwires {"scope":"unnumbered"}` (the default),
  `renumberwires {"scope":"all"}`, `renumberwires {"scope":"all","clear_fixed":true}`; `"wires":["<id>"]` or `"page":"<id>"`
  numbers only those, and `"take_off":true` takes numbers off (with `"clear_fixed":true` the fixed ones too);
  `fixwirenumbers {"wires":["<id>"],"fixed":true}` (`false` frees them), `nets {"number":"24V-04"}` (read only),
  `setprop {"wire":"<id>","key":"colours","value":"Violet stripe"}`, `setprop {"wire":"<id>","key":"length","value":"12.5"}`
  (its run length in metres). `setprop` refuses `wire_number` and `potential` on a wire: use `wirenumber` and `potential`, which
  change the net.
- `setdefault {"key": "wiring.label_box", "value": "yes"}`.
- `wirelabelform {"wires":["<id>"],"form":"inline"}` (`above`, or `setting`), and for the project
  `setdefault {"key": "wiring.label_form", "value": "inline"}`.
- `setdefault {"key": "wiring.label_colour", "value": "no"}`.
- `textplace {"wire":"<id>","kind":"wire_label","at":[x,y]}` places a wire's label (`route` names the line instead,
  `representation` its drawing; a wire drawn as several lines is refused until you name one), and `"reset":true` gives the place
  back to the program.

- **Busbars:** `busbar {"wires": [id, …]}` makes the wires of those runs a new busbar (the next `-WB` tag, or `"tag"`);
  `"device": id` joins them to an existing busbar; `"device": null` turns them back into wires.

- **Wire labels at a PLC slot:** `setdefault {"key": "wiring.label_row", "value": "no"}`.

- **Point to point:** `wiresettings` with `scheme` (`potential`: `24V-07`; `page`: `24V-105.03`; `page-column`: one sequence per
  page and column), `digits`, `colour_style` (`code2`, `code3`, `name`), `label_height`, `label_rule` (`net`, `each`),
  `label_min_length` and `number_by` (`net`, `conductor`). The three numbering switches are project settings:
  `setdefault {"key":"wiring.number_auto","value":"yes"}`, `wiring.number_cores` (`yes`, `no`) and `wiring.number_order`
  (`columns`, `rows`).

- **A size of a wire type:** `wiresize {"wire_type": "Panel A", "size": "1.5", "amps": 15, "colours": [{"colour": "BK"}]}`.
- **Bring in a table of wire:** `importlist {"path": "C:/lists/sizes.csv", "kind": "wire_types", "wire_type": "Panel A", "dry_run": true}`.
- **Import a wire list:** `importlist {"path": "C:/lists/wires.csv", "kind": "wires", "dry_run": true}`.
