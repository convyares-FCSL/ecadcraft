# The kinds of a simulation

Status: Agreed by the owner; the first circuit is being built (SIM-1; the [list of briefs](README.md) names its release)

**What it is for:** trying a circuit for faults in its logic and in its drawing before anyone builds it. It is not a perfect picture of the
electricity, and where the two pull apart the simple and clear way wins.

A simulation can only show what it has been told. This page fixes what a thing can be, what a person can do to it, and what it does then.
Every symbol has one of these kinds, if only passthrough. What has none is grey on the page and nothing flows through it.

## Two things are said, and nothing is guessed

1. **The kind belongs to the device**: a coil with contacts, a breaker, a load.
2. **The ways belong to each symbol**: which of its points are joined, and whether that way is open or closed at rest. A normally closed
   contact on page 7 has one way, 21 to 22, closed at rest. It moves with its device, on whichever page that is drawn.

A way is always one of: **always joined**, **open at rest**, **closed at rest**, **change-over** (common, closed side, open side). It is a
power way or an auxiliary one, and it moves **at once** or **after the device's time**.

Where a value comes from, first one found: typed on the device, then its part, then its symbol. No kind is ever read out of a name, a tag
letter or a point's number.

## The kinds

| Kind | What you can do to it | What it does | What it must be told | If not told |
| --- | --- | --- | --- | --- |
| **Passthrough** | Nothing | Joins its points, always | Which points | They stay apart, and it is grey |
| **Disconnect** | Open, close | Opens every way by hand and stays so; its auxiliary contacts move along. It never trips | Its ways | Grey |
| **Breaker or fuse** | On, off, trip, reset | Opens by itself on too much current, and says so. A fuse is replaced, a breaker switched on again | Its rating, its curve or range; what opens (below) | Switches by hand, never trips by itself, and says that |
| **Button or switch** | Press, hold, turn | Moves its contacts, then **springs back**, **stays** until pressed again, or **turns** through positions | Which of the three; for a turned one, the positions each contact is closed in | Springs back |
| **Sensor** | On and off, or a value | A contact, a switched output (PNP, NPN), or a signal (4 to 20 mA, 0 to 10 V, a temperature). One that needs a supply gives nothing without it | What it gives; the range of a value | A contact |
| **Coil with contacts** | A fault: welded, stuck | Its contacts move while its coil has its voltage. Or it **latches** (one coil sets, one resets), or changes over **at each pulse** | The coil's voltage | Pulls in at any voltage, and says that |
| **Timer** | As a coil | Its delayed contacts move after its time: **on delay**, **off delay**, **pulse** or **flashing**. It may have contacts that move at once too | Which one, and the time | 1 s, marked as not set |
| **Safety relay** | Reset is worked by its button | Its outputs close when both channels are made, the feedback loop is closed and the reset has come. They open when either channel does, and close again only after **both** have been open | One channel or two; reset by itself, by hand, or by hand when let go; feedback loop or not; which outputs are delayed, and by how much | Two channels, by hand when let go, with feedback |
| **Supply** | On, off | Gives its output voltage while its input is live, up to its current. The incoming mains has no input and is always there until it is lost | Its output voltage and current; for a mains, its potentials | Voltage from the potential it feeds; no limit on the current |
| **Load** | A fault: jammed, burnt out | Draws its current while it has its voltage, and shows it: a lamp lights, a valve opens, a motor turns | Its voltage, and its current or its power | Works, and its amps are left out |
| **Drive** | A fault | A load that needs its supply, its enable and a speed, and runs its motor up and down over a time. Its ready and fault contacts move. A soft starter is one without a speed | Its enable, speed, direction and safe-stop points; its times | Runs as soon as it is fed |
| **PLC output** | 0 or 1, or a value | Gives the supply of its group, or closes its relay contact, or gives its signal. Its card must have its supply | Known already from the slot | |
| **PLC input** | Nothing, only force | Reads 0 or 1, or a value | Known already from the slot | |

**Drawing only:** arrows to other pages and the marks on cables are no device. They are never grey and have no kind.

### Where one kind covers several devices

- **Breaker or fuse: what opens.** A breaker opens its own ways. An **overload relay** leaves its power ways joined and moves only its trip
  contacts (95/96 and 97/98): the contactor is what stops the motor. An electronic protector trips one channel by itself and is reset by its input.
