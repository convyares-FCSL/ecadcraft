# 093: Modular symbols, each put together from a head and what is added to it

**Status:** Draft. The heads, what is added to each and the symbols that stay simple are agreed with the owner (2027-01-02). So is
how it is stored. Nothing is built.

## Modular and smart

The owner's words (2027-01-02), and they are two different things:

- A **modular** symbol is put together: a person picks its head and adds to it, and the drawing and the terminal numbers follow.
- A **smart** symbol knows how it works in the simulation.

| | Smart | Not smart |
| --- | --- | --- |
| **Modular** | A relay with the contacts added to it | A black box |
| **Not modular** | An NO contact | A revision triangle |

This brief is about the modular ones. The symbol builder in the app says "Smart options" for what repeats and for the contacts that are added: by these words
that is modular, and its texts and its page change with this brief.

One symbol, not one for each type. The PLC builder is the model: there a person picks what a card has, and its drawing and terminals follow. No
maker is named. The safety relay was the first: a person picks its blocks (power, inputs, reset, feedback, outputs), which gives the expansion and
the delayed expansion too.

## The blocks of the safety relay

| Block | Choices | To start with | What is drawn |
| --- | --- | --- | --- |
| **Power** | none, DC, AC, AC/DC | DC | `A1` and `A2`, marked + and −, `~`, or `~/=`. None leaves them out |
| **Input** | none, single, dual (2 NC), dual (NC and NO), OSSD, two-hand | dual (2 NC) | The terminals of that input. Two-hand adds a mark for both at once |
| **Reset input** | none, automatic, manual; both say what they act on: rising edge, falling edge or pulse | manual, falling edge | A part of its own in the frame, with the reset terminals, the word for automatic or manual, and the sign of the edge or pulse |
| **Feedback** | none, in the reset input, its own input | in the reset input | In the reset input: marked there, with the same terminals, and offered only where there is a reset. Its own: a part of its own with `Y1` and `Y2` |
| **Bus link** | no, yes | no | A link at the side. It is a choice of its own: a relay can have inputs and a bus link |
| **Safety contacts** | 0 to 8 positions, each NO or NC, and each with no delay, off-delay or on-delay | 3 NO with no delay | The contacts, mechanically linked; a delayed one has its arc |
| **Auxiliary contacts** | 0 to 4 positions, each NO or NC | 1 NC | Set apart from the safety contacts |
| **Status outputs** (solid state) | none, 1, 2 | none | One terminal each, PNP |

A person picks them in this order, front to back. There are no ready-made relays to start from.

## What is refused

Nothing: a relay may have no safety contact at all, and what does not fit, such as feedback with a reset that is not there, is not offered.

## Terminal numbers

Given by the blocks (EN 50005); a person can type over each.

| Use | Numbers |
| --- | --- |
| Power | `A1`, `A2` |
| Inputs | `S11`/`S12`, `S21`/`S22`; for OSSD `S12`, `S22` |
| Reset | `S33`/`S34`, or `S34`/`S35` |
| Feedback | `Y1`/`Y2` |
| Safety contacts | By their place, 1 to 8: NO `13`/`14`, NC `21`/`22`; delayed NO ends in 7 and 8 (`37`/`38`), delayed NC in 5 and 6 (`45`/`46`) |
| Auxiliary | The next places after the safety contacts: NC ends in 1 and 2, NO in 3 and 4 |
| Status outputs | `Y32`, `Y35` |

## Drawing

- Every terminal is on the grid. The frame grows sideways with its contacts.
- Power, inputs, reset and feedback each have a part of the frame, with a line between them.
- From left to right: power; inputs, reset and feedback; the logic with `K1` and `K2`, and a two-hand mark; safety contacts in
  their order; auxiliary contacts and status outputs.
- Safety contacts have the bar of a mechanical link. A wider gap or a thin line sets the auxiliary ones apart.
- It is drawn whole in one frame, or as a head (power, inputs, reset, feedback, logic) with each contact placed by itself, joined by the tag.

## What it is tested with

