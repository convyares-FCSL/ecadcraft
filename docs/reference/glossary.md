# Glossary

The words ECAD uses in everything a person sees: button labels, prompts, replies, the hover lens, the panels and
the documents. Code, file and command names use the same words where noted.

## Where conductors land

These names hold in code as well as on screen.

| Word | In code | Means | Example |
| --- | --- | --- | --- |
| **connection point** | `ConnectionPoint` | A place on a device where a conductor's end can be attached: a coil's `A1`, a contact's `13`, a motor's `U1`, one level of a terminal block, and each pin of a connector. "Pin" is acceptable where space is tight. | `-K01:A1`; "end attached to connection point A1"; **Add Connection Point** |
| **terminal block** | `TerminalBlock` | One unit on the DIN rail, in the IEC 60947-7-1 sense. It may have several levels, each with its own connection points. On screen "terminal" may still stand for it where the meaning is clear; in code never. | `-X01:1` |
| **terminal strip** | `TerminalStrip` | One tagged run of terminal blocks side by side on a rail, with its accessories (end stops, plates, markers, jumper bars). | `-X01` with blocks 1, 2, 3 |
| **connector** | `Connector` | A plug or socket (or both halves that mate, or a bulkhead). Its pins are connection points. | `-X10` |
| **jumper bar** | `JumperBar` | A plug-in or screw part that joins terminal blocks of one terminal strip, or levels of one block: a part on the strip, not a wire. ECAD stores it on the strip as the ends it joins (`TerminalStrip.jumper_bars`), shows them as text (`1-4`, `7, 9, 11`) and draws it as a dashed line through the blocks on every page. A wire between two blocks is a **bridge**; levels the block joins itself are an **internal bridge**. | `-X01` 1-4 |

**"Terminal" alone is never a code word:** a type, field, module, file or function says `ConnectionPoint`,
`TerminalBlock` or `TerminalStrip`, whichever it means. **Link** is not the word for a jumper bar, a bridge or an internal bridge.

**In code and files** the connection point is `ConnectionPoint` / `ConnectionPointId`, its ops
`AddConnectionPoint` and `RemoveConnectionPoint`, its file chunk `connection_point`, the command
`addconnectionpoint`, and JSON parameters and answers say `connection_point(s)`. A terminal strip is a device
whose type is `DeviceType::TerminalStrip`; its blocks are its positions, and its jumper bars are `TerminalStrip.jumper_bars`
and the parameter `jumper_bar`. Cross-references are `references` (commands `references`,
`cablereferences`). A device is `Device` / `DeviceId`, with the ops `CreateDevice`, `DeleteDevice`,
`SetDeviceDefinition` and `ModifyDevice`; what it is lives in its `DeviceType`. A conductor is a `Wire` /
`WireId` in code, its ops `CreateWire`, `DeleteWire` and `ModifyWire`, its file chunk `wire`; JSON parameters and
answers say `wire(s)`, and a device is `device(s)`. A `ConductorId` is the conductor's lasting
identity, kept when its wire is rewritten (its `WireId` changes), and `NumberBy::Conductor` numbers by it.

## Devices and what draws them

