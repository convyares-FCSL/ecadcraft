# Checks: wires, nets and numbers

What each check on lines, wires, nets and wire numbers means, in the order of the
[list](../checks.md#wires-nets-and-numbers). How nets and potentials work is in [Wires](../wires.md). Every number in
the examples is made up.

A potential whose **Check** is cleared in **Wiring ▸ Potentials** is read as if it were not there: a row about two
potentials goes when either is left out.

## Net joins two potentials

**What it means.** Two supplies, or a supply and its return, are one conductor: a short circuit when it is switched on.

**The rule.** What a potential is comes from its **Kind** and **Supply** in the potentials table, never from its name;
one with a supply and no kind counts as a line. What joins the two decides what is said:

| Joined | By a jumper bar, a wire bridge or a terminal that joins its levels | By wires alone |
| --- | --- | --- |
| A line and a return or an earth (24V and 0V, L1 and PE) | This row | This row |
| Two lines (L1 and L3, 24V and 230V) | This row | This row |
| Two lines that may be one supply | [Potentials joined that may be one supply](#potentials-joined-that-may-be-one-supply) | The same |
| A potential with no kind and no supply | The same warning | [Mixed potentials in one net](#mixed-potentials-in-one-net) |
| A neutral and an earth (N and PE) | [Neutral joined to earth](#neutral-joined-to-earth) | The same |
| Two returns, or a DC return and an earth (0V and PE) | Mixed potentials in one net | The same |
| One potential, or a potential and a net with none | None | None |

On a terminal strip there is one row for each bar (bars that meet count as one), for each bridge and for each terminal
that joins its own levels, at the terminal. A joint made by wires has one row, and **Go to** shows a wire of the
potential that does not belong there.

Arrows join too. Two lines, or a line and a return, joined by an arrow's name are said as they are by a wire. Where one of
them has no kind and no supply, this row says it.

**Exceptions.** A bar straight across a fuse, a breaker or a contact is said once, as [Contact with both sides on one
net](wiring.md#contact-with-both-sides-on-one-net).

**What it leaves out.** A net whose wires name no potential: nothing says what it is. Two supplies joined inside a
device ECAD does not know the inside of.

**Fine.** A bar over terminals 1 to 3, all on L1. **Not fine.** The same bar with 3 on L3: `-X1: a jumper bar joins 1
(L1) to 3 (L3): a short circuit`. A line from L1 to L3: `L1, L3 are joined by a wire: a short circuit`.

**To put it right.** Shorten or remove the bar, or delete the line that joins the two. When both are one supply, give
the wires one potential.

**Settings.** **Kind**, **Supply** and **Check** of each potential, in **Wiring ▸ Potentials**. Nothing is refused: the
bar is placed and the row says so.

## Potentials joined that may be one supply

**What it means.** Two potentials are joined, and the drawing gives a reason why that may be right. Look at it once.

**The rule.** A bar, a bridge, a terminal's joined levels, a wire or an arrow's name joins two lines, and one of these
holds:

- both are DC of one voltage in the potentials table (15 V and -15 V are two): two supplies in parallel, or two parts of one;
- both come from one line through fuses, breakers, contacts, terminals or plugs: the joint goes round the fuse;
- each is behind a relay or a contactor of its own, as on the motor side of a reversing starter: a short circuit only if
  both close together.

On a terminal strip, a potential with no kind and no supply joined to any other has this row too: ECAD can't tell.

**What it leaves out.** Whether two contactors lock each other out. Which of two supplies in parallel feeds what. Two DC
lines of one voltage are [an error](#net-joins-two-potentials) until both have their supply typed.

**Fine.** 24V-1 and 24V-2, each `24 V DC` in the table, on two strips. **Not fine.** A bar joins them on -X1
and nobody has looked at it: `-X1: a jumper bar joins 1 (24V-1) to 2 (24V-2): check that it is meant`.

**To put it right.** Remove the bar when it is a mistake. When it is meant, use one potential for both, or ignore the
row with the reason.

**Settings.** **Kind** and **Supply** of each potential, in **Wiring ▸ Potentials**.

## Neutral joined to earth

**What it means.** The neutral and the protective earth are one conductor at this place. That belongs at one place of an installation.
Anywhere else part of the load current goes back through the earth: a residual-current device trips or no longer protects, and metal
parts carry current.

**The rule.** A potential of the kind **neutral** and one of the kind **earth** are joined by a jumper bar, a wire bridge, a terminal that
joins its levels, a wire or an arrow's name. One row for each bar, bridge or terminal of a strip, and one for each net where wires or
arrows join them.

**Exceptions.** The place marked as the project's **neutral and earth bond** has no row. There is one: every other place where the two are
joined is said to be a second one. A place is marked at a connection point, and stands for what joins neutral and earth there.

**What it leaves out.** A 0V joined to earth: that is a **return**, and [a note](#mixed-potentials-in-one-net). A bond outside the drawing, in
the supply or a transformer. A project that marks no bond has no row for that: it may be somewhere else.

**Fine.** The incoming strip -X1 joins terminal 4 (N) to 5 (PE) with a bar, and that is the bond. **Not fine.** A second bar in another
enclosure: `-X7: a jumper bar joins 1 (N) to 2 (PE): neutral joined to earth, a second time (the bond is at -X1:4)`.

**To put it right.** Take the bar or the wire away. When it is the one place where the two belong together, press **This is the bond** on
the row. Marking another place moves the mark.

**Settings.** **Kind** of each potential, and **Neutral and earth bond**, which shows the place and clears it, in **Wiring ▸ Potentials**.

## Two nets share a number

**What it means.** Two wires that are not joined have one number, so a technician who finds it can be at the wrong one.

**The rule.** Two or more nets have the same wire number. Each has a row.

**Exceptions.** The shared number of a potential whose **Numbered** is off, such as `PE`: every net of it has that
number on purpose.

**What it leaves out.** Numbers that differ only on paper, such as `24V-1` and `24V-01`: they are two numbers. With a
number for each wire instead of each net, the wires of one net.

**Fine.** Two pages with 24V-07 on wires joined by arrows named alike: one net. **Not fine.** 24V-07 typed on the wire
to -K01 and on the wire to -K02, which nothing joins: `24V-07`, once for each.

**To put it right.** Clear one of the numbers and let ECAD give it a new one, or join the nets when they are meant to be
one.

**Settings.** **Numbered** and **Prefix** of each potential, in **Wiring ▸ Potentials** ([Wire
numbers](../wires.md#wire-numbers)).

## One net, two fixed numbers

**What it means.** Everything on one net has one number, but two were typed.

**The rule.** Two or more different numbers are fixed by hand on wires of one net. The row names them.

**What it leaves out.** Numbers that ECAD gave: they give way to a fixed one.

**Fine.** One wire of a net fixed as 101; the others follow. **Not fine.** Two nets, fixed as 101 and 205, are joined by
a new line: `101, 205`.

**To put it right.** Clear one of the two, or delete the line that joins the nets.

**Settings.** None of its own.

## Open end

**What it means.** A line ends on nothing, so it connects nothing there. A line is a wire only when both its ends are on
something: until then it is in no wire list, has no number and is not in the BOM. The potential chosen for it is kept, and
the wire takes it when it forms.

**The rule.** One end of a line is on a connection point or on another line, and the other end is free.

**Exceptions.** A supply's line has no row: its other end is on a connection point whose wires carry a potential, and
the free end is where the supply goes on. A terminal's sides count as one point for this.

**What it leaves out.** A line free at both ends: that is a [loose wire](#loose-wire). Points with no line at all: they
are listed as [Connection point not connected](#connection-point-not-connected).

**Fine.** A line from -Q01:2 to -K01:1. **Not fine.** The same line stopped short of the contactor.

**To put it right.** Drag the free end to the point it is for, draw on from it, or delete the line.

**Settings.** None of its own. **Draw ▸ Check ▸ Show ▸ Open ends** rings them on the page.

## Loose wire

**What it means.** A line is connected at neither end. It is left over, or both ends missed. It is one row, not one for each
end, and is no wire yet, as under [Open end](#open-end).

**The rule.** Both ends are free.

**Exceptions.** A line that two or more others end on joins them, and stops where it was drawn to: it has no row.

**What it leaves out.** Whether its ends are close to a point. Where an end lies on another line, [Looks
connected](#looks-connected) says so as well.

**Fine.** A line drawn across the page for 24V, with five lines hanging from it. **Not fine.** The same line with one,
or none.

**To put it right.** Connect its ends, or delete it.

**Settings.** None of its own.

## Looks connected

**What it means.** Two lines meet on the page but are not joined. On paper it reads as a connection; in the lists it is
none.

**The rule.** The free end of a line lies on another line, or on the free end of another. Two ends that meet have one
row.

**What it leaves out.** Two lines that cross with no end there: a crossing is no joint. An end that lies near a line but
not on it. A line that ends beside a connection point.

**Fine.** A T: the line ends on the other one and has a dot or an angle there. **Not fine.** A line placed so that its
end just lies on another.

**To put it right.** **Join** in the row joins the two there. Move one of them away when they are not meant to meet.

**Settings.** None of its own.

## Wire runs through a symbol without connecting to it

**What it means.** The page shows a wire on a symbol's connection point, and the lists have no connection there. Someone who
wires from the drawing connects the device; the wire list takes the wire past it.

**The rule.** A line lies on a connection point of a device's symbol, within 0.5 mm, on a straight piece or at a corner,
and does not end there. One row for each symbol a line runs through, at the first point it passes.

**What it leaves out.** A point that is on the wire's own net by another way: it is connected. A line that crosses a symbol
between its points. A line's own end near a point, which is an open end or a line drawn away. Reference arrows.

**Fine.** Contact `-K1` stands on wire 101. The wire comes to its point 13 and another wire goes on from 14: two rows in
the wire list. **Not fine.** Wire 101 runs from `-F1:2` to `-X1:1` straight over 13 and 14 of `-K1`. The wire list has one row,
`-F1:2` to `-X1:1`, and nothing at `-K1`.

**To put it right.** Move the symbol off the wire and back onto it: it is wired in as it lands. If it is not, the text beside
the pointer says why: a PE wire is cut only by a terminal or a connector, another wire joins inside the symbol, two wires pass
one point, the wire has a connection point on one side of the symbol only, or the wire ends on another point of the symbol. Then change that wire, or move the symbol clear
of it.

**Settings.** None of its own.

## End drawn away from its connection point

**What it means.** The wire is still connected, but its line no longer ends at the point. The page shows something else
than the lists.

**The rule.** An end of a line belongs to a connection point, and is not drawn where that point is on the page.

**What it leaves out.** Lines whose point is not on the same page.

**Fine.** A symbol is moved and its lines follow. **Not fine.** The line stops 5 mm from the symbol it belongs to, or ends
at point 21 of a button and is connected to point 11 of its other contact.

**To put it right.** Drag the end back to its point. If the line is where you want it, delete it and draw it again: it joins the point it is
drawn to.

**Settings.** None of its own.

## Net with a single connection point

**What it means.** A net has a wire but reaches one point only, so the wire goes nowhere.

**The rule.** The net has a wire, one connection point, and no arrow.

**What it leaves out.** A net with an arrow: [Reference without partner](#reference-without-partner) speaks of
that. A line with a free end is no wire yet, and has rows of its own.

**Fine.** A wire from -K01:A2 to -X1:4. **Not fine.** A wire that leaves -K01:A2 and comes back to it: `-K01:A2`.

**To put it right.** Take the wire to the second point it was meant for, or delete it.

**Settings.** None of its own.

## Connection point not connected

**What it means.** A device has a point with nothing on it. It may be spare; it may be forgotten.

**The rule.** No wire and no line is on the point. A terminal's sides are one point, listed once.

**Exceptions.** No row for:

- a point marked **not used** ([Wires](../wires.md#draw-a-wire));
- a point its symbol joins inside to one that is wired;
- the points a symbol may leave open, such as a spare pin of a connector, a spare output of a fuse bank, or the supply
  points of a PLC slot.

**What it leaves out.** Whether the point must be wired. An arrow with no line on it.

**Fine.** The spare contact 23–24 of -K01, marked not used. **Not fine.** Its coil with nothing on A2: `-K01:A2`.

**To put it right.** Wire it, or mark it not used.

**Settings.** None of its own.

## Connection point has more wires than it accepts

**What it means.** A terminal clamps a set number of wires. One more is a loose wire waiting to happen, or needs a twin
ferrule nobody ordered.

**The rule.** The wires that end on the point are counted, on every page, and compared with the number it takes. That is
2 unless its symbol or [the point itself](../properties.md) says another number, 1 to 64. The row names each wire by its
number, when it has one, and the point at its other end.

**What it leaves out.** Jumper bars, a device's own links and a line that ends on nothing are no wires here. The sizes
of the wires. A point on a plain [T](../wires.md#draw-a-wire) counts only the wires that ECAD ends on it: the order a
net is wired in follows its lines, and goes round a point that is full where the lines leave another way.

**Fine.** Four coils hung from one 24V line. They are wired -K01 to -K02 to -K03 to -K04, so the middle two have 2 wires
each and the outer two have 1. **Not fine.** Three lines drawn from -K03:A1 straight to -K01:A1, -K02:A1 and -K04:A1.
Each line is a wire, so the point has 3 and takes 2: `-K03:A1 takes 2 conductors; 3 are connected: 24V → -K01:A1, 24V →
-K02:A1, 24V → -K04:A1`.

**To put it right.** Draw one of the lines from another point of the net, or let it end on another line (a T) instead of
on the point. Where the point really takes more, select it and set how many it takes.

**Settings.** **Takes**, for each point, in **Symbol properties ▸ Connection points**.

## Reference without partner

**What it means.** An arrow says that the wire goes on somewhere else, and its other end is not drawn.

**The rule.** The arrow is linked with none, and no other arrow in the project has its name.

**What it leaves out.** Whether the partner is wired. Arrows whose names are alike but not the same, such as `24V` and
`24V1`.

**Fine.** `24V` on page 2 and `24V` on page 5. **Not fine.** `24V` on page 2 alone: `24V`.

**To put it right.** Start **Add reference**, click the arrow and then its other end; or correct the name. An arrow to a drawing that is not in this project is
right as it is: ignore the row.

**Settings.** None of its own.

## Arrow with wires on both its tail and its tip

**What it means.** An arrow is the end of a wire. With a wire on each side it reads as a wire that passes through it.

**The rule.** A line is on the tail of an arrow and another on its tip.

**What it leaves out.** Two lines on one of the two places.

**Fine.** One line on the tail. **Not fine.** One on each: `24V has a wire on its tail and another on its tip`.

**To put it right.** Move one of the lines to the place the other is on, or place a second arrow.

**Settings.** None of its own.

## Mixed potentials in one net

**What it means.** One net carries two potentials in a way that is often meant, or that ECAD can't judge.

**The rule.** The net has two or more potentials, and they are:

- returns or neutrals only, or DC returns and an earth: two supplies' 0V joined, or 0V earthed;
- joined by wires, with one among them that has no kind and no supply in the potentials table.

**What it leaves out.** A line joined to anything else: that is [an error](#net-joins-two-potentials) or [a
warning](#potentials-joined-that-may-be-one-supply).

**0V joined to earth.** A wire, a terminal or a T on the line will do: draw the PE wire to 0V wherever it is joined. Each
keeps its own name, number, colour and size up to the point where they meet, and the wire between them is a PE wire. The row
names that point, and every further one. In a simulation 0V is then earthed, and no supply is shorted by it.

**Example.** A PE wire lands on terminal 3 of the 0V strip: `0V is earthed at -X02:3`. It is right as it is. A net on `24V`
and on `SPARE`, which has no kind, has the row `24V, SPARE`: give `SPARE` its kind and it is judged.

**To put it right.** Give each potential its **Kind**. When the joint is meant, ignore the row with the reason.

**Settings.** **Kind** of each potential, in **Wiring ▸ Potentials**.

## Unnumbered nets

**What it means.** Wires have no number, so their ferrules are blank and the wire list can't name them.

**The rule.** The nets that have a wire and no number are counted. One row says how many.

**Exceptions.** While **Provisional tags until Finalise** is on, the row is [Wire numbers
provisional](#wire-numbers-provisional) instead.

**What it leaves out.** Which nets they are. Lines that are no wire yet.

**Fine.** Every net numbered. **Not fine.** `12 nets have no number`.

**To put it right.** **Number them** in the row.

**Settings.** How numbers are made, in **Settings** ([Wire numbers](../wires.md#wire-numbers)).

## Reference name not a potential

**What it means.** An arrow's name is not in the potentials table, so the net it joins has no potential by it: no
prefix, no colour and no supply.

**The rule.** The arrow's name is neither a potential nor the number of its own net.

**What it leaves out.** Whether the name is a likely misspelling.

**Fine.** `24V`, which is in the table, or `L1-04` on the net with that number. **Not fine.** `24VDC` when the table has
`24V`: `24VDC`.

**To put it right.** Correct the name, or add the potential to the table.

**Settings.** The table itself, in **Wiring ▸ Potentials**.

## Wire numbers provisional

**What it means.** The wires get their numbers when the project is finalised, and it is not yet.

**The rule.** **Provisional tags until Finalise** is on, and nets have a wire and no number. One row says how many.

**What it leaves out.** Provisional device tags: they have a check of their own.

**Fine.** Finalised, every net numbered. **Not fine.** On an issue: `12 wire numbers provisional`.

**To put it right.** **Finalise** in the row opens **Finalise numbering**.

**Settings.** **Provisional tags**, in **Settings ▸ Text and tags**.

## Wires of several colours drawn in one (too many dashes on the page)

**What it means.** A wire of two or three colours is drawn in its first colour with dashes of the others. One page has
more dashes than ECAD draws, and the rest of its wires show the first colour only.

**The rule.** The dashes of all lines of several colours on a page are added up, in the order of the lines. A dash is
2 mm: a line of two colours has one in every 4 mm, a line of three has two in every 6 mm. A line that would take the page past 20 000, or that has more than 4 000 itself, is left without. A page has one
row, with the number of wires.

**What it leaves out.** The colours in labels and lists: they stay whole.

**Fine.** 100 lines of 200 mm on a page: each has a dash for every 4 mm, 50, and 100 × 50 = 5 000. **Not fine.** 500
such lines: 25 000.

**To put it right.** Spread the page's circuits over two pages, or draw the wire type in one colour.

**Settings.** **Line colour** of a wire type, in **Wiring ▸ Wire types**.

## Wire type not found; drawn without one

**What it means.** A wire or a potential names a wire type that is no longer there, so there is no part and no figure from it.

**The rule.** The wire type set on the wire itself, or on a potential, is in neither the project nor its libraries. A potential has
one row, however many wires it has.

**What it leaves out.** A wire or a potential with no wire type: blank is nothing said.

**Fine.** `H07V-K 1.5 mm² BK`, in the list of types. **Not fine.** The type is no longer in the list and 3 wires are
still set to it: a row for each. Or 24V names it, with 40 wires: one row.

**To put it right.** Pick another type for the wire or the potential, or put the type back.

**Settings.** None of its own. The types are in **Wiring ▸ Wire types**.

## Wire smaller than the minimum size of its potential

**What it means.** The smallest wire a potential takes is set in its row, and a wire has a smaller size typed on
it. A minimum is often set for strength or by a customer's specification, so a thinner wire can be refused even where it
carries the current.

**The rule.** The size typed on a panel wire is compared with the **Smallest size** of
its potential. A wire with no potential of its own, such as the one between a contact and a coil, goes by the potential
that feeds it, traced back through terminals, plugs, contacts, fuses and breakers. Where it can be fed from more than
one, it has no minimum.

**What it leaves out.** Cable cores and busbar runs. Wires with no size, and a US size where the minimum is in mm², or the other way round. A potential with no minimum.
A wire with no size typed never has this row: it takes the potential's.

**Fine.** 24V has a minimum of 0.75 mm² and the wire is 0.75 mm² or 1 mm². **Not fine.** The wire is typed 0.5 mm²:
`24V-01 is 0.5 mm²; 24V takes 0.75 mm² or more`. The wire past a relay contact fed from 24V, typed 0.5 mm², has the same
row.

**To put it right.** **Use the larger size** sets the minimum on the wire. Or clear its size, and it takes its
potential's. Ignore the row when the smaller wire is meant.

**Settings.** **Smallest size** in **Wiring ▸ Potentials** ([Wires](../wires.md#the-wire-a-potential-takes)). Blank is no minimum.

## Wire of a size its terminal or ferrule does not take

**What it means.** A clamp holds wires of certain sizes. A wire that is too thick does not go in; one that is too thin comes
loose. A ferrule that is too large does not hold, and one that is too small does not go on.

**The rule.** The wire's size, its own or the one its potential gives it, is compared with **Wire sizes it takes** of the
terminal at each end, and of the ferrule its wire type has for that size. A terminal's are its own part's, else those of its
type on the strip, else the project's, else those the terminal type says. A cable's core has the size typed for it, else its cable's. A size in mm² is compared with a range in mm², and one in AWG or kcmil with a range in those (`1/0 AWG-500 kcmil`). There is a row for each
terminal, and one for the ferrule.

**What it leaves out.** Wires with no size. Parts that do not say which sizes they take, or say so only in the other unit.
Busbar runs, and the ferrules of a cable's cores: a cable type has none. The terminals of devices that are not terminal strips. Several wires in one clamp.

**Fine.** -X1:1 takes 0.14 to 4 mm² and the wire is 2.5 mm². **Not fine.** The wire is 6 mm²: `L1-01 is 6 mm²; terminal -X1:1
takes 0.14-4`. The same with a ferrule for 0.5 to 1 mm² on a wire of 1.5 mm²: `24V-01 is 1.5 mm²; its ferrule takes 0.5-1`.

**To put it right.** Choose a terminal, or a ferrule, for that size. Or change the wire's size, if the current allows it. If the
part's sizes were typed wrong, correct them.

**Settings.** **Wire sizes it takes** of a terminal's part, in the strip's Properties or in **Settings**. Those of a
ferrule are under **Ferrule takes** in the sizes of its wire type, **Wiring ▸ Wire types**.

## Wire length not set (set an allowance in its wire type)

**What it means.** The BOM lists a wire by the metre, and wires with no length typed are not in its metres: too little
is ordered.

**The rule.** A wire type has a manufacturer part number in one of its sizes, the BOM lists it, and its allowance (the metres taken for a
wire with no length) is not set. One row for each type.

**What it leaves out.** Whether any wire of the type has no length: the row comes for the type. Types the BOM leaves
out, and types with no manufacturer part number.

**Fine.** The type's allowance is 1.5 m, and ten wires of it with no length: 10 × 1.5 = 15 m in the BOM. **Not fine.**
No allowance: `Wire length not set for Blue 1.0 (set an allowance in its wire type)`, and 0 m.

**To put it right.** The row opens the wire types. Set the allowance, or leave the type out of the BOM.

**Settings.** **Allowance (m per wire)** of a wire type, and whether the BOM lists it, in Properties beside **Wiring ▸ Wire types**.