| Relay | Power | Input | Reset | Feedback | Contacts |
| --- | --- | --- | --- | --- | --- |
| Emergency stop or guard | DC | dual (2 NC) | manual, falling edge | in the reset input | 3 at once, 1 NC |
| Expansion, wired | DC | none: its power is its input | none | its own | 4 at once, 1 NC |
| Expansion, on the bus | none | none, with a bus link | none | none | 4 at once, 1 NC |
| Delayed expansion | DC | single | none | its own | 3 delayed (off-delay) |
| Two-hand | DC | two-hand | none | its own | 2 at once, 1 NC |

A large relay on the market, read from its front, asks for more than the blocks above can give, apart from its contacts:

- 7 safety contacts and 2 NC after them (`81`/`82`, `91`/`92`): the blocks give these.
- **A second pair for the supply,** `B1` and `B2` beside `A1` and `A2`, with `B2` and the earth on one terminal. Not
  offered: it is rare on a relay with one safety function, and that is what this is.
- **The same terminal twice:** `S11`, `S12` and `Y1` each stand there two times. Not offered either.
- **More names:** `S37`, `S52`, `Y30` and `Y31`.

## What stands in the way today

- A symbol that grows today has **one** thing that repeats ([how](../design/symbol-builder.md)). This needs several blocks that are chosen apart from each
  other, so what is stored about a device grows. That is a change of the stored form.
- In a simulation a safety relay needs a supply and one channel or more, so the wired expansion,
  which has no channel, and the expansion on the bus, which has no supply, can't be tried yet.

## The same for every device with contacts or poles

The **head** is the symbol a person picks: it says what the device is and what it does. What is **added** to it is the modular part: its poles, and a
row of contact positions, each switched between NO, NC and change-over. Agreed with the owner (2027-01-02).

