# Checks: power and heat

What each check on power and heat means, in the order of the [list](../checks.md#power-and-heat). How the figures are worked out is
in [Power](../power.md). Every value in the examples is made up.

## Current drawn above the supply's capacity

**What it means.** The loads take more current than the breaker, power supply or transformer may give. A breaker trips, a power
supply's voltage falls, a transformer overheats.

**The rule.** The current the source's loads draw is more than its capacity. A breaker or fuse, and a transformer typed as `3~`, count their
most loaded line; a power supply and any other transformer count all their loads together. The capacity is the rated current,
less its derating: a breaker's In, what a channel of an electronic circuit protector is set to, a power supply's **Output current**, a transformer's **Output current** when typed, else its
power over its secondary voltage, or for `3~` over 1.732 times that voltage. Blank phases count as one phase on a transformer
with at most two output points.

**What it leaves out.** A source whose rated current is not known has a row of its own. A load whose current is not known counts
as nothing, and the row then says at least.

**Fine.** A transformer of 240 VA at 24 V gives 240 / 24 = 10 A, and its lamp takes 8 A. **Not fine.** The same transformer typed
as `3~` gives 240 / (1.732 x 24) = 5.77 A in each line, and 8 A on one line is over it. Nor is a lamp of 5 A on a channel set to 4 A: `-F01:1's loads draw 5 A; its
capacity is 4 A`.

**To put it right.** Choose a larger supply, move loads to another one, or correct the current typed on a load.

**Settings.** The [diversity groups](../power.md) of loads that are not all on at once.

## Supply above its warn level

**What it means.** The supply, breaker or fuse is near its limit. It holds now, with little left for another load or a warmer day.

**The rule.** The current its loads draw is more than the warn level of its capacity, and not more than all of it.

**What it leaves out.** A source over its capacity has the error in its place. A motor circuit breaker that feeds motors and nothing else: it is set
to the current they draw, so a load near its own is how it should be. Over its capacity it has the error.

**Fine.** A 3.4 A motor on a 4 A motor circuit breaker. 8 A from the 10 A supply -G01 is 80 %, not above it. **Not fine.** 8.5 A: `-G01's loads draw 8.5 A, 85 % of its capacity
of 10 A (warn at 80 %)`.

**To put it right.** Nothing is wrong yet. Choose a larger supply or move loads if more are to come.

**Settings.** **Warn when a supply is loaded to**, 80 % unless changed, in **Settings ▸ Panel and power ▸ Power and heat**. The
[diversity groups](../power.md) of loads that are not all on at once.

## Inrush above the supply's boost

**What it means.** When a load starts, the supply is asked for more than it can give for a moment. Its voltage dips and other devices
may reset.

**The rule.** The inrush is more than the source's **Boost (A)**. The inrush is what all its loads draw, plus the most any one of them takes
above that when it switches on: its **Inrush (A)** less its current drawn. With **Loads start** at `all`, every load switches on at once.

**What it leaves out.** A source with no boost typed. A load with no inrush counts at the current it draws when running. How long the
inrush lasts is not looked at.

**Fine.** -G01's loads draw 2 A, and its valve goes from 1 A to 2 A at switch-on: 2 + 1 = 3 A, within a boost of 3.5 A. **Not
fine.** The valve takes 3 A at switch-on: 2 + 2 = 4 A, `-G01's inrush is 4 A; its boost is 3.5 A`.

**To put it right.** Choose a supply with more boost, move the load, or let the loads start one after the other.

**Settings.** **Loads start** in **Settings ▸ Panel and power ▸ Power and heat**.

## Supply not checked against its capacity (a load's current is not known)

**What it means.** At least one load has no current, so nobody knows whether the supply is large enough.

**The rule.** One note for each source whose known loads are within its capacity, or that has no load with a known current. It also
comes for a source derated by a temperature that itself rests on such loads. A device that leads on to loads ECAD does not follow has
the row too, as more current is drawn from what feeds it than is counted.

**What it leaves out.** A source that is over, or near its limit, by the known loads alone has that row in its place.

**Fine.** Every load past -G01 has a current. **Not fine.** One of them has none: `-G01's loads draw at least 2 A, by those whose
current is known; not checked against its capacity of 10 A`.

**To put it right.** Type the current or power of the loads. **Show in Power** lists them, and which have no current.

**Settings.** None of its own.

## Load fed by two sources

**What it means.** Two supplies, breakers or fuses reach the same load. Switching one off does not make it dead, and each may push
current into the other.

**The rule.** The load is traced from two sources or more. Each counts it in full.

**What it leaves out.** A PLC slot's backplane is no second source. Whether a contact between them is open is not known: both ways
count as closed.

**Fine.** -H01 past -Q01 only. **Not fine.** Past -Q01 and -Q02: `-H01 is fed by -Q01 and -Q02`.

**To put it right.** Remove the second feed. When it is meant, as with two supplies for safety or a change-over, ignore the row.

**Settings.** None of its own.

## Load reached by no source

**What it means.** The load is wired, but nothing drawn feeds it. Its current is missing in every supply and breaker.

**The rule.** The load has a wire on it, and no source leads to it.

**What it leaves out.** A load with no wire yet. One past a device that ECAD does not follow, or on a potential that reaches no supply:
that device or potential has the row.

**Fine.** -H91 on a wire that comes from -Q03. **Not fine.** Its wire ends at an open terminal: `-H91 is reached by no source: its
current counts in no supply or breaker`.

**To put it right.** Draw the feed, or the reference arrow to it. When one of several supplies feeds the potential by name, set
its **Fed by**.

**Settings.** **Fed by** in **Wiring ▸ Potentials**.

## Supply with loads but no rated current

**What it means.** The supply or breaker feeds loads and nothing says what it may give, so it is not checked.

**The rule.** One row for each source with loads and no capacity: no In on a breaker, no **Output current** on a power supply, no
output current or power and voltage on a transformer.

**What it leaves out.** A project in which no source at all has a rated current: Power is then not in use, and has no rows about
loads.

**Fine.** -G01 with **Output current** 10 A. **Not fine.** -G02 with none, in the same project: `-G02 has loads but no rated current`.

**To put it right.** Type the rating on the device.

**Settings.** None of its own.

## Loads with no current data

**What it means.** These loads count as unknown, so the supplies above them are checked only in part.

**The rule.** One row with the number of loads under a source that have no current and no power. A power supply
under a breaker counts too, when it has neither an input current nor an efficiency.

**What it leaves out.** Motors that have a power have a row of their own. A load that no source reaches has one too.

**Fine.** A lamp with `2 W` at 24 V: 2 / 24 = 0.083 A. **Not fine.** A lamp with nothing typed: `1 load under a source has no current
and no power`.

**To put it right.** In Power, open each source marked `no load data` and type what its loads draw.

**Settings.** None of its own.

## Motor with no rated current

**What it means.** The motor's power is the power at its shaft, so by itself it does not say what the motor draws. The motor counts as
unknown.

**The rule.** One row for each motor under a source with a power, no rated current, and too little to work it out from: the voltage,
the power factor (none for a DC motor) and the efficiency are needed too ([A motor's figures](../devices.md#a-motors-figures)).

**What it leaves out.** A motor with no power either is counted under **Loads with no current data**.

**Fine.** A three-phase motor of 1.5 kW at 400 V, power factor 0.8, efficiency 85 %: 1500 / (√3 × 400 × 0.8 × 0.85) = 3.18 A. **Not
fine.** 1.5 kW alone: `-M1 has power but no rated current; type the plate current`.

**To put it right.** Type the current from the motor's plate.

**Settings.** None of its own.

## Potential with no supply typed

**What it means.** Loads on this potential that give only a power have no current, as the voltage is not known.

**The rule.** A source feeds the potential and no supply is typed for it.

**What it leaves out.** Returns and earths, potentials no source feeds, and those left out of the checks.

**Fine.** `24V` with `24 V DC`. **Not fine.** `24V` with none: the name alone says nothing. `24V has no supply typed; power on its nets
gives no current`.

**To put it right.** Press **Open potentials** and type the supply, or pick the **Incoming supply**.

**Settings.** The supplies, in **Wiring ▸ Potentials**.

## Potential nets reach no supply

**What it means.** Lines of this potential are drawn in places that nothing drawn joins to its supply. Their loads count nowhere.

**The rule.** One row for each potential, with how many of its nets are not joined to a source. They are taken as fed by the
potential's **Fed by** device, or by the one source that gives this potential elsewhere. The row comes when there is neither, or when
**Fed by** names a device that gives no supply. A net with only a breaker on it counts when a device that ECAD does not follow leads
to it from a source, such as a safety relay drawn as a plain box: volts typed on the potential do not make it a source there. **Power**
names the breaker under **no source reaches**, and the volt drop past it says **at least**.

**What it leaves out.** Potentials left out of the checks. A breaker on a potential that nothing drawn leads to: the incoming supply is
taken to come in there.

**Fine.** `24V` on two pages with an arrow between them, or with one supply that gives it. **Not fine.** `24V` from -G01 and -G02, and
a third page with no arrow: `24V: 1 net reaches no supply; set Fed by`. The same for `24V-S`, 24 V DC with a blank **Fed by**, from
-K10:14 to the breaker -Q05, with 24V drawn to -K10:13.

**To put it right.** Draw the reference arrow, or set **Fed by**.

**Settings.** **Fed by** in **Wiring ▸ Potentials**.

## Supplies feed each other in a loop

**What it means.** Going from supply to supply comes back to the first one. It is mostly a wire on the wrong side of a breaker.

**The rule.** A source feeds another that feeds the first, straight or through more. One draw is left out so that the sums end, and
all in the loop then read at least.

**What it leaves out.** Two sources side by side to one load are no loop.

**Fine.** -Q01 feeds -G01, and -G01 feeds -Q02. **Not fine.** -Q02 also leads back to what feeds -Q01: `-Q01 and -Q02 feed each other;
-Q02's draw on -Q01 is left out`.

**To put it right.** Find the wire that leads back, and take it to the right side.

**Settings.** None of its own.

## Power value out of range, not used

**What it means.** A figure in the file cannot be right, so the sums leave it out.

**The rule.** A power or heat value of a device, or a heat condition of an enclosure, is outside what ECAD lets you type: a
heat loss from 0 to 10 000 W, a current from 0.001 to 6 300 A, a temperature of an enclosure from −60 to 120 °C. The other limits
are in [Power](../power.md#what-power-reads).

**What it leaves out.** Values typed in ECAD: it refuses them there and then. So the row comes only with a file made elsewhere.

**Fine.** A heat loss of 12 W. **Not fine.** One of −12 W: `-G01's heat loss is out of range and is not used`.

**To put it right.** Type the right value in Properties, or clear it.

**Settings.** None of its own.

## Supply trace stopped at its bound

**What it means.** The supply feeds so much that ECAD stopped following it. What lies further on is not counted.

**The rule.** The trace of one source reached 4,096 nets.

**What it leaves out.** Everything past that point: the source runs at least what is shown.

**Fine.** Any usual panel. **Not fine.** A potential of thousands of separate lines joined to one source with no breaker between.

**To put it right.** Look for a join that should not be there, or draw the breakers that split the supply.

**Settings.** None.

## Power supply with no supply side

**What it means.** ECAD cannot tell which points of the power supply or transformer are fed and which give. So it feeds nothing in
Power, and draws nothing from what feeds it.

**The rule.** None of its connection points has a **Side**.

**What it leaves out.** Other devices: only a power supply's and a transformer's sides are read. With one point set the row goes, so
set them all.

**Fine.** -G01 with L and N as supply side, + and - as outputs. **Not fine.** -G01 with a symbol of your own whose points have none.

**To put it right.** Set **Side** in **Symbol properties ▸ Connection points**, or in the symbol itself, so that every copy starts
with it ([Draw a new symbol](../library.md#draw-a-new-symbol)).

**Settings.** None.

## Potential fed by a device that is gone

**What it means.** The potential was told which device feeds it, and that device is no longer in the project.

**The rule.** The **Fed by** of the potential names a device that is not there.

**What it leaves out.** A blank **Fed by**, and potentials left out of the checks.

**Fine.** `24V`, fed by -G01, which is in the project. **Not fine.** -G01 was deleted: `24V is fed by a device that is no longer in the
project`.

**To put it right.** Press **Open potentials**, and name another device or clear **Fed by**.

**Settings.** **Fed by** in **Wiring ▸ Potentials**.

## Heat loss above the enclosure's capacity

**What it means.** The inside gets hotter than its limit. Devices fail early, breakers trip below their rating and wires carry less.

**The rule.** The heat loss of every device at the enclosure's location together is more than the enclosure's capacity: (its W/K +
the fans' W/K) × (inside limit − ambient). A fan removes 0.335 W/K for each m³/h. A device's heat loss goes by how loaded it is
([Heat](../power.md#heat)).

**What it leaves out.** An enclosure with no heat conditions of its own. Devices with no heat loss typed count as nothing and have a
note. Sun, air conditioners and heat exchangers are not counted, and the temperature is the mean: it is warmer at the top.

**Fine.** 2.16 m² at 5.5 W/m²K is 11.88 W/K, a fan of 100 m³/h adds 33.5: from 35 to 40 °C it loses 45.38 × 5 = 226.9 W, and its
devices give off 120 W. **Not fine.** They give off 320 W: `+CAB1's heat loss is 320 W; its capacity is 226.9 W at 40 °C`.

**To put it right.** Add a fan or a larger one, take a larger enclosure, or move what makes the heat.

**Settings.** The enclosure's **Conditions**, else **Enclosure ambient (°C)** and **Enclosure inside limit (°C)**, 35 and 40
unless changed, in **Settings ▸ Panel and power ▸ Power and heat**. The heat-transfer table, which starts empty.

## Enclosure heat loss above its warn level

**What it means.** The enclosure is near its capacity, with little left for another device or a hotter day.

**The rule.** Its heat loss is more than the warn level of its capacity, and not more than all of it.

**What it leaves out.** An enclosure that is over has the error in its place.

**Fine.** 120 W of a capacity of 226.9 W: 53 %. **Not fine.** 200 W: `+CAB1's heat loss is 88 % of its capacity`.

**To put it right.** Nothing is wrong yet. Plan more cooling before you add to it.

**Settings.** **Warn when a supply is loaded to**, in **Settings ▸ Panel and power ▸ Power and heat**, the same as for supplies: 80 % unless changed.

## Enclosure not checked against its capacity (a load's current is not known)

**What it means.** Part of the heat follows from loads whose current is not known, so the enclosure may be hotter than it reads.

**The rule.** The heat worked out from the known loads is within the warn level, and a supply or breaker in the enclosure feeds a load
with no current.

**What it leaves out.** When the known heat alone is over the limit or the warn level, that row comes in its place.

**Fine.** Every load of -G01 in +CAB1 has a current. **Not fine.** One has none: `+CAB1's heat loss is at least 120 W, by the
loads whose current is known; not checked against its capacity of 226.9 W at 40 °C`.

**To put it right.** Type the current or power of the loads.

**Settings.** None of its own.

## Enclosure heater too small

**What it means.** On the coldest day the inside falls below what its devices may stand. Water can condense on them.

**The rule.** The heaters located in the enclosure give less than its W/K × (minimum inside − minimum ambient). Its devices and coolers are
taken as off, as they may be. A heater with no **Heater power (W)** typed gives nothing here, and is named when no other gives any.

**What it leaves out.** An enclosure with no minimum temperatures typed, or with no heat transfer chosen.

**Fine.** 11.88 W/K from −10 to 5 °C needs 11.88 × 15 = 178.2 W, and -E01 gives 200 W. **Not fine.** It gives 150 W: `+CAB1 needs 178.2 W
of heating; -E01 gives 150 W`.

**To put it right.** Choose a larger heater or add one, and give it the enclosure's location.

**Settings.** The minimum ambient and minimum inside temperature of the enclosure.

## Enclosure limit not above its ambient

**What it means.** The enclosure is asked to be no warmer inside than the air around it. Without a cooler that cannot be, however little
heat it makes.

**The rule.** Its inside limit is the same as its ambient or lower, and no air conditioner in it takes out more than the heat that comes in
through its surface and fans at that limit. A cooling power counts as in [Coolers and heaters](../power.md#coolers-and-heaters).

**What it leaves out.** No other heat check but the heater's and the missing heat losses is made while this stands.

**Fine.** Ambient 35 °C, limit 40 °C. Or limit 30 °C with 300 W of cooling stated at 30 °C inside: 11.88 W/K lets 11.88 × 5 = 59.4 W in, and
240.6 W are left for the devices. **Not fine.** 35 °C and 35 °C: `+CAB1's limit 35 °C is not above its 35 °C ambient`.

**To put it right.** Correct the ambient or the limit, or add an air conditioner with its figures typed.

**Settings.** The enclosure's **Ambient** and **Inside limit**, else those in **Settings ▸ Panel and power ▸ Power and heat**.

## Enclosure with no heat transfer chosen

**What it means.** How much heat the enclosure loses through its walls is not known, so its heat is not checked.

**The rule.** The enclosure has heat conditions, and no **Heat transfer**: neither an entry of the table nor a value in W/K.

**What it leaves out.** An enclosure with no heat conditions at all.

**Fine.** `11.9 W/K` typed, or an entry of 5.5 W/m²K. **Not fine.** Only an ambient typed: `+CAB1 has no heat transfer chosen`.

**To put it right.** Press **Choose heat transfer**. While the table is empty the row opens it: add the value your enclosure's
manufacturer gives, as ECAD ships none.

**Settings.** **Settings ▸ Panel and power ▸ Heat an enclosure loses**.

## Devices with no heat loss typed

**What it means.** These devices count as making no heat, so the enclosure reads cooler than it is.

**The rule.** One row for each enclosure with heat conditions: the number of devices at its location with no heat loss typed. A power supply
with an efficiency has its heat loss worked out, and is not counted.

**What it leaves out.** Devices that make no heat are counted too, until you type `0`.

**Fine.** A supply that gives 240 W at 90 %: 240 × (1 / 0.9 − 1) = 26.7 W. **Not fine.** Three devices with nothing typed: `+CAB1: 3
devices have no heat loss typed`.

**To put it right.** Type the **Heat loss (W)** from each datasheet, `0` where there is none.

**Settings.** None of its own.
