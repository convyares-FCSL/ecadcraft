# Cables

A **cable** (`-W01`) groups wires that run together; each wire is one of its **cores**. You make
one by drawing a short line, the **slash**, across the wires, or build it first in
Wiring ▸ Cables and assign wires to it later. The wires themselves do not change. Continuing a cable on
another page is in [References](references.md); cables on terminal strips and the cable schedule
are in [Terminal strips](terminal-strips.md) and [Reports](reports.md).

## Make a cable with a slash

1. Press **C** (or **Cable** in Draw ▸ Home). The prompt says
   `Specify first point of cable line`. The tool's [card](drawing.md#the-tool-card) offers the cable: **New cable**, or one that is there already.
2. Click on one side of the wires and move across them. Before the second click a ring marks each
   wire the slash takes and the intent line counts them (`-> 3 wires, 1 other object ignored`).
   Nothing is written yet.
3. Click. The cable is on the page as it will be drawn, and the card asks what it is:
   - **Name**: the next free tag stands there. Type another in the card, or straight over the page.
   - **Cable type**: one of the project's, or **New type…** and its name, such as `H07RN-F 4G1.5`, whose cores are read from it.
   - **Length**, in metres.
   - The cores, each with its colour and its wire. A colour can be picked for one core
     ([Choosing a colour](wires.md#choosing-a-colour)); the others stay as the cable type has them. They take the wires in the order the slash crosses them. Pick another
     wire for a core and the two cores change places. A core over is **Spare**.
4. Press **Enter**. The cable is made with those wires as its cores; the slash stays, with a small dot on each wire it
   holds. **Cancel** or Esc takes it away again and nothing is written.

What cannot be so is said under its box, and the card stays open: a name another cable or device has, a cable type with fewer
cores than wires crossed.

**Don't ask again** in the card draws every cable from then on with the next tag, with no question. It is kept for you, not
in the project: **Settings ▸ Drawing ▸ Ask after a cable is drawn** turns the question on again.

**The line of a cable is dashed**: its slash, and the trunk of a cable drawn as a fan, on screen, in print, in the PDF and in
a DXF. Its cores stay solid. Settings ▸ Wires and cables ▸ **Cable line** (`wiring.cable_line`, `dashed` or
`continuous`) makes it solid for the project. The bar of a cable on a terminal strip's page is always solid.

New cables are tagged `-W01`, `-W02`… (devices and cables share one set of tags). Undo removes the
slash, its dots and the cable in one step.

**What the slash takes.** A wire counts when the slash crosses it, passes through one of its
bends, or ends on it. A wire the slash meets only at the wire's own end, or runs along, is not
taken; the reply says how many were left out. Other lines it crosses are ignored and reported;
arcs, circles, text and symbols are never taken. The cores are ordered by where the slash crosses
them, from its first point; the order means nothing else. A line with no wire yet can be slashed
too: its core moves onto the wire when the line is finished.

**One cable per wire.** A slash across a wire already in a cable is refused: `Wire … is already in
cable …; a wire can be in only one cable. For another cable, draw a second line beside it.` The prompt stays, so you can try
another point. The second line, straight between the same two points, takes the other cable: [Cables side by side](#cables-side-by-side).

**An existing cable.** Type `C` (Cable) at the prompt, then a cable's tag, or Enter for **New**:
the slash then assigns that cable. While the tool runs, Device properties lists **New cable**, the
cables not drawn yet, and the drawn cables. A slash with a drawn cable's tag shows that cable again, on
any page and as often as you need it on one page: the wires it crosses that are already the cable's
cores are shown again, and wires in no cable become new cores of it (the next spare cores of its offer,
or unlabelled cores when it has none). So one cable can carry its power cores on one page and its
signal cores on another. Each slash keeps its own list of the cores it shows
([below](#which-cores-a-slash-shows)). A crossed wire that is in another cable, or more new wires than the offer has
spare cores, is refused and nothing is changed.

Typed: `cableslash {"from":[28,-3],"to":[32,18]}`, with `"tag":"-W1"` to name it or
`"cable":"-W01"` to assign an existing cable. A new cable takes `"cable_type":"H07RN-F 4G1.5"`, `"length":12.5` and
`"cores":["1","2","GNYE"]`, the core of each wire in the order the slash crosses them, and `"core_colours":{"1":"BN","2":"WH/BU/RD"}`,
the colours of cores by hand, in the same call. Typed, nothing is asked.

## Work with a cable

Right-click the slash for the cable's wheel:

| Slot | Does |
| --- | --- |
| **Edit tag** (top) | Asks for the cable's tag in a small box. **Core labels** beside it gives each core a number or colour |
| **Cable view** | Switches between traditional, fan and text ([below](#traditional-and-fan-view)) |
| **Go to reference** (right) | Goes to the cable's other end on another page |
| **Show row** | Opens Wiring ▸ Cables with its row picked |
| **Properties** (bottom) | Opens the right panel on the cable |
| **Delete** (bottom left) | Deletes the cable; its wires stay |
| **Scoot** (left) | Slides its mark along the wires |
| **Add reference** (top left) | Says that the cable goes on elsewhere, or arrives from there ([References](references.md#add-a-reference)). **Join** beside it moves where the fan's trunk joins an end |

- **Add a wire:** the wire wheel's **Add to cable**. Rest on the slot for the list of cables, each with its tag,
  type and how many cores are spare (`-W05  H07RN-F 5G1.5 · 3 spare`), and click one: the wire takes that cable's
  next spare core. Resting on a cable opens its spare cores beside it, with their colours; click one to take
  that core. By keyboard, Tab and the arrows walk the list: Right goes into a cable's cores, Left comes back and Enter
  picks. A core marked **Spare** is left open on purpose: it is never
  offered and no wire takes it. A cable with no core to take is listed but can't be picked. A
  click on the slot itself makes a new cable with the wire. With several wires picked, **Add to cable** in Draw ▸ Cable asks for the
  tag: that of a cable there is, or a new one. Typed: `cableadd {"wires":["<id>"]}`, with `"cable":"<id>"` for a cable that exists and
  `"cores":["3"]` for the core each wire takes.
- **Take a wire off:** **Take off cable** on its wheel, where **Add to cable** stands for a wire in no cable; also in Ctrl+Space. The wire,
  its number and its lines stay; its core is spare again and leaves the slash. Typed:
  `cabletakeoff {"wires":["<id>"]}`. A wire that goes on to another page with the cable stays in it until the cable's
  reference there is deleted: the slot is greyed and says so.
- **Delete:** erasing the slash removes only the drawing; the cable stays. Erasing one of several
  slashes also takes off the cores only that page shows, unless another slash there shows them too. The wheel's **Delete**
  deletes the cable itself: `Cable … deleted; its 3 wires are kept.`
- **Hover** the slash: the cable's tag and view, and the wires of the cores this slash shows (`Shows 2 of its 5 cores`
  when the cable has more). On a wire: `In cable …`, with its core. A wire with no number is named by where it runs
  (`wire -K1:A1 to -X1:3`), here and in every answer, and a cable with no tag reads `(no tag)`.
- **On the sheet** each slash carries the cable's tag at its right-hand end, with its type under it (`-W01`,
  `H07RN-F 4G1.5`; a type whose name does not say its cores is shown by its cores and size, and so is a cable with
  no type). Where the slash ends close to its last core, the texts move up (or down) so that they are over no core and
  no core number.
- Click the slash: Properties shows the cable's panel, the same as in Wiring ▸ Cables. Name and type the cable
  there, or with `setprop {"cable":"<id>","key":"tag","value":"-W5"}`.

## Drain core

A screened cable's drain, the bare conductor touching its screen, is a core of the cable: tick it **Drain** in the
cable's **Cores** table (`setprop {"cable":"<id>","key":"drain.<core>","value":"yes"}`; `no` or null clears it). The drain is beyond the
cable's offered cores (a `2x2x0.5` cable's drain is not one of its pairs), so ticking a core the cable does not
have yet adds it, and the next wire slashed with the cable takes it; it is never counted as a core over the
offer. The core table, the cable list and `cablecores` list it as **drain**, after the offered cores. A drain
core must land at both ends like an in-use core. A cable with a drain core and no screen is a check row, **Drain
core on a cable with no screen**, with **Show** on its Shield field.

A core drawn onto another line (a T, also through a pair of arrows), as where several cables' drains meet at one
connector's shell or their 0 V cores at one pin, runs between its own cable's two ends: the wire list, the core table, the cable list
and the connector and terminal reports give the connector the cable's other cores go to, wherever along the line the T is and
whichever cable was slashed first, and its line prints its own number. Slash each cable where its own core is drawn. A drain goes
by all the other cores. Any other core goes by those whose lines leave no choice: a line from one point straight to another, which
joins those two, or a net of two points. A core with none to go by goes where the [order of its net](wires.md#draw-a-wire) takes it,
as a wire of no cable does. With arrows, any of the lines takes the slash, also the one between the arrow and the T.

**Labels at a joint:** where the lines of two cables meet above a pin, the label on each side of the joint is that of the cable
whose core runs there, also beyond an arrow. A line drawn past the joint in one go has a label for each cable's part of it; each
moves along its own part. The short piece from the joint down to the pin belongs to both cables, and has no label of its own when it is part of
a longer line; drawn as a line by itself, it names one of the two. A slash takes the core that runs where it crosses the line.

Moving the end of a core's line onto another connection point keeps the core on that line, also where a drain lands on
it.

## Cables side by side

Two cables can run between the same two points, such as two screens from shell -X01:2 to shell -X02:2, and cables can join their
points in a ring. Draw a line for each core and slash each line with its own cable. Each core then has a line of its own in the wire
list, the cable schedule and the connector and terminal reports, with its own two ends, cable, core and length. The wires share
their net, so they have the same number, unless the project numbers each wire by itself. A terminal or pin counts them all: two
screens on one shell are two wires on it.

- **One line, one cable.** A second cable's slash on a line that has one is refused. Draw a second line beside it.
- **Two lines with no cable on them** are one wire, however often they are drawn. A wire of its own comes with a cable's core.
- **Erase a core's line** and that core comes off its wire. It stays in its cable, not placed, and the other cable's core stays as it
  was. Undo gives both back.
- **Move, bend or join the line**, and the core stays on it. A terminal put on the line parts it: the core stays on the piece its slash
  crosses, and the other piece is a wire of its own.
- **A core put on a wire by name**, typed or from a list, has no line of its own. Two of those between the same points cannot be told
  apart by the drawing; slash their lines.

What still has no line in the list is named by Checks: [Line missing from the wire list](checks/cables.md#line-missing-from-the-wire-list).

## Screen, pairs and length

In traditional view each slash shows what the cable is, from its own data:

- **Screen** (the cable's or its type's Shield): a dashed oval round each pair's crossings (`pairs`), one round
  all of them (`overall`), or both (`overall+pairs`).
- **Which cores are in which shield:** a cable type such as `4x2x0.25` puts its cores in pairs. For any other cable, pick
  the cores in the **Cores** table (Ctrl or Shift for more than one) and press **Pair** or **Group** in the ribbon's **Cores** group, or
  right-click them. A pair is two cores, a group two or more; they get the lowest number no other core has, and cores with
  one number share a shield. **Ungroup** takes the picked cores out. Each is one step in History. The number can also be typed, under **Pair or
  group**. It stays until the cable is given a type or cores that say something else.
  Typed: `coreedit {"cable":"-W01","cores":["BN","WH"],"group":"pair"}` (`pair`, `group` or `none`), or one core's number with
  `setprop {"cable":"<id>","key":"group.<core>","value":"2"}` (null takes it out).
- **Where the shield is earthed:** each end in the cable's Properties has **Shield earth**: *Not said*, *Earthed here* or
  *Not earthed here*; a cable with an overall shield and pair shields says it for each. The slash then says so under the
  tag, naming what the end lands on: `Shield earthed at -X1 only`, `Overall shield earthed at -X1 and -M3`. While
  nobody said, the drawing says nothing. Typed:
  `cableedit {"cable":"-W01","set":{"from":{"shield_earthed":"overall"},"to":{"shield_earthed":"none"}}}` (`none`,
  `overall`, `pairs`, `overall+pairs`; null for not said).
- **Drain:** a dashed grey line from the screen's oval to the drain core's wire, with a dot there; the drain
  core's label at the slash is **Name of a screen or drain core** (Settings ▸ Wires and cables, `wiring.cable_drain_label`, `SLD`).
- **Twisted pairs** (the pairs of a grouped offer such as `2x2x0.5`): just past the slash, on the side away from
  the core labels, the pair's two wires cross, open and cross again over 10 mm. Only the drawing bends; the
  wires keep their own lines, and a pair whose wires bend or are not parallel there is drawn straight.
- **Length:** `LEN = 2m` under the tag and type, from the cable's Length; **Cable length at the slash**
  (`wiring.cable_length`, `show` or `hide`) turns it off.
- **Type:** under the tag, the cable's type, else its cores; **Cable type at the slash** (`wiring.cable_type`, `yes` or
  `no`) turns it off for the project.

## Cores of more than one size

A core can have a size of its own, with a cable type or without one: a motor cable has four cores of 2.5 mm² and two of
1.5 mm² for the brake. In **Wiring ▸ Cables**, pick the cores in the **Cores** table and type or pick the size in one
of their **Size** cells: all the cores picked get it, in one step. **As the cable type** gives them the cable's size back.
Or type them all in the cable's **Cores**, in its Properties: `4G2.5+2x1.5`.

- **The Cores box** says what the cable is, `4G2.5+2x1.5`, and takes the same form: each size with its cores, joined by `+`, with
  `G` for the size the green/yellow core has, and pairs or triples as `2x2x0.5+3x1.5`. Cores more than there were are added. A core that has one
  of the sizes keeps it, up to the count typed; the others take theirs in core order. As for any cores typed, never fewer than those in use. A part
  that does not read is refused, and nothing is changed: why, and what can be typed, stands under the box.
- One size typed there, `6G4`, is the size of the whole cable: every core gets it, those with a size of their own too. A cable type picked for a
  cable leaves a core its own size.
- **Remove** on a core of a cable with no cable type changes nothing on the others: `4G1.5` without its core 2 has the cores `1, 3, GNYE`, each
  of 1.5 mm², and pairs stay pairs. A list typed over a count does the same for each core it names.
- Cores with names of their own (`BN, BK, GY`) stay named in the box; their sizes are in the **Cores** table.
- A cable type has such cores too: type `4G2.5+2x1.5` in its **Cores**, and each core of its cables has the size of its part. A type made
  by a name such as `Servo 4G2.5+2x1.5` gets its six cores with their sizes. A core renamed on the cable has no size from the type: give it one.
- **How it reads:** a cable with cores and no cable type is said by size, in the order of its cores: `4G2.5+2x1.5`, with `G` where the
  green/yellow core is one of them, and pairs as pairs. A cable type keeps its name, with the cores by size after it when the name does not say them:
  `Motor cable (4G2.5+2x1.5)`. This is so at its slash, in the lists and in the cable schedule. The drain core is not counted.
- **Where it is used:** the wire list, the core labels, the drawing in **Detail**, the cable schedule's file in a release, volt drop,
  the cable's rating and the check of the size a terminal takes. A cable is rated by the thinnest of the cores that come from its protective
  device; with no device, by the cores with the most current. With no wire on any core, by the thinnest of all. It needs no cable
  type, and the cores may have names (`BN, BK, GY`): once a size is typed for one, the cable is rated, and where the size of a core
  that counts is not known the row says that the size is missing.
- **Which size counts,** the same everywhere: the core's own, else the size in the cable's own **Cores** (`4G1.5`), else its cable type's.
- A size set on the core's wire alone, in Properties, comes before the core's. Typing one in the **Cores** table clears it.
- Typed: `coreedit {"cable":"-W01","cores":["4","5"],"size":"1.5"}` (null: as the cable type). `cablecores` says each core's size.

## Twist and screen marks

A twist or a screen can also be drawn by hand, anywhere along a cable's cores: on a cable drawn as text, on cores with
no slash, or in traditional view. Each is a library symbol (**Twisted pair** and **Cable screen**, under Connectors in
the Symbol library), drawn on the cable and never a device: it has no connection points, so the cores, their nets and
the wire list stay exactly as they were, and the cores still list under the cable.

- **Draw one:** pick **Twist or screen** in Draw ▸ Cable (or **Twisted pair** or **Cable screen** in the Symbol
  library, or Ctrl+Space ▸ **Cable mark**), then click
  between the two cores. **Twist**, **Screen** and **All cores** at the prompt switch between them; the tool stays on
  until Enter.
- **Which cores:** the pair or group of the nearest core, where the cable's cores have one (a twist takes two of them, a
  screen all of them); with no groups, the two nearest. **All cores** is one screen round every core of the cable there.
  The mark is laid onto them, sized to their spacing.
- **Twist:** the two cores cross once under it, an X; the cores stay straight at their own spacing on either side. Each core line is drawn broken across the mark, so
  only the crossing shows; the break is worked out from the mark's place each time the page is drawn, and the wires
  keep their own lines.
- **Screen:** a dashed oval round its cores and no other; the cores run on through it. The ovals of one cable that stand at one
  end are joined by a line, and a grey drain line stands out from the outer oval and runs along the cable to the other
  marked end (one marked end: a short stub). At an end where the shield is earthed (**Shield earth** in the cable's Properties)
  the drain line ends in an earth sign. A screen round all the cores beside the pairs' own stands for them there.
- **Remove one:** select it and erase it, or undo.

In the command window: `cablemark {cable?, symbol: "twist" | "screen", at: [x, y], degrees?, all?}` (the cable by tag or ID,
default the one whose core is nearest `at`; `degrees` the cores' direction there, default the nearest core line's; `all` for a screen round every core there).

## Core labels

The cable wheel's **Core labels** (or Ctrl+Space **Core label**): click a wire of the cable and type
its core number or colour (`1`, `BK`), Enter; the prompt moves on to the next wire. Enter with
nothing typed leaves a label as it was; a single `.` clears it. `u` undoes one label at a time.

A core label is free text of at most 32 characters; duplicates in one cable are allowed. ECAD never
numbers cores itself or checks them against colours. In traditional view a label sits just past
the slash; in fan view on its own core, between the bend and the wire number.

Typed: `cablecore {"wire":"<id>","core":"1"}` (`null` or `""` clears);
`cablecore {"cable":"<id>","cores":["1","2",null]}` sets every core at once, in member order.

## Traditional and fan view

A cable is shown **traditional** (every wire, and the slash) or as a **fan**: a label box (tag,
type) on a thick trunk that joins a thick spine at each end, a curved bend where each
wire leaves the spine, and a thin tail to each wire end with its core label and wire number.
Each core's label is centred on its core, in a gap in the line, and all of an end stand in one line. On upright cores
they read across when there is room between the cores, otherwise along them. The trunk meets the middle of the cores.

- Switch with the cable wheel's **Cable view**, or Ctrl+Space **Cable view** and a click on the cable.
  With several objects selected it switches every cable they name: if all are fans they all go
  back, otherwise they all become fans.
- The view changes only what is drawn: nothing is written to the project, the change count does
  not move, and undo skips it.
- The fan is ordinary drawing content on the reserved layer `ECAD-CABLES`, in ink: it snaps,
  selects, prints and exports as shown. Drawing new objects on that layer is refused.
- Editing the fan itself is refused: `This cable is shown in fan view; switch to traditional view
  to edit.` Moving a device whose connection points have fan wires attached is allowed; the fan
  follows.
- **Join** (the wheel's slot, or Ctrl+Space **Cable join**): click the fan near an end, then where the
  trunk should join that end's spine; **Middle** puts it back. The join stays on the spine between
  the outermost wires.
- Thick and thin show with lineweights on, which ECAD turns on when it opens or creates a project.
- A cable of one wire is not offered a fan. A fan cable with only one of its wires on a page is
  drawn traditional there. At a reference end the fan stops at the reference's flag.
- Where a cable goes on to another page, its **flag** (the arrow box with the page reference) is as wide as the cable's
  cores on that page, however many there are and whichever way they run. Each core meets the flag, and none runs through its
  text. The flag is sized for the height references are drawn at (Text styles, **References**).
  On screen a ring stands just past the flag's point, or a red disc when the cable has no other end yet; neither prints.

Typed: `cableview {"cable":"<id>"}` switches one cable (`"view":"fan"` or `"traditional"` sets
it); `cableview {}` lists every cable's view. `cablefan {"cable":"<id>","end":"A","at":[x,y]}`
moves a join (`"at":0.25` a quarter of the way along, `"at":null` the middle).

### Drawn as text

A cable can be drawn with no slash: each core then reads its line along the wire, the cable's tag, the core's
colour and label, and its size (`-W05 / BK 1 / 1.5`, the parts it has; the size is the wire's own when it has
one; **Core size in a cable's text**, `wiring.cable_core_size`, turns it off for the project). Every core shows its line, numbered or not, whatever the label rule. Unlike the views above this is part of
the project: it is saved, counts as a change and undoes.

- **Length:** a cable with a Length of its own (a part's default length is not enough) shows `LEN = 1m` once a page,
  beside its first core's line on the other side of the wire, reading the same way; **Cable length at the slash**
  (`wiring.cable_length`) hides it for the project. One cable's length hides alone, leaving its core lines:
  `showtext {"kind": "cable_length", "show": "no", "cable": "<cable id>"}` (`null` inherits again). Drag it along the
  cable's cores, or use **Move text**: it goes beside the core nearest to where you drop it, and stays there when the
  line is drawn again; **Reset** puts it back. Typed, on the open page:
  `textplace {"kind":"cable_length","cable":"<id>","at":[x,y]}`, or `"reset":true`.
- Settings ▸ Wires and cables ▸ **Cables drawn as** (`wiring.cable_form`, `slash` or `text`) sets it for
  the project; a cable set apart from it keeps its own.
- Typed: `cableview {"cable":"<id>","view":"text"}` draws one cable as text; `"view":"traditional"` gives it its
  slash again.
- The cable wheel's **Cable view** lists **Traditional**, **Fan** and **As text**. Ctrl+Space **Draw cable as text** and
  **Draw cable with a slash** act on the selected cable, or on the cable of a selected core: a text cable has no
  slash to right-click, so select one of its cores (or find it in Wiring ▸ Cables).
- A core whose wire runs over several long legs prints its line on each leg at least `wire.cable_text.leg_min` long
  (default 60 mm); a wire with no such leg prints it once, on its longest. For one text on each line however long its
  legs are, set **Shortest wire with a cable text of its own** (Settings ▸ Wires and cables, under **More**) to 1000 mm. `textplace {"representation":"<line>",
  "kind":"wire_label","leg":2,"at":[x,y]}` moves the text of leg 2 (legs count from 0, the first segment) to the nearest
  point of that leg; `"reset":true` with `leg` puts that one back, without `leg` all of them. A dragged text keeps its
  leg. The places are stored on the line (`label_at`, a list of millimetres along it).

### Remembered views

Views are remembered per person and per project, outside the `.ecadproj` file, in `cable-views.json`:
`%APPDATA%\ECAD\` on Windows, `$XDG_CONFIG_HOME/ecad/` or `~/.config/ecad/` on Linux. The
environment variable `ECAD_SETTINGS_DIR` names another folder. Someone else opening the file sees
every cable traditional.

- If the file cannot be read, every cable opens traditional and ECAD says so; if it cannot be
  written, the switch still happens for the session.
- The file is never read past 1 MiB, and at most 25 000 cables of one project are remembered in
  fan view.
- The same project in two windows: the window that switches last decides what is remembered.

## The cable manager

**Wiring ▸ Cables** lists every cable, drawn or not, and builds cables before they are drawn. Its commands
are on the ribbon.

1. **Add cable** adds a new `-W` row, badge `not drawn`, selected, with its Properties open.
2. In Properties set **Tag**, **Cable type** (which gives its cores; **New type…** at the end of its list makes a type
   from the name typed, its cores and size read from the name: `H07RN-F 4G1.5`; **Custom** is for a cable on no list), **Cores**, **Length**, **Shield**, and each
   end's planned **Function**, **Location** and **Gland**. Each value is one undo step; a bad value
   turns the box red with the reason, and nothing is written. From and To show the plan
   (`+FIELD (planned)`).
   A type can be typed in the table's **Cable type** column too. The name of a type you have finds it, in any case and
   spacing (`h07rn-f 4g1.5`). For any other name Properties opens on **New type** with the name filled in: Enter makes the
   type and sets it on the cable; Esc or a click elsewhere leaves the cable as it was.
3. **Add core** raises the core offer by one (`4G` → `5G`). Reducing the cores below those in use
   is refused, naming them; so is an offer with enough cores that does not name the labels in use (cores `BK1` and
   `BK2` against `2X1.5`, whose cores are `1` and `2`): label the cores as it names them (**Core labels**), or give
   the cores by name. Typed, `cableedit` still sets the cores: a count (`7`, `7G` with a green/yellow earth,
   `5X` without), with its size (`7G1.5`, `3x2.5`), pairs or triples (`4x2x0.25`), [more than one size](#cores-of-more-than-one-size)
   (`4G2.5+2x1.5`), or the cores by name
   (`BN, BK, GY, BU`). A bare number is always a count; one core named `2` is `{"listed": ["2"]}`. Each core
   takes its size from its wire's own, else its own, else the offer's, else the cable type's. What a
   cable is (`YSLY-JZ 7G1.5`) is its cable type: type the name as the **Cable type** and ECAD makes one, with the
   cores the name says.
4. **Assign** (or the Checks row) switches to Draw on the page whose location matches the planned
   From end and starts the slash with the selected cable picked. The crossed wires become its cores
   in order (`-> 3 wires onto -W03 (1, 2, 3)`); more wires than free cores is refused. Esc writes nothing.
5. **Remove** takes what you clicked last. A core picked in **Cores** of a cable with no cable type leaves
   the cable's cores, the cable stays: the core goes from the list (`BN, BK, GY` → `BN, GY`; a count becomes
   its cores less that one, `4G` → `1, 3, GNYE`). A cable with a cable type keeps its type and its cores:
   **Mark spare** sets the picked core aside as spare (Remove is greyed and says so), shown **Spare**; Undo
   puts it back in use. A core that carries a wire stays in use. The green/yellow earth (PE) core (a `G`
   offer's earth, or a core coloured green/yellow) stays (an `X` cable has none). A cable keeps at least one core.
   What cannot go is said in words over the cores. A cable picked in
   **Cables** is removed when it is not drawn; a drawn cable is refused with the pages it is drawn on
   (`-W01 is drawn on 2/D5. Delete it on its page.`).

**Glands.** Each end has one of three: a gland **chosen by rule**, a gland you picked, or **No gland at this end**
(it goes into a connector or a trunking entry). The end's **Gland** box in Properties holds the three, and the list's
**Glands** column reads `M20, M25`.

A gland is picked from the **gland types** (**Settings ▸ Wires and cables ▸ Gland types**). A gland type has a **Gland size**,
the **Cable diameter from** and **to** it takes, two ticks, **For shielded cable** and **For armoured cable**, and its
part. The standard sizes are there from the start, M12 to M63 and PG7 to PG48, as a size and nothing else: which
diameters a gland takes is its manufacturer's to say. Add the glands you buy with **New gland type**, or give a standard
size its part and diameters. With no diameters on a gland type, whether the cable fits is not checked and nothing is said.

- **The rule.** Give the cable type its **Outer diameter**, its **Shield** and the **Armoured** tick. An end then takes a
  gland type whose diameters take the cable and whose two ticks are just what the cable needs: first one with a part,
  then the smallest. It follows when the cable, its type or a gland type changes; nothing is stored on the cable. A
  gland type with no diameters is never chosen; you pick it.
- **Picked by hand,** a gland stays, whatever the cable becomes. When it no longer suits (the usual case: the cable is
  changed to a shielded one and the standard gland stays), the end and Checks say so at once: **Gland that does not suit
  its cable**, one row for each reason.
- **Shield connected inside** (shown at each end of a cable with an overall shield): the shield is joined to earth on a
  clamp or a terminal inside the enclosure, not in the gland, so a gland for cable without a shield is right. The shields
  of pairs alone end at terminals and never need such a gland.
- **None chosen.** When some gland type has diameters, the end says why it got none: the cable type has no outer
  diameter, or no gland type suits. Only the second is
  a Checks row, for an end that is drawn. A gland picked for a cable with no diameter is not judged on size.

A gland with a part is on the BOM, one for each end that has one, under the cable's tag (its type's **Include in BOM** takes it off, and
**Consumable** lists it with the consumables); one with no part is listed in
Checks under **No part chosen**. Typed:
`setstyle {"catalogue":"gland","new":true,"name":"Stock M20","fields":{"size":"M20","diameter_from":7,"diameter_to":13,"for_shielded":true}}`,
`cableedit {"cable":"-W01","set":{"to":{"gland":"Stock M20","shield_inside":true}}}`; `"gland":"none"` is no gland and
`null` has it chosen.

**Custom.** For a cable or a gland that is on no list, choose **Custom** at the end of its **Cable type** or **Gland**
list. Its values are typed in the boxes under it, for that one cable or that one end: size, core colours, outer diameter,
ratings, sheath and approval for a cable (its cores, shield and part have rows of their own); size, diameters, ticks and part for a gland.
Leave blank what you do not know: it gives no result where it would be used, and no check asks for it. **Save as type**
keeps the values under a name, on the list for the next one; a core count, a shield or a part typed on the cable goes
with them, and the cable reads as before. Choosing another type drops the values (Undo brings them back). A wire's
**Wire type** has it too ([Styles](styles.md#wire-types)). Typed: `cableedit {"cable":"-W01","set":{"cable_type":"custom"}}`,
`customtype {"cable":"-W01","fields":{"size":"1.5","outer_diameter":9.5}}`, `customtype {"cable":"-W01","end":"to","fields":{"size":"M20"}}`,
`customtype {"cable":"-W01","save_as":"Site 4G1.5"}`.

**Cable types.** A cable's type gives its cores and size; a value typed on the cable wins over the
type's. A new type whose name says its cores (`H07RN-F 4G1.5`) starts with them. A type in use cannot be deleted. See [Styles](styles.md).

**Rated voltage, sheath and approval.** A cable type keeps the **Rated voltage** on its datasheet (`300/500 V`: a core to
earth, then between cores; `0.6/1 kV`; or one voltage, `600 V`), its **Sheath** (`PVC`, `PUR`) and its **Approval** (`VDE`,
`UL/CSA`). Checks warns when the supply typed for a potential is above the rated voltage, for a cable on that potential or
fed from it through terminals, contacts and breakers: `-W03 is rated 300/500 V, below the supply of L1, L2, L3
(690 V 3~)`. A voltage typed in the cable's **Rating** is used in place of the potentials'. With no rated voltage or no
supply typed nothing is said, and a project can switch the check off (**Cable rated below its supply's voltage**). A
cable with **Custom** values is checked when they include a size or a rated current.

**Part.** A cable takes its part from its cable type field by field, the way a strip's part takes the project's.
A blank **Manufacturer** or **Manufacturer Part No** fills from the type, shown `inherited`. The type's supplier, supplier part
number and description describe the type's part: a cable with no part number of its own takes them, even
when the type has no part number either; one with its own part number takes them only when it is the type's. Type another part number and they stay blank until typed on the cable;
the type's manufacturer still fills. Its **Supplier**, **Supplier Part No** and **Pack size** are typed in the same place, **Parts (BOM)** in its details on
Wiring ▸ Cables. The cable stores only what is typed on it: the
file inspector's Readable view shows that record, and clearing a field (`null`) shows the type's again.
`cablenew` and `cableedit` answer with `inherited`, the fields taken from the type
(`manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `description`, `datasheet`, `link`).
Its [Datasheet and Link](devices.md#datasheet-and-link) follow the type as its supplier does.

**Reports ▸ Cables** has **Include not-drawn cables** (on by default). Typed:
`cablelist {"include_not_drawn": false}`.

Typed: `cablenew {"cores":"4G","to":{"location":"+FIELD","gland":"M20"}}`,
`cableedit {"cable":"-W01","set":{"length":12,"shield":"overall"}}` (`null` clears a field),
`cableremove {"cable":"-W01"}`.

## Import a cable list

A cable list kept in Excel comes in as cables, before or after anything is drawn: **Import** on the ribbon of **Wiring ▸
Cables**, or **File ▸ Import a list…** with **One row is ▸ A cable**. It is looked at first and imported in one step to undo,
as a [device list](devices.md#import-a-device-list) is.

What a list can have: **Tag** (the one column it must have), Description, Type, Cores, Size, Length, Shield, From location,
To location, Manufacturer, Manufacturer Part No, Supplier and Supplier Part No.

- **A cable the project has** is changed only where the row has a value; a tag it has not is a new cable, not drawn yet.
- **Type** is read as it is typed on the cable: the cable type of that name, else a new one of that name, with the cores and
  size the name says (`H07RN-F 4G1.5`).
- **Size** goes with **Cores**: `4G` and `1.5` are `4G1.5`; `5` and `1.5` are `5x1.5`, which does not say whether one is the
  earth. Cores that say their own size keep it.
- **From** and **To** are locations. A device there is said and left: a cable's end goes to a device when it is drawn.

Typed: `importlist {"path": "C:/lists/cables.xlsx", "kind": "cables", "dry_run": true}`.

## Which end is which

A cable has two ends, From and To, each the devices its cores land on at that end; the cable lists show each end
as its location and those devices. A core can be drawn either way round, so its wire's direction does not decide:
the cable remembers the device at its From end (**Swap ends** writes it), and every other core is placed by the devices it lands on. Until somebody swaps the
ends, From is the end planned as From, else the end the first core's wire is drawn from: the end nearer what feeds it, or with nothing
feeding it the one higher on the page, then the one further left. A tag never decides it. If one end reaches more than one place, **Cable cores do not run
between the same two places** is raised: a cable has two ends.

## A core moved away from its cable

Move one end of a core's wire to a device in another location and the core no longer runs where its cable goes. The move
is made and the cable keeps the core, but the command line and the line at the top of the drawing say so at once:
`-W01 core 1, wire 24V-05, runs -F11:2 (+CP1) to -H02:X1 (+FIELD); the cable's other cores run +CP1 to +JB1. Move it
back, or erase and redraw it to take it off the cable.` A wire with no number is left out of the line. Checks shows the same, at the end that is out of place, under **Cable cores do not run between the same
two places** until it is put right (with only two cores it can't tell which one moved, so it lists the places instead).
Another device in the same location, or in another place the cable's cores already go to, is no warning; nor is a cable
with one core. A device with no location is not judged.

## Checks about cables

Among the rows ([Checks](checks.md)): **Two cables share a tag**, **More cores used than the cable
offers**, **Core used by two wires**, **Cables without a core count**, **Cable reference with no
other end**, **Drain core on a cable with no shield**, **Cable line does not meet a core it shows**, **Cable cores do not run between the same two places**, a cable not in the drawing yet (Note), a core not assigned, a core landed at one end
only, a drawn end no gland type suits and a gland that does not suit its cable (with **Set gland**), and **Style not found** for a cable whose
type is not in the project.

## Which cores a slash shows

A slash shows the cores of the wires it was drawn across, and remembers them. Its dots, the core labels beside it, the
hover, Properties and the cable list all read that one list.

- **Move a wire** and it stays with its own slash. If the slash no longer crosses it, the slash is drawn on, in its
  own direction, until it meets the wire. Another slash of the cable that the wire now runs under does not take it.
- **Move the slash** and it still shows the same cores. **Renumbering** a wire changes nothing.
- When the slash cannot meet a wire however far it is drawn on, Checks says so: **Cable slash does not meet a core it
  shows**.
- **Delete a wire**, or erase its last line on the page, and the slash stops showing its core. Undo gives it back.
- **Add to cable** on a wire that a slash of that cable crosses adds the core to that slash too.
- To show fewer cores, erase the slash and draw it again. A **copied** slash is a plain line and says nothing of the
  cable.

## Limits

- Only straight two-point slashes; one cable per slash.
- Moving a wire does not change the cables it is in ([what is said](#a-core-moved-away-from-its-cable)). Deleting a cable's last wire leaves an empty cable.
- The fan's tails are at least 20 mm, and shorter where its two ends are near each other; its bends are 2.5 mm. Ends too
  near for a trunk between them are drawn traditional. The trunk's corners are sharp.
- One gland for each end: a gland that takes several cables is not known.

## The Cables workspace

**Wiring ▸ Cables** is three panels: a table, a drawing, a table. Each panel has the workspaces' head: a
grip at its left (drag it up or down to reorder the panels), its name with a fold arrow, and **…** at its
right (**Move up**, **Move down**, **Fold**). The order and the folds are remembered.

- **Cables**: every cable as a table (Cable, Cable type, Cores, Length, From, To, Glands, Cores used, [Checks](workspace.md#the-checks-column)), with
  its **Search** box in the head (it looks in every column the cable schedule can have, shown or not). Pick a row; the cable stays picked when a new tag or a deletion
  moves the rows. Cable, Cable type and Length are typed in
  their cells. **Cable type** is one of the project's cable types, by name (the demo has three, `H07RN-F 3G1.5`,
  `H07RN-F 4G1.5` and `H07RN-F 5G2.5`); a name that is no cable type is refused, and a new one is made in
  **Settings ▸ Wires and cables ▸ Cable types**. A click on a column's
  heading sorts every cable by it, whatever page is shown. **Its page** shows a cable's first drawing in the book, as a click on a
  row of Checks about the cable does. The table shows a page at a time,
  ten cables at first, with the page numbers under it; **…** ▸ **5**, **10**, **15**
  or **20 a page** sets how many, and fewer leaves more room for the cores.
- **Detail**: the picked cable drawn end to end, its name in the head: its two ends, each core in its colour
  through to its connection point, and an open end in red.
- **Cores**: the picked cable's cores as a table (core, colour, size, **Pair or group**, each end and the wire there,
  status, **Spare**, and the [Checks](workspace.md#the-checks-column) on its wire; what is said of a core with no wire is on
  the cable's row). **Colour** is picked in its cell, for
  that core alone ([Choosing a colour](wires.md#choosing-a-colour); `setprop {"cable":"<id>","key":"colour.<core>","value":"WH/BU/RD"}`); blank, it is the
  core's label where that is a colour, else the cable type's. **Size** is typed or picked, for one core or for all the cores picked ([Cores of more than one size](#cores-of-more-than-one-size)); **Pair or group** is the
  number of the pair or group the core is in. It takes the room that is left and pages when a cable has more
  cores than fit. This is
  where what is missing shows; a core left open on purpose is marked **Spare** (the same as **Mark spare**).

The ribbon's **Cable** group has **Add cable** (a new cable, picked at once), **Assign** (assign the picked cable, when it is not
drawn yet, in the drawing), **Add core** and **Remove**. In its panel, under the group's name, are **Duplicate** (another cable of the same type, part and length, with the next tag, on no page yet and with none of its cores in use; a cable with no cable type is copied without cores), **Mark spare** (the picked core) and **Swap ends** (swap the picked cable's From and To end in the project: each core's From and To, and each end's plan and gland, go with them, in one step that Undo takes back; typed, `cableedit {"cable":"-W01","swap_ends":true}`). The **Cores** group has **Pair**, **Group** and **Ungroup** for the cores picked ([Screen, pairs and length](#screen-pairs-and-length)). Then come **Its page**,
**Columns**; **Import** ([a cable list](#import-a-cable-list)) and **Export** (every cable, as CSV or Excel, whatever page is shown); and in **Report**, **Add to project**, or **Update page** once a page shows the list
([From a list to its page](reports.md#from-a-list-to-its-page)). **Properties** shows the picked cable, laid out as every bought thing is: **Identity** (tag, cable type, cores,
length, shield), **Parts (BOM)** (its manufacturer, manufacturer part number, description, pack size, **Supplied** premade or from a reel, and
**Include in BOM**; see [How it is bought](reports.md#how-it-is-bought)), **Rating**, **Ends** and
where it is drawn, each slash with its cores (`2/D5: 1, 2`). **Rating** shows the cable's volt drop, or a dash and what is missing for one
([Circuits](circuits.md), "Volt drop"). Its cores are its own, else its cable type's; **Add core** and **Remove** are in the ribbon. A slash
clicked in Draw shows the same panel. The
head has one check line; when there are more, **Checks** at the foot lists them with their go-tos.
