# Checks: wiring that can't work

What each check on short circuits and on wiring that can't work means, in the order of the
[list](../checks.md#wiring-that-cant-work). They read the circuit: which points share a net, and what each device is.
Nothing is read from a tag or a description. **No row here does not mean the wiring is right**: each topic says what it
does not see.

Two things hold for all of them. A net on a potential whose **Check** is cleared in **Wiring ▸ Potentials** has no row.
Two points that a symbol joins inside itself are one point of the device, never a fault.

## Load with both sides on one net

**What it means.** Both sides of a coil, a lamp or another load are joined, so it has no voltage across it and can never
work. If the net comes to be fed from both sides of the supply, it is a short circuit.

**The rule.** The points of the load that share a net are looked at, the earth point left out:

| The device | What has a row |
| --- | --- |
| A coil, a lamp or another load with two points | Both on one net |
| A motor with three winding points | Any two on one net |
| A load with more points, each marked with a letter and `1` or `2` | Both ends of one coil or winding, such as `A1` and `A2` of a valve with coils `A` and `B` |
| A motor with more points marked so | The same, and two of its line ends, such as `U1` and `V1` |
| Any of them with more than two points | All of its points on one net |

**Exceptions.** Where a terminal strip joins a line to a return or an earth on that net, the strip has the row ([Net
joins two potentials](nets.md#net-joins-two-potentials)) and the load has none: it only follows from it.

**What it leaves out.** Two points of a load with more than two that may belong together, such as two colours of a lamp
that share a feed. ECAD knows a coil or a winding by its marking, a letter with 1 and 2; with any other marking only all
points joined has a row. The contacts of a relay are not its coil: they have [a check of their
own](#contact-with-both-sides-on-one-net). Sensors, PLC slots and general devices are not looked at.

**Fine.** Coil -K01 has `A1` on a wire from a push button and `A2` on 0V. A motor started star-delta has `U2`, `V2` and
`W2` joined in star. **Not fine.** `A1` and `A2` both on 0V: `-K01: A1 and A2 are on one net, so it can never work`.
`-M01: U1 and V1 are on one net`.

**To put it right.** Move one of the two wires to the point it was meant for. Select the net with the wheel's **Show
net** to see what joins them: often a T drawn on the wrong line, or an arrow with the wrong name.

**Settings.** None of its own.

## Contact with both sides on one net

**What it means.** Both sides of one pole are joined, so opening the contact, breaker or fuse changes nothing: what is
after it stays live.

**The rule.** Each pole of a contact, a switch, a breaker, a fuse or an overload relay is taken by itself. It has a row
when its two sides are on one net; a change-over when its common is on the net of either way out. Two outputs of a fuse
bank or of an electronic circuit protector are no pole.

**What it leaves out.** Poles in series or in parallel: they share the net between them, never the two sides of one
pole. A pole bypassed through another device, such as a second contact or a fuse across it: that is how a start button
is held in or a drive bypassed, so the check can't tell it from a mistake.

**Fine.** The contact -K01:13-14 across the start button -S01:13-14 holds it in: the two are in parallel, with -S01:13
and -K01:13 on one net and -S01:14 and -K01:14 on another. **Not fine.** A wire from -Q01:1 to -Q01:2: `-Q01:1-2 is
bypassed: both sides are on one net`.

**To put it right.** Delete the wire or the jumper bar that goes round the pole. When a pole is linked out on purpose,
ignore the row with the reason.

**Settings.** None of its own.

## Coil with one side open

**What it means.** One side of a relay's or contactor's coil is wired and the other is not. No current can flow, so it never pulls in
and nothing it switches works.

**The rule.** The coil, or the input of a solid-state relay, has a wire or a line on one side and nothing on the other. The two sides are
A1 and A2, or the two ends of each coil of a device with more (B1 and B2). The row is at the open side.

**Exceptions.** No row when the open side is marked **not used** ([Wires](../wires.md#draw-a-wire)), or when its symbol joins it inside to
a point that is wired.

**What it leaves out.** A coil with nothing on either side: it is still being drawn, and its points are listed as [Connection point not
connected](nets.md#connection-point-not-connected). A lamp, a valve or another load with one side open is listed there too.

**Fine.** -K05 with 24V switched to A1 and 0V on A2. **Not fine.** The 0V wire was forgotten: `-K05:A2 has no wire and the other side of the
coil, A1, has: it can never pull in`.

**To put it right.** Draw the wire to the point the row names.

**Settings.** None of its own.

## Supply that goes nowhere

**What it means.** A supply is wired to one side of a pole, and nothing is on the other. A phase, or a whole circuit,
was forgotten.

**The rule.** All of these hold:

- the pole has a wire on one side and nothing on the other, not even a line on its way somewhere;
- another pole of the same device is wired on both sides;
- the wired side is on a line or a return potential, or is traced back through terminals, plugs and contacts to a
  supply, a fuse or a breaker;
- for an auxiliary contact: that line feeds no load anywhere else either.

A main pole (marked with one digit, or a letter and a digit such as `L1`) has the row whatever else its line feeds, as
the main poles of a device switch together and one left open is a lost phase.

**What it leaves out.**

- A device with no pole wired through: it looks like one still being drawn, or a spare. Its open points are listed as
  [Connection point not connected](nets.md#connection-point-not-connected).
- An auxiliary contact whose line also feeds something else: spare contacts are often commoned.
- A line that also ends in a free line, in an arrow with no partner or in a plug with no mate, or comes to a sensor's or
  PLC slot's signal or to a general device. ECAD can't tell what those need.

**Fine.** Contactor -K01 has its poles 1–2, 3–4 and 5–6 all wired. **Not fine.** L3 comes to -K01:5 and nothing is on 6:
`The line into -K01:5 stops there: -K01:6 has no wire`.

**To put it right.** Draw the wire from the point the row names, or take the supply off the pole when it is a spare.

**Settings.** None of its own.

## Terminals of one potential not joined

**What it means.** Two groups of terminals on one strip are both called 24V, but nothing joins them. One is fed; the
other goes to loads that will have no supply. A jumper bar was forgotten.

**The rule.** The terminals of a strip on one potential are put in groups, each what is joined through wires, bars,
terminals, plugs and contacts. A group has a row when another group is fed (a supply's output, or a fuse or breaker, is
on it), nothing feeds this one, and it comes to a load. The + and - of a sensor and of a PLC slot count as loads. A line
with a free end does not count as a feed.

**Exceptions.** Two groups whose wire numbers are fixed by hand and differ are two circuits on purpose. A fuse or a
breaker of its own makes a group fed.

**What it leaves out.** An earth. A net that carries two potentials. A group that comes to a general device or to a
signal of a sensor or a PLC slot, and terminals with no wire or no potential. Groups on two different strips.

A second supply of the same potential that comes in from outside and is drawn straight to the terminals looks the same,
and has a row though it is right. Give the two supplies different potential names.

**Fine.** Terminals 1 to 6 of -X1 are on 24V with a jumper bar over all six. **Not fine.** The bar covers 1 to 4, and 5
and 6 go to two valves: `-X1: 5, 6 (24V) are not joined to the strip's other 24V terminals; nothing feeds them`.

**To put it right.** Lengthen the jumper bar, or add one or a wire bridge ([Terminal strips](../terminal-strips.md)).

**Settings.** None of its own.

## Supply with its outputs joined

**What it means.** The two outputs of a power supply, a battery or a transformer are joined: a short circuit at the
supply.

**The rule.** The points whose **Side** is the output are looked at, by their markings. With two markings, such as `+`
and `-`, a row comes when one of each is on one net, whether or not the wires name a potential. With more, when a point
marked + in the symbol shares a net with one marked -, or when all of them are on one net.

**Exceptions.** Joined on a terminal strip with its potentials named, the bar has the row instead ([Net joins two
potentials](nets.md#net-joins-two-potentials)).

**What it leaves out.** Two points with one marking, such as two `+` terminals. Two taps of one transformer winding.
With more than two outputs, two that are not + and -: some supplies are meant to have outputs joined, and where their
wires carry a line and a return, **Net joins two potentials** says it.

**Fine.** -G01 has `+` on 24V and `-` on 0V, with 0V earthed. **Not fine.** A line from `+` lands on the 0V line: `-G01:
its outputs + and - are joined`.

**To put it right.** Take the wire off one of them.

**Settings.** **Side** of each point, in **Properties ▸ Symbol ▸ Connection points**.

## DC device connected the wrong way round

**What it means.** A device that works one way round only has its + on 0V, its - on 24V, or its + on a lower voltage than its -. It does not work, or it is
damaged when switched on.

**The rule.** Only a device that [has a polarity](../wires.md#which-points-are--and--) is looked at, by the sign stored
for each point, never by its marking. What a point is on is the potential its net names, else the one it comes to
through terminals, plugs, fuses and breakers. A row comes when a + point is on a return, or a - point on a line, by
**Kind** in the potentials table; and when the + point is on a lower DC voltage than the - point, by the **Supply** of the two
lines. One device has one row, with both points in it when both are wrong.

**Exceptions.**

- On a line with a negative supply, such as `-15 V DC`, it is the other way round: a - point belongs there, with the + on
  0V. Type the **Supply** of that potential with its minus.
- A - on one line with the + on another, such as a supply standing on another one, is no fault while the + is on the higher
  voltage: + on 48V and - on 24V is right.
- When the two points are joined to each other, that row stands alone ([Load with both sides on one
  net](#load-with-both-sides-on-one-net), [Supply with its outputs joined](#supply-with-its-outputs-joined)).

**What it leaves out.** A device with no polarity: a plain coil or lamp works either way. A device with a contact or a
switch between it and its supply, as what a contact switches may be reversed on purpose. A potential with no **Kind**,
an earth, one with an AC supply typed, two lines of which one has no voltage typed, and a net that comes to both a line and a return.

**Fine.** A proximity switch -B01 with its + on 24V and its - on 0V. **Not fine.** The two swapped: `-B01 is reversed: 1
(+) is on 0V and 3 (-) is on 24V`. Only the first one wrong: `-B01: 1 is a + point, but it is on 0V`. A
device with its + on 24V and its - on 48V is reversed too, and so is one with its + on -10V and its - on 0V.

**To put it right.** Swap the two wires, or correct the potential's **Kind** or **Supply**.

**Settings.** **Has polarity** for a device, in **Properties ▸ Symbol ▸ Connection points**; the signs are the symbol's.
**Kind** and **Supply** are in **Wiring ▸ Potentials**.

## Signal between supplies with no common 0 V

**What it means.** A signal runs between two devices on two supplies, and the 0 V of the two are joined nowhere. The
current of the signal has no way back to the supply it came from, so a PLC input reads nothing from a sensor that works.

**The rule.** Each signal of a PLC slot is followed through terminals, plugs, contacts, fuses and breakers to what it
ends at: a sensor, an output of another slot, a general device with a point marked -, and for an output a coil, a lamp or
another load. The 0 V of each end is the potential of **Kind** return its - comes to; of a channel it is the channel's own
return point where one is wired, else the common that serves it, else the slot's -. A row comes when the two are different
potentials and nothing in the project joins them: no wire, terminal, jumper bar, plug, fuse or breaker, no power supply
with a - on both, and no earth that both are bonded to.

All the signals between the same two supplies are one row, which names up to six of them and how many more there are.

**Exceptions.** The names of the potentials play no part: 0V and M are one where they are joined, and two where they are not.

**What it leaves out.**

- A device whose - has no wire, or comes to no named potential: its supply is not known. Name the 0 V of each supply to
  have its signals checked.
- A channel whose common is not drawn, and a slot fed only through its node's supply.
- A volt-free contact, such as a push button, fed from the + of another supply.
- A relay output, a thermocouple and a resistance thermometer, which have no supply of their own.
- Signals on a neutral, and a potential left out of the checks.

**Fine.** -B01 is on 24V2 and 0V2, the input slot -A1 on 24V and 0V, and a wire joins 0V2 to 0V at the terminals. **Not
fine.** The same without that wire: `0V and 0V2 are not joined, so this signal between the two supplies has no way back:
-B01:4 to -A1:1`.

**To put it right.** Join the two 0 V at one place, feed both devices from one supply, or put a relay or an isolator between
them where the supplies are kept apart on purpose.

**Settings.** None of its own. **Kind** is in **Wiring ▸ Potentials**.