- **Breaker or fuse: which contacts say what.** An auxiliary contact follows the switch, a signal contact moves only on a trip. Each contact
  says which it is.
- **An RCD** switches and trips when it is clicked. Leakage to earth is not worked out, so it does not trip by itself.
- **An emergency stop** is a button that stays, let go by turning.
- **A solid-state relay** is a coil with contacts. **A valve with two coils** is two loads.
- **A device with a second function,** such as a motor breaker with a release coil or a guard switch with a lock, has more than one kind, each on
  the symbol that draws it. That comes after the first circuits work.

## How it is worked out

- **The ground** is the wires as they are stored: each is one link between two points, so one can be cut. To these come the bridges, the jumper
  bars and every way that is closed at that moment.
- **A supply gives a voltage, a load is a resistance** worked out from its rating. Volts and amps follow for the whole circuit, so two coils in
  series get half the voltage each and neither pulls in, and a neutral that has come off shows what it does.
- **Three phases** stand 120° apart in the order of the project's potentials. So 400 V stands between two and 230 V to N, and a motor knows
  which way it turns.
- **A value goes over its wires.** A 4 to 20 mA signal is a current in its loop, held back by a resistance until the amps are right, so a
  loop that is open or has too much in it shows. A 0 to 10 V signal is a voltage behind 10 ohms. A sensor with two wires, marked + and -, is
  fed by its loop; one with a supply of its own has a third point, or two more that are marked. An input takes 250 ohms for a current and a
  megohm for a voltage, and reads what is there. A thermometer has no volts: its input reads it while every wire between them is whole.
- **Where a signal goes wrong it is said:** a loop that is broken, turned round or on an input for another signal, a sensor with no supply, an
  output that reaches nothing. What goes to a device nothing is known of is not judged.
- **It goes in steps.** Volts, then what moves because of them, then volts again, until nothing moves. A relay that switches itself off
  through its own contact is said to chatter; it never holds the program up.
- **Two sides of a supply joined with nothing between** is a short circuit. The smallest breaker in that way trips at once; with none, the
  supply says it is shorted.
- **It agrees with Calculations.** The current of a load, a rating and a supply's limit come from the same functions.
- **A potential drawn again on another page** with no wire to it is fed from where the potential is made, as the load list has it.
- **Nothing is live behind a grey device because of a name.** Any of its points can lead to any other, so a net behind it is dead even when its
  wires have the name of the one before it. It is said once, with all that is dead behind it. The same goes for a contact or an output of
  which only that is unknown, and for the channels of a safety relay, which have a voltage of their own.
- **A line behind a contact is no mains,** even with a supply typed: `24V_SAFE` behind a safety relay has what comes through it.

### The figures it starts with

Agreed as a start. Each can be changed for the project in Manage. Held against makers' data sheets, not against the standards themselves: the pull-in
at 85 %, letting go at 50 % (data sheets say 30 to 60 %), 1.13 times for a breaker (an overload relay trips somewhere between 1.05 and 1.2), and the 15 V
and 5 V of an input (a type 3 input already reads 1 from 11 V). Not found in a source yet: the multiples of the curves, and that of a motor breaker.

| What | Figure |
| --- | --- |
| A coil pulls in from | 85 % of its voltage |
| and lets go under | 50 % |
| A contactor moves in | 20 ms in, 10 ms out |
| A 24 V DC input reads 1 from, and 0 under | 15 V, 5 V; it stays as it was between |
| A load is too high, and says so, from | 110 % of its voltage |
| and breaks over | 130 % |
| A breaker holds up to | 1.13 times its rating |
| above it, it trips after | 5 s. A real one may take an hour, which nobody waits for |
| and at once from | 3, 5 and 10 times for curve B, C and D |
| A motor runs up in | 1 s |

The figures for signals, not found in a source yet: a sensor with two wires keeps 10 V for itself, an input for 4 to 20 mA has a broken loop
under 3.6 mA, and any input is past its end from 5 % over it. A thermometer with no range typed takes what its type can measure (Pt100: -200 to
850 °C) and begins at the low end.

### Sensors that follow a device

A sensor is switched by a person or a test. After the first circuits work it can also be told to follow a device: a flow switch that closes 2 s
after -M1 runs and opens when it stops. It needs three things told: the device, the time, and whether it closes or opens.