| Heads, each a symbol to pick | What is added | Replaces |
| --- | --- | --- |
| Relay or contactor; relay with AC coil; timer on-delay, off-delay, pulse; latching relay. The head of a latching relay says which coil it is: set, reset, pulse or reverse | NO, NC, change-over, at once or delayed | `coil`, `coil_ac`, `coil_on_delay`, `coil_off_delay`, `coil_pulse`, `coil_latching`, `coil_set`, `coil_reset` |
| Solid-state relay. The head is its input, A1 and A2 | 0 to 3 outputs, each NO. Starts with none, as a coil does | `ssrin` |
| Solenoid. The head says what it works (a valve, a proportional valve, something else) and whether it has one coil or two | DC or AC; spring return or stays, with two coils stays or spring to the middle; nothing, a diode or a varistor across each coil; an indicator lamp; 0 to 4 contacts that report its position. Starts as one DC coil with spring return and no contacts | `valve`, `valve2` |
| MCB, motor circuit breaker, MCCB, RCBO. The head says the trip in three boxes, None, Current and Thermal, where Current and Thermal can both be on; and for a trip, fixed or adjustable | 1P, 2P or 3P; with or without N; auxiliary contacts | `mcb1`, `mcb1n`, `mpcb3`, `mccb`, `rcbo2` and their sizes |
| RCD; switch-disconnector; fused switch-disconnector | 1P, 2P or 3P; with or without N; auxiliary contacts | `rcd`, `isolator`, `isolatorfuse` and their sizes |
| Fuse | 1P, 2P or 3P | `fuse` and its sizes |
| Push button; push button, latching | 1 to 8 contact positions | `pbno`, `pbnc`, `latchno`, `latchnc`, `latchnonc` |
| Emergency stop | 1 to 8 contact positions | `estop` and its sizes, `estop3` |
| Selector switch. The head says what turns it, a knob, a key or a hand lever, and has the list of switch positions | 1 to 8 contact positions | `sel`, `selnc`, `selnonc`, `sel3`, `sel3back`, `sel3back2`, `keyno`, `keynonc`, `swco` |
| Limit, interlock, float, pressure, flow and temperature switch | 1 to 8 contact positions | The NO and the NC of each |
| Safety relay | The blocks above | `safetyrelay`, `safetyhead` |
| Motor. The head says the supply: 3-phase, single-phase or DC; and for 3-phase, 3 terminals or 6 for star-delta | Nothing | `motor1`, `motor3`, `motor6`, `motordc` |
| Fan. The head says the supply: 3-phase, single-phase or DC | Nothing | `fan1`, `fan3` |
| Power supply. The head says the input (single-phase, 3-phase or DC), one or two of each output, and a DC OK contact or none, in any mix | Nothing | `psu`, `psu3`, `psuok1`, `psuok3`, `dcdc` |
| Power transformer. The head says single-phase or 3-phase, and whether the centre line between the windings goes to earth | 1 to 4 input windings and 1 to 4 output windings, each set by itself | `trafo3`, and `trafo` where it is for power |
| Control transformer. The head says an iron or an air core, and with an iron core whether the centre line goes to earth | 1 to 4 primary and 1 to 4 secondary windings, each with its taps; the windings of a side separate, in series or in parallel | `trafo`, `trafotap`, `trafoct` |
| PLC: five heads, CPU, bus coupler, IO, power supply and power feed. Each says its supplies, 0 to 2 earth terminals, and terminals at the top or the bottom | CPU, bus coupler and IO: up to 8 groups of IO, each with its kind, number of channels and wires; and, apart from them, up to 4 networks under Communication, each with its ports | `plcai`, `plcao`, `plccm`, `plccpu`, `plcdi`, `plcdq`, `plcim`, `plciol`, `plcpm`, `plcps`, `plcrtd`, `chai`, `chao`, `chdi`, `chdq`, `chiol`, `chrtd`, `chtc`, `chterm` |
| Black box. The head says its width and height, and how far apart its terminals are: 5, 10 or 20 mm | Terminals on each of its four sides, 0 to 24 a side and at least one in all. Starts with 4 at the top and 4 at the bottom | `blackbox` |
| Network switch | 1 to 32 ports in all, network (RJ45) and fibre; 1 to 4 power inputs, each none, DC or AC; an alarm contact. Starts with 5 network ports and one DC input | `netswitch` |
| Stack light. The head says its power: a common minus, a common plus, plus and minus for a base that is always powered, or independent, where each element has two terminals of its own | 1 to 8 elements, each a steady light, a flashing light, a buzzer or a horn; a light has its colour. Starts with red, yellow and green, steady, on a common minus | None: it is new, put together from `lamp`, `beacon`, `buzzer` and `horn` |
| Sensor with an electronic output. The head says proximity or photoelectric | 2, 3 or 4 wires; with 3 or 4, PNP or NPN; an NO or an NC contact, or with 4 wires both. Starts with 3 wires, PNP, NO | `prox2`, `prox3`, `photo3`, `photo4` |
| Resistance thermometer | 2, 3 or 4 wires | `rtd2`, `rtd3`, `rtd4` |
| Connector. The head says plug, socket, or plug and socket | Its type, its pins, an earth pin or none, an outline or none, and 5, 10 or 20 mm between pins | `pinpair`; `plug2`, `3`, `4`, `6`, `8`, `12`; `socket2`, `3`, `4`, `6`, `8`, `12`; `m12p4`, `5`, `8`; `m12s4`, `5`, `8`; `dsub9p`, `15p`, `25p`; `dsub9s`, `15s`, `25s` |

- **Contact positions** are the same on every push button and switch: 1 to 8, each NO, NC or change-over. A relay or timer has 0 to 8.
- **Switch positions** of a selector are a list too, up to 6. One of them is **Off**, numbered 0, and there is always one; each of the others is stay
  or spring return, numbered from the left. Off stands in the middle unless a person puts it elsewhere: 0-1, 1-0-2, or 0-1-2 with Off at the left.
  A spring turns the switch back towards Off, as far as the first position that stays. With three positions or more, a contact also says which
  positions work it, one or several. The positions it is closed in follow from that.
- **Latching relay:** each coil is placed by itself. Set and reset are two coils of one device, with one tag; the contacts are added at the set coil.
  Pulse is one coil that changes the contacts over each time. Reverse is one coil that sets one way round and resets the other.
- **To start with,** a relay or timer has no contacts: the coil is placed by itself, and its contacts are used elsewhere. A push button or switch has
  a single NO and the emergency stop a single NC, as their heads are never drawn alone. A contact that is added starts as NO.
  A selector has a knob and the positions 0 and 1, with no spring.
- **Breakers to start with:** an MCB is 1P, a motor circuit breaker and an MCCB are 3P; all three trip on current and thermal, with no neutral. No
  breaker, RCD or switch-disconnector starts with an auxiliary contact.
