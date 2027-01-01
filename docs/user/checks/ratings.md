# Checks: ratings

What each check on ratings means, in the order of the [list](../checks.md#ratings). How the figures are worked out is in
[Circuits](../circuits.md). Every rating in the examples is made up.

## Protective device with no poles marked

**What it means.** ECAD can't tell which side of the breaker or fuse is fed and which side it protects. Until it can, no wire is
sized for it and Power does not go through it.

**The rule.** A fuse, a breaker or any other device that trips on overcurrent has at least one point on its load side. A point's side
is its own **Side**; when no point of the device has one, it is what the symbol says, or the marking: `1`, `3`, `5`, `7`, `L1` to `L3`
and `N1` are fed, `2`, `4`, `6`, `8`, `T1` to `T3` and `N2` go to the load. The numbers of a fuse bank and the channels of an electronic
circuit protector are outputs. A row comes when that gives no point on the load side.

**What it leaves out.** Residual current devices and overload relays, which pass on what feeds them. Earths, a protector's minus and the
points of an auxiliary contact are never poles, so a device with only those drawn has no row. Neither has a protector with only its feed
drawn so far.

**Fine.** -F01 with points `1` and `2`: fed at 1, and what is on 2 is protected. **Not fine.** -F01 drawn with a symbol of your own
whose points are `A` and `B`: `-F01 has no poles marked: ECAD can't tell what it protects. Is it fed at A, with B to the load?`

**To put it right.** Press **Yes, mark them** when the row has it right, or **Other way round**. The row offers the usual pairs: `13` with
`14`, `R`, `S` and `T` with `U`, `V` and `W`, `IN1` with `OUT1`, else the points two by two in order. For anything else set
**Side** for each point in **Symbol properties ▸ Connection points**. Points with no such pair of numbers go together in order, the first that is fed with the first to the load. To
have it right for every copy, edit the symbol: the builder asks for its poles.

**Settings.** None of its own.

## Device with no rating

**What it means.** Nothing says what the device can carry, or what it draws. Its wires are not compared with it, and Power counts
it as unknown.

**The rule.** One row for each device of a kind that has a rating and has none of its rating fields filled in: a protective device,
a power supply or transformer, a motor, a load, an indicator, a busbar, a coil or solid-state relay, and a sensor that takes a supply. One
field is enough to end the row.

**What it leaves out.** Push buttons and selectors, sensors that are only a contact, terminals, connectors, PLC slots and general
devices. Text that does not read as a rating is a note, not a rating: the row quotes it.

**Fine.** -Q01 with `B16`: curve B, 16 A. **Not fine.** -Q02 with `see datasheet`: `-Q02 has no rating ('see datasheet' is a note)`.

**To put it right.** Type the rating in Properties, or choose a part that has one ([Devices](../devices.md)).

**Settings.** None of its own.

## Rating differs from its supply

**What it means.** The device is not made for what feeds it. At the wrong voltage or frequency a motor runs hot, slow or not at all; a coil
on too little does not pull in, and a coil, a lamp or a sensor on too much burns out.

**The rule.** The device is compared with the supply typed for the potentials that feed it: those at its own terminals, else the
nearest ones back through terminals, plugs, cables, contactors and other contacts, overload relays, breakers and fuses.

A coil, the input of a solid-state relay, a lamp, a heater, valve or other load, the input of a power supply or a transformer, and a sensor's supply have a
row when:

- the rated voltage is further from the supply's than the tolerance, in percent of the supply's voltage. Which voltage it sees goes by what its points
  come to: a line and the neutral, two lines, three lines, or the DC supply, `-24 V DC` counting as 24 V;
- it is rated in AC and is on a DC supply, or the reverse, whatever the voltage.

A motor has a row when:

- its rated voltage is further from the supply's than the tolerance, in percent of the supply's voltage. A three-phase motor goes by
  the voltage between lines; a single-phase one by the voltage to the neutral, or between lines when it is connected to two; a DC
  one by the DC supply's voltage, `-24 V DC` counting as 24 V;
- it is not rated for the supply's frequency, give or take 0.5 Hz. `50/60 Hz` is rated for both, `47–63 Hz` for all between;
- it is a three-phase motor on a single-phase supply, an AC motor on a DC one, or a DC motor on an AC one;
- the supply does not say the voltage it needs, such as the one to the neutral.

**What it leaves out.**

- *A blank rating, or a potential with no supply typed.* Nothing is compared, and there is no row to say so.
- *A device on one line of an AC supply with nothing known on its other side.* It could be on either voltage.
- *A coil or lamp worked by a PLC output,* unless its wire names a potential: what the output gives is not read.
- *The frequency of anything but a motor.*
- *A device on a drive, a soft starter or an inverter.* What comes out of it is not the supply before it, so the way back ends there
  and nothing is compared, also when a bypass contactor leads round it to the lines. Any device that ECAD does not know the
  inside of counts as one when it is on the way, on a net that has no potential. Where such a device only takes its
  supply, set the point's **Side** to the supply side in **Symbol properties ▸ Connection points**, and it no longer does.
- *The star of a star-delta starter.* The motor is compared with the lines before the contactors, at the voltage between them,
  never with what a winding sees while it starts in star.
- *What a transformer or a power supply gives,* unless the wires after it name a potential with a supply of its own.
- A device that nothing named feeds, or that two different supplies can feed, such as the mains and a generator of another voltage. A
  potential left out of the checks.

**Fine.** 415 V on a 400 V supply: 15 V off, and 5 % of 400 V is 20 V. **Not fine.** 230 V on it: `-M1 is rated 230 V; its supply
gives 400 V line-to-line, L1 (400/230 V 3~ 50 Hz)`. It says the same with a breaker, a contactor, an overload relay and a cable between
the lines and the motor. A **Motor, DC** rated 24 V on `24V` is fine; a single-phase motor there is not: `-M2 is on a DC supply, 24V (24 V DC)`.

A lamp rated 240 V AC between L1 and N is fine: 10 V off 230 V, and 5 % is 11.5 V. A coil is not, on the wrong voltage or the wrong kind: `-K1's coil is rated 110 V DC;
its supply gives 24 V, 24V (24 V DC)`, `-K1's coil is rated 24 V AC and is on a DC supply, 24V (24 V DC)`.

**To put it right.** Correct the device's rating or the wire's potential. For a motor, look at its connection too (star or delta), draw a DC motor with **Motor, DC**, or the supply in **Wiring ▸ Potentials**.

**Settings.** **Supply voltage tolerance (%)**, 5 unless changed, in **Settings ▸ Panel and power ▸ Current and volt drop**. A coil made for both AC and DC is typed as the one it is on.

## Wire or cable rated below its protective device

**What it means.** The wire or cable can carry less than what is upstream of it lets through. In a fault or an overload it
overheats, and nothing switches it off in time.

**The rule.** A wire is sized for what is upstream of it, back towards the supply, never for what it happens to feed. The
first of these found from the wire counts, in full:

| Upstream | The current that counts |
| --- | --- |
| A protective device: a breaker, a fuse, a fuse of a bank or a strip | Its In |
| A channel of an [electronic circuit protector](../devices.md#electronic-circuit-protectors) | The current it is set to |
| A DC power supply, with no protective device between | Its **Output current** |
| A transformer, with no protective device between | Its rated secondary current: **Output current** when typed, else its power over its secondary voltage, or for `3~` over 1.732 times that voltage |
| The incoming supply, with no protective device drawn between | What it is **Protected at** ([Wires](../wires.md#what-a-supply-is-protected-at)), when typed |
| A potential with a supply of its own, with none drawn between | Its own **Protected at**, when typed |

A transformer can feed a short circuit with many times its rating. So what follows it never makes its wires smaller, and the
note **Rated wires and cables with no protective device** stays beside this row.

What the incoming supply is protected at counts in full on every wire and cable from it up to the first breaker or fuse drawn;
nothing after them makes it less. A main breaker, once drawn, takes over from there on. With **Protected at** blank those
wires are not judged.

**Exceptions.**

- *An auxiliary contact.* Only what is on a breaker's or fuse's own poles is behind it. A wire on its auxiliary contact (`13`–`14`,
  `21`–`22`, `95`–`96`) is sized for the device that feeds the contact, however large the breaker the contact is part of. Which points
  are the poles' is each point's **Side** in **Symbol properties ▸ Connection points**, set when the symbol is placed, not its number.
- *A DC power supply that feeds breakers only.* It limits its own current, so a wire from it may be sized for the breakers it
  feeds: their In added up, never more than the output current. All of these must hold, else the output current counts:
  - all that the wire feeds, through terminals and branches, is breakers, fuses, fuse banks or electronic circuit protectors, each with its rating typed. A
    lamp, a contact or a plug on the way ends the exception. A fuse bank counts the fuses of all its outputs, and an electronic circuit
    protector what all its channels are set to. An output or a channel that has a wire but no current ends the exception;
  - it is a panel wire, not a core of a cable;
  - the supply has a location, and every terminal and breaker on the way is at that same location.

  Its length plays no part. A note says so for each supply:
  [Wires sized for the breakers they feed](#wires-sized-for-the-breakers-they-feed-not-for-the-power-supply).
- *Several devices at once.* Where two or more breakers, fuses or supplies feed the wire together, their In added up counts:
  [Fed by two protective devices](#fed-by-two-protective-devices).
- *Wires in parallel.* Wires between the same two places share the current: by their size and length when those are known
  for every one, else equally, and the row then says so. The same two places are the same two points, the clamps of one
  terminal, or the + outputs of one supply. Terminals joined by a jumper bar are different places. Where two of them run between the
  same two points, as with [cables side by side](../cables.md#cables-side-by-side), and a size or length is missing, no share is
  known, and each is sized for the whole current.

- *The way back, 0V or N.* It is sized for the circuits whose return it is, all those with a load past it seen from the supply:
  - of one circuit, the In of its breaker or fuse. A load with none before it counts what the supply gives;
  - of several, their In added up, and the row names them. It is never more than the supply can give: the output current of a power
    supply or transformer, or what the incoming supply is **Protected at**. Where that is not known the sum counts, and the row says so;
  - on several lines of an AC supply, the most on any one line. How far the lines balance is not looked at;
  - a 0V that is also bonded to earth is a return as before. An earth never is;
  - wires in a ring count all that hangs on the ring, and a cable the most in any of its return cores.

**What it leaves out.** On the way back, a circuit whose rating is not known is left out of the sum. A wire with no size or no
rating table is not judged, nor one whose upstream device has no rating: those have rows of their own. A transformer with more than two
output points and no **Phases** typed gives no result. A load is not compared with what a supply is protected at, only the
wires are.

**Fine.** A 40 A supply feeds a terminal, and from there two 6 A breakers in the same enclosure. The wire to the terminal
counts 6 + 6 = 12 A: 1.5 mm² that carries 15 A passes. Each wire to a breaker counts 6 A. An electronic circuit protector
in place of the breakers, with channels set to 4 A and 6 A, counts 4 + 6 = 10 A. The 16 A breaker -Q01 has a contact
13/14 fed by the 2 A breaker -Q02: the wire from 14 to a lamp counts 2 A.

**Not fine.** A transformer of 240 VA at 24 V gives 240 / 24 = 10 A. A wire from it that carries 8 A is an error, though only a
2 A breaker follows: `24V-01 carries 8 A; -T01 is 10 A`. With the incoming supply protected at 32 A, a 24 A wire from it to
a main breaker of 16 A is one too: `L1-01 carries 24 A; the incoming supply is protected at 32 A`. One that carries 36 A passes.

**The way back, fine.** Four 6 A breakers on a 10 A supply feed a lamp each, and one 0V goes from lamp to lamp. The first wire of it is
the return of all four, 4 × 6 = 24 A, but the supply gives 10 A: a wire that carries 12 A passes. The last one counts 6 A. **Not
fine.** A 16 A breaker with 1.5 mm² that carries 17.5 A out, and 0.75 mm² that carries 12 A back: `0V-02 carries 12 A; it is the return
of -F01, 16 A`.

**To put it right.** Use a larger size (the row offers it when the table has one), or put a protective device with a smaller
In nearer the supply. For a shared return, give a circuit a return of its own to the supply. For a supply that feeds breakers, type the rating of each and set the locations.

**Settings.** The rating table, installation method and temperatures set what a wire carries ([circuits.md](../circuits.md)).
**Protected by** on the wire names the device by hand; a supply named so counts its whole output current. **Protected at** is
in **Wiring ▸ Potentials**.

## Conductor at or above its maximum temperature

**What it means.** The place is as hot as the insulation may ever be, before any current flows. The conductor can carry nothing
there.

**The rule.** The temperature around it is not below the maximum of its insulation. For a panel wire that is the panel temperature
of the hottest location it ends in, else the project's; or the temperature [Heat](../power.md#heat) gives the enclosure it ends in, where
that is higher. For a cable it is its own **Ambient**, else the project's.

**What it leaves out.** A conductor rated by hand (**Manual**), whose figure is taken as it is, and one whose table gives the
temperature factors itself. An enclosure Heat has no temperature for, as its heat transfer is not given, goes by the panel temperature
alone. Heat may count only the loads whose current is known: the enclosure is at least that warm.

**Fine.** A 70 °C wire rated at 30 °C, in a panel at 40 °C: it carries √((70 − 40) / (70 − 30)) = 0.87 of its rated current. **Not
fine.** The same wire in a panel at 70 °C: `+CAB1 at 70 °C is not below 24V-01's 70 °C`. So is one
in a panel typed at 40 °C whose devices give off 416 W, with 11.88 W/K lost at 35 °C outside: 35 + 416 / 11.88 = 70.0 °C.

**To put it right.** Use a wire type with a higher maximum temperature, cool the place (a fan, a larger enclosure), or correct the temperature typed.

**Settings.** **Panel temperature (°C)** and **Field ambient (°C)** in **Settings ▸ Panel and power ▸ Current and volt drop**, the **Panel temperature (°C)** of a
location box and the **Ambient** of a cable.

## Current drawn above the protective device's rating

**What it means.** More current is drawn through the wire or cable than the breaker or fuse ahead of it may carry. It trips or blows in normal
running.

**The rule.** The current drawn is more than the device's In, or more than the In of several that
[feed it at once](#fed-by-two-protective-devices) added up. It is the one typed on the wire or cable, else the current from
[Power](../circuits.md#current-from-power). When only some of the loads have a known current and those are over already, the row says
at least.

**What it leaves out.** A wire from a transformer, which limits no current, and a return or earth. A current equal to In passes. How
long it lasts, and how a breaker trips, is not looked at.

**Fine.** 3.5 A past the 4 A breaker -Q03. **Not fine.** 5 A past it: `24V-07: current drawn 5 A, above -Q03's 4 A`.

**To put it right.** Share the loads over more breakers, use a larger breaker with a wire to suit, or correct a load's current.

**Settings.** None of its own.

## Current drawn not checked against the protective device's rating (a current is not known)

**What it means.** A load past the breaker or fuse has no current, so nobody knows whether the breaker is large enough.

**The rule.** One note for each device, with how many wires and cables it is about. The loads whose current is known are within In,
or none is known.

**What it leaves out.** A device that Power already has the same note for, a transformer, and returns and earths. When the known
loads alone are over In, **Current drawn above the protective device's rating** comes in its place.

**Fine.** Two lamps of 1 A past -Q03, 4 A. **Not fine.** One of them has no current: `-Q03: the current drawn through 1 wire or
cable is not checked against its rating, as not all of it is known`.

**To put it right.** Type the current or power of every load, or the **Current drawn** of the wire or cable. **Show in Power** lists the
loads and which have no current.

**Settings.** None of its own.

## Volt drop over its limit

**What it means.** So much voltage is lost in the wire or cable that the load may not work well: a contactor chatters, a motor
runs hot, a sensor drops out.

**The rule.** The drop of this one wire or cable, in percent of its voltage, is above the limit. The drop is 2 × R × I × L / 1000
for DC and single-phase, there and back, and √3 × R × I × L / 1000 for three-phase: R in Ω/km from the rating table, corrected to the
conductor's maximum temperature, I in A, L in m. Lines that do not carry the same go by the worst one
([Volt drop](../circuits.md#volt-drop)).

**Exceptions.** When the load is not all known, the row says at least, or for a cable is worked out at the rating of its protective
device and says would drop.

**What it leaves out.** Sizes above 16 mm², where reactance counts too. The limit is for each wire and cable by itself: all that drops
on the way to a load has [a limit of its own](#volt-drop-from-the-supply-to-the-load-over-its-limit). A potential left out of the
checks has no row.

**Fine.** 2 A at 24 V DC over 20 m of a conductor of 10 Ω/km at 20 °C and 70 °C at most: R is 10 × (1 + 0.00393 × 50) = 11.97
Ω/km, the drop 2 × 11.97 × 2 × 20 / 1000 = 0.96 V, 4.0 %. **Not fine.** The same over 30 m: 1.44 V, `-W01 drops 6.0 % at 2 A; limit
5 %`.

**To put it right.** Use the larger size the row names, shorten the run, or feed the load at a higher voltage.

**Settings.** **Volt-drop limit (%)**, 5 unless changed, in **Settings ▸ Panel and power ▸ Current and volt drop**, or the limit of the cable itself.

## Volt drop from the supply to the load over its limit

**What it means.** Each wire and cable on the way may be within its own limit, and the load still gets too little: what it works at is
the supply less all that drops before it.

**The rule.** The volt drops of every wire and cable from the supply to the load, added up in percent, are above the limit. It is the
figure the Rating section shows as **From the supply** ([how it is added up](../circuits.md#from-the-supply)), but for a way back with
figures of its own (below). There is one row for each load, not
one for each wire on the way: it names the load, the total, and the wire or cable that drops the most.

**Exceptions.** The sum starts again at 0 after a power supply or a transformer, which gives a voltage of its own; the power supply
itself is a load of what feeds it. Where contacts give several ways to the load, the worst counts. When a length or a load's current
on the way is missing, the row says at least: what is missing only adds to it. The way back counts as long as the way out and of its size. Where
every wire of the load's own way back to the supply has a length and a size, those count in its place, each with all the current that
comes back by it. That is not done with a diversity group in Power, or where the return is a ring or has two supplies. When a cable is worked out at the rating of its
protective device, because a load is not known, the row says would be.

**What it leaves out.** A total that is within the limit with something missing has no row. What drops before the drawing starts, in the
installation, is not known. A PLC slot fed by its node has no wire of its own. A load on a potential left out of the checks has no row.

**Fine.** A lamp of 2 A at 230 V past three cables of 60 m each, 1.5 mm² at 14.36 Ω/km when warm: each drops 2 × 14.36 × 2 × 60 / 1000 =
3.45 V, 1.5 %, and the lamp is 4.5 % down. **Not fine.** The same with three cables of 160 m: each drops 2 × 14.36 × 2 × 160 / 1000 = 9.19 V,
4.0 %, within the 5 % for one cable. The lamp is 12.0 % down, at 202 V: `-H91 is 12 % down from the supply; limit 5 %; -W91 drops the
most, 4.0 %`.

**The way back.** 2 A at 24 V DC over 20 m of 1.5 mm² at 14.36 Ω/km when warm loses 14.36 × 2 × 20 / 1000 = 0.57 V out and as much back:
4.8 %, fine. Back by 20 m of 0.5 mm² at 47.86 Ω/km it loses 1.91 V, 2.49 V in all: `-H01 is 10.4 % down from the supply`.

**To put it right.** Start with the wire or cable the row names: use a larger size, or shorten the run. Otherwise feed the load at a
higher voltage, or from a supply nearer to it.

**Settings.** **Volt-drop limit from supply to load (%)**, 5 unless changed, in **Settings ▸ Panel and power ▸ Current and volt drop**.

## Panel wires with no bundling factor

**What it means.** Wires that run together warm each other and carry less. ECAD has counted these as if each ran alone, so they may
carry less than it says.

**The rule.** One row with the number of rated panel wires that have no **Bundled** value, their own or the project's. They are
worked out at × 1.00.

**What it leaves out.** Cables, and wires rated by hand.

**Fine.** Wires with **Bundled** `0.8`: 20 A counts as 16 A. **Not fine.** None typed: `12 panel wires have no bundling factor (×
1.00 used)`.

**To put it right.** Set **Bundling** once for the project, and type it on the wires that differ. For wires that do run alone type
`1`.

**Settings.** **Bundling** in **Settings ▸ Panel and power ▸ Current and volt drop**: a factor from 0.30 to 1.00, or a number of circuits (`3 bunched`) that the rating
table has a factor for.

## Protected by names no device

**What it means.** The wire or cable was told by hand what protects it, and that device or fuse is not in the project. So it is not
compared with anything.

**The rule.** Its **Protected by** names a device, or one fuse of it, that is not there.

**What it leaves out.** A blank **Protected by**: ECAD then finds the device from the drawing.

**Fine.** **Protected by** `-F01:3`, and -F01 has a third fuse. **Not fine.** -F01 is no longer in the project.

**To put it right.** Press **Clear Protected by** to let ECAD find the device, or name another.

**Settings.** None of its own.

## Rated wires and cables with no protective device

**What it means.** No breaker or fuse was found upstream, so nothing on the drawing switches the wire off in a fault.

**The rule.** From the wire back through terminals and contacts, no protective device is reached. A DC power supply counts as
one, as it limits its own current. A transformer does not: its wires are judged by its secondary current and are counted here
too. When 64 nets were followed and none was found, the wire has a row of its own that asks for **Protected by**.

**What it leaves out.** Wires and cables with no rating data.

**Fine.** A 2 A fuse straight after the transformer: the wires past the fuse are not counted. **Not fine.** A transformer that
feeds a coil straight: 1 is counted, whatever the wire's size.

**To put it right.** Draw the breaker or fuse, or name it in **Protected by**. When it is ahead of the incoming supply and on no
page, type its rating under **Protected at**.

**Settings.** **Protected at** in **Wiring ▸ Potentials**: once typed, what comes from that supply is no longer counted.

## Wires sized for the breakers they feed, not for the power supply

**What it means.** Some wires from a DC power supply are smaller than its output current asks for, because they feed breakers
only. They hold only while each breaker keeps its load under its In. A short circuit on such a wire itself is limited by the
supply alone, so keep them short.

**The rule.** One note for each supply that has such a wire, with the In of all the breakers those wires feed and the supply's
output current. When it holds is under
[Wire or cable rated below its protective device](#wire-or-cable-rated-below-its-protective-device).

**What it leaves out.** A supply whose output current is no more than its breakers together: its wires are sized for that
output. How long the wires are is not checked.

**Example.** -G01 gives 40 A and feeds two 6 A breakers: `Wires from -G01 are sized for the breakers they feed, 12 A together,
not for its 40 A output; keep them short.` With an output of 10 A there is no note, as 10 A is what the wires count.

**To put it right.** Nothing is wrong when the wires are short. Else size them for the whole output, or fit a breaker at the
supply. Ignore the row, or turn the check off, once you have looked.

**Settings.** None of its own.

## Fed by two protective devices

**What it means.** Current can come to the wire from two or more breakers, fuses or supplies. Opening one does not make it
dead, and what follows can carry what all of them let through together.

**The rule.** Every breaker, fuse, power supply and transformer is followed from its load side. Where the ways of several meet, the
wires and cables that lead on from there are sized for their In added up, and the row names them. How many terminals each passes on the
way makes no difference. The wire from one of them up to the place they meet is sized for that one alone.

**Exceptions.**

- *One behind the other.* A breaker with a contact round it adds nothing: all of it comes from the device above, which counts.
- *Devices on different potentials.* Breakers whose line sides are on `L1` and on `L2`, or on the mains and on a generator, can't
  both be closed on to one wire. Those on one potential are added up, and the largest of these sums counts. One whose line
  side has no named potential is added to each.
- *A cable.* Each core is taken by itself and the largest counts: cores on different breakers are not added up, and the row says
  which was used.
- *A wire between them with nothing connected to it but them* has no way on, so the larger In counts and the row names both.
- *Protected by*, typed on the wire or cable, counts alone.

**What it leaves out.** Which contacts are ever closed together. Two ways that can't both be closed, as with two contactors
that lock each other out, are not worked out: on one potential they count as if both were closed. The poles of one breaker wired in
parallel count its In once. A device with no readable rating is named and adds nothing; it has a row of its own.

**Fine.** A wire past one breaker. A wire of 24 A past -Q92, 10 A, and -Q93, 6 A, in parallel carries more than 10 + 6 = 16 A: the note stays, with no
error beside it. **Not fine.** One of 10 A there, enough for either breaker by itself: `L1-04 carries 10 A; -Q92, -Q93
feed it at once, 16 A together`, beside the note `L1-04 is fed by -Q92, -Q93 at once; sized for 16 A, all of them together`.

**To put it right.** Remove the second feed when it is a mistake. When it is meant, size what follows for the sum. When only one can
ever be closed, name the device that counts in **Protected by**.

**Settings.** None of its own.

## Device rating has no readable current

**What it means.** A device upstream of a rated wire has no current to compare with, so the wire is not judged.

**The rule.** A breaker or fuse needs its rating, a DC power supply its **Output current**, and a transformer its **Output
current** or its power, secondary voltage and phases. Blank phases count as one phase on a transformer with at most two
output points.

**What it leaves out.** Devices that no rated wire comes from.

**Fine.** `400/24 V` and `240 VA`: 10 A. **Not fine.** `240 VA` with no voltage: `-T01's secondary current is not known`.

**To put it right.** Type the missing value on the device.

**Settings.** None of its own.

## Protected by a device that is not a protective kind

**What it means.** The wire or cable was told by hand that a device protects it, and that device does not switch off an overload: a
contactor, a switch.

**The rule.** **Protected by** names a device that is no breaker, fuse, fuse bank, electronic circuit protector or DC power supply. Its
rating is still used when it has one.

**What it leaves out.** A fuse position of a terminal strip is a fuse. A transformer named so has the row too, as it limits no
current.

**Fine.** **Protected by** `-Q01`, a breaker. **Not fine.** `-K01`, a contactor: `24V-05 is protected by -K01 by hand; -K01 is not a
protective device`.

**To put it right.** Name the breaker or fuse, or clear **Protected by**.

**Settings.** None of its own.

## Wires with no rating data

**What it means.** What the wire can carry is not known, so it is not compared with what is upstream of it. A wire that is too
thin stays unseen.

**The rule.** Counted is each panel wire with no rating of its own, from its wire type or by hand, that comes from something
that gives it a current to be sized for: a protective device, a DC power supply, a transformer, or a supply that has a
**Protected at**. A cable or wire that is rated but lacks a value is counted too. All of them are one row.

**What it leaves out.** A project that rates no wire or cable has no row. Nor is a wire counted that comes from none of these, a
custom wire, or a cable with no rating.

**Fine.** A wire from the 10 A transformer `-T01` of a size with 16 A in its wire type: it is compared, 16 A with 10 A. **Not
fine.** The same wire of a type with no sizes, in a project that rates its other wires: `1 wire or cable has no rating
data`.

A wire whose type lacks what its amps rest on is in a row of its own, one for each wire type and size, that names the blank:

- no amps for the size: `Panel wire gives no amps for 2.5 mm²: wires with no rated current 4`;
- peak amps only, or whether they are continuous not said. A motor lead's 20 A peak says nothing of the 9 A it carries all day;
- the temperature the amps are for, or the highest the conductor may reach. Both are in the factor for the panel's temperature: 27 A
  at 30 °C in a 70 °C wire is 27 × √((70 − 40) / (70 − 30)) = 27 × 0.87 = 23.5 A in a panel at 40 °C, and with either blank no figure can be had.

**To put it right.** Give the size its amps and the wire type what they are for ([Wire types](../styles.md#wire-types)), choose a rating
table that has the size, or rate the wire by hand.

**Settings.** The wire types, in **Wiring ▸ Wire types**, and **Settings ▸ Panel and power ▸ Rating tables**.

## No rating table value for this subject

**What it means.** What the conductor carries is to come from the rating table, and the table does not say. So it is not
checked.

**The rule.** One row for each wire or cable, with what is missing: no table chosen, no size to look up, no row for that size,
method, insulation and number of loaded conductors, no factor for the temperature or the grouping, or no resistance for the volt
drop. The row also comes when it is not known how many conductors are loaded, two or three, as the supply is not typed. For a cable
above 16 mm² it says that the volt drop is not worked out.

**What it leaves out.** Subjects rated from the datasheet or by hand do not look up a capacity. A grouping given as a number of
circuits does need the table.

**Fine.** A table with the row `capacity,E,pvc,3,1.5,20` and a three-phase cable of 1.5 mm² on a tray. **Not fine.** The same cable in
4 mm², with no such row.

**To put it right.** Add the row, from a source you are licensed to use: ECAD ships no values. Or rate by the datasheet; **Use
Datasheet** does it where the type has a rated current.

**Settings.** **Rating table**, **Installation method**, **Field cable basis** and **Panel wire basis** in **Settings ▸ Panel and power ▸ Current and volt drop**
([Rating tables](../circuits.md#rating-tables)).

## Rating table rows not read

**What it means.** Some lines of your rating table are not in use, so values you think are there are missing.

**The rule.** One row for the chosen table, with how many lines do not read and the first of them with the reason.

**What it leaves out.** Tables that are not chosen, comments (`#`) and the header line.

**Fine.** `capacity,E,pvc,3,1.5,20`. **Not fine.** A line with a word where the amps belong: `Rating table 'My table': 1 row not read`
and which line.

**To put it right.** Correct the line in **Settings ▸ Panel and power ▸ Rating tables**.

**Settings.** **Rating table** in **Settings ▸ Panel and power ▸ Current and volt drop**.

## Rating table values out of order

**What it means.** Two values in your table contradict each other, most often a typing slip. A wrong value makes a thin wire pass.

**The rule.** The first pair found in the chosen table where:

- a larger size carries less than a smaller one, for the same method, insulation and loaded conductors;
- three loaded conductors carry more than two;
- the grouping factor rises with the number of circuits;
- the resistance does not fall as the size rises.

**What it leaves out.** Values that are wrong but in order. Only the first pair is named.

**Fine.** 20 A for 1.5 mm² and 27 A for 2.5 mm². **Not fine.** 20 A and 17 A: `capacity at 2.5 mm² is below 1.5 mm² (E, pvc, 3)`.

**To put it right.** Check both values against your source and correct the wrong one.

**Settings.** **Rating table** in **Settings ▸ Panel and power ▸ Current and volt drop**.

## Cables with no cable type (values assumed)

**What it means.** The cable's conductor and insulation are not known, so its rating rests on a guess.

**The rule.** One row with the number of cables that are rated and have no cable type. They are taken as copper, 70 °C, class 5.

**What it leaves out.** A cable with no type and nothing to rate it by: it is not rated.

**Fine.** -W01 with a cable type. **Not fine.** -W02 with only `3x1.5` and a rating table chosen: `1 cable has no cable type; Cu,
70 °C, class 5 assumed`.

**To put it right.** Choose the cable's type.

**Settings.** **Settings ▸ Wires and cables ▸ Cable types**.

## Cables with no known current and no device (no volt drop)

**What it means.** Nothing says how much current the cable carries, so its volt drop is not known.

**The rule.** One row with the number of rated cables that have a length, no current drawn, typed or from Power, and no protective device
found.

**What it leaves out.** Cables with no length are counted under **Wires and cables with no volt drop**. Wires are counted there
too.

**Fine.** -W01, 20 m, to a lamp of 0.5 A. **Not fine.** -W02, 20 m, to a device with no current and with no breaker drawn.

**To put it right.** Type the current of what the cable feeds, or the cable's **Current drawn**, or draw the breaker.

**Settings.** None of its own.

## Wires and cables with no volt drop (a value is missing)

**What it means.** The volt drop of these is not known, so a run that is too long stays unseen.

**The rule.** One row for each thing that is missing, with the number of wires, and another with the number of cables: the length,
the load's current, the size, a cable's rating table or its resistance, a wire's resistance or highest temperature in its wire type, a potential or its
supply. Sizes above 16 mm² are counted here,
as they are not worked out. The whole list, with what to do, is under [Volt drop](../circuits.md#volt-drop).

**What it leaves out.** Wires and cables with no rating data and no length. Returns and earths, which are counted with their line. A
cable that has a row of its own for what it lacks.

**Fine.** -W01 with a length, a size the table has a resistance for, a load and a supply. **Not fine.** Three with no length: `Cables
with no volt drop, no length: 3`.

**To put it right.** Fill in what the row names; a wire's resistance is in the size of its [wire type](../styles.md#wire-types). If you do not check the volt drop of panel wires, ignore the row.

**Settings.** **Rating table** in **Settings ▸ Panel and power ▸ Current and volt drop**.

## Cable rated below its supply's voltage

**What it means.** The cable's insulation is not made for the voltage on it.

**The rule.** The rated voltage of the cable, as `300/500 V`, is below its supply: the first figure against the voltage from a line to
earth, the second against the voltage between lines. The supply is the **Voltage** typed on the cable, else each supply its cores
are on or come from.

**What it leaves out.** A cable with no rated voltage, a potential with no supply typed, and one left out of the checks. A DC
voltage and a voltage typed on the cable are compared with the second figure only.

**Fine.** A 300/500 V cable on 400/230 V: 230 is within 300, 400 within 500. **Not fine.** A 300/300 V cable there: 400 V is above
300 V.

**To put it right.** Choose a cable type with a higher rated voltage, or correct the supply.

**Settings.** The supplies, in **Wiring ▸ Potentials**.

## Cable cores on different supplies

**What it means.** One cable carries two supplies, such as 230 V AC and 24 V DC. Every core then needs insulation for the higher one,
and signals can be disturbed.

**The rule.** The line potentials on the cable's cores have different supplies typed. The row names them. The volt drop is not worked
out, as it is not known which supply counts.

**What it leaves out.** Potentials with no supply typed or left out of the checks, and earths. That one cable is mixed is not said to
be wrong: it is a note.

**Fine.** Three cores on `L1`, `L2` and `L3` of one 400/230 V supply. **Not fine.** One core on `L1` and one on `24V`.

**To put it right.** Use two cables. When it is meant, type the cable's **Voltage** and **System** for the volt drop, and ignore the
row.

**Settings.** The supplies, in **Wiring ▸ Potentials**.

## Cable supply with no line-to-neutral voltage

**What it means.** The cable feeds a load from a line to the neutral, and the voltage between them is not typed. So it has no volt
drop.

**The rule.** The supply is typed with one voltage, `400 V 3~`, and the cable's circuit goes by the voltage to the neutral. ECAD never
works one out from the other.

**What it leaves out.** A cable that lacks something else first, such as its length: that is counted under **Wires and cables with no
volt drop**.

**Fine.** `400/230 V 3~ 50 Hz`. **Not fine.** `400 V 3~ 50 Hz`, and a cable with one line and N.

**To put it right.** Press **Open potentials** and type both voltages.

**Settings.** **Incoming supply** in **Wiring ▸ Potentials**.

## Rating value ECAD does not read

**What it means.** The panel temperature of a location box is not a temperature ECAD can use, so the wires there are rated at the
project's.

**The rule.** The **Panel temperature (°C)** of a location box is not a number from −40 to 90.

**What it leaves out.** A blank one: the project's temperature counts, and that is no fault.

**Fine.** `45`. **Not fine.** `warm`, from a file made elsewhere.

**To put it right.** Type the temperature in the box's Properties, or clear it.

**Settings.** **Panel temperature (°C)** in **Settings ▸ Panel and power ▸ Current and volt drop**.