- They are told in the **setup** of a trial or of a test, with the supply, the figures that differ and how devices stand at the start. That is
  JSON beside the drawing; nothing of it is stored in the project.
- Closes or opens is said as **on** or **off**, as a click on it is: on is that it senses something. So a flow switch drawn with a contact that is
  closed at rest opens when the flow comes, and a contact drawn the wrong way shows.
- One with a value goes evenly to it in that time while the device runs, and as fast back to its low end when it stops.
- A motor runs until it stands still. A person's click on the sensor wins until the device starts or stops the next time.

### What it does not do

The starting current of a motor or a lamp, wave forms, leakage to earth, heat, and the PLC's own program. It says so in the guide.
Selectivity and real trip times come with the trip curves (CHK-52).

**A line drawn as a ring** has no wire on its last piece, as the program stores it. When a wire of that ring is cut, the far side goes dead in the
simulation, while in the panel the ring would feed it from the other side. The simulation says so at the cut until rings are stored.

## What the program knows already

| Kind | Built-in symbols | Known today | Missing |
| --- | --- | --- | --- |
| Passthrough | 61: terminals and their levels, connectors, bulkheads, pins | All of it (bridges) | |
| Disconnect | 2: disconnect terminal, 3-pole switch-disconnector | The terminal | The switch is stored as a hand switch like any button, with no poles |
| Breaker or fuse | 22: MCB, RCBO, RCD, motor breaker, overload relay, fuses, fuse banks, electronic protectors | Kind and rating | Which points make a pole; auxiliary or trip contact; the dial of a motor breaker (only its range is stored) |
| Button or switch | 4: push buttons, selector, change-over | Worked by hand | Springs back, stays or turns; positions |
| Sensor | 18 | What it senses and what it gives | Whether a PNP output is open or closed at rest |
| Coil with contacts | 10: coil, contacts, power contacts, SSR | Coil voltage, which contacts are its own | Latching, pulse |
| Timer | none | | All of it |
| Safety relay | none | | All of it |
| Supply | 3: power supply, transformer, PLC supply | Voltage and current | |
| Load | 7: motors, lamp, heater, valves | Ratings | |
| Drive | none | Only as a PLC slot, or as how a motor starts | All of it |
| PLC input and output | 20: channels, cards | Signal, terminals, commons and supply groups | A card with no groups set: its commons |
| Drawing only | 4: arrows, twist, screen | | |

151 in all. Whether a drawn contact is open or closed at rest is known for the built-in symbols only, from a table in the program. **An edited copy
of a contact has lost it,** and the symbol builder can't set it.

## What is to be stored