- No head needs a symbol of its own for "NO and NC": the contact positions say it.
- **Stay simple:** the plain and the delayed NO, NC and change-over contacts; the power contact of a contactor, in 3P and 4P only (`power`, without its
  1P and 2P); the output of a solid-state relay (`ssrout`), for one drawn where its circuit is; and the overload relay with its trip contacts.
- **Windings of a power transformer:** single-phase, each has two ends or a tap as well, and an output winding can have its centre tap to earth;
  3-phase, each is delta, star, or star with N.
- **Windings of a control transformer:** each has 0 to 5 taps between its ends, and a secondary can have its centre tap to earth. With two windings or
  more on a side, the head draws how they are joined: separate, in series or in parallel. A terminal can be named after its voltage.
- Both start with one winding on each side, no taps and no earth. The centre line to earth has a terminal of its own; an air core has no centre line.
- **PLC slot:** picked and built like the others, in the same place. Nodes, slot numbers, addresses, signals and the terminals of a part stay as they
  are ([how](../user/plc.md)); this is another way to choose what a slot has, not another way to keep it. A CPU or a bus coupler may have groups
  or none.
- **Supplies of a PLC slot:** `Us` feeds the CPU and the cards, `Up` the load. DC is `L+` and `M`; AC is `L` and `N`.

  | Slot | Us | Up | Earth, to start with |
  |---|---|---|---|
  | CPU, bus coupler | DC or AC | None, DC or AC | 1 |
  | Power feed | Passed through; new, DC; new, AC | Passed through; new, DC; new, AC | 1 |
  | Power supply | Its input is AC or DC; its output is `L+` and `M` | | 1 |
  | IO | Its own `L+` and `M`, or none | | None |

  A power feed draws each supply as a line along the cards. A new one ends the one before it and starts at its terminals; one passed through has none.
  A CPU, a bus coupler and an IO card can show the same two lines or not, and start without them. On a CPU and a bus coupler they start at its `Us`
  and `Up` terminals. On an IO card, each of `Us` and `Up` is passed through, as most cards do, or blocked,
  as some output cards do: a blocked one ends in the card, and goes on only from a power feed that starts a new one. The lines are at one height on
  every card, so that they meet from card to card.
- **Communication is a list of its own, beside IO, and there is no communication slot:** a communication card is an IO slot with no channels.
  Each network says its number of ports, 1 to 4, and how it is connected. On Ethernet, by RJ45, M12 or fibre: Ethernet, PROFINET, EtherCAT, EtherNet/IP, Modbus
  TCP, POWERLINK. The others, by
  terminals, D-sub or M12: RS-232, RS-422, RS-485, Modbus RTU, PROFIBUS, CANopen, DeviceNet, CC-Link, AS-Interface. The ports are named as the
  program names them now, `X1 P1` and `X1 P2`.
- The program's list of networks (`NetworkType`) has one word, Serial, for the RS ones, and none for plain Ethernet. They are to be added to it, and a
  network chosen here is the slot's network connection, not a second record of it.
- **Wires to a PLC channel:** each group says how many, and a channel has exactly those terminals. Channels wired another way are a group of their own;
  channels of one kind count on from group to group. An analogue input no longer always has `U+`, `U-`, `Uv` and `I+`.

  | Kind | 1 wire | 2 wires | 3 wires | 4 wires | Starts with |
  |---|---|---|---|---|---|
  | Digital input | `in` | `in` `L+` | `in` `L+` `M` | | 1 |
  | Digital output | `out` | `out` `M` | `out` `L+` `M` | | 1 |
  | Analogue input | `+` | `+` `-` | `Uv` `+` `-` | `Uv` `M` `+` `-` | 2 |
  | Analogue output | `+` | `+` `-` | | `+` `-` `S+` `S-` | 2 |
  | Resistance thermometer | | `I+` `I-` | `I+` `S-` `I-` | `I+` `S+` `S-` `I-` | 4 |
  | Thermocouple | | `+` `-` | | | 2 |
  | IO-Link | | | `C` `US` `M` | `C` `RES` `US` `M` | 4 |

