# The learning path

How somebody learns ECADCraft: one job that grows over three levels, the same job the US way, and short lessons that stand alone. This page holds the plan: what
each chapter teaches, what it uses of the program, and what has to be made for it. The lessons themselves will be user guides and videos.

**The goal:** somebody who knows electrics and has never used ECADCraft ends up able to do a real industrial job with it, from an empty project to a
set of drawings that a technician can build from, find faults with and change later.

**How it works**

- **One job.** Each level starts from the file the level before it ended with, and adds a revision. Nobody starts again.
- **Each level ends with something real:** an issued book. Its finished file is also a sample on Home, so there are no other samples to keep.
- **Use, make, prove.** Basic uses what the program comes with. Advanced makes things of one's own. Expert has the whole job, tested and handed over.
- **Every chapter** has the same form: what you will have at the end, a file to start from, the steps, what to look for, a file to compare with.
- **Parts are made up.** They are of a maker that does not exist, **ECM**, so no lesson depends on a real maker's data or permission.

| Level | The job | Ends with | Length |
| --- | --- | --- | --- |
| [Basic](#basic-a-motor-control-panel) | A control panel for one motor, both directions | Revision A, published | 8 chapters |
| [Advanced](#advanced-the-motor-drives-a-conveyor) | The motor drives a conveyor: field devices, guard, junction box | Revision B | 8 chapters |
| [Expert](#expert-plc-drive-and-the-full-pack) | A PLC and a drive take over | Revision C, the full pack | 7 chapters |
| [US](#us-the-basic-panel-again) | The Basic panel, drawn for the US | The same panel, side by side | 4 chapters |
| [One-offs](#one-offs) | Whatever one needs | | 6 lessons |

In the tables below, **Program** says whether ECADCraft can do it today: ✓ it can, **W** it is being built, **–** not started.

## Basic: a motor control panel

**The machine.** A 1.5 kW three-phase motor runs forward or in reverse. On a start button a horn sounds for 3 seconds, then the motor starts. A stop button
stops it. An emergency stop takes the power from the motor through a safety relay, and the motor stays off until it is reset and started again.

| It has | Tag | For |
| --- | --- | --- |
| Main switch, motor protection | `-Q01`, `-Q02` | Power in, and the motor |
| Safety contactor | `-K01` | In line with the other two, so that one welded contact does not keep the motor running |
| Contactors forward and reverse | `-K02`, `-K03` | Interlocked, electrically and mechanically |
| Relays: forward asked, reverse asked | `-K04`, `-K05` | Hold the request while the horn sounds |
| On-delay relay, 3 s | `-K06` | The start warning |
| Safety relay | `-K07` | Two channels from the emergency stop, manual reset, with the contactors' NC contacts in its reset circuit |
| Power supply 24 V DC, its protection | `-T01`, `-F01`, `-F02` | Control voltage |
| Stop, forward, reverse, reset, emergency stop | `-S01` to `-S05` | On the door |
| Lamps: power on, forward, reverse, emergency stop | `-P01` to `-P04` | On the door |
| Horn, motor | `-P05`, `-M01` | Outside the panel |
| Strips for power and control | `-X01`, `-X02` | Everything that leaves the panel |

The tags above show the idea; the sample has those that the program gives.

| # | Chapter | You learn | Uses | Program |
| --- | --- | --- | --- | --- |
| 1 | **Start the job** | New project, its number and customer, the title block, the cover, adding pages, saving (there is nothing to save) | Home, Draw, Settings | ✓, cover **W** |
| 2 | **Power to the motor** | Finding and placing symbols, drawing three wires at once, moving and turning, undo; the two contactors that swap two phases | Draw | ✓ |
| 3 | **The 24 V supply** | Supplies and potentials, an arrow to another page and following it | Draw, Settings | ✓ |
| 4 | **Control** | A coil and its contacts on other pages, the contact table, holding, interlock, a timer and the horn | Draw, Devices | ✓ |
| 5 | **Emergency stop** | A device with many terminals, two channels, the reset circuit. What it is for, in plain words; how to design safety is for Advanced | Draw | ✓ |
| 6 | **Terminals and the motor cable** | Placing terminals, the strip as a list, a cable by a slash, choosing its type | Terminals, Wiring | ✓ |
| 7 | **Try it** | Run, press a button, see what is live, **Why is it off?** | Simulation ▸ Live | ✓ |
| 8 | **Check and publish** | Wire numbers, checks, the parts list and the wire list, revision A, the book as a PDF | Checks, Devices, Release | ✓ |

**Pages:** cover, contents, power, 24 V supply, emergency stop, control, lamps and horn, terminals, panel layout, parts list.

**To make for Basic**

| What | Needed |
| --- | --- |
| Schematic (2D) | The finished project, and a start file for each of chapters 2 to 8 |
| Panel (2D) | One panel layout page, **given ready-made** so that the panel can be built. Drawing one is in Advanced |
| 3D | None |
| ECM parts | The 14 kinds marked B [below](#the-ecm-parts) |
| Symbols | All there. Each chapter names those it uses |
| Simulation | It must run as described: horn, 3 s, motor, both directions, never both contactors, and off at the emergency stop. Kept as tests, so that the sample can't break unseen |

## Advanced: the motor drives a conveyor

**The machine grows.** The motor turns out to drive a conveyor, and the customer wants more: a sensor at each end stops it, a guard over the drive end has a safety
switch, there is a control station beside the belt, and everything in the field comes through a junction box.

| # | Chapter | You learn | Uses | Program |
| --- | --- | --- | --- | --- |
| 1 | **Change an issued job** | Opening revision B, looking back through the History, comparing with what was issued, the marks round what changed | Release, History | ✓ |
| 2 | **The field** | Locations (`+CP1`, `+JB1`, `+FIELD`), location boxes, sensors, the guard switch. **Safety properly:** the risk assessment comes first, two channels, what a reset may do | Draw, Devices | ✓ |
| 3 | **Cables and connectors** | Cores, pairs and screens, plugs and sockets, a cable over two pages, the cable list | Wiring | ✓ |
| 4 | **Terminals in full** | Levels, jumper bars, accessories, spare terminals, and the strip as a diagram on a **strip page** | Terminals | ✓ |
| 5 | **Your own symbol** | Drawing it, its terminals, what it does in the simulation; its panel side: size, mounting, hole; keeping it in a library | Library | **W** |
| 6 | **Real parts** | Picking a part by its number, accessories, the purchase list | Devices, Library | – (SYM-10, SYM-35) |
| 7 | **The panel** | Plate, door and sides, rails, trunking, placing devices, does the door shut, the drilling drawing | Panels | ✓ |
| 8 | **Find a fault** | Cutting a wire, tripping a breaker, taking a supply away, the graph of what happened when; then revision B goes out | Simulation ▸ Live, Release | ✓ |

**To make for Advanced**

| What | Needed |
| --- | --- |
| Schematic (2D) | The finished project at revision B, and start files |
| Panel (2D) | The layout in full: plate, door, a gland plate, the junction box as a second enclosure |
| 3D | None |
| ECM parts | The 9 kinds marked A, with sizes, terminals, accessories and holes |
| Symbols | The one that chapter 5 makes: an ECM sensor splitter box that no library has, with its panel side |
| Simulation | The sensors and the guard work. Three faults with the answer to each |

## Expert: PLC, drive and the full pack

**The machine grows up.** A variable speed drive takes the place of the forward and reverse contactors, a PLC takes the place of the relays, and the two talk over a network.
The safety relay and its contactor stay.

| # | Chapter | You learn | Uses | Program |
| --- | --- | --- | --- | --- |
| 1 | **The PLC** | Nodes, slots and channels, signals, the I/O list, PLC pages | PLC | ✓ |
| 2 | **Drive and network** | A drive's terminals, the screened motor cable and its earth, the network page | Draw, PLC | ✓ |
| 3 | **Will it hold?** | A 24 V supply with a UPS, ratings, wire and cable sizes, volt drop, heat in the panel | Calculations | ✓ |
| 4 | **Single-line** | The same devices on one overview, with nothing drawn twice | Draw | **W** (DRW-24) |
| 5 | **The panel in 3D** | The cabinet in SolidCraft, which part is which device, and the layout back on the page | Panels ▸ 3D | ✓ |
| 6 | **Prove it** | Tests that are kept and run again, their results as a PDF | Simulation ▸ Manage | ✓ |
| 7 | **The full pack** | Labels for wires and devices, checks at nothing open, revision C, the whole book for the workshop and for the customer | Release | ✓ |

**To make for Expert**

| What | Needed |
| --- | --- |
| Schematic (2D) | The finished project at revision C, and start files |
| Panel (2D) | The layout with the drive, PLC, UPS and network switch, brought back from 3D |
| 3D | The cabinet as a SolidCraft design, with its plate, door, rails and trunking, **and a model of each ECM part in the panel** |
| ECM parts | The 8 kinds marked E, and a 3D model for every kind that stands in the panel |
| Symbols | All there but the single-line ones on the page, which come with DRW-24 |
| Simulation | The PLC played by hand, and a test for each thing the machine must do |

## US: the Basic panel again

The same panel and the same circuit, so that only the way of drawing is new. 480 V power, 24 V DC control. Each page stands beside its ISO page.

| # | Chapter | You learn | Program |
| --- | --- | --- | --- |
| 1 | **The standard and the sheet** | Picking US for a project, ANSI sheets and their title block, dates and inches | **W** |
| 2 | **Symbols and tags** | The same device in both, the US tag letters, NO and NC side by side | **W** |
| 3 | **Wires** | AWG sizes, the colours used for 480 V and for 24 V DC, conduit sizes | **W** |
| 4 | **The same book** | The parts list and the terminals, then publishing | ✓ |

It is drawn in the ordinary layout, as many US firms do. **Ladder pages** get a lesson of their own once the program has them (DRW-28).

**To make for US:** the finished project; US versions of the ECM parts (480 V, AWG clamps); nothing in 3D. It uses the US library, and copies no standard's text.

## One-offs

Each stands alone and starts from a finished file of the path. None is needed to go on.

| Lesson | You learn | Starts from |
| --- | --- | --- |
| **Try an idea without touching the job** | Branches and merge: a soft starter in place of the contactors, compared, then merged or left | Advanced |
| **Your own PLC program** | The drawing plays the machine for a real TwinCAT program | Expert |
| **The link to 3D** | The same as Expert chapter 5, for those who came only for that | Advanced |
| **Your company's library** | A company library on ISO or US, its title block and logo, its own types | Basic |
| **Bring in a list** | I/O, cable and wire lists from a spreadsheet | Expert |
| **Work with an AI agent** | Letting it read, letting it draw, seeing and undoing what it did | Basic |

## The ECM parts

ECM, the Electric CAD Monkey, is a made-up maker, with the monkey as its logo. Its library, `ecm.ecadlib`, is an ordinary maker's library: it also shows other people how to make one, and the program's own tests use it. Every data
sheet value is invented, is plausible, and is marked as made up. Nothing is copied from a maker.

**Each part has:** a part number, a description, its ratings, its terminals with their names, the symbols it is drawn with, its width, height and depth, how it is mounted, its hole if
it goes through a door, and its accessories. Those with a tick under 3D also get a simple model, drawn by us: the right size, its terminals and its front, no more.

| Kind | Level | Symbols | In the panel | 3D |
| --- | --- | --- | --- | --- |
| Main switch, 3-pole, door handle | B | `isolator3` | Plate and door | ✓ |
| Motor protection, 2.5 to 4 A | B | `mpcb3` | Rail | ✓ |
| Contactor 9 A, 24 V DC coil, 1 NO + 1 NC | B | `coil`, `power3`, `no`, `nc` | Rail | ✓ |
| Mechanical interlock for two contactors | B | An accessory | Between them | |
| Relay, 2 change-over, with socket | B | `coil`, `co` | Rail | ✓ |
| On-delay relay | B | `coil_on_delay`, `no_on_delay`, `nc_on_delay` | Rail | ✓ |
| Safety relay, two channels, manual reset | B | `safetyrelay` | Rail | ✓ |
| Power supply 24 V DC, 5 A | B | `psu` | Rail | ✓ |
| Circuit breakers, 1 and 2-pole | B | `mcb1`, `mcb2` | Rail | ✓ |
| Push buttons and lamps, 22 mm | B | `pbno`, `pbnc`, `lamp` | Door, 22.5 mm hole | ✓ |
| Emergency stop, 2 NC | B | `estop` | Door, 22.5 mm hole | ✓ |
| Terminals: feed-through, PE, fuse; end plate, end stop, jumper bar | B | `terminal_block` and its kinds | Rail | ✓ |
| Horn, 24 V DC | B | `horn` | Outside | |
| Enclosure 600 × 600 × 210, plate, rail, trunking, glands, motor cable, wires | B | | The panel | ✓ |
| Motor 1.5 kW | B, in the list only | `motor3` | Outside | |
| Inductive sensor, M12 | A | `prox3` | Field | |
| Photoelectric sensor, M12 | A | `photo4` | Field | |
| Guard switch, 2 NC | A | `interlocknc` | Field | |
| M12 plugs, sockets and ready-made cables | A | `m12p4`, `m12s4` | Field | |
| Multi-pole plug for the junction box | A | `plug8`, `socket8` | Side of the enclosure | |
| Junction box with its strip | A | | A second enclosure | |
| Sensor terminals, two-level terminals | A | `terminal_block_sensor`, `terminal_block2` | Rail | ✓ |
| Control station, 3 buttons | A | `pbno`, `pbnc` | Field | |
| Sensor splitter box, whose symbol the reader draws | A | Made in chapter 5 | Field | |
| PLC: head, 8 DI, 8 DQ, 4 AI | E | `plccpu`, `plcdi`, `plcdq`, `plcai` | Rail | ✓ |
| Drive 1.5 kW | E | `drive3`, `drivectl` | Plate | ✓ |
| Line filter | E | `filter3` | Plate | ✓ |
| DC UPS and its battery | E | `ups`, `battery` | Rail and plate | ✓ |
| Electronic protection, 4 channels | E | `ecp4` | Rail | ✓ |
| Network switch, 5 ports | E | `netswitch` | Rail | ✓ |
| Screened motor cable, network cable, screen clamps | E | | Rail | |
| Panel fan with filter | E | `fan1` | Side | ✓ |

**About 20 models in 3D,** all of them plain boxes with a front, made in SolidCraft. They are our own, so they may be given away with the sample.

## What has to be made, in order

| # | What | For |
| --- | --- | --- |
| 1 | **Basic's finished project,** with its tests in the simulation | The first public release |
| 2 | The ECM library with the parts marked B, and the picking of parts from a library | Basic's parts list, and trying the makers' packs |
| 3 | The Basic lesson: 8 chapters with a start file each, as a guide | After the release |
| 4 | Basic's videos, one for a chapter | After its guide |
| 5 | US, as it changes only the look | After Basic |
| 6 | Advanced: parts A, project, guide, videos | |
| 7 | Expert: parts E, the 3D cabinet and models, project, guide, videos | |
| 8 | The one-offs, each when its turn comes; the link to 3D first, as the plugin needs it | |

## Rules for everything made here

- **Somebody will copy it.** Each sample is drawn as a good engineer would draw a real one. An electrical engineer looks at each before it goes out.
- **Safety is shown, not promised.** No sample claims a performance level or that it meets a standard. Each says that a real machine needs its own risk assessment.
- A sample opens with no check open, or the lesson says why one is.
- Nothing in it comes from a real job, customer or maker.
- A lesson's pictures are made from its own file by a tool, so that they can be made again when the program changes.