| Word | Means |
| --- | --- |
| **device** | A real part with a tag (`-K01`), its properties (description, manufacturer, manufacturer part number, location `+`, function `=`), its type (`DeviceType`: power supply, protection, switching, …) and its connection points. A device without a tag (an outline converted with **Convert to Component**) is listed under "No tag". In code: `Device`. |
| **symbol** | The drawing of a device, or part of one, on a page: a coil, a contact, a terminal block. One device can be drawn by several symbols on several pages (`-K01`'s coil on page 2, its contacts on pages 2 and 3). |
| **representation** | The model's link between a subject (a device, a conductor, a cable) and what draws it on one page: a symbol, a drawn outline, a wire's route, a cable's slash or reference. |
| **definition** | A symbol's shape and its connection points, embedded in the project (82 symbols come built in). |
| **change-over contact** | A contact with a common, a normally-closed and a normally-open point: `-K01:11`/`12`/`14`. |
| **switch-disconnector** | A switch worked by hand that also isolates: the main isolator (`-Q01`). Search finds it as "isolator" or "main switch". |
| **motor circuit breaker** | A breaker set to a motor's current within its range, which also trips on overload (`-Q12`, `2.5–4 A, 50 kA`). "MPCB" is acceptable where space is tight. |
| **overload relay** | A thermal relay set to a motor's current; it opens its own NC contact, not the circuit (`-F10`, `2.5–4 A, class 10`). |
| **fuse bank** | One device holding several fuses fed from one supply point, with a connection point and a rating per fuse: `-F01:L+`, `-F01:3`. |
| **electronic circuit protector** | One device with one feed and several channels out, each an electronic trip set to a current of its own: `-F01:L+`, `-F01:3`. "ECP" is acceptable where space is tight. |
| **fuse terminal block** | A fuse in a DIN-rail terminal housing, placed as a protection device of its own (protection type `FuseTerminalBlock`): `-F02`. A terminal strip can also hold fuse positions (terminal block type fuse), each with its own rating. |
| **connector half** | The plug or the socket side of a connector, drawn as a body with one connection point per pin. Mated pins of the two halves are one net: `-X03:1`. |
| **bulkhead** | A connector through a panel wall; each pin is one connection point that wires reach from both sides: `-X04:1`. |
| **sub-part** | A device that belongs to another device and is named by it, with no tag of its own: a sensor's connector `X01` prints as `-B07 X01`. It can have sub-parts of its own. In code `PartOf` on the device. |

## Connections

| Word | Means |
| --- | --- |
| **conductor** | One electrical connection with two ends, A and B, each attached to a connection point or loose. The model object behind a wire. |
| **wire** | A conductor as drawn: its route on a page. Continued on another page, the same conductor has a route there too. |
| **net** | Everything electrically joined: connection points linked by conductors, reference arrows with the same name, and bridges inside a device. Derived from the attachments, never stored; crossings never join; a line that ends on another line (a T) joins it. |
| **junction** | The dot drawn where a line ends on another line (a T). Drawn from the lines, never stored, and not a connection point. |
| **reference arrow** | An arrow where a net leaves a page. It is one net with the arrow it is linked with, or else with every arrow of its name (`24V`). Files and commands call it `continuation`. |
| **potential** | What a wire carries for numbering and defaults: `L`, `L1`…`L3`, `N`, `PE`, `24V`, `0V`. It sets the number prefix and the wire: its type, colour and smallest size. Several nets share one potential (`24V-01`, `24V-02`). |
| **wire number** | The number a net carries and every one of its conductors shows (`24V-07`). Automatic, or **fixed** by hand. Stored on the conductors once issued, so adding a wire never renumbers others. |
| **wire type** | The wire as its maker sells it: one insulation, in many sizes, each size with its figures and the colours it is sold in. A potential names the one its wires take; a wire can be given another. One is built in, **Panel wire**, with no figures; standards and projects add their own. How its line and its label look is part of it: there is no separate wire style. In code the record is a `WireType`; a wire's choice is `wire.type`. |
| **cable** | A group of conductors that run together (`-W01`), made with a slash across their wires. Its members are its **cores**. Cable and device tags share one namespace. |
| **core** | One conductor of a cable, with its core number or colour (`1`, `BK`). |
| **not drawn** | A cable built in Project ▸ Cables that has no wires and no slash yet. It is shown as `not drawn`, never as an error. |
| **assign** | Make wires the cores of an existing cable, by slashing them or with **Add to cable**. |
| **planned end** | Where each end of a cable is meant to be, as a function and location (`=PUMP +CAB1` at the From end), set before it is drawn. |
| **gland** | The cable gland at an end of a cable. A **gland type** (`GlandType`) is a library entry: its gland size (`M20`), the cable diameters it takes, whether it is for shielded or armoured cable, and its part. An end's gland is **picked** by hand, **chosen by rule**, or there is none (`EndGland`). |
| **custom type** | The values typed for one cable, one wire or the gland at one cable end, instead of a type from the list: a style record of the kind `custom` (`RecordKind`), on no list. **Save as type** names it and puts it there. |
| **shield connected inside** | A cable end whose shield is joined to earth inside the enclosure, not in the gland. |
| **drawing order** | Page in book order, then column, then row of the sheet grid, then top to bottom and left to right inside a cell. Renumber and Finalise number in it. |
| **fixed** | A tag or wire number chosen by hand that Renumber and Finalise never change (`F`). Typing a tag fixes it. |
| **provisional tag** | A placeholder tag (`-K?3`, `-W?1`, wire `24V-?`) that **Finalise numbering** replaces. Not issued. |
| **cable reference** | Where a cable leaves one page (To) or arrives on another (From), linked to its other end and shown as the other end's page and zone on its sheet (`105/B3` in a new project). An end with no other end is an **orphan** (`?`). |

## Pages

| Word | Means |
| --- | --- |
| **page** | One drawing sheet of the project. Exactly one is the **active page**, shown and editable in the page window. |
| **page number** | The number a page is shown with, chosen by the designer (`100`, `105a`) and kept when the page moves; a page without one shows its position. |
| **page kind** | Where a page's content comes from: **Drawn** (a person draws it), **Panel layout** (one enclosure, to scale), or one of the generated kinds, named as it is (`Cover`, `Contents`, `Terminal plan`…). Set when the page is made and never changed. |
| **page type** | How a page looks and which rules it follows: its sheet, frame, title block, zones, and whether it is checked and numbered. **Schematic**, **Single-line**, **Plain**, **Report**… or one the project adds. A drawn page can have any of them, so a page is called schematic only when its type is meant. |
| **folder** | A named group of pages in the Pages tree; folders nest (at most 8 deep). Within a folder, pages come before sub-folders. |
| **sheet** | The paper a page is drawn on (A3 by default; A4 to A0, a US size or a custom one, landscape or portrait), with its **frame** and grid. The paper's bottom-left corner is the drawing's origin. |
| **frame** | The border inside the paper's margins, divided into zones: **columns** from the left and **rows** from the top, over the whole frame. A new A3 project numbers columns `1`–`8` and letters rows `A`–`F`; the sheet can letter or number either. |
| **column**, **row** | The frame's zones, used in reference texts. A new project writes the page, then the zone, letter first: `105/B3` is page 105, row B, column 3. The reference style can also be `105-B-3` or `/105.3` (page and column). |
| **title block** | The box along the bottom of the frame showing the project's and the page's facts and the revisions. Derived from the properties, never drawn by hand. |
| **revision** | One step in the project's release history (`Rev A`, `B`…), with its date, description, who drew, checked and approved it and when. Users only ever see "revision", never "version". |
| **checkpoint** | A point in the project's history that someone named (History ▸ Mark a checkpoint) to compare with or come back to. Not issued, and not a revision. Never called a "version" on screen (that word belongs to symbols). |
| **issue** | Releasing a revision: its fields are fixed and the project as it is then can be reopened read-only (**Reopen**). Undoing an issue asks first. |
| **release** | Issuing a revision and writing its outputs to one folder. Also the folder itself. |
| **release folder** | `release/Rev B/` beside the project file (by default): the PDF book, the CSV lists, the check rows accepted at release and `release.json`, all stamped `Rev B`. Outside the project file. |
| **pre-release check** | The Checks of the state about to be issued, grouped for a release and shown before anything is written. |
| **release gap** | A warning a release lists but does not stop for: open ends, orphan reference ends, provisional tags and wire numbers, `?` parts. |
| **preview** | A read-only view of another page, for checking a reference's other end. |
| **generated page** | A page whose content ECAD draws from the project (cover, contents, revision list, parts list). It has a number, description and folder like any page; nothing on it is stored. |
| **sheet** (of a page) | One printed A3 (or other) sheet. A generated page whose table does not fit continues on more sheets of the same page; Total counts sheets. |

## Locations, functions and reports

| Word | Means |
| --- | --- |
| **function** | What a device is for (`=F1`, `=PUMPS`), the IEC 81346 `=` aspect. Stored on the device and set by you; a function box or page function proposes it when you place or move a symbol. Functions are a tree: one can be inside another. Renaming one in Devices ▸ Structure renames it everywhere. |
| **location** | Where a device physically is (`+CP1`, `+FIELD`), the IEC 81346 `+` aspect. Stored on the device and set by you; a location box or page location proposes it when you place or move a symbol. A part of a device (a connector half, a field device's cabinet-side terminal blocks) may have its own. Locations are a tree: one can be inside another. Renaming one in Devices ▸ Structure renames it everywhere. |
| **full designation** | A location or function with every level above it, from the top down: `+SITE+ROOM+CP1`, `=PLANT=PUMPS`. What is shown and typed; never stored. |
| **level** (of a designation) | One location or function of the tree, named by its own tag (`+CP1`). At most 8 levels deep. A terminal block's level is another thing (below). |
| **revision cloud** | A closed outline of arcs round a change, with a triangle that names the revision it marks. |
| **location box** | A dash-dot rectangle or closed polyline on a page, labelled with its location (`+…`), its function (`=…`; then also called a function box) or both. It proposes its location or function for the symbols placed or moved into it; it never changes a device by itself. Innermost wins. |
| **device outline** | A frame on a page round what belongs to one device (a drive drawn in pieces, a PLC card's channels), carrying the device's tag. A drawing aid: not a symbol of the device and not a second device. |
| **node overview** | A PLC node's slots side by side, each with its type, its tag and the page it is drawn on. The PLC nodes page has one of every node; one put on a drawn page is a drawing aid: not a symbol of the node, and it joins no wire. |
| **report** | A table derived from the project (BOM, wire list, cable schedule). Its rows are never stored. What a list of wires, cables, cable types, wire types, connector pins, parts or fuses shows (`Report`: columns, filter, sort, group and place) is stored once it is changed from the ready-made one. What is chosen on the list on screen is the person's own and changes a report only by **Add to project** or **Update page**. |
| **Print Book** | One PDF of every page (or a folder, or a page list) in book order, generated pages included. |

## Terminal strips and cables

| Word | Means |
| --- | --- |
| **bridge** | A wire whose two ends are on two terminal blocks of one strip (`-X01:3–4`). Derived: nothing says "bridge" in the file. The wire report shows it as `Bridge -X01`. |
| **clamp** | One place a conductor lands on a level of a terminal block, numbered 1… in the order of its symbol's points (`.1.2`: level 1, clamp 2). A level has two: clamp 1 on the top or left of its symbol, clamp 2 on the bottom or right; a block drawn with a point on each side of its circle has N and W on clamp 1, S and E on clamp 2. A terminal block has no inside or outside: the terminal plan lists each conductor under the clamp it lands on. |
| **spare terminal block** | A position the strip offers (**Terminals offered**, `12` or `12+2PE`) that no terminal block symbol draws yet. |
| **core offer** | The cores a cable has: its **Cores** (`7`, `7G`, `5X`, `BN,BK,GY,BU,GNYE`), else read from its type (`7G1.5` → `7G`: cores 1–6 and green-yellow). Cores of two sizes are written `4G2.5+2x1.5`, and the sizes are the cores' own. |
| **used / spare / over core** | A core a wire of the cable takes / offered and not taken / a wire beyond the offer. A new wire added to a cable takes the next spare core. |
| **terminal plan** | Per strip, one row per position (drawn and spare): each clamp's targets, wire numbers, cables and cores, jumper bars, bridges and place. Derived, shown in Reports ▸ Terminals and on a generated **Terminal plan** page. |
| **terminal list** | A report: one row per terminal of every strip, with what lands on each clamp at its two sides, a line for each wire. |
| **device list** | A report: one row per device, drawn or not, with its part and where it is drawn. |
| **connector plan** | The report with a row for each pin of a connector: what lands on its socket at the left, on its plug at the right. |
| **cable schedule** | The report that lists every cable with its type, part, cores, used and spare, its two ends and its length. Each cable's cores are a file of their own. |

## Panel layout

| Word | In code | Means |
| --- | --- | --- |
| **enclosure** | `Enclosure` | The cabinet or box at one location (`+CP1`): its outer size, its mounting plate and its door. At most one enclosure per location entry. |
| **mounting plate** (plate) | `Face::Plate` | The plate inside the enclosure that rails, trunking and devices are fixed to, drawn seen from the front. |
| **door** | `Face::DoorOutside`, `Face::DoorInside` | The enclosure's door, seen from outside (as the operator sees it): pilot lights, push buttons, meters, the handle; or from inside, where they are wired. |
| **wall** | `Face::is_wall` | The left side, the right side, the top, the bottom or the back of the enclosure, seen from outside or (but for the back) from inside. |
| **face** (side) | `Face` | One of the twelve sides things are placed on: the plate, and the door and the walls from outside and from inside. Every position on a panel layout page is in millimetres on one face, from its bottom-left corner. |
| **panel layout page** | `PageKind::PanelLayout` | The page that draws one enclosure at a scale (`1:4`): whole faces, or a part of one. One of an enclosure's pages is its **overview**, which holds the footprints. |
| **view** | `View`, `ViewSet` | One face as a page of whole faces shows it. The person ticks which a page has; their order is fixed. |
| **footprint** | `Role::Footprint` | A device's outline on a panel layout page, at its real size: another representation of the same device, never a second device. |
| **depth view** | `View::Depth`, `DepthFrom` | The cabinet cut open, seen from its left or right: the plate, the door and what stands on both, worked out from sizes. |
| **plate to door** | `Enclosure::room` | The room inside an enclosure: from the front of the mounting plate to the shut door. |
| **depth behind** | `Datasheet::behind` | How far a device in a door or a wall reaches behind it; datasheets call it the installation depth. |
| **panel item** | `PanelItem` | Something drawn on a face that is not a device: a rail, a trunking run, a cut-out, a fitted plate or a dimension. |
| **rail** | `PanelItemKind::Rail` | A DIN rail run (TS35 × 7.5, TS35 × 15, TS15). Devices that mount on a rail sit on it. |
| **trunking** | `PanelItemKind::Trunking` | A wiring duct run with a width, a depth and a type (slotted, closed, tray). |
| **cut-out** | `PanelItemKind::CutOut`, `Datasheet::cut_out` | A hole in the plate or door: drawn by hand (fan, handle, the opening behind a gland plate) or from a door device's datasheet (a 22.5 mm push-button hole). |
| **fitted plate** | `PanelItemKind::FittedPlate`, `PlateUse` | A loose plate screwed to a face: a **gland plate**, a **connector plate** or a **side mounting plate**. What is put on it names it and moves with it. |
| **datasheet values** | `Datasheet` | The typed values from a device's datasheet that the drawing and Power need: its size, how it mounts, its door cut-out, a terminal strip's pitch, and its power values. Typed on the device until the parts catalogue. |
| **consumable** | `OnBom::Consumables` | What is cut or used up and bought for the job, listed in the BOM's own group: a rail, trunking run, busbar and the ferrule of a wire's size by what they are, anything else by its tick (labels, cable ties). |
| **stock length** | `PartLine::stock_length` | The length one piece of a part is sold in, when it is cut to length: a 2 m DIN rail. The lengths made from it are its **cuts**. |
| **not in panel yet** | — | A device of an enclosure's location with no footprint, still to place. |
| **panel standard values** | `panel.*` registry entries | A standard's or project's panel values: a new enclosure's size (`panel.enclosure.size`, `600x800x250`) and plate margin (35 mm), the snap step (5 mm), the placeholder size of a device with no size (`45x90`), and the trunking sizes (width × depth, 25 to 120 mm). |
| **panel exchange file** | `PanelExchange` | One enclosure written for a 3D program: the enclosure, its faces and runs, and its devices with their ids, tags, parts, sizes and placements. |
| **exchange folder** | `Folder` | The one folder per person on a computer, `ECADCraft/3D link` in the home folder or the one chosen in Settings, through which panels go to the 3D program and their drawings come back; one subfolder per project. |
| **fingerprint** | `Fingerprint` | The SHA-256 of a panel exchange file's canonical content; a panel drawing file names the one its 3D design was built from. |
| **underlay** (background drawing) | `Underlay` | A DXF from another program shown on a page under everything else, as a plain background: its bytes kept in the project, where it sits and its scale. It names no device. At most one per page. |
| **kept copy** | `Asset` | The bytes of a file the project keeps in itself (an underlay's DXF, a part view), by their hash. |
| **in 3D** | `in_3d` | What the 3D program last said of an enclosure, a device or a panel item, kept beside ECAD's own values. Nothing fills it yet. |
| **part view** | `Picture`, `SheetIn3d` | What is seen of one part from in front of its face, from 3D: a device's picture, or the outline of the plate or the door with its holes. |

## Power

| Word | In code | Means |
| --- | --- | --- |
| **source** | — | A device that feeds others and has a capacity: a fuse, MCB, RCBO or motor circuit breaker, one output of a fuse bank, one channel of an electronic circuit protector, a fuse position of a terminal strip, a power supply's output. |
| **load** | — | A device that draws current from a source: a load, motor, indicator, sensor, a coil, a PLC node, a power supply's input, or any device with a typed current drawn. |
| **load tree** | — | Each source and what it feeds, traced from the drawing. A source fed by another (an MCB feeding a power supply) is a **branch** of it. |
| **rating** | — | The figure the manufacturer gives for a device, as typed: its rated current, power or voltage. What it gives in its place is worked out from it. |
| **capacity** (A, W; a backplane's in mA) | `SourceBudget::capacity`, `EnclosureBudget::capacity` | What a conductor can carry, or a source can give, for as long as it is asked: a wire's or a cable's, as its rating works it out; a source's rated current, derated where typed. Of an enclosure, the heat it can lose: its W/K together times (inside limit − ambient). |
| **current drawn** (A; from a backplane in mA) | `current_drawn` | What a load takes when running. Of a source, a wire or a cable: what the loads on it take together, after diversity, in the most loaded line. |
| **load** (%) | `load()` | The current drawn against the capacity; of an enclosure, its heat loss against its capacity: **heat load (%)** in the Panels list. |
| **heat loss** (W) | `heat_loss` | The heat a device gives off: typed at its rated load, from its datasheet, and scaled to its load where that is known. Of an enclosure: its devices' and its other loads' together. |
| **other load** (W) | `OtherLoad` | Heat in an enclosure that no device of the project gives off, typed on the enclosure with a few words of what it is. |
| **inrush** (A) | `inrush` | The short current at switch-on, the whole of it. Of a source: the current drawn while its largest load switches on, or all of them when the project says so. |
| **boost** (A) | `PowerValues::boost` | What a source gives for a short time above its rating. |
| **spare** (A) | — | Capacity minus current drawn. |
| **diversity group** | `DiversityGroup` | Loads that are not all on at once, named by the designer, with a count on at once (`4` of 6 valves) or a factor (`70 %`). The project's table starts empty. |
| **warn level** | `power.warn_level` | The share of capacity above which a source is reported (80 % unless the project says otherwise). |
| **potential kind** | `PotentialKind` | What a potential is: a **phase** (`L1`), a **neutral** (`N`), **DC +** (`24V`), **DC −** (`-10V`, its volts signed against the return), **DC 0 V** (the return, `0V`), **earth** (`PE`), **control**, **signal**, **safety** or **custom** (none of these: read as one with no kind). A phase, DC +, DC −, control and safety feed loads; a neutral and DC 0 V carry the current back; a signal is in no load list and no volt drop. The kind and the voltage are filled in from the name when a potential is made. Power walks only the kinds that feed, and potentials with no kind. |
| **test pulse** | `TestPulse`, `PointPulse` | The signal a safety relay or a safety output sends down each channel of a safety circuit, so that it sees when two channels touch: a name and the device that sends it. A connection point or a PLC channel **gives** one or **expects** one. |
| **neutral and earth bond** | `WiringSettings::neutral_earth_bond` | The one connection point where the project joins neutral to earth on purpose. |
| **fed by** | `PotentialDef::fed_by` | The device typed as feeding a potential, for its nets that reach no source on their own wires. |
| **power values** | `PowerValues` | The power part of a device's datasheet values: heat loss, current drawn, inrush, boost, derating, what it is of a cooler or heater with its figures, its diversity group. |
| **cooling or heating** | `Climate` | What a device does to the air of its enclosure: a fan, a filter fan, a heater, an air conditioner, a heat exchanger or a custom one, with the figures of its datasheet. |
| **cooling power** (W) | `CoolingPower` | The heat an air conditioner takes out, at the inside and ambient temperatures its datasheet states it at. |
| **cooling per kelvin** (W/K) | `ClimateFigure::CoolingPerKelvin` | The heat an exchanger takes out for each kelvin the inside is above the ambient. |

| **installation** | `Installation` | How an enclosure stands: on a wall or free-standing, each side free or against a neighbour or wall. Not a device's **mounting**. |
| **heat transfer** | `HeatTransfer` | What an enclosure loses per kelvin: an entry of the project's heat-transfer table (W/m²K, from the enclosure's manufacturer) times its free surface, or typed for the whole enclosure (W/K). |

## Terminal strip accessories

| Word | Means |
| --- | --- |
| **item** | One thing on a strip's rail: a terminal block, an end stop, an end plate, a partition or a strip label. The strip is the ordered list of them (`TerminalStrip.items`). |
| **accessory** | A part on the rail that is not a terminal block: end stop, end plate, partition plate, marker, strip label, jumper bar. Placed by you, or by the strip's rule when you ask. |
| **end stop** | The clamp that holds a strip on the rail (an "end clamp"). |
| **end plate** | The cover on a terminal block's open side. |
| **partition** | A partition plate between two positions: separates groups and stops a jumper bar. |
| **marker** | The label clipped onto one terminal block, bought as cards of several. |
| **strip label** | The marker that carries the strip's tag, usually on an end stop. |
| **gap** | Where a plate or stop sits: start, after a position, or end. |
| **bar** | One jumper bar as bought (10-way unless the strip or project says otherwise); a jumper bar needs span ÷ bar size, rounded up. |

## Multi-level terminal blocks

| Word | Means |
| --- | --- |
| **position** | One terminal block on the rail: the connection points of the strip that share one position label (`1`, `2.1`). |
| **level** | One deck of a position, with its clamps (two connection points; a fuse or disconnect level does not join them). Numbered 1… from the top deck. A level drawn with one clamp is a Checks error. |
| **terminal block type** | What a position is: feed-through, PE, two-level, two-level bridged, three-level, L/N/PE, sensor, disconnect, fuse. |
| **level name** | A level's short name in its label: `L`, `N`, `PE`; `S`, `+`, `-`; `1`, `2`, `3`. A default a project or strip can change. |
| **terminal label** | What the page and the plan show for one level: the position, the separator and the level name (`1.L`), or the level's own label (`TerminalBlock.levels`). |
| **internal bridge** | Levels of one position joined inside the block by its type (a bridged two-level terminal block). |
| **free level** | A level of a drawn position that no symbol draws yet. |

## PLC nodes, slots and channels

The full definitions and their rules are in [PLC](../design/plc.md).

| Word | Means |
| --- | --- |
| **node** | A collection of slots with a tag, a location and a function, and nothing else: `N01`. Not "rack" or "station". |
| **slot** | One collection of terminals in a node, normally one part and one type: a "16x DI", a "2x AI", a CPU, a supply. It carries the tag: `N01S05`. Not "card" or "module". |
| **network connection** | One place a device, a slot included, joins a network: the network, its name, an address and ports. A device has none, one or several. |
| **slot body** | The outline of a PLC slot, a CPU included, with its supply points; its channels join it as PLC input and output symbols: `-A01:L+`. |
| **PLC type** | What a slot is: CPU, coupler, DI, DQ, AI, AO, mixed, IO-Link, communication, supply, safety. |
| **channel** | One signal of a slot, or one IO-Link port, usually with one to four connections. It has one or more **channel points**, one per **role**. |
| **slot terminals** | What is printed on a slot's part: each terminal's text, its use (signal, supply out, common, shield, supply in) and its channels, with the **supply groups**: the channels one incoming supply feeds. Each is a point on the slot's edge; one that several channels share is one point in the project. |
| **role** | What a channel point is: `in`, `out`, `+`, `-`, `U+`, `U-`, `Uv`, `I+`, `S+`, `S-`, `I-`, `L+`, `C/Q`, `L-`. |
| **pin** | The label printed at a channel point and typed after the tag (`-A02:4`): the point's connection point label. |
| **channel number** | The channel's index shown from the slot's first number (0 or 1): `channel 3`. |
| **address** | What the PLC program calls the channel: automatic by slot and channel (`I2.3`, `%IX2.3`, `I:3/03`), or typed. |
| **used**, **reserved**, **spare** | A channel with a wire on any of its terminals; one with no wire but a description or a PLC variable; one with none of them. |
| **I/O list** | A report: one row per channel of every slot, under its slot and node: address, PLC variable, description, signal, safe state, terminal, what it goes to, page. |
| **network cable** | A cable of the project with an end at a network port of each of two devices. The network page is drawn from them. |
| **I/O test sheet** | One row per channel in address order, with a box to tick, room for initials and a date, and signatures at the end. |

## Connectors

| Word | Means |
| --- | --- |
| **connector** | One device (`-X10`) with up to two halves that mate. |
| **half** | The socket side or the plug side of a connector, shown and typed as `-X10.S` / `-X10.P`. A half is a BOM row and has its own location, not a tag of its own. |
| **side** | Which half a pin belongs to: socket (female contacts) or plug (male contacts). |
| **pin** | One contact position of a connector (`1`, `A`, `PE`); one connection point on each half that draws it. |
| **mate** | The pin of the same name on the other half; mated pins are one net. |
| **family** | Plain, D-sub, M12, RJ45 bulkhead, USB-A or USB-B bulkhead; both halves of a connector have one. |
| **saved connector type** | A connector kept under a name in the project, as a pattern to make others from; `SavedConnector` in code. A connector takes a copy of it. |
| **pin pair** | A symbol showing one pin on both halves at once (socket cup over plug pin), as drawn in wire runs. |
| **bulkhead** | A one-piece through-panel connector: one point per pin that wires reach from both sides; it has no halves. |

## Symbols

| Word | Means |
| --- | --- |
| **symbol** | An embedded definition people can place: built-in (a starter), project (made here) or, later, from a library. |
| **project symbol** | A symbol made or edited in this project. Its source reads "Project". |
| **version** | One saved content of a symbol. Versions of one symbol share a **lineage**; the newest is what Place uses. |
| **placed copy** | One symbol representation showing a version of a symbol. |
| **text slot** | Where a device text (tag, description, rating…) of a placed copy goes, in the symbol's frame. A reference arrow's symbol has slots for its number, place and description. |
| **origin** (tool) | The symbol's base point, (0, 0) of its frame: the point the cursor holds when placing. Where provenance is shown it is called **source**, never origin. |
| **update available** | A placed copy whose symbol has a newer version in the project. |
| **clash** | A change an update cannot make to a placed copy without losing a connection. |

## Reference arrows

| Word | Means |
| --- | --- |
| **reference arrow** | The tagless arrow (`kind = continuation`) that joins its net to the arrow it is linked with, or else to every arrow with the same name, on any page. Not a *continuation sheet* (a generated report's next page). |
| **other end** | Another arrow with the same name. An arrow shows its other ends' places (`102/C2, 103/B5`) where its symbol has the slot for them, derived, never typed. |
| **caption** | A short text on an arrow (`TO CONTROL SUPPLY`) saying where it goes. Display only: it joins nothing. |
| **caption run** | The arrows on one page with the same caption and direction, next to each other, drawn under one bracket with the caption. |

## One word each

| Word | In code | Means |
| --- | --- | --- |
| **references** | `references` | Every cross-reference: a coil's contact list and a contact's coil place, a cable's other end, a reference arrow's other ends, and any other text that points at a place on another page. Areas, modules and views use this one word (not "xref", "cross-refs" or "refs"). |
| **draw** | `draw` | Making something visible on a page or screen. Never "look" for the same thing. |

Area and folder names in code are the glossary's plural nouns: `references`, `cables`,
`terminal_strips`, `connectors`, `devices`, `circuits`, `reports`.