- **Black box:** its size is typed, in steps of 5 mm, and starts at 25 by 15. It is never smaller than its terminals need: a size too small for them
  grows to fit, and goes back when they are taken off. Each side counts from the top or the left, so one more terminal moves none of the others on
  that side. The numbers run top, bottom, left, right.
- **Connector:** the types, their usual numbers of pins and the pins' names are those of `connector_families.csv`, as the connector builder has them. A
  pin of the socket is `S:1`, of the plug `P:1`. The other half can still be drawn on another page. Starts with a plain plug and socket of 4 pins.
- **The earth pin of a connector** is one more pin, on the end, labelled `PE` (`GND` in US): 4 pins and earth are `1`, `2`, `3`, `4`, `PE`. A type whose
  number of pins counts the earth says it apart: `3 + PE`. With the earth pin there are 64 pins at the most.
- The program finds the two halves of a connector by a symbol for each number of pins, so the connector commands change with this head. It takes
  the place of the one socket and one plug of the roadmap (SYM-74).
- **A single plug pin and a single socket pin stay simple** (`pinp`, `pins`), as the contacts do. So do the connectors in one piece: RJ45, USB and the
  socket outlet.
- **Solenoid:** a diode goes with DC only. The ISO picture shows the valve and its spring; the US one shows the coil, as now.
- **Signals stay simple.** The lamp, the beacon and the LED have a field for the colour, which may stay empty; the horn and the buzzer have none. Red, green,
  yellow, orange or amber, blue, white, or not said.
  ISO prints the code beside the symbol (`RD`); US prints the letter in the lamp, or beside the LED (`R`). A stack light has the same colours.
- **Sensor with an electronic output:** pin 4 is the NO output and pin 2 the NC one, so the number follows the contact. `PNP` or `NPN` stands beside the
  frame. With two wires the load is in line with the sensor, and there is neither.
- **Headings in the library:** the limit, interlock, float, pressure, flow and temperature switches are Process switches; the black box is under Generic.
- **Every symbol has its own version in ISO and in US,** and the US library is a library by itself: its symbol is a symbol of its own where the drawing is
  the same too. Neither is copied from the other when it is built, and a change to one does not change the other.
- **Still to draw,** in ISO and US: the DC fan, the power supply in one frame that fits every mix, and the transformer with more than
  one winding on a side.
- **Drawn, in ISO and US:** functional earth (the earth symbol under an arc, its terminal `FE`), connection to the frame, capacitor, polarised
  capacitor, potentiometer, inductor, LED, bridge rectifier, RC suppressor, surge arrester, ammeter, voltmeter, hour meter, current transformer, and USB-C
  in one piece, with its pins and with one cable.
- **Still to build: the revision triangle by itself.** The triangle of a revision cloud names the revision it marks; the one placed by itself does the
  same, so it is a mark of the program, as the cloud is, and no symbol file.
- **Still to draw in the library,** in ISO and US: the proximity switch with 4 wires, the photoelectric sensor with 2, and the pulse coil of a latching
  relay (ISO: `T` in the small box, beside `S` and `R`; US: `IR` in the circle and `IMPULSE` beside it).
- **How the US library draws them:** the AC coil (`AC` beside the circle), the pulse timer coil (`TR`, `ONE SHOT`), the reverse latching coil (`L/U`,
  `POLARIZED`), and the change-over contact with on-delay and with off-delay: one hinged arm at rest on NC,
  with an arrow that points the way the delayed movement goes: to NO for on-delay, to NC for off-delay.

## The symbols that are not modular

These are placed whole: 147 that are in the library and stay, and the revision triangle, still to build. A symbol is here or in the table of heads, never in both. A number says how
many symbols share the name.