For whoever adds it to the file format (SIM-9); it can be read without the code. All of it is left out of the file when empty. A person can give
the same things for one trial already (`kinds` in the setup, [`commands.md`](../agents/commands.md#what-a-device-is)), in the same words, so
that what was tried can be stored as it is.

**Where each value is.** On the **symbol**: what is true of every device drawn with it. On the **part**: what a part number brings. On the
**device**: what is typed for one. The first one found counts, in the order device, part, symbol. Points are named by their key in the symbol, not
by their label: a label can be changed on one device.

### What a device is

| Field | On | Type | Left out when |
| --- | --- | --- | --- |
| Kind | symbol, part, device | one of: passthrough, disconnect, breaker, fuse, overload relay, residual-current device, button, switch that stays, switch that turns, sensor with contacts, sensor with a switched output, sensor with a value, relay, latching relay, pulse relay, timer, safety relay, drive, power supply, lamp, motor, load | the stored type says it already: a coil with contacts, a breaker, a motor. A symbol of which nobody has said it is unknown, and that must stay different from passthrough |
| Points by what they are for | symbol | for each role a list of point keys. Roles: coil, set, reset, supply, input, output, feedback, load points; a safety relay has one or two channels of two points each; a passthrough has groups of points it joins | the kind has none, or the symbol has only the points the role needs. Of a pair with a plus and a minus, the plus is first |
| Where the built-in symbol came from | symbol | library and symbol id, as today (`origin`) | never. Copies without it exist in older projects: the main switch and the motor breaker of one project had none, and are only known because the rest of the symbol is as the built-in one. Writing the origin back when such a project is opened or its symbols are updated would end that |

### Its ways

A list on the **symbol**, one row for each contact or pole. An edited copy of a built-in contact keeps the list, and the symbol builder can set it.

| Field | Type | Left out when |
| --- | --- | --- |
| Pole | `PoleKind`, as a contact list has it: open at rest, closed at rest, change-over | never |
| Points | two point keys; of a change-over the common, the closed side and the open side | never |
| Power | yes or no: a main pole, or an auxiliary contact | an auxiliary contact |
| Moves | with its device; on a trip only; never (the main poles of an overload relay); after its time | with its device |
| Closed in | the positions, counted from 0, in which a contact of a switch that turns is closed | any other kind |

### Its figures

| Field | On | Type | Left out when |
| --- | --- | --- | --- |
| Voltage it is made for | part, device | volts, AC or DC. Stored today for coils, loads, lamps, motors and sensors; new for a timer, a safety relay and a drive | not known: it works at any voltage, and that is said |
| What it draws | part, device | amperes, or watts; one of the two. As the voltage | not known: its amps are left out |
| Rated current and curve | part, device | as stored today for a breaker | not known: it never trips by itself |
| The dial of a motor breaker or an overload relay | device | amperes, within the stored range | the high end of the range counts, as today |
| Positions of a switch that turns | symbol, part | whole number, 2 to 64 | any other kind |
| Function of a timer | part, device | on delay, off delay, pulse, flashing | never for a timer |
| Time of a timer, or of the delayed outputs of a safety relay | device, part | milliseconds | not known: 1 s, marked as not set |
| Reset of a safety relay | part, device | by itself, by hand, by hand when let go | by hand when let go |
| A sensor's signal and measuring range | part, device | as stored today | as today |
| What a power supply gives, and its most | part, device | as stored today | as today |
| A drive | symbol, part, device | its enable, speed, direction and safe-stop points by role; its times up and down in milliseconds | any other kind. It cannot be given for a trial yet |

### Tests and setups (SIM-7, SIM-11)

These belong to the **project** and not to a device: they are a list beside the drawing, and changing one is no change to the drawing.

| Field | Type | Left out when |
| --- | --- | --- |
| Name of a test | text, no two alike in the project | never |
| Notes | text | empty |
| Repeat | whole number, 1 to 1000 | 1 |
| Steps | a list in order. Each does something to a thing, waits some milliseconds, or checks how a thing stands, with how long it has for that; a step can have a note | never |
| Setup of a test, and one shared by all | the five fields below | empty |
| – supply that comes in | a supply, as in the potentials table | as the drawing says |
| – start | steps that take no time | as drawn |
| – figures | a name and a number for each | as usual |
| – sensors that follow a device | sensor, device, milliseconds, and on, off or a value | none |
| – kinds | what a person gave for a symbol or a device, as above | none. It moves to the symbol or the device when it is stored there |
| Last result | passed or not, each step with its time and what was found, the notices, and the setup it ran with | never run |

**One thing to decide:** a test names its things by their tags, so it goes wrong when a tag changes. In the project the id of the device, the wire
or the potential, and of a channel its number, should be stored, with the tag only for a file that is given away.

Switch positions, cut wires and faults are never stored in the drawing. A test keeps its own (SIM-7).

**Until then** the simulation reads the kinds of the built-in symbols from a table of its own, made to be replaced. An edited copy, and any other
symbol of a person's own, is grey until its kind is given for the trial.

## Where it goes

`circuits/simulation/` in `ecad-electrical`, as the [decisions](../design/decisions.md) place all circuit calculations. The rules know nothing of
the screen, the clock or files: a step of time is handed to them. How it looks is SIM-3's.

## The first circuit

A motor with its breaker, its contactor, an emergency stop, start and stop buttons and an overload relay. It is right when:

1. Start pulls the contactor in, it holds itself, and the motor turns.
2. Stop, the emergency stop, the overload's trip and a lost supply each drop it, and none of them starts it again when it comes back.
3. Cutting any one wire of the control circuit stops the motor or keeps it from starting, or the simulation says which wire does not.
4. The amps on the motor's wires are those of Calculations.
5. A welded contactor keeps the motor running after Stop.
6. Over its rating, the breaker trips and says why. On 230 V windings, 400 V breaks the motor.
7. With two contactors for forward and reverse, the motor turns the other way; with both in, the breaker trips at once.
