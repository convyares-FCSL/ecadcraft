# Library

The symbols you place: the built-in ISO symbols, those you draw yourself, and those of library files you open. A project keeps a copy of
every symbol it uses, so it never depends on another file, and a drawing does not change when ECAD does.

| To | Do this |
| --- | --- |
| Find and place a symbol | [The Symbol library panel](#the-symbol-library-panel), beside the page |
| See all there is, and where it is used | [The Library workspace](#the-library-workspace) (Ctrl+9) |
| Draw your own | [Draw a new symbol](#draw-a-new-symbol) |
| Make one of lines already on a page | [Make a symbol from the page](#make-a-symbol-from-the-page) |
| Change one, with the copies that are placed | [Edit a symbol](#edit-a-symbol) |
| Use the symbols of a library file | [Libraries](#libraries) |
| Take the newer drawing of a built-in one | [Updating built-in symbols](#updating-built-in-symbols) |

## The Symbol library panel

At the left of a page. **Device** opens it to choose from ([Devices](devices.md#place-a-device)).

1. Type in **Find a symbol**: a name, a tag letter or a word such as "isolator", "MPCB" or "overload". Or unfold a group.
2. Click the symbol, or press Enter for the first one found. Then click on the page.

- **What it finds** stands under **This project** first, then **Libraries** (the files you [opened](#libraries)), then **Built-in**. The three
  icons beside the search show or hide each.
- **Rest on a tile** for its whole name and where it comes from. Make the panel wider for more in a row.
- **Your own symbols** are first in their group: the one you gave them, or that of the built-in symbol they were copied from, else Other.
- **Connector**, first among the connectors, starts the [connector builder](connectors.md).

You can also place from Library (**Place** on the ribbon), or with Ctrl+Space and the symbol's name.

**Right-click** a symbol for:

| Item | What it does |
| --- | --- |
| **Place** | Starts placing it, as a click does |
| **Add to Favourites**, **Remove from Favourites** | Favourites stand at the top. They are yours, on this computer, in every project |
| **Edit in the symbol builder** | Opens it to edit. Grey on a built-in one: copy it first |
| **New symbol from this…** | A new symbol that starts as this one |
| **Copy to this project** | Makes a built-in symbol one of the project's own, named "… (copy)" |
| **Show in Library** | Opens Library on it |
| **Delete** | Deletes one of the project's own, with its earlier versions. One that is used stays, and ECAD names what uses it. **Undo** brings a deleted one back |

**Right-click** a heading for **New symbol** in that group, **Fold all** and **Open all**.

Some built-in symbols cannot be copied: most terminals, a channel's terminal, the reference arrows and a cable's marks. ECAD says why.

## The Library workspace

**Library** (Ctrl+9) has five tabs: **[Libraries](#libraries)**, **Symbols**, **Parts**, **Title blocks**
([Pages](pages.md#title-blocks)) and **Images** ([Images](images.md)).

**Symbols**

- **Find** by name, tag letter or pin. A group's word finds the group, such as `protection` or `sensors`. Everyday words work too, in any order: `isolator`,
  `motor breaker`, `normally open contact`. They are English in every language. **Source** shows all, the built-in ones,
  the project's own or those of libraries.
- **The tree** at the left has the categories, each with the project's own symbols first. A click on a heading folds it.
- **Properties** has the picked symbol's picture, its connection points and texts, and where it is used in this project.
- **The ribbon** has **Symbol** (a new one), **Edit**, **Place**, **Symbol from drawing** and **Find symbol**. A right-click has the menu
  [above](#the-symbol-library-panel).

**Parts** lists the parts of your libraries and, under them, those this project uses ([Parts](#parts)).

## Libraries

A library is one file, `.ecadlib`, with symbols and other things for every project to pick from. **Library ▸ Libraries** lists those of this
computer. **ISO** is built in. Others were [installed with ECADCraft](#libraries-installed-with-ecadcraft), or are a file you open, from this computer
or a shared drive.

1. Press **Open file** and choose an `.ecadlib` file. It is read while you work on.
2. Pick it in the list to see what it holds: each group, how many, and where you find them.
3. Its symbols are now in the [Symbol library panel](#the-symbol-library-panel), in **Library ▸ Symbols** and in Find symbol. Place one as any other.

**Placing one makes this project's own copy**, which says which library it came from. The project never needs the file again: nobody else
needs the library to open it, and a newer file changes no drawing.

| In the list | What it means |
| --- | --- |
| **Up to date** | The file is read as it stands. When it changes, it is read again |
| **Drive not there, last copy used** | The file can't be reached. ECAD uses the copy it kept, and looks again by itself |
| **Can't be opened** | Nothing of it is used. What is wrong stands beside it, with **Try again** |
| **Can't be a standard** | It lacks values that a standard has to give. **Left out** names each. Its symbols can still be picked |
| **3 things left out** | These can't be used; the rest is. **Left out** says where each is and what to write, and **Copy this list** is for whoever makes the library |

- **Offered** decides whether a group is there to pick from, for every project on this computer. Turned off, what a project took stays, and no
  drawing changes. Groups with only values have no such switch.
- **ISO beside another standard.** In a project whose standard does not stand on ISO, the symbols of ISO are not offered. Turn on **Offered** for
  them here to pick from them as from any other library. Projects that stand on ISO keep a switch of their own.
- **Used in this project** lists what the project has taken, its version, and whether the copy was edited here.
- **Remove** takes a library off the list. Its file stays, and so does what projects took. ISO can't be removed.
- **Show in folder**, in Properties, opens the folder the file is in.

**Not there yet:** of a library, only symbols of devices and parts can be picked, not its terminals, cable types, title blocks or reports.
The tab shows how many it holds and says so. **New from this**, **Send out**, **Look at update** and **Save to
library** are grey, and say why when you rest on them.

### Libraries installed with ECADCraft

The list says **Installed with ECADCraft** where a file would stand.

- **In Windows** the installer asks which you want, and those are offered at once. To add or remove one later: **Settings ▸ Apps ▸ Installed apps ▸
  ECADCraft ▸ Modify**. A newer ECADCraft keeps your choice.
- **On Linux, and in the zip for Windows,** all of them come along and none is offered at first, so you start with ISO alone. Pick one in the list and turn on
  **Offered** for its symbols.
- **Remove** is grey for one, as its file belongs to the program. Turn off **Offered** instead.
- **You opened the same library yourself?** It is listed once: the newer of the two is used, and the installed one when they are as new. Under the list stands
  which one was passed over. **Offered** goes for both, and **Remove** takes yours off the list.

## In this project

One library is the project's **standard**, picked in [Settings ▸ Standard](styles.md#pick-the-standard). What it stands on comes with it: a company's library,
then ISO, then the base. **Library ▸ Libraries ▸ In this project** shows them side by side, the nearest first, with a row for each group.

- **You get** names the libraries the project gets a group from. Where two have the same thing, the one further left counts.
- **The switch** turns a group of one library off in this project, and the next library answers. Before it is done, a question shows what changes, with a
  place of your drawing now and after. It is one step of undo, and symbols already drawn stay. The lowest library is always on.
- **Pick a row** to see in Properties what the project gets, library by library: each value, those this project sets itself, and the symbols, terminal
  types and reports of the group that were edited here.
- **Change standard…** goes to Settings ▸ Standard.

**A symbol that replaces another** is the one you place. A company's own coil is placed wherever you pick **Contactor / relay coil**, and the first one
makes this project's copy. The same goes for what ECAD places for you: terminals, PLC slots and channels, connectors, arrows to other pages, cable marks and the
next contact of a relay are those of the project's standard, where it has its own. If the library is not open on this computer and the project has no copy
yet, the built-in symbol is placed and the command line says so; where the standard does not stand on ISO, nothing is placed and ECAD asks you to open the library.

**A standard that does not stand on ISO** takes nothing from it: no value, no list of supplies to pick from, no symbol. A symbol that it does not have is named when
you ask for it, and is not drawn from ISO unless you [turned that on](#libraries): a strip, a PLC page or a connector that needs it is then not drawn, and ECAD says
which symbol is missing. The symbols you pick from are the standard's too, in the list beside the page and in the library. Still the same with any standard: the
types of terminals, the signs in the contact table under a relay, and the mark over a cable with more than two cores.

## Parts

A library can hold parts: a manufacturer's number with what it is, its ratings, its size, its terminals and the symbol it is drawn by.

**On a device:** type in **Manufacturer Part No** in Device properties. The parts that fit what you typed are listed under the field, and under the
list is what the one you look at would bring. Click it, or type its number in full and press Enter. The chevron lists, with nothing typed, the parts
this device can have: of its kind, and with no rating against one it has. A number that no library has is kept as you typed it.

What a part brings:

| | |
|---|---|
| Its fields | Manufacturer, description, supplier, data sheet, ratings, contacts, size and how it is fixed. A field that you typed stays as you typed it |
| Its symbols | The contacts it has are under **Symbols**, each to place with a click |
| What is in its box | In the parts list, as accessories of the device |
| What fits it | Under the field, each with a **+**: a click adds it as an accessory |

- **Blank is as the part says.** Clear a field and the part's value is there again.
- **Another number** takes back what the first part gave, and leaves what you typed.
- **A value of yours that differs** from the part's is a row in [Checks](checks/parts.md). Nothing is changed for you.
- The project keeps the part it took, so it opens the same where the library is not.
- All of it is one step for **Undo**.

**In Library ▸ Parts** the first list is the parts of your libraries. Search by number, manufacturer or words of the description, and choose a kind or a
manufacturer. With a device selected, **Fits -K1** leaves only what that device can have, and **Take for -K1** gives it the one you picked.
**Place** (or a double-click) goes to the page with the symbol of the part: each click there makes a device that has it. Properties shows what the picked
part brings. The second list only reads: manufacturer, part number, description, how many use it, its size and which tags. Its head counts the devices
with no Manufacturer Part No.

In a script: `partfind` finds, `partshow` shows one whole, `partpick` gives one to devices, and `place` takes a `part`.

### Cables and wires

A library can also hold types of cable and wire: a manufacturer's cable with its number, or one that no manufacturer is named for, such as `H07V-K`.

- **A cable by its number:** pick the cable in **Wiring ▸ Cables** and type in **Manufacturer Part No** in its Properties. It works as it does for a device:
  the cables that fit are listed, with what the one you look at would bring, and the chevron lists them all. Or pick one in **Library ▸ Parts** and click
  **Take for -W1**, the cable you picked last.
- **A type with no manufacturer:** the types of your libraries are at the end of the **Cable type** list of a cable and of the **Wire type** list of a wire, each
  with the library it is from. A type of wire that has a manufacturer is there too.

The cable gets its manufacturer, number, description, cores with their colours and sizes, screen, diameter and ratings. It is a cable type of the project from then on:
it is in Settings with your own, other cables can have it, and it stays when the library is not there.

- **What you typed stays:** cores, length, screen, description and supplier that you typed on the cable are over those of its type. Where you had typed another part
  number, its supplier part number, pack sizes and web pages go with it.
- **Too few cores:** a cable with wires on more cores than the type has does not take it. ECAD says which cores are used; nothing is removed.
- **A name the project has already:** the new type gets the short name of its library after it, `Flex 4G1.5 (ECM)`.
- The BOM lists a cable on a reel only where its settings say so ([How it is bought](reports.md#how-it-is-bought)).
- A type of wire brings no part number: a wire is bought by its size and colour.

In a script: `partfind {kind: "cable"}`, or `"wire"`, finds them, and `partpick` takes `cables` or `wires` in place of `devices`.

## Built-in symbols

| Kind | Symbols |
| --- | --- |
| Coils and contacts | NO, NC, change-over, and power contacts (1 to 4 poles, `L1` to `T4`); solid-state relays; the trip contacts of an overload relay (95-96 and 97-98) |
| Timers | The coil of an on-delay and of an off-delay timer, with NO, NC and change-over contacts for each; the coil of a timer that gives a pulse |
| Other relay coils | The set coil (S) and the reset coil (R) of a latching relay, a latching relay with one coil (mechanically latched, or set and reset by polarity), and an AC relay |
| Protection | Isolators, with fuses or without, MCBs, an MCB with N, and an MCCB with trip settings, for as many poles as you need; RCDs for 1 or 3 poles and N; motor circuit breakers, overload relays, RCBOs, fuses, a fuse terminal and fuse banks; a surge arrester, a varistor, an RC suppressor, a diode and a bridge rectifier |
| Supplies and loads | Power supplies (for one phase and three, plain and with a DC OK contact), a DC/DC converter, a DC UPS and a battery, drives, transformers (single-phase, 3-phase, with a centre tap to earth, with taps), mains filters, motors (3-phase with 3 or 6 terminals, single-phase and DC), fans, solenoid valves, a heater, lamps, an LED, a horn, a buzzer and a beacon |
| Small parts | A resistor, a potentiometer, a capacitor (also polarised), an inductor or choke. A capacitor and a potentiometer can't be tried in the simulation yet |
| Meters | An ammeter, a voltmeter, an hour meter, and a current transformer |
| Operators | Push buttons that spring back or stay in, selectors with two positions and with three (1-0-2, which stay or spring back), key switches, emergency stops |
| Sensors | Proximity switches (2- and 3-wire), photoelectric sensors (3- and 4-wire), a light barrier in two parts, float, flow, pressure, temperature, roller and interlock switches; transmitters; resistance thermometers (2-, 3- and 4-wire), a thermocouple, a PTC thermistor |
| Safety | A safety relay with its contacts (3 NO and 1 NC), or without them: place NO and NC contacts with its tag |
| Earth | Plain earth, protective earth and functional earth, and a connection to the frame, where a wire ends; an earth bar with 1 to 40 termination points |
| Terminals and connectors | Terminal blocks, connector halves (plain, D-sub, M12), a socket outlet, RJ45, USB-A, USB-B and USB-C bulkheads (with their pins, or as one connector for one cable) |
| Cables | A twisted pair, a screen, and the pieces of a long screen: start, middle, end, end with earth |
| PLC, network and references | Slot bodies and channels; a network switch with 4 to 16 ports; the reference arrows |
| Single-line drawings | 30 symbols, from the incoming supply to the motor. They go on a [Single-line page](single-line.md) |
| What has no symbol yet | A black box. **Edit symbol** changes its terminals |

**More contacts or poles on one symbol:** push buttons, selectors, key switches, emergency stops, the switches of float, flow, pressure, temperature, position and guard,
MCBs, MCCBs, isolators, RCDs, fuses and power contacts start with the usual number. Select one on the page and change how many it draws under **Drawn here** in Properties. What is added has the
next numbers (`23 24` after `13 14`), and all of it works together in the simulation. For NO and NC in one symbol there are ready ones, or place an NC with the same tag.
There is one tile for each of them and none for a size: a search for `3-pole` finds the MCB, and you set its number. The sizes of before, as `mcb3`, stay in the
projects that use them, and can be placed by typing their key.

**Sizes** are those that print on A3. A contact, coil, lamp or push button is 10 mm from connection point to connection point, with poles 5 mm apart;
an MCB or motor circuit breaker 15 mm; an RCBO or RCD 20 mm; a motor Ø 12 mm; a terminal Ø 2 mm.

**They line up.** Every connection point is on the 5 mm grid, and symbols with as many poles have them at the same places. A breaker, a contactor, an
overload relay and a motor one below the other are joined by straight wires.

**The tag letter** comes with the symbol (a coil `K`, a fuse bank `F`). Change it in **Settings ▸ Text and tags**
([Devices](devices.md#tag-settings)).

**A pulse timer, a latching relay and an AC relay** have a coil of their own and the plain contacts: place NO, NC or change-over with the tag of the coil.
A latching relay with two coils is one device: once one of them is placed, the other is offered for it as its contacts are ([the three kinds](simulation.md#a-latching-relay)).

**The contacts of a timer** are placed with the tag of its coil, as those of a contactor are, and stand in its contact table. Use the delayed ones for what
waits and the plain NO and NC for what moves with the coil. A delayed contact is numbered 7-8 (NO), 5-6 (NC) or 5-6-8 (change-over) after its place among the
contacts, as `17/18` and `25/26`; a plain one 3-4, 1-2 or 1-2-4. The list of the device's contacts can
[say which are delayed](references.md#say-what-contacts-a-device-has), and then they are placed from it too. How long they wait is in [A timer](simulation.md#a-timer).

**The auxiliary contacts of a motor circuit breaker** or overload relay are NO and NC contacts placed with the same tag (`-Q12`). Each shows where the
breaker is, and the breaker's contact table lists them.

- The breaker is rated by its setting range, `2.5–4 A, 50 kA`, and also takes a rated current, trip class, poles and rated voltage: `4 A, 2.5–4 A,
  class 10, 50 kA, 3P, 690 V AC`.
- The overload relay is rated by its range and trip class: `2.5–4 A, class 10`.

**The safety relay** has its test pulses out at S11 and S21, their inputs at S12 and S22, its reset at S34 and a signal for a PLC at Y32. The reset is
one terminal: 24 V through a button, or an output of a PLC. A relay whose reset has two terminals is a symbol of your own.

**An emergency stop stands straight over it** when it is turned over: select it and press **Mirror Y** in Draw ▸ Modify. Its 11 and 21 are then at the
bottom, over S11 and S21.

**A drive** is fed by one phase or by three. Its control terminals are a symbol of their own: place it with the drive's tag, on another page if you like.
In the simulation their 24V terminal gives nothing, so feed EN and the safe stop from the 24 V of the drawing.

## Draw a new symbol

1. Press **Library ▸ Symbol**. The builder opens on an empty sheet with a grid, and its tools take the place of the **Symbols** tab's buttons on the
   ribbon. **Before it can be placed**, at the right, shows what is still missing.
2. **Draw** it (D) with the tools of a page: Line, Polyline, Rectangle, Circle, Arc. **Text** (T) is for a text that is always the same.
3. **Point** (C), a connection point: click where a wire lands, usually at the end of a lead. It goes on the 5 mm grid. Type its label (`L+`, `PE`), or press
   Enter for none.
4. **Slot** (S), a place for text: click where a text of the device goes: tag, description, rating, part number, manufacturer, function, location. **R** turns it,
   **H** and **V** change its alignment. A [reference arrow's symbol](references.md#the-arrows-symbol) has its own three.
5. **Origin** (O): click the point that the cursor holds when you place it.
6. In **Details** give it a name, a key (`psu1`) and a tag prefix (`G`), and say what that letter stands for (`Power supplies`).
7. **Drawn for** says which drawing it is made for: **Schematic**, **Single-line** or **Panel**. A schematic symbol goes on the drawn pages, a single-line
   one on a [Single-line page](single-line.md). One for a panel can be kept and looked at.
8. Press **Save to project**, at the left of the ribbon. While it is grey, hold the pointer on it: it says what is missing. The symbol stands under **This project**; **Place** places it.

**The builder keeps your draft.** Open another tab or workspace and come back to **Symbols**: it is as you left it. **Close** goes back to the
symbols, and what you changed stands under **Drafts**, with **Resume** and **Discard**, also after ECAD stops. Nothing is in the project until you save.

### Smart options: contacts, and what repeats

Press **Contacts** or **Repeat** on the ribbon, or under **Smart options** in **Details**. Leave them out for a plain symbol.

**+ Contacts** puts in a contact that is ready drawn, with its terminals numbered (`13 14`). **+ Add at the end** adds the next (`23 24`), and
**− Remove the last** takes one away. Each is **open** or **closed** at rest. **Worked by** draws the sign of a push button or of a handle that turns.

**+ Repeat** draws a part of your own drawing many times. Draw it once, as one fuse with its busbar to the next, pick what repeats, and press it:

1. The colours show what each part does: **Repeats**, **Between**, **Stretches** or **Goes to the end**. What has no colour is drawn once. Where that is
   wrong, click the part and change it at **Picked part**.
2. Set **Goes** (across or down), **Spacing**, **How many** there may be (`1-12`, or only `9, 15, 25`), and how its terminals are numbered.
3. **What comes of it**, under the drawing, shows it with few, some and many. **Starts with** is how many it is saved with.

**On a page** each placed symbol can draw another number. Select it and open **Drawn here** in Properties:

- **How many** draws more or fewer of what repeats.
- **Contacts drawn** chooses the contacts that stand here. Another copy of the same device can draw the others.
- **Contact 1 closed in** sets the positions a contact is closed in, for this device wherever it is drawn.

A connection point with a wire on it never goes: ECADCraft refuses the change and names the wire.

### How it works

Needed only for the [simulation](simulation.md). Pick the tab **How it works** and say what it is: a switch or button, a breaker, a coil, a load or a
sensor. For a switch, pick a ready set of positions, such as **1 - 0 - 2**. Then pick a position above the drawing and **click a contact** to close
or open it there. The position **at rest** is the one pages and prints show. A position can spring back when it is let go.
**Position** and **Remove the last**, on the ribbon, add one at the end and take it away.

It is stored when you save, as a step of its own: undoing a new symbol takes two steps. What this form has no field for, as a timer's time, is set with
[Give it a kind…](simulation.md#tell-it-what-your-own-symbols-are).

### Panel

The tab **Panel** says how the device stands on a [panel layout](panel-layout.md): how it is **Mounted**, its **Width**, **Height** and **Depth**, for
one on a rail the **Rail above lower edge**, and for one in a door or a wall the **Hole** and the **Depth behind**. Leave blank what you don't know: a
box of the right size with its tag is enough for most layouts.

The **grid** behind the front is at its real scale, and says what one square is, so you can count a size. The rail is drawn behind the front where the
device holds on to it: blank, that is the middle.

Turn on **Terminals** to show on the front which terminal is where. It starts with none:

- **Click on the front** where a terminal is. It is the next connection point of the symbol that has no place yet.
- The list says which connection point each one is. Pick another there; one that is used already swaps with it. **Remove** takes it off the front.
- **Add all** puts those with no place yet where the drawing suggests.

Turn it off to take them all away. The symbol's connection points on the schematic stay as they are.

A shape the symbol has, such as a raised middle, is kept as it is when you save.

A device uses these values only where it says nothing itself. In its Properties they are shown faint, and typing another is for that device alone. A
terminal strip takes none of them, as it is as long as its terminals.

### What a connection point says

In **Details** each point has a row:

- **How many wires it takes:** two unless you change it.
- **+ or -**, on a DC device. Turn on **Has polarity** when the device works one way round only ([Which points are + and
  -](wires.md#which-points-are--and--)).
- **Supply side or output**, on a power supply, a transformer or a protective device. Every copy you place starts with it. Left as **not set**, the
  point's marking says it.
- **Protective earth**, on or off. Every copy you place starts with it. A point with the key PE or PE2 is earth until you switch it off.
- **Poles**, on a breaker or a fuse whose points say neither: the builder asks which they are, and offers the usual pairs as two buttons, one each way
  round.

### Change what is drawn

**Select** (V) picks; Shift adds or takes away. A box drawn to the left also takes what it only touches. Then drag it, move it with the arrow keys,
turn it (**R**), mirror it (**X**), duplicate it (Ctrl+D) or delete it. A single shape is stretched by its grips. Ctrl+Z, Ctrl+Y and
the two arrows at the top of the window work inside the draft. The builder always snaps to its grid, and the wheel zooms: that is why Grid, Snap, Ortho
and the zoom are grey in the bottom bar here.

**Modify** works on what is selected: its tools are on the ribbon, more of them under its name, and M takes one after the other. With nothing selected, click what it is for.

| Tool | Does |
| --- | --- |
| **Move**, **Copy** | Click what to move, then where it goes. **Copy** goes on until Enter |
| **Rotate**, **Mirror X**, **Mirror Y** | A quarter turn, or the sides change places. **Mirror in a line** asks for the line |
| **Trim**, **Extend** | Click the part to take off, or near the end to bring on to the next line |
| **Align in a row**, **Align in a column** | The one on the left, or the upper one, stays, and the others line up with it |
| **Array** | Rows and columns, or round a point. Copied points take the next numbers |
| **Match properties** | Click a text, then the text that takes its height |
| **Fillet**, **Chamfer** | Click the two sides of a corner, then type the radius, or how far back to cut |

## Make a symbol from the page

1. Select lines and texts on a page, such as a box with leads and the text `-LS1`.
2. Choose **Make symbol**, at the right of the wheel. The builder shows them on the grid.
3. Look at what it offers, drawn dashed: free line ends as connection points, a text like a tag as the tag's place. Accept them in **Details**.
4. **Save to project** accepts what is still offered, and puts a device with the new symbol in place of the drawing. Untick **Replace the drawing on page …** to keep the
   lines.

A [device drawn from lines](devices.md#make-a-device-from-a-drawing) has **Make symbol** on its wheel. It keeps the device, its connection points and
its wires.

## Edit a symbol

1. Right-click a placed copy and choose **Edit symbol**, or press **Edit** in Library. A built-in symbol becomes a copy of the project's own, and
   stays the kind of thing it is: a CPU redrawn is still a CPU.
2. Change it and save.
3. If copies are placed, **Before saving** lists each of them, by page and tag, and what changes there. Tick those to update, and press **Save**. It
   is one step of undo.

- **A clash** is a copy where the change would lose a connection. Its row is red, names the wire and is not ticked.
- **A copy you leave** shows **update available** in Symbol properties, with **Update** and **Compare**.
- **An update keeps** the device, its connection points and its wires. The end of a wire follows a point that has moved. A label or a number of wires
  set by hand on the device stays; which points are + and - is always the symbol's.
- **A terminal keeps its type:** a fuse, a disconnect or a terminal of several levels whose symbol you edit is still that on its strip, in the lists and in the BOM.
- **Points joined inside** a built-in symbol stay joined: a terminal redrawn with a third clamp is still one piece of metal.
- A symbol drawn on an empty sheet is a general device.

## Updating built-in symbols

When a newer ECAD draws a built-in symbol differently, your project keeps its older copy until you say so. Then the Symbol library shows **Update from
library (n)**, and Checks has the note **Built-in symbols older than the library** with the same button.

It moves every copy of those symbols to the newer drawing, in one step of undo. Each copy keeps its place, its texts and its wires. A symbol whose new
drawing no longer has a point that a copy uses is refused, and the copy is named. Your own symbols are not touched.

## Limits

- A symbol you draw lives in its project: there are no shared library files yet.
- No maker's parts come with the program: parts are in the libraries that you open.
- A cable has no part from a library yet. A part of your own is made in the source folder of a library, not in the program.
- What can be typed is in [Commands and scripts](scripts.md#library).