| Group | Symbols |
| --- | --- |
| Basics | Resistor; Potentiometer; Capacitor (2); Inductor or choke; Diode; LED; Bridge rectifier; Varistor; RC suppressor |
| Contacts | Power contact; NO contact; NC contact; Change-over contact; NO, delayed (2); NC, delayed (2); Change-over, delayed (2); Solid-state relay output |
| Overload relay | Overload relay (3) |
| Protection | Electronic circuit protector (6); Surge arrester |
| Terminals | Terminal; PE terminal; Disconnect terminal; Fuse terminal (2); Two-level terminal (6); Three-level terminal (8); L/N/PE terminal (4); Sensor terminal (4); Sensor terminal, two decks (7) |
| Earth | Earth point; Protective earth; Functional earth; Connection to the frame; Earth bar |
| Meters | Meter (3); Current transformer |
| Single pins and one-piece connectors | Single plug pin; Single socket pin; RJ45 (2); USB (6); Socket outlet |
| Cable screens | Cable screen (5); Twisted pair |
| Sensors | Light barrier (2); Thermocouple; PTC thermistor; Transmitter (5) |
| Signals | Indicator lamp; Beacon; Horn; Buzzer |
| Drives and loads | Drive (3); Heater |
| Supplies and filters | Battery; UPS; Mains filter (2) |
| PLC points | PLC input; PLC output |
| References and marks | Revision triangle; Continuation (3) |
| Single-line | Drive; Heater; Load; Motor; Starter, reversing; Soft starter; Starter, star-delta; Starter, direct-on-line; Socket outlet; Contactor; Generic device; Fuse; Switch-disconnector; Fused switch-disconnector; MCB; MCCB, adjustable trip; Motor circuit breaker; Overload relay; RCBO; RCD; Surge arrester; Current transformer; Meter; Busbar; Change-over switch; Generator; Power supply; Incoming supply; Transformer; UPS with battery |

## How it is stored and when it is finished

**Each thing is said once.** What the device is goes on the device. What only this drawing of it shows goes on the placed symbol, in `draws`.

- **The choices:** the device gets one new optional field, `modular`, with a typed form for each family: the head's choices and the list of what is
  added. Left out means what the head starts with.
- **What already has a place stays there,** and `modular` does not repeat it:
  - the names of a switch's positions, its rest position and its springs in `behaviour`; Off is the rest position;
  - the positions a contact is closed in, in `closed_in`, by the number of the contact;
  - the groups of a PLC slot in `PlcSlot`, its networks in `network_connections`, and the pins of a connector in `Connector`.
- **Each added item keeps its number** when another is removed. The keys of its terminals come from that number, and the printed labels from its place.
- **`draws`** says which contacts, which coil and which half of a connector are drawn here, and looks: size, outline, spacing, top or bottom.
- **A contact of a selector placed elsewhere:** one of the head's contacts is named in `draws.contacts`, and its positions come from the device. A plain
  contact with the selector's tag says its own, in a new `draws.closed_in`. With three positions or more and nothing said, a check reports it and the
  simulation does not move it: it never guesses. A change to the switch's positions updates every contact in the same command.
- **Networks:** Ethernet, RS-232, RS-422 and RS-485 become types of their own, each with how it is connected, and `Serial` goes: in an older file it
  becomes Custom, named Serial. This is done apart from the modular symbols.
- **Connectors:** the commands go by what the placed symbol draws, its half in `draws`, and by the pins in `Connector`, not by which symbol it is. The
  earth pin is `earth_pin` on `Connector`, with the key `S:PE` or `P:PE`; the standard gives its label. The commands change first, with the symbols
  there are and the connector tests unchanged. Then the symbols are swapped.
- **Finished** means that every family in the table works on the page, in the contact lists, in the BOM and in the simulation, for both ISO and US,
  with tests.
- **All or nothing:** it is built on a branch of its own, `feature/smart-blocks`, after the other open jobs, with the old symbols taken out in the
  same branch. Nothing of it goes into the ISO set or the US library before that.

## Decided

- **The plain NO, NC and change-over contacts stay** (the owner, 2027-01-02), simple and quick to place. The modular relay, contactor and safety
  relay use those same contacts, their drawing and what they do in the simulation, and do not draw them again.
- **The two symbols there are now go** (`safetyrelay` and `safetyhead`) once this one is in (the owner, 2027-01-01). A project holds its own
  copy of each symbol it uses. Before they go, a test opens a project that has both, and shows that it draws, lists and simulates as before.
- **A wired expansion is worked by its power** (the owner, 2027-01-02): `A1` and `A2` are its input, and it has no `S` terminals. Its other
  terminals are the contacts (`13`/`14`, `23`/`24` and on) and the feedback.
- **No second supply pair** on a safety relay, and no terminal twice (the owner, 2027-01-02).
