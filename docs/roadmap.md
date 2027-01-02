# ECAD roadmap

**The one list of what is planned, open or put off.** If work is not here, it is not planned. A brief in [briefs/](briefs/README.md) says
how an item is built; it never holds an item this page does not.

**On this page:** [the plan at a glance](#the-plan-at-a-glance), then the releases ahead in order, [Deferred](#deferred), what [waits for
the owner](#waiting-for-the-owner), what was [dropped](#dropped) or [joined](#joined), and last everything [built already](#built).

## How this page is kept

- **Every item has a number that never changes,** also when it moves to another release. Lanes, commits and pull requests name it.
- **The mark after an item's number says how far it is:** none, not started; `W`, built and in the current wave, not in `dev` yet; `✓`,
  done and in `dev`. The row stays, and the user guide says what the app now does. Half built has no mark: the "Today" column says what is
  missing. An item built as part of another is under [Joined](#joined), and one decided against under [Dropped](#dropped). Items finished
  before 24 December 2026 are not listed.
- **Design first** at the end of a row: its look is agreed with the owner, as pictures, before any of it is built.
- **Stores** at the end of a row: it adds something to the project file, so the format lane adds it.
- **When something is put off, found missing or asked for, it is added here the same day,** in a release or under [Deferred](#deferred). A
  "later" note in a brief, a lane's log or a pull request does not count.
- **A release is not tagged while it has rows without a `✓`.** Each is built, or moved to a named release by the owner. When it is tagged,
  its rows move to [Built](#built).
- A button that is greyed in the app has a row here, or it goes.
- **From** says where an item came from: the owner, the approved design, using the app (tests, reference drawings, hand trials), or a
  review. A new number is the next free one of its area.

## In progress

**0.4.1** is done, and tagged `ecad-v0.4.1`. The work goes on with 0.5.0. The live list of work is the [open pull requests into
`dev`](https://github.com/convyares-FCSL/ecadcraft/pulls?q=is%3Apr+is%3Aopen+base%3Adev). Releases are tagged on `dev`. To take an item
on, ask in Discussions › Proposals first.

## The plan at a glance

| Release | What it finishes |
| --- | --- |
| 0.2.7 to 0.3.0 | [Built](#built): the app mostly complete, the alpha |
| **0.3.1** | **Right first:** every fault the first full trial found, in a circuit, on paper or in what the window says |
| **0.3.2** | **Quicker to draw:** symbols join in line, one small card for every tool, Draw's ribbon and side panels |
| **0.3.3** | **Lists you can work in:** everything changed where it is listed; wire types and potentials set apart |
| **0.3.4** | **Settings, Help and first impressions** |
| **0.4.0** | **Simulation and the PLC:** run a circuit, watch and force, test scripts, and the link to a real PLC over ADS and OPC UA |
| **0.4.1** | **The electrical code in its layers:** the largest crate divided by what each part is for. Nothing new on screen |
| **0.5.0** | **Libraries:** the `.ecadlib` file and its manager, the ISO library, and every symbol and default gone through |
| 0.5.1 | Parts and their data: choose a part and the rest fills in |
| 0.5.2 | **The US way** (symbols, sheets, ladder pages, inches), and the Standard Company library |
| 0.5.3 | Samples and lessons |
| **0.6.0** | **Makers' data,** a library for each maker, PLC cards included; the project file is fixed with the first public release, most likely this one |
| **0.7.0** | **Plugins:** the app opened to others, and what is tied to one vendor |
| **0.8.0** | **Everything else:** more makers, other systems (old drawings, other CAD), and what was waiting |
| 0.8.1 | Proof for the finished machine: fault protection and the test sheet |
| 0.8.2 | Wires on the panel: routes, trunking fill, the workshop's cut list |
| [First public release](#the-first-public-release-when-the-owner-says-so) | The installer, the packages, the website and the videos: not tied to a version, most likely with 0.6 |
| [Deferred](#deferred) | Agreed ideas for after that |

**What decides where an item goes:**

1. **Wrong before slow, slow before new.** What is wrong or misleading comes first, then what a person meets all day, then what is new.
2. **A thing is defined before anything is built on it.** Wire types and potentials (WIR-106) before their screens; what a symbol says
   about its behaviour and its front (SIM-1, SYM-27) before the symbols are gone through; all of it before the file is fixed.
3. **Shown once it stands.** Videos, lessons and the last pictures come after the screens they show.
4. **Libraries before makers' data, and both before strangers.** Libraries, parts and makers' data have releases of their own.

### What runs at the same time

A **release** is what a person gets, and is tested as one. A **lane** is a part of the code, and is what keeps work apart: no two lanes
that run together own the same folder. So several releases are worked on at once, and each is tagged when its rows are in.

| Step | Side by side | What each has to itself |
| --- | --- | --- |
| 1. Right first (0.3.1) | The circuit and every check, then its speed · the page and paper · the window · the guides, the demo project and the PDF | `ecad-electrical/checks` and `circuits` · symbols, labels, `ecad-electrical/wires` and `ecad-drawing-style` · `ecad-app/shell` and `inspector` · `docs` and `samples` |
| 2. What all share | The ribbon (UI-51) · the one list (UI-54 to UI-57) · the one card (DRW-48, UI-60) · the wire and its figures (WIR-106, WIR-109, WIR-110, WIR-97) | `ecad-app/commands` · `ecad-widgets/table` · the tool's prompt and picker in `ecad-app/shell` · `ecad-model` and `ecad-electrical/wires` |
| 3. The screens (0.3.2 to 0.3.4) | The drawing tools · the side panels · Devices and Parts · Terminals and PLC · Wiring · Panels, Library and title blocks · Settings and Agent · Home, Help and Release | `ecad-engine`'s tools · `inspector`, `pages`, `history`, and the left panels and **New page** in `shell` · `devices`, `reports` · `terminal_strips`, `plc` · `wires`, `cables`, and Potentials and wire types in `settings` · `panels`, `library`, `title_blocks` · `settings`, `agent` · the rest of `shell`, `publish` |
| 4. Libraries (0.5 and 0.6) | The library file first; then the ISO library with its review group by group · parts, then a library for each maker · the US way and the company library, then samples · fault protection · panels and routing | Data files, each library its own · `ecad-electrical/circuits` · `ecad-electrical/panel` |

- **No other lane that changes the app runs beside step 2.** Its four parts touch every screen, but not each other. It is short, and it is what keeps the lanes
  of step 3 apart.
- **At most four lanes run at once** beside the simulation and the 3D link, so step 3 goes in two rounds. First the drawing tools, the side
  panels, Wiring, and Terminals and PLC; then Devices and Parts, Panels, Library and title blocks, Settings and Agent, and Home, Help and Release.
- **In the engine, the drawing tools lane has the files that take clicks** (`interact`), and the lane of a list has the commands of its subject.
- **Simulation runs beside all of it from the start,** on a branch of its own, as the 3D link and leaving CADCraft did. It is new code
  that reads the drawing and changes nothing in it: the kinds first (SIM-1), then an engine with no window, tested on small circuits, then
  the page and its panels, last the scripts and Manage. It adds one workspace and one file of commands, takes in `dev` every few days,
  stores nothing in the project file until the format lane adds it, and works with a table of kinds of its own until the symbols carry
  theirs (SIM-9). It goes out when it is ready, 0.4.0 at the latest.
- **From step 4 on there are three more tracks** that do not wait for each other: libraries and parts, fault protection, and routing.
  Fault protection starts as soon as a wire holds its figures (WIR-110), routing once there are panel symbols (SYM-27). A track that is
  ready early goes out early: the owner moves its rows to the next release.
- **Two things still stand alone:** the review of how the app is built (TOOL-25), and fixing the file, both in 0.6.0. The other lanes
  pause for them.
- **The side panels lane owns the properties panel.** The lists use its parts, and ask it for a change.
- **A new setting** goes where the list of SET-12 puts it.
- **The 3D link** (PAN-46, PAN-47) runs beside all of it, where SolidCraft is installed.
- **New stored fields go through the format lane.** A lane says what it must store (the rows that say **Stores**); the format lane adds it
  all, and the record version moves once per release. Until then the lane builds its items that store nothing new.
- **What is left in common** (the texts of the app, the list of checks) is changed in small commits and merged daily.
- **Agree the look first.** What each screen of 0.3.2 to 0.3.4 holds has been agreed with the owner in mocks; the designer finishes the
  look one screen at a time, ahead of its lane.

## Settled

These hold until the owner changes them here. A review, a lane or a new idea does not reopen them; it adds an item below, and agreed work
keeps its place.

- **The order:** the releases above. Simulation and the PLC are 0.4, libraries 0.5, makers' data 0.6, plugins 0.7, and everything else
  0.8. 0.4 is built beside 0.3.4 and 0.5, on another computer, and none of them waits for it. An item keeps its release until the owner moves it.
- **The name** is ECADCraft.
- **An independent, open source app** under MIT or Apache-2.0. It works alongside SolidCraft through the panel exchange file, and does not
  become a plugin or a part of another app.
- **ECADCraft stands on its own,** without CADCraft's code beyond what [ATTRIBUTION.md](../ATTRIBUTION.md) names.
- **No backward compatibility before the first public release,** and always after it.
- **What is tied to one vendor is a plugin,** built after the plugins themselves and after the first public release: its file formats, its
  catalogue, its configurators. ADS, the link to TwinCAT, is the one exception and is built in. Makers' libraries are data, not plugins.
- **Parts and symbols come from library files,** never built into the program.
- **The reference pack shows what the app must be able to do;** it is not the standard, and the app is never made worse to match it.
- **The small rows matter as much as the large ones.** A page that says 24 V where it should, with no text over other text, is what makes
  professional software.
- **Only what a change reaches is worked out,** in every calculation and every list.

## Who it is for

A small production team, or one electrical designer, who has to design and release a panel without the resources a
mechanical department has. The promise: a small panel, drawn, checked and issued in a day, with a drawing the
workshop can trust. Draw first and choose the parts later; one file; no database and no server.

What follows from it:

- **Right before broad.** A drawing that is wired wrong and looks right is the worst fault the app can have. Circuit
  checks are a main feature.
- **Real jobs lead.** The owner draws real jobs in it, and what slows them down goes to the top of this list.
- **The first public release is most likely 0.6:** the owner says when, and it goes out with the release that is ready then. From it on, every version opens the files of every earlier public one. Before it there is no
  backward compatibility, so the base stays clean.

## What we aim for

A panel book an engineer would hand to a panel builder, done better than the tools it replaces:

- **Frame:** A3 pages with a lettered column grid and numbered rows; every reference names a page, a column
  and a row. Page numbers are chosen by the designer (`100`, `105`, `110`…), not counted.
- **Title block:** a revision table with status, function (`=`) and location (`+`), the project and drawing
  title, the drawing number, and this, next and total page.
- **Conductors:** each drawn as it is wired, labelled with its wire number, cross-section and colour
  (`L-01 2.5 Brown`); every conductor on one potential shares the number. Cable cores are labelled at their
  ends.
- **Devices:** IEC tags (`-K01`, `-Q03`), dashed location boxes, contact references under contacts, contact
  mirror tables under coils, PLC cards with channel labels.
- **Generated pages:** cover, revision list and contents, BOM by location, a graphical page per terminal
  strip (jumper bars, cables and cores), a cable-type list and a cable list.

## Release 0.3.1: right first

What the first full trial of 0.3.0 found wrong or misleading: in a circuit, on paper, or in what the window says. Small rows count as much
as large ones. Each fault gets a failing test before it is mended.

**First:** UI-41, then TOOL-36, alone, as almost every change meets in those tables. Then CHK-42 and UI-64, as they hide other faults; DRW-41, a drawing that looks wired and is not; and UI-50, which finishes UI-41.

**First in**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-41 ✓ | Only the person changes workspace. Draw and Panels each keep a page of their own: picking a page of the other one, stepping the pages, adding or deleting a page, undo and an agent never switch. A workspace with no page to show has its empty screen ([how](user/workspace.md#the-workspaces)) | Built. **Go to**, a link and Search commands go to the workspace of what they show | Owner |
| TOOL-36 ✓ | The tables that list every command and every ribbon button split into one file for each workspace, with nothing changed for the person using it | Built: a file for each workspace's ribbon and for each subject's commands, joined in the order they had | Reading the code |
| REP-33 ✓ | Comparing two revisions names every value of a device that changed, with what it was and what it is: a breaker's poles, current, curve and breaking capacity, a coil's voltage, a motor's power, a connector's pins | Built: a changed value was listed as "Type", with nothing under Was and Now | Use |

**What is wired, and what the checks say**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-41 ✓ | A symbol placed, moved or copied onto the straight piece of a wire is wired into it, as a terminal is: a contactor on a wire gives two wires. A wire or Multi-wire drawn straight through a symbol is wired to both its sides. All the poles that stand on wires, or none. Never into a PE wire, unless it is a terminal or a connector. The wires that will be cut are marked before the click. Where it can't be done the pointer says why, and the check warns that the wire runs through the symbol without connecting to it. It does not depend on the switch of DRW-42. One undo step | Built ([how](user/wires.md)): the wires to be cut are marked before the click, and a wire that still runs over a point without joining it is a row in Checks. Only a terminal or a connector pin was cut in; any other symbol looked wired and was not | Audit |
| CHK-42 ✓ | Nothing says "No checks" when there are some. The panel of a page, a device, a wire or a terminal shows all that Checks has on it, and a wire's **Status** has no tick while it has an error. One loose line is one row | Built: every panel and the wire list's Status ask one place, which also knows a net's row is about every wire and terminal of it. A line with a free end is one row, **Open end** or **Loose wire** | Owner |
| WIR-105 ✓ | A cable's ends are headed **From** and **To** everywhere: in the list, its detail and on paper, in the order it is drawn | Built: **From** and **To** in the list, the drawing, the detail, Checks and the reports ([how](user/cables.md#which-end-is-which)). From is the end planned so, else the end the first core is drawn from; **Swap ends** turns it round, and no tag decides it | Owner |
| WIR-112 ✓ | Two cables' screens or cores between the same two points, and cables in a ring, each have their line in the wire list, with the ends their own cable has | Built: each core that runs along a drawn line has a wire of its own ([how](user/cables.md#cables-side-by-side)), and the check **Line missing from the wire list** names what is left, such as a second line with no cable on it. One drawn line still takes one cable: the second needs a line of its own | Building WIR-92 |
| REP-40 ✓ | A comb busbar is on the BOM as often as it is bought, also where one length is cut for several places. First a test that shows when the count is wrong | Built: two tags of one part are 2 in pieces, and 1 in metres with a Stock length. Two tags in two locations are 1 by part and 1 in each location. A comb busbar lies in one place, so one tag whose runs join devices on two rails has the length on its own rail only, and Checks says so: **Comb busbar on two rails, counted on one** ([how](user/checks/panel.md#comb-busbar-on-two-rails-counted-on-one)) | Reference drawings |
| CHK-45 ✓ | A contact whose device has no coil, or nothing else that works it, is a row in Checks | Built: one row a device, at its first contact. A hand, a breaker, an overload, a sensor, the device a part belongs to and a linked auxiliary block's contactor count as what works it, and a coil on any page | Audit |
| CHK-46 ✓ | A second coil given a tag that has one already is asked about when it is placed, and is a row in Checks | Built: the prompt says where the coil is and Enter does not take a second one; the row says where each is, and **Ignore** says it is right. A coil with points of its own (B1, B2) has no row | Audit |
| CHK-47 ✓ | Neutral joined to earth, and a coil with one side open, are warnings. One place in the project can be marked as the neutral and earth bond, and is then right. Stores | Built: N is a potential of the kind neutral, and 0V a return, whose earth stays a note. The bond is marked from the row (**This is the bond**) or typed, and shown above the potentials table. A second one says where the first is. Lamps and valves with one side open stay notes | Audit |
| CHK-48 ✓ | The voltage of a coil, a lamp, a power supply and a sensor is held against the supply that feeds it, as a motor's is | Built: coils, SSR inputs, lamps, loads, power supplies, transformers and sensors, by the same way back and tolerance as a motor. AC on DC is a row whatever the voltage; a blank value has none. What a PLC output gives is not read | Audit |
| CHK-20 ✓ | A signal between two devices whose supplies do not share a 0 V is reported: a PLC input on one supply and its sensor on another reads nothing until the two are joined | Built: PLC signals to sensors, other slots, coils, lamps and loads, one row for two supplies. A volt-free contact fed from another supply and a 0 V with no name are not read | Owner |
| CHK-44 ✓ | Two CPUs in one PLC node are a row in Checks, and the second is asked about when it is added | Built: a row for the node, a question in the PLC screen's Add slot, and the reply of `place`, `plcadd` and `plcslot` | Owner |
| CHK-60 ✓ | Going to a cable from a check or a list shows its first drawing in the book | Built: every row about the cable, its row in a list and **Set cores…** go to its first drawing, also after a page is moved. A row about one core or one slash goes to that one | Building TOOL-34 |
| CHK-50 ✓ | Notes of one kind, such as **No part chosen** and **Required fields**, are one row that opens | Built, on the Checks screen and in the right panel: two or more notes of a kind are one row with their number, closed until it is opened. Errors and warnings keep a row each | Audit |

**On the page and on paper**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-43 ✓ | A symbol always lands on the grid, also after the pointer has rested on another symbol | Built, with Snap on: a symbol placed, moved, copied or pasted lands on the grid. It could land 0.25 to 0.5 mm off | Audit |
| CHK-41 ✓ | Text that prints over other text, a wire or an arrow is a row in Checks, with a jump to it. A contact table keeps clear of an arrow's text too | Built: every text of a drawn page is measured as it prints, and one more than 0.3 mm over another text, a wire or an arrow is a row that names what it is over; so is one over another device's symbol or past the frame. Report pages and panel layouts are not read | Audit |
| WIR-93 ✓ | A wire's number, size and colour are clearly apart in its label, upright as well: 24V-01 and 0.5 can't be read as one number | Built: twice the space between two words, wherever a label is drawn | Audit |
| WIR-113 ✓ | A wire's number, size and colour keep off a location box's outline, as they keep off wires and symbols | Built: a label ECAD places goes along its wire, or to its other side, clear of the dashed line. One moved by hand stays where it was put | Audit |
| WIR-94 ✓ | A reference arrow says what it carries: its name, such as 24V or 0V, prints beside its places from the start, on screen, in the PDF and in print. The name keeps clear of the wire's number and other text. It can still be switched off | Built: in line after its places, or beside the arrow where that is not free | Audit |
| DRW-55 ✓ | A symbol prints its description, its manufacturer and part number, its location and its function beside its tag, all on from the start, each with a tick to turn it off. The tag is the largest, then the description, then the others in one size. The place of its coil or its contacts prints in red, under the description or on the other side. Looked at first as a picture of a full A3 page at its printed size. Design first. Stores | Built: each text beside a symbol has a tick in Symbol properties, Page properties and Settings, with where its value comes from, and `showtext` sets every one of them for a symbol or a page. A contact table always starts 10 mm under its coil, a project setting. Checks lists a text that runs into something | Owner |
| PLC-53 ✓ | The page made for a PLC slot keeps the whole slot inside the frame | Built: every slot tried fits, on A3, A4, Letter, Legal and Tabloid, and the channels a sheet does not take go on on the next page. Tests hold it on A3, Letter and upright A4. The slot found past the edge was no such page: its channels were put down by hand, in one row (PLC-54) | Audit |
| PLC-54 ✓ | **Draw the missing channels** stops at the frame's edge and says which channels are left, as **PLC** in Draw does | Built: the channels that fit go down, and Properties and the answer name those left. Pressed again on another page, it goes on with them where a page made for the slot has them; where something is drawn there, or none fits, it draws none and says so | Building PLC-53 |
| WIR-99 ✓ | A cable drawn with its cores fanned out keeps its look, with the name in a box on the trunk, and is right at any number of cores and any distance: where the cores fan in and out, each core's label is centred on its core and all stand in one line, and the trunk meets the middle | Built for 2 to 12 cores; a cable of one core has no fan, and one too short for a trunk is drawn traditional | Owner |
| SYM-33 ✓ | A terminal's label stands in the same place in the symbol builder and on the page | Built: the builder writes each label where the page does | Audit |
| REP-37 ✓ | Pages added one after another go into the book in the order they were added ([how](user/pages.md#add-rename-number-and-move-pages)) | Built. The order was lost where a page waits in the other workspace: a report added in Panels, a panel page added in Draw | Audit |

**What the window says and does**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-50 ✓ | A page is opened where you are. A panel page picked in Draw's Browser opens in Draw, with the tools that do not apply greyed; the next and previous check do the same. Only what you press to go somewhere changes the workspace | Built ([how](user/workspace.md#the-workspaces)) | Owner |
| UI-64 ✓ | A box that looks as if it can be typed in can be. What is only read is drawn as read, and a test keeps it so | Built ([how](user/workspace.md#properties)) | Owner |
| DRW-54 ✓ | A command left running on a page never blocks another workspace: going to another tab or back ends it, the page takes no keys while it is hidden, and a refusal names the command that is running | Built ([how](user/workspace.md#the-workspaces)) | Owner |
| UI-53 ✓ | **Split** is taken off until it is built properly (UI-4) | Built ([how](user/workspace.md#the-lists)) | Owner |
| UI-52 ✓ | The small menus of the ribbon are as wide as what is in them | Built ([how](user/drawing.md#the-ribbons-tools)) | Owner |
| UI-61 ✓ | The right panel is headed by what it shows, or by nothing | Built ([how](user/workspace.md#the-lists)) | Owner |
| UI-40 ✓ | One standard question, **Are you sure?** with **Yes** and **No**, before any command that changes a lot at once. **Renumber pages** and deleting pages are the first to ask it; others join as they are found | Built ([how](user/pages.md#add-rename-number-and-move-pages)) | Owner |
| UI-73 ✓ | The wheel of an empty place on a page has **Print…** | Built: Print… is at the left and Paste stays at the top left; a test holds that no two entries of a wheel share a place | Building TOOL-30 |
| UI-62 ✓ | The notice on Home about projects with no file yet names them, opens or lets go of each, and can be closed | Built ([how](user/projects.md#recent)) | Owner |
| UI-66 ✓ | A panel at the right opens at the first click on its head, and a check picked in a list is shown there | Built ([how](user/checks.md#where-to-see-them)). Heads that do nothing after a start were found beside a list in a narrow window, and mended; on a page it could not be made to happen, so it is looked for again in the next trial | Use |
| PAN-44 ✓ | **Panels ▸ Panels** shows all its rows, and a narrow side's title never runs over the text beside it | Built ([how](user/panel-layout.md#panels--manage)) | Owner |
| DEV-93 ✓ | **Choose part…** says what it does until there is a catalogue (SYM-10): it opens a field to type in | Built ([how](user/reports.md#the-bom)) | Audit |
| FIL-51 ✓ | A merge that asks about two ratings names what differs and shows both values | Built ([how](user/history.md#choose-for-each-conflict)). The question is one for all of a device's ratings, so each side's change to another rating is not kept by itself | Building REP-33 |

**Speed and the project**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-40 ✓ | A change works out only the power and currents it reaches: the circuits of the device or wire changed, never the whole project. A device that feeds and draws nothing works out none. The cost stays the same as the project grows, so there are no spikes. The benchmark times placing and changing a device too, both one that draws current and one that does not. Built after the new checks above, as it is in the same code | Built. A device or a wire drawn, moved, changed, split or deleted, a point's role and a cable's cores work out only the circuits they reach, and none for a device that feeds and draws nothing. The load tree, the currents, the returns, the temperatures inside and the Power and Heat rows of the Checks list are kept by what they are about, changed in place, and made again only where the edit reaches: as many sources, nets, wires, returns, devices of an enclosure and rows among 440 devices as among 44, by count, not time. Still read whole by an edit: a potential's nets nothing drawn feeds, a net or a 0 V it touches, and the enclosure it is in, however large each is; and the kept ratings, looked through for those that name their device by hand and, when the temperature inside an enclosure is another, for those of the wires in it. Rare changes still work out the whole project: a project setting, a standard, a style, a changed symbol, a location, a location box, an enclosure, the first or last source with a rated current, and any change while sources feed each other. A page added, changed or moved makes every Power and Heat row again, and no current. Left: timing it | Owner |
| CHK-61 ✓ | The reason a wire's rating gives for having no volt drop is the one that holds after the last edit | Built: a wire past a breaker, a fuse or a contact is worked out again when a second potential is joined to the one that feeds it, and when a side of the breaker is told otherwise. What was kept for such a wire, its type, colour and size too, was the one of before the edit until the project was opened again. The random test of `views/currents.rs` compares the reason as well | Owner |
| TOOL-28 ✓ | Every step that has become slower since 0.2.0 is mended or has its reason written beside it | Built: what the slower steps do more of was counted on the large project, and the work done twice is gone. The order of the book is kept until a page moves; a page looks only at its own cables; an edit reads only the connectors it touched; the PLC checks go through a page once; the check before a release sorts its list once; the branch left is let go of beside the switch. By count, not time: a small edit and a page opened take about a fifth less, PLC edits a fifth to two fifths, the check before a release four fifths. The causes of the rest are in [the recorded figures](reference/benchmarks.md), which also says where none is known. Left: timing it, the owner's yes to the higher figures (the Reason column stays blank until then), and power and currents (CHK-40) | Audit |
| TOOL-35 ✓ | Why the PDF of the drawn pages takes long to make and is large: mended, or its reason written down | Built: a line of text goes into the PDF in one piece, not letter by letter, and the shape of each letter is no longer worked out only to be thrown away. On a made project (100 pages, 1,000 devices, 5,000 wires; pages 1 to 80 printed, not the project of the audit) the file goes from 508 to 367 KB with the same words. The rest of its size: the drawing of the pages 269 KB, compressed; links, layers and the list of objects 88 KB, not compressed; one font for the whole file, 9 KB. The rest of the time: about half is each page worked out as the screen does, its tags and cable labels first of all; writing the file safely to the disk is about 7%, compressing 4%. The order of the book is worked out once for a page, no longer for each cable that goes on to another. The time itself is still to be measured | Audit |
| TOOL-44 ✓ | What the memory is used for, and what of it can go | Built: the grid that finds loose wire ends for the checks takes 12 MB, 27 before, on a made project (100 pages, 1,000 devices, 5,000 wires; not the project of the audit). What is in use there after the checks and reports, 108 MB: the reading of the file's history just after opening 27, given back when it ends; the checks 20, that grid with them; the project and its indexes about 25; the reports 7. A print adds about 30 while it runs. The system counts up to 60 MB more, which is the program file itself, shared and given back when others need it. What could still go: the history could be checked in parts, and the reports made only when looked at | Audit |
| AGT-9 ✓ | A script or an agent saves the PDF to a file in a folder it may use ([how](agents/mcp.md#the-gate)) | Built. A file that is there already is written over only when the command says so | Audit |
| TOOL-30 ✓ | The guides say what the program does | Built. The user guides' clicks, menus, tabs and lists are read against the code | Reading the code |
| TOOL-34 ✓ | The demo project is right: its motor has an earth wire and its devices have their ratings | Built. The earth runs from -X01 through the green-yellow core of -W01 to the motor | Audit |
| TOOL-26 ✓ | GitHub's checks give no warning about an old Node.js: `actions/checkout` moves to a current version, and every other pinned action is looked at; the left-over clean-up of the cache, which never starts, is taken out. Before each release, a full run's warnings are read and any old action is updated. Straight after 0.3.0 | `actions/checkout` v4 asks for Node.js 20, which GitHub is retiring; it runs on 24 with a warning | Owner |

## Release 0.3.2: quicker to draw

The same drawing with fewer clicks. Each tool asks for what it needs in one small card, then gets out of the way.

**First:** UI-51, the ribbon every tool stands on, DRW-48, the one card all the tools use, and WIR-106, what a wire type and a potential each
hold, which WIR-96 needs; then DRW-42.

**The tools**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-42 ✓ | **Join in line:** a symbol placed so that a point of it faces a free point of another is wired to it, upright or level alike, up to a distance set in Settings for each user (80 mm to start with). The wires are shown dashed before the click, and the status line counts them after it. It stops at anything in the way, and never joins two terminals, PE to anything but PE, two different potentials, two supplies, or the far side of a load to a contact or another load. A move draws no new wire. A switch in the bottom bar, on by default, kept for each user; an agent has to ask for it. One undo step with the symbol | Built ([how](user/wires.md)): **Join in line** in the bottom bar, its distance in Settings ▸ Appearance, `join_in_line` for an agent. A reference arrow is not joined. Every wire was drawn by hand, or with Multi-wire | Owner |
| UI-51 ✓ | Draw's ribbon in tabs: **Home**, with what is used all day, then **Place**, **Wire**, **Cable**, **Number**, **Modify** and **Annotate**, each with every command that is now in a list under a group's name; then Pages, Check and View. The project's details can be opened from Pages. Design first | Built ([how](user/drawing.md#the-ribbons-tools)). A narrow window folds the groups as before | Owner |
| DRW-48 ✓ | One card for every tool that asks something, always in the same place: top left beside the left panels, clear of the ribbon, or top middle, top right or floating if you choose so, and it stays as chosen. It can be made larger. A card that has something to confirm has **Enter** and **Cancel**. Design first | Built ([how](user/drawing.md#the-tool-card)). The connector builder, Multi-wire's settings, the cable to draw and the options and typed answers of every other tool are in it | Owner |
| DRW-49 ✓ | One picker for symbols, not two: **Device** opens the **Symbol library**, with its groups, search and favourites, and connectors beside them; what is about to be placed shows in the right panel. Design first | Built ([how](user/devices.md#place-a-device)): the panel opens where it stands and is put back afterwards; the tool card is left for what the Device panel has no field for | Owner |
| WIR-106 ✓ | A written page first, agreed before WIR-96 and the wire rows of 0.3.3. The **potential** is the net, and what a designer works with: voltage, kind, supply, checks, and the wire it uses unless another is picked: its wire type, its colour and its smallest size. The **wire type** is the physical wire that follows from it, as a maker sells it: one insulation, in many sizes, each size in several colours. Every figure is kept with its size, once, whatever the colour. The colour is for the wireman and to tell wires apart; no calculation reads it. A wire can be given another type, colour or size by hand, and says so. The page also says which calculation and check reads which figure. Then the model and the screens follow it. Design first. Stores | The page is written ([design](design/wires.md)) and the rule is built ([how](user/wires.md#the-wire-a-potential-takes)): a wire's type, colour and size are each what is set by hand, else the potential's, else, past a breaker, a fuse or a contact, those of the one potential that feeds it, else blank; every figure is that of the size in its type. The one built-in type, **Panel wire**, has no figures. Before a potential's wire changes on screen ECAD asks, with the number of wires and pages. The wire type, colour, smallest size, line and test pulse of a potential are picked in Wiring ▸ Potentials, and a wire says for its type, colour and size whether each is by hand or from which potential, and gives one back. A control potential behind a contact is on the supply that leads there, in the load list, Checks and volt drop alike. | Owner |
| UI-60 ✓ | Two to four choices are buttons side by side; more are a list with their full names | Built ([how](user/drawing.md#the-tool-card)), in every tool's card. Multi-wire's kinds of wires come with WIR-96 | Owner |
| TER-50 ✓ | **Terminal** goes on a strip you pick, or on a new one made by typing its tag; it picks from the types used most (feedthrough first, then disconnect, fuse, earth), and Space changes between one terminal and a line across several wires. Design first | Built ([how](user/terminal-strips.md#place-terminal-blocks)). The types are the built-in ones until TER-14 gives a project its own | Owner |
| PLC-49 ✓ | **PLC** places a PLC and not a symbol: a node, which goes down as its overview, or a slot with its channels. A new node or slot is made right there, from the same list of types as in PLC. **Flip** turns a slot over before it is placed. All its points, or only those from one to another, for a card of 32 or one that is half used. Design first | The card places a slot with **Flip** and **Points**, joined to the wires it comes down on, or a node as its overview, drawn as on the PLC nodes page. New nodes and slots are made there, a slot with the number of channels typed | Owner |
| WIR-96 ✓ | **Multi-wire** in the card, a line for each setting. Wires: three phase with a tick for each of L1, L2, L3, N and PE; one phase with L1, L2, N and PE; DC with +, 0 and -; or control, which is only how many. Spacing: a slider, or typed. Corners. Then the potential, which brings its own wire type, and the wire type, to change it (WIR-106); **Wire** has the two as well. The wires show their colours from the first click | Built ([how](user/wires.md#several-wires-at-once)). A type, colour or size by hand is not kept on a line with a free end, which has no wire yet | Owner |
| WIR-98 ✓ | After a cable is drawn, the card asks its name, type and cores, with **Enter** and **Cancel**, and can be switched off for good. The line of a cable is dashed, by setting. Design first | Built ([how](user/cables.md#make-a-cable-with-a-slash)); its length is asked too. The bar of a cable on a terminal strip's page is still solid | Owner |
| DRW-50 ✓ | **Reference** both ways: click one end, then the other, on any page, and they are joined; or place one end now and find it later by its name, description or page to add the other. Either way it can have a description (TO PSU). Behind the arrow stand the wire's number above the line and the place below it; the description stands in front. Design first. Stores | Built ([how](user/references.md#add-a-reference)): two clicks on any pages, or **One end for now** and the list of ends that wait in the card; the arrow drawn is still one of today's two (DRW-57) | Owner |
| DRW-57 ✓ | The reference arrow is a symbol anyone can edit, chosen on the card: open, filled, hexagon, or one of the project's own, with its three texts placed in the symbol builder | Built ([how](user/references.md#the-arrows-symbol)): the pictures on the card and in Properties, a button to the symbol in the Library and back, and three text slots in the symbol builder. A cable's end is still a flag | Owner |
| DRW-60 ✓ | Grab and Move take a reference arrow's wire along, as they do a symbol's | **Move** takes the wire's end along, **Grab** draws the wire again with square corners, and **Scoot** slides both ([how](user/drawing.md#move-turn-copy-delete)) | Found with moves tried at random |
| DRW-44 ✓ | A wire that ends on another wire is finished there. Esc takes back the last corner, not the whole wire | It carries on until Enter or a double click, and Esc loses all of it | Audit |
| DRW-51 ✓ | **Text** starts where you click and you type at once, at the project's size; height and turn are changed afterwards | It asks for the height and the turn before the words; the size, 2.5 mm, is large beside the drawing's 2 mm and has no setting | Owner |
| DRW-52 ✓ | A box for a location or a function: draw it, and the card offers those of the project or a new one, as a new page does, with **Enter** and **Cancel**. It also says where the name goes, as this is often added last and has to fit in: one of the four corners, inside or outside the box, horizontal or vertical. **Function** has a button beside **Location** | Built ([how](user/locations.md#location-boxes-and-function-boxes)). A name stays at its corner when something else is there: moving it is the drafter's | Owner |
| UI-74 ✓ | The list of devices that have another location or function (**Move all**, **Leave all**) stands clear of the ribbon and the panels, and its label names the one it asks about | Built ([how](user/locations.md#proposals-and-the-conflict-list)): in the tool card, under **Another location** or **Another function** | DRW-52 |
| DRW-47 ✓ | **Distance** draws the line, its level part and its upright part, dotted and each with its length on it, in a colour no wire has | One line like a wire, with the lengths in a box beside the pointer | Owner |
| UI-65 ✓ | Snap, grid and wire spacing typed or slid as well as picked; **Snap to grid** as one choice; connection points hidden to start with | Fixed choices only; the points are shown to start with | Owner |
| UI-63 ✓ | **P** opens the picker and types nothing | Built: a key that starts something types nothing, also while it is held | Audit |
| WIR-95 ✓ | **Show potential** says what it does, and is greyed with its reason until a wire is picked | It looks as if it does nothing: it lights a picked wire's potential on every page, and only refuses when none is picked | Owner |

**The left panels**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-39 ✓ | The browser's head on one line: the search beside its three icons, and no **Renumber pages** button there | Built ([how](user/pages.md)): the search with the list and thumbnail buttons beside it. **Pages ▸ Renumber** has the command | Owner |
| UI-67 ✓ | Pages picked in the Browser are lit as in any list, several are dragged into a folder at once, and a right-click on a page has **New folder**. The first right-click on the empty space opens its menu. Each page has the icon of its type | Built ([how](user/pages.md)): Ctrl, Shift and dragging as in the lists, several pages moved in one step, and a page's menu for the ticks' Move, Duplicate and Delete. A right-click beside an open menu only closed it, and the line of an empty folder had no menu: both open it now | Owner |
| DRW-45 ✓ | **New page** is one small box: number, description, type and folder, all filled in to start with. No arrow beside **New page** | Built ([how](user/pages.md)): the same box from every way in, asking the strip or the location only for the types that need one. The number follows the folder until one is typed, and one in use is said before Enter | Owner |
| DRW-46 ✓ | A folder says `Start number: 200` after its name, or `-` while it has none. The pages of one with `-` are numbered on from the page before, by the ordinary page numbering of Settings | Built ([how](user/pages.md)): the words after the name, and **Renumber** goes on from the page before through a folder with none | Owner |
| DEV-87 ✓ | **Devices**: buttons with icons for type, location, function and none, in that order and on the line of the search; a type says what it is (`K Contactor`), in words typed with its letter wherever a type is made, in Settings or in Library; no contacts still to draw; tips on the marks at the right; and the right-click a device's symbol has. A long group folds again. Design first. Stores | Built: the four buttons on the search's line, the line without contacts still to draw, the tips, the menu, **Show fewer**, and what a letter stands for (`K Contactors and relays`), typed in Settings ▸ Tags and numbering or with a symbol in the Library. Until it is typed, a letter has the types of the devices under it | Owner |
| SYM-29 ✓ | **Symbol library**: built-in or project as icons on the line of the search; pictures of one size, with more columns when the panel is wider; the counts at the right side, and correct; **Favourites**, yours in every project; a right-click to edit, copy or start a new symbol from one; and no **Basic**, each of its symbols in a group of its kind | Built ([how](user/library.md#the-symbol-library-panel)). The picker of **Device** shows the same list. A type given to a project's symbol is still one of the eight words of the file, which have none for signals, terminals, power supplies and references: such a symbol is in the group of the built-in it was copied from. The words follow when the file format next moves | Owner |
| SYM-28 ✓ | The Place picker finds the project's own symbols, before the built-in ones | Built ([how](user/library.md#the-symbol-library-panel)). The panel, Library and Find symbol search the same way | Audit |
| FIL-50 ✓ | **History** draws its branches and merges as lines, so it is seen where each left and where it came back. A merged branch is one line until you open it. A step says what was done, not **Revision** alone. The changes stand under their dates: a day folds to one row, and a month past to one | Built ([how](user/history.md#the-days)): the lines go on through a folded day, and a step names its tag or its page too | Owner |

**The right panels**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-59 ✓ | **View ▸ Panels** lists every panel with a tick and a **Left** or **Right** beside it, in one order: **Page browser** (now Browser), **Device browser** (now Devices), Symbol library, History, then **Page properties**, **Device properties**, **Symbol properties**, Check, Agent. The panels stand in that order too, and the separate Checks button beside the list goes. Agent is one of them and never takes the Device panel's place | Built: View ▸ Panels ticks each of the nine and puts it Left or Right, they stand in one order, and Agent is a panel of its own. F8 opens the checks from any tab | Owner |
| UI-58 ✓ | **Page properties**, the panel now called Page: number, description, location, function and sheet first, then its type and its folder, both changed here too; then the texts shown; then its other defaults in short groups that fold. A page's type stands once. Design first | Built: the same first part on a drawn, a panel layout and a generated page, and its number, description, type and folder changed there. The texts are today's until DRW-55 | Owner |
| SYM-30 ✓ | **Symbol properties**, the panel now called Symbol: how far a label stands off, typed; the texts of DRW-55 and also the reference and the five user fields, each with its tick; then one table that folds, with each connection point, its pin label and what it goes to, once. No description of its own, as that is the device's, and no **Line and colour**. Design first. Stores | Built ([how](user/properties.md)): one offset for the block of texts, for the project or one symbol; a tick for each text, the named user fields included; one table of the connection points. How many wires a point takes, **Not used** and its side are in the point's opened row | Owner |
| DEV-88 ✓ | One set of sections for a device, the same in Draw and in Devices: tag, description, location and function at the top; parts; rating; what it is on the panel (size, mounting, heat); its symbols, each once; notes; then network and pictures, only for a device that has them. There is no quantity on a part here (DEV-92). A rating stands under Rating and never among notes. A part's quantity is changed in the Parts list, as it is the BOM's; no **Row** button at the top. Design first | Built: one panel for both. Network, pictures and linked devices are opened under **Add** on a device that has none. How many of a part a device takes, its unit and its pack size are typed beside the Parts list, for the row picked there | Owner |

**Symbols and title blocks**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-32 ✓ | **Library ▸ Symbols**: groups that fold, and a right-click to add, edit, copy and delete | Built ([how](user/library.md#the-library-workspace)), with the menus of the Symbol library panel. A symbol in use is not deleted, and ECAD says where it is used | Owner |
| DRW-53 ✓ | A list of title blocks with their pictures, those of the project and the built-in ones, with new, copy, rename and delete; **New** starts from one you pick by its picture. On a built-in one the tools give way to one button, **Copy to edit**. Design first | Built ([how](user/pages.md#title-blocks)): the list with pictures, rename, copy, delete and a right click; New from a picture; Copy to edit. One is taken to another project through a library (SYM-31) | Owner |
| DRW-56 ✓ | Zoom and pan in the title block editor | Built ([how](user/pages.md#title-blocks)): the wheel, the middle button, F, Shift+F, **Fit** and the zoom % as on a page | Owner |

## Release 0.3.3: lists you can work in

Everything about a device, a wire or a terminal can be changed in its list, and every list works the same way. The one table all lists
share is changed once, first; then the workspaces one by one.

**First:** UI-54, UI-55 and UI-56, which every list gets at once. The wire rows stand on WIR-106, built in 0.3.2.

**Every list**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-54 ✓ | Columns dragged into the order you want, kept for you, with **Reset columns**; a list wider than the window scrolls sideways and its first columns (the tag) stay in view | Built ([how](user/workspace.md#columns)) | Owner |
| UI-55 ✓ | Filter chips joined by **and** or by **or**, with a switch that reads **All of these** or **Any of these**. The box over a list says **Search**, and shows the rows that match | Built ([how](user/workspace.md#the-lists)) | Owner |
| UI-56 ✓ | `- - -` in a cell that does not apply, blank only in one that is still to be filled, in every list and on its report page | Built ([how](user/workspace.md#blank-cells)) | Owner |
| CHK-43 ✓ | A **Checks** column in every list, with the worst mark of the row and a click to its checks | Built ([The Checks column](user/workspace.md#the-checks-column)). The column, the row's panel, the count over the list and a PLC slot's tile read the rows of Checks alone, and a row that counts (`22 wires have no Size`) is on each thing it counts | Owner |
| CHK-64 ✓ | A PLC channel's red square, and `checks` in `plcnodes`, are the open rows of Checks, as the slot's tile is | Built ([how](user/plc.md#the-plc-workspace)). A square is red for the rows that name its channel | Found in CHK-43 |
| CHK-65 ✓ | The **Checks** column of a slot's channels has the rows of a channel that is not drawn yet, such as an address given twice | Built ([how](user/plc.md#checks)). In PLC and in the I/O list, and its mark opens those checks alone | Building CHK-64 |
| CHK-62 ✓ | **Test pulses that meet or come back wrong:** two different pulses of a safety relay or safety card joined anywhere, and a pulse back at an input that expects another, such as two channels crossed in a remote emergency stop. It names both ends and the contact block between them | Built ([joined](user/checks/wiring.md#two-test-pulses-joined), [wrong input](user/checks/wiring.md#test-pulse-at-the-wrong-input)) | Owner |
| CHK-63 ✓ | A safety input that expects a test pulse and is fed from plain 24 V, and a test pulse that ends at an input that is no safety input, are rows in Checks. With PLC-55 | Built ([fed with none](user/checks/wiring.md#safety-input-fed-with-no-test-pulse), [standard input](user/checks/wiring.md#test-pulse-at-a-standard-input)). The second is said of a PLC channel stated to be a standard one only | Building CHK-62 |
| UI-57 ✓ | The columns of each list start in one order: tag or item, description, manufacturer, part number, location, function, quantity, then what is special to the list, then its checks and the page with its go-to. Terminals keeps an order of its own (TER-46) | Built ([how](user/workspace.md#columns)) | Owner |
| UI-76 ✓ | A right-click near the ribbon, the bottom bar or a side of the window opens the wheel and no more | Built: letting the button go chooses only once the pointer has moved off from where it was pressed, however far the wheel was moved in to be seen whole | Building TOOL-56 |

**Devices and parts**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DEV-94 ✓ | **Devices** starts with tag, description, manufacturer, part number, location, function, quantity, in the BOM, rating, current and heat; then its symbols and its place on the panel as two columns, each a page to go to; no **To draw**. **Parts list** starts with the item, description, manufacturer, part number, supplier, supplier's number, quantity, unit and quantity to order | Built ([Devices](user/devices.md), [Parts list](user/reports.md)) | Owner |
| DEV-89 ✓ | **Parts list** and **Purchase list** each a tab of its own on the ribbon, beside Devices: Devices to look after devices, Parts list for the BOM, Purchase list to buy. **Save as Excel** and **Copy as CSV** go from the panel; **Export** on the ribbon does both | Built ([how](user/reports.md#the-purchase-list)); the Checks list's two exports are on its ribbon too | Owner |
| DEV-90 ✓ | An order of your own for the Parts list and the Purchase list: item numbers you type or drag, and groups you name (enclosure, AC, DC, PLC). A new item waits under **Not grouped**, or under **Consumables** if it is one; an item need not be a device, such as a licence. Group by never moves a column. The Item number on the panel's BOM labels follows. Stores | Built ([how](user/reports.md#an-order-of-your-own)): **New group** and **My groups** on the ribbon, rows dragged or numbered in both lists | Owner |
| DEV-92 ✓ | The unit, the pack size and the quantity to order of a device's part changed in the Parts list itself, with one line that says how they work together: bought each, by the metre or by the pack, and a pack size asked for only when it is by the pack. Stores | Built ([how](user/reports.md#each-by-the-metre-or-by-the-pack)): on the row in both lists, for one row or several | Owner |
| DEV-95 ✓ | The heading **Consumables, +CP1** of a parts list grouped by location, in French and in German | Built | Building CHK-65 |

**Terminals**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TER-46 ✓ | The terminals of a strip in the order they are wired: page, from, cable, core, wire, size, terminal size, jumper bar, wire, size, core, cable, to; then its type, part number, accessories and checks. Any other column can be added. A strip's plan page has a go-to beside it. Design first | Built ([how](user/terminal-strips.md#terminals--strips)): six more columns can be ticked | Owner |
| TER-47 ✓ | A terminal's position, level and type changed on its row and in its panel, one or several at once. Its label and its rating can be typed in the table, as the guide says | Built ([how](user/terminal-strips.md#change-a-terminal)): on the row, in Properties, on the menu and on the ribbon, by the same commands. Label and Rating are columns to tick | Owner |
| TER-48 ✓ | A right-click on a terminal adds a terminal, adds an accessory or deletes, and one on a strip works the strip. The ribbon has three groups, **Strip**, **Terminal** and **Accessory**, so it is clear which list a button acts on | Built ([how](user/terminal-strips.md#the-menus-of-a-strip-a-terminal-and-an-accessory)): the menus work on every row picked, and a greyed item says why | Owner |
| TER-49 ✓ | **End stop** at the start and at the end, and **End plate**, as ticks on the strip. Stores | Built ([how](user/terminal-strips.md#accessories)): three ticks on the strip's row, for one strip or several | Owner |

**Wires, cables and potentials**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| WIR-101 ✓ | A wire's type, colour, size, number and potential changed in **Wiring ▸ Wires**, one or many rows at once, and in its panel | Built ([how](user/wires.md#change-wires-in-the-table)) | Owner |
| WIR-108 ✓ | **Wiring ▸ Wire types**, a tab beside Potentials. A wire type has a line for each size, and each size a tick for each colour it is used in. The sizes are offered from the ISO or the US series (0.5 to 50 mm², or AWG), and any other can be typed. Design first | Under Settings ▸ Standards, among the styles | Owner |
| WIR-109 ✓ | Each size of a wire type holds its outside diameter, its weight and copper, the amps and what they are based on, its resistance, its part number for each colour and a link to its data sheet. Typed, or brought in from a maker's table as CSV or Excel. Stores | A wire type has a size, a colour and a part number; amps and resistance stand in a rating table of their own in Settings, as lines of text; nothing holds diameter, weight or copper | Owner |
| WIR-110 ✓ | One place that every calculation and check reads a wire's figures from. Now: amps against the breaker and the load, volt drop from the resistance, and whether the terminal and the ferrule take the size. Later from the same place: metres, part numbers and weight in the Purchase list and the fill of the trunking (0.7.1), earth loop and short circuit (0.7.0). A simulation (0.6.0) reads the potential, not the wire. A figure that is missing is named, never guessed | Read from the rating table chosen in Settings, which knows nothing of the wire type | Owner |
| WIR-111 ✓ | One way to pick a colour, the same for a wire, a wire type and a cable core: the usual colours ready to click, green/yellow among them, and **Other** for a mix of up to three, in order. A line of three colours is drawn in all three | Colours are typed as codes, in several places. The file holds up to three, but a line of three is drawn black | Owner |
| WIR-114 ✓ | A wire's number stands in the same place every time the same thing is drawn | With a connector across a wire, the number is on one half or on the other, by chance; the picture in the connectors guide shows it | Checks |
| WIR-115 ✓ | A busbar run that shares its drawn line with another wire is seen as a busbar | Built ([how](user/wires.md#busbars), [design](design/wires.md#a-line-that-two-wires-share)): the whole line has the busbar's dashes and weight, on screen, in print and in the PDF; its colour and number stay the wire's | The simulation |
| WIR-97 ✓ | **New potential** adds its row at once, with the name ready to type and the rest filled in from it; its panel can be typed in; more kinds than line, return and earth. Stores | Built ([how](user/wires.md#the-potentials-table), [design](design/wires.md#the-kinds-of-potential)): what the name filled in is told, and **Custom** is the last of the kinds | Owner |
| WIR-103 ✓ | Pick two or more cores and press **Pair** or **Group** | The pair or group number is typed in its column, which is not found | Owner |
| WIR-104 ✓ | Any core with a size or a colour of its own, with a cable type or without one, as in a motor cable with power and control cores | One size for the whole cable; the file could hold more | Owner |
| WIR-102 ✓ | Whether a core of a cable has a wire number is a project setting | Off as standard; with a number for each wire, cores still showed theirs | Owner |
| WIR-100 ✓ | **Connectors** stands under Wiring | Built: Wiring ▸ Connectors, between Cables and Potentials | Owner |

**PLC**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-45 ✓ | A right-click on a node or a slot: delete, duplicate, properties, go to, add to project. **Add to project** and **Go to** stand in the node's group on the ribbon too | Built ([The PLC workspace](user/plc.md#the-plc-workspace)) | Owner |
| PLC-46 ✓ | For a slot too the button is **Add to project** and no longer **Make its page**, and it asks which slots: this one, the picked, the missing or all. The app then goes to the page it made | Built ([Add slots to the project](user/plc.md#add-slots-to-the-project)) | Owner |
| PLC-47 ✓ | A CPU, a coupler and a communication card come with their network connections, shown at the top of their panel | Built ([Network connections](user/devices.md#network-connections)): one connection each, of the network most of the project is on. No PLC type says how many it has or of what kind | Owner |
| PLC-48 ✓ | One **Import** and one **Export** in each group, told apart by the group and the icon | Built ([The PLC workspace](user/plc.md#the-plc-workspace)) | Owner |
| PLC-55 ✓ | The test pulse a point or a PLC channel gives or expects is seen and set in its panel and its list, so that CHK-62 has something to go by without a typed command. A blank one is no question | Built ([Test pulses](user/wires.md#test-pulses)): in the channels' table, a slot's Properties and a point's own settings; the I/O list has it as a column | Building CHK-62 |

**Panels**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-42 ✓ | **Panels ▸ Panels**, now **Manage**, laid out again: the enclosures as tall as their rows need, five at most, their details in the order tag, description, location and function, then the contents with their state, a filter and the item first, and a ribbon group for each of the three. A click on a location stays where it is | Built ([how](user/panel-layout.md#panels--manage)). Contents shows its state (`To place`, `Placed, no size`) as before. The two lists show pages or scroll as **Long lists** says; the Checks column comes with CHK-43 | Owner |
| PAN-43 ✓ | The tabs of Panels: **2D Layout**, **3D**, **Manage**, View. The 3D tab keeps the layout in view, with what it says about the link behind an **i** | Built ([how](user/panel-3d.md#export-for-3d)) | Owner |
| PAN-45 ✓ | A device on a panel layout is dragged with the mouse, snapping to its rail, as a symbol is on a page | Built ([how](user/panel-layout.md#drag-it)): rails, trunking, cut-outs and fitted plates too, and several together | Building the 3D link |

**Drawing**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-61 ✓ | A symbol on a schematic page is dragged with the mouse, one or several picked, and its wires follow as they do with Grab. A click still only picks it, and **Esc** puts it back | Built ([how](user/drawing.md#move-turn-copy-delete)): it is Grab with the button held, and the box at the pointer leaves what moves in sight. A device drawn from lines still goes by Grab or Move | Owner |

**The program**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-59 ✓ | A new project nobody has changed leaves no file: starting the program and closing it again adds nothing to the projects folder. The first change makes the file | Built ([how](user/saving.md#a-new-project)) | Owner |
| TOOL-50 ✓ | **A small clean-up, once the simulation is in and before anything is stored for it:** the translation status files hold only what was checked, the tests share one set of helpers, and code that nothing uses goes. What `ecad-electrical` still takes from the app and from `ecad-file` is TOOL-61 | Built | Audit |
| TOOL-43 ✓ | Why the first start of the day is slow: mended, or its reason written down | On Linux it is not slow any more. The installed fonts are listed once the window is shown; before, every start opened every font file of the computer. Timed with `ECAD_STARTUP_TIMING=1` on a computer that had just been started: the demo stands after 0.77 s, and 0.64 to 0.76 s with everything in memory. With nothing in memory, 0.86 and 0.88 s, and 0.3.2 takes the same (0.83 and 0.88 s). About 0.3 s goes on asking the graphics driver how smooth it can draw, and as much on the window and the driver's own start. Windows is TOOL-63 | Audit |
| TOOL-54 ✓ | The test that takes pictures of drawing by mouse (`drawing_by_mouse_screenshots`) passes with pictures asked for as well as without | Built: connection points are hidden until they are switched on, and the test now switches them on before it looks for their rings | Building PAN-45 |
| TOOL-55 ✓ | The test of a PLC slot's menu in Devices (`the_device_browser_and_devices_have_the_same_menu_on_a_slot`) passes with the lists that scroll sideways | Built: a right-click opens the menu anywhere on a row, in every list | Building TER-48 |
| TOOL-56 ✓ | The demo project's pages read clearly with the fixed places of a symbol's texts: no text over a symbol, no contact table across a wire, and the texts of two reference arrows apart. It is what a new person opens first | Built: the pages are spread over their sheets with the wiring as it was. The three phases come and go 10 mm apart, a breaker's and an overload's contact table stands at the right of its symbol, each path of the control page has a column of its own, and Checks has nothing to say of texts on the demo. A test holds it so | The simulation |
| TOOL-57 ✓ | The test that takes pictures of the cards (`look_check_cards`) passes with pictures asked for | Built: it opens the menu of the card by its name, **Page properties**. The other everyday tests that take pictures pass with `ECAD_TESTER_SHOTS` set | Building PLC-47 |
| TOOL-58 ✓ | The test of a tag turned a quarter (`a_tag_block_turned_a_quarter_reads_upwards_beside_its_symbol`) passes every time | Built: the program drew the tag right each time; every symbol of the demo project, turned, reads upwards. The test turned one of the contactor's symbols and read the tag of another. It now turns each of them, coil and contacts, and reads that symbol's own tag | Owner |
| TOOL-60 ✓ | The tests of the app driven from outside (`window::bridge` in `ecad-mcp`) pass every time, on a busy machine too | Built. The window's background work (a page's picture, a photo, Home's looks at files) held the window until it ended; it lets go with the window now. No answer was lost: the test took the token an earlier window on the same port had left, and now waits for the window's own | Building the simulation |
| TOOL-62 ✓ | The test that takes pictures of a script's steps (`child_takes_the_pictures_of_a_test`) passes with pictures asked for | Built: it types the note in **Manage**, then goes back to **Live** to run the test | Building TOOL-56 |
| TOOL-59 ✓ | `docs/reference/tokens.md` has a row for the icon `icon.info` | Built: the list and the program have the same icons again | Building WIR-101 |

## Release 0.3.4: settings, Help and first impressions

What someone meets in the first ten minutes, and the settings everyone gets lost in.

**First:** SET-12, agreed on paper as a list before any page is drawn; every other settings row follows it.

**Settings**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SET-12 ✓ | Settings gone through one by one: kept, moved, joined or taken out, in one list the owner agrees; it also says where each new setting of 0.3.2 and 0.3.3 goes. Then fewer pages in plain words, **This project** apart from **This computer**, no Advanced and no page that repeats others; the full list stands once, for finding a setting by name. A search that finds everything, one way of saving on every page, and **Restore this page's defaults**. Every setting has a line that says what it changes. Design first | Built: sixteen pages in two halves, **This project** and **This computer**; every default on one line with a plain name and what it changes, or where the thing itself is edited; no Everyday and no Advanced; every value is written when its field is left, one step to undo, with no Save or OK; **Restore this page's defaults** says first what changes and leaves what a person typed. The search finds a line by its name, what it changes or its key, and each check, required field and key. The full list on **Standard** is read only and opens the place of each default | Owner |
| SET-13 ✓ | The four settings that do nothing are taken out, and a test keeps it so. Settings that stand twice on one page stand once | Built: three did nothing and are out (`plc.references.table`, `print.continuation_numbers`, `print.missing_mark`); the fourth, `print.contact_table_fallback`, was gone already. `cargo xtask layers` names a default that nothing reads. Twelve stood twice and stand once: the digits of a tag, wire colours, wire labels and the shortest wire; and on **Text styles** the font and whether seven kinds of text are shown. **Shown** of the wire labels can be picked in the table now | Reading the code |
| SET-14 ✓ | **Project**: the project's details first, the title block's picture below them, opened by a click on **Project** itself. **Standards** is a page of its own at the top level | Built: **Standard** is a page at the top level, with the full list of defaults at its foot. **Project** has the details first and the title block's picture below them | Owner |
| SET-15 ✓ | **Sheets**: pick a frame from pictures, see it change, and set its columns, rows, border, references and contact tables in one place, with title blocks and page types beside it. Design first | Built ([how](user/pages.md#frames)): **Sheets** starts with a picture of every frame, drawn by the program itself. The settings of the one clicked stand beside a larger picture that follows what is typed: paper, columns, rows, margins, border, lines and the way to its title block. **Use for this project** says first how many pages change; **New from this** makes one of your own. References, contact tables, page types and the cover are below. A frame has its own title block: picking the block of another frame for it needs a new stored field and is left out | Owner |
| SET-16 ✓ | **Text styles** and **Tags and numbering** as one table each, with a sample drawn as you change it; the settings under a table look like the table | Built ([texts](user/styles.md#text-styles), [letters](user/devices.md#tag-settings)): one table of texts with each as it prints, one of tag letters with the next tag of each; on tabs with **How tags are written**, what is rare under **More** | Owner |
| DRW-62 ✓ | **Bold** prints bold: the drawings' font comes with its Bold face, for tags, titles, table headers and any text ticked **Bold** | Built ([how](user/styles.md#text-styles)): bold text is in the font's own Bold face on screen, in print, in a PDF and in a DXF. Other text stays SemiBold, and a print with regular text keeps its bold | Owner |
| SET-17 ✓ | User fields for wires, terminals, connectors, PLC and locations too, each with a kind (text, number, list) and whether it prints. Stores | Built ([how](user/properties.md#user-fields)): ten kinds of thing have five each, with a kind and whether it prints | Owner |
| AGT-8 ✓ | **Agent** as a page of its own at the top level: on or off, what it may do, which folders, and what each agent did lately | Built ([how](user/agent-access.md)): **Read only** or **Change the drawing**, the folders it may use, held where files are opened, and the last 20 visits. Asking first is AGT-10 | Owner |
| SET-18 ✓ | Your own settings (**This computer**) saved to a file, and taken in on another computer | Built ([how](user/projects.md#your-settings-in-a-file)): at the foot of **Folders and copies**, a tick for each page; Folders and Agent only when ticked | From other programs |
| UI-68 ✓ | Your own keys: any command given another key in **Settings ▸ Keys**, with a warning when the key is taken, and **Restore this page's defaults** | Built ([how](user/projects.md)): **Change**, **Add** and **Reset** for each key, a taken key is refused and says by what, also on **Reset**, and the whole page is restored in one click that **Undo** takes back | From other programs |
| UI-77 ✓ | **Settings ▸ Look** shows every theme as a picture in its own colours: a click tries it, and two buttons under it make it your light or your dark theme, any theme either. **Use now** is Light, Dark or As the computer | Built ([how](user/drawing.md#themes)): the strip goes along when it is full, and a theme added to the list has its picture with no other change | Owner |
| UI-78 ✓ | The box for a longer text has the edge of a one-line field in every theme, at rest too, as in **Report a problem** | Built: both boxes are drawn by one function, and a test compares their edges in each theme | Building UI-48 |
| UI-79 ✓ | What stands after a one-line field is one gap from its box, on either side and under it. It stood 8 px too near, so a word or a button could touch the box | Built: the field takes the room of its whole box, and a table no longer gets an empty column after one | Building UI-48 |
| PAN-41 ✓ | The folder for the 3D link is a setting, beside the folders for projects in **Settings ▸ Projects and copies** and set the same way, with today's folder as the default. The card in **Panels ▸ 3D** goes on showing it, with **Copy**. When it changes, ECAD says that SolidCraft has to approve the new one: remove the plugin, install it again | Built ([how](user/panel-3d.md#the-folder-for-the-3d-link)) | Owner |

**Home and new projects**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-42 ✓ | A project on Home shows its latest revision, its project number and customer, and its menu has **Rename** and **Project properties**; more room between the buttons. **Tidy the list** takes off projects whose file is gone. **Samples** opens the demo project until there are more (SYM-19) | Built. The menu is the right-click on a row; the picked project has the same as buttons | Owner |
| UI-47 ✓ | **New project** asks for the project number, with customer, drawn by and the rest under **More**, and sets the language of the drawings, from those there are. Design first | Built. A blank detail is left blank. Who draws goes into the first revision | Owner |
| FIL-49 ✓ | **Use as template**: a new project started from one you have, never called a copy. It keeps the pages, title blocks, panel layout, devices with their tags, parts, wires, cables, strips and PLC, the settings, standard, logo, company, locations, cover notes and simulation tests. It starts without the history, revisions, title, project and drawing number, customer, site, status, order quantities, ignored checks, test results, the link to a 3D model, what was typed in a page's title block, and the values of your own fields, whose names stay. The dialog says so before it is made | Built ([how](user/projects.md#use-as-template)). Revision clouds and the old path of a background drawing go too. One table says what is kept, and a stored field missing from it fails a test | Owner |
| FIL-60 ✓ | **Use as template** on a large project leaves the window free: it says which of three steps it is at, and **Cancel** ends it. Cancelled or not made, what was typed in **New project** is still there | Built ([how](user/projects.md#use-as-template)): the project is made beside the window, and its file after it is shown | Owner |

**Help, What's new and the rest**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-44 ✓ | Help you can find something in: a start page with a few large topics, a contents list on each guide, headings that stand out, tables drawn as tables, search that jumps to the word, and Back and Forward. **Checks** is one page: a folded table for each group, each row to its own page. Design first | 45 pages, some near 10,000 words, with no contents and headings that hardly show; a table is lines of text; Back only after a link | Owner |
| UI-45 ✓ | The guides without the words for programmers: typed commands, JSON and names in code go to a guide for scripts, and the glossary keeps only words a person sees | Done: the guide for scripts, the glossary, and the guides Quick start, Drawing, Wires, Devices, Cables, Terminal strips, Panel layout, Power, Circuits, References, Locations, History, Releases, Publish, Labels, Pages, Projects, Styles, Properties, Reports, Checks, Connectors, Library, Panels, Images and A background drawing. PLC, Simulation and Panel layout in 3D come with 0.4.0, whose branch has them; until then a test lists them (`TYPED` in `ecad-app/src/shell/help/links.rs`) | Owner |
| UI-43 ✓ | **What's new** by version, the newest open and the others folded, each area once, with pictures for the large things, a clear version number and a link to this roadmap | One long page of this version only; Reports is there seven times | Owner |
| UI-46 ✓ | **About** with the version and when it was built, **Copy details** for a report, and links: the website, GitHub, this roadmap; then the attributions, fonts and licences, folded | In part: all but the link to the website, which waits until there is one | Owner |
| TOOL-46 ✓ | `ecad-mcp --version` says which build it is, as **About** does for the app | Built: `--version` of both programs gives the version and the commit, from one build step | Building 0.3.0 |
| TOOL-47 ✓ | An agent that connects in the first moment after a window opens is let in, and what a window that was killed left behind is cleared away: the next window of that port, and any start of the app, removes the token files no running window owns | Built: a window deletes the old file as soon as it has the port, and a start of the app deletes each file whose port has no window that takes its token. Tried on Linux only | Building 0.3.2 |
| UI-48 ✓ | **Report a problem** with a type (bug, idea, question), a title and what happened, the only two that must be filled in. All else is off until you tick it: a picture of the window, shown small and taken again if it is wrong; pictures of your own; the project file, with its size and who will see it. The text that is sent is still shown whole. Design first | Built ([how](user/quick-start.md#reporting-a-problem)). A web address carries no files, so they are put in a folder that opens beside the browser, to drag into the form | Owner |

**Release and the menus**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| REP-34 ✓ | Release opens on **Publish** each time. Its folders fold, and the pages can be grouped by nothing, by folder or by type | Built | Owner |
| REP-35 ✓ | **Release ▸ Revisions** shows your own revision columns and lets you add, name and take them out there; **Add to project** makes the revision page. A column of your own belongs to your standard, so every new project has it | Built | Owner |
| REP-36 ✓ | Labels for the printer are made in one place, **Release ▸ Labels**, from any list | Built | Owner |
| REP-42 ✓ | Rows of a report that say the same joined into one, by a choice in the report's setup | Built ([how](user/reports.md#rows-that-say-the-same)) | Design |
| UI-80 ✓ | Nothing an engineer needs is reached only by a typed command: what a fuse supplies, the wire sizes a ferrule takes, a device and its auxiliary block, and a page of chosen rails or areas each have their place on screen | Built | Writing UI-45 |
| REP-43 ✓ | The lists have one home, their workspace: the old Reports window goes, and what only it has moves there | Built | Writing UI-45 |
| UI-49 ✓ | The File menu: no **Import a list**, which stands on the lists; **Print** leads to Publish and **Release** to Revisions | Built | Owner |

**The project**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-51 ✓ | **`ecad-electrical` untangled, the first four steps of seven,** before the library is built on it. A written plan first: which modules stand on which, what becomes a crate of its own, and a check that keeps it so. Nothing changes for the person using it | The plan is written ([how](design/electrical-modules.md)): six layers, one new crate, seven steps. Steps 1 to 4 are built: `cargo xtask layers` refuses a new use of a later layer inside the crate and lists the pairs of files that still have one, 162 of 264; what a finding is, the report tables, how input is read, and what the library needs of slots, pins, cable cores and styles have files of their own. The crate `ecad-library` is agreed. Steps 5 to 7 are 0.4.1 | Audit |
| TOOL-66 ✓ | **Your own fields written once.** "Own field 3 of a wire" is one rule for every kind of thing, with one column that every list, report and title block uses, so that a new kind of thing or a sixth field is one change in one place. A check keeps it so. Nothing changes on screen or in the file | Built | Owner |
| TOOL-65 ✓ | The test of the projects with no file on Home holds whatever the load on the computer | Built: the program could open the wrong project. It went by the time of the journal's file, which is when the disk took the change, up to 5 s after it was made; it goes by the time of the last change now, on Home too | Building UI-42 |
| TOOL-38 ✓ | **The app's icon:** the letters EC as wires ending in terminal screws, in the window, the taskbar and the title bar, and large and faint in About | Built ([assets/icon](../assets/icon/README.md)). The program file's own icon in Windows goes with the installer (TOOL-7) | Owner |

## The first public release: when the owner says so

The owner picks the release, most likely 0.6. The website goes live with it, and its **Get it** button downloads the latest stable
installer. The project file is fixed in that same release ([below](#when-the-format-is-fixed)). The rows here are built during 0.6.0.

**Alpha, beta, production.** ECADCraft is an alpha until this release, and a beta from it on. Production is 1.0.0: once people have used it for
a while and it has what we want. It has no date, and no other release turns into it by itself.

**In this order:** the plan for the new repository (TOOL-33), as every link and download hangs on it; the licences (TOOL-39), then the installer
(TOOL-7) and the Linux package (TOOL-40); the move; the GitHub releases (TOOL-74); then the website (TOOL-8). The account of how it was made (TOOL-75) comes with the release and does not hold it up.

**What could hold it up**

| What | Why |
| --- | --- |
| The new repository (TOOL-33) | The website and the download address point at it, so it has to be done first |
| The installer and its licences (TOOL-7, TOOL-39) | Without them there is nothing to get. It has to be tried on PCs with no developer tools |
| The fixed file ([what is left](#when-the-format-is-fixed)) | From this release on every version opens its files, so a mistake in it stays |
| The single-line symbols (SYM-71) | The ISO ones are in the library and go on the single-line drawings (DRW-24). The US ones are not drawn yet |
| The right to ship makers' data (SYM-34) | It depends on others. It holds up a maker's library, not the program: one that is not settled stays out |
| Three outside people (TOOL-17) | They need the installer first, and time to put right what they find |

Signing (TOOL-31) depends on a scheme that may say no, so the release does not wait for it: the website then says what Windows will show. The videos
(TOOL-37) and the learning path (UI-36) can follow.

**The program to download**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-7 | An installer built on GitHub and tried on a PC with no developer tools, with nothing of the builder's machine in it, the Microsoft runtime it needs included, every licence listed and in the package (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `licenses/`, the fonts' own; SolidCraft's notice in the plugin's package). It is for the owner's own trials first; it goes to people the owner knows when the owner says the app is ready for them, not by a date. It is signed later (TOOL-31) | Made, not yet tried in Windows: `cargo xtask package` makes an installer for one person and a zip to run from any folder, with the runtime inside, and stops when a file names the builder's machine ([how](developer/build.md#profiles)). The workflow on GitHub is written and has not run. Its page asks which libraries and manufacturers' packs to install beside ISO, and Windows' Modify adds or removes one later. Later: the page in German and French, an update that keeps a pin on the taskbar, winget, Windows on Arm, and `.ecadlib` opened by a double-click, which the program can't take yet | Review |
| TOOL-39 W | **Every licence** of what is in the package, found by a tool, listed in **About** and put in the package, and the build stops on one that is missing | Built: `cargo xtask release` writes `licences.txt` beside the programs, About lists it in pages, and a licence or a text that is missing stops the build. The package of the SolidCraft plugin has a list of its own, made the same way by `cargo xtask release-plugin` | Review |
| TOOL-40 | **A package for Linux,** one file that runs on the usual desktops with nothing to build. It adds the launcher entry, without which GNOME shows a plain icon in the taskbar | A `.tar.gz` and a `.deb` are made by `cargo xtask package`. So is the AppImage, the one file, with the licences of the small program it starts with, which holds libfuse (LGPL), in its list. Later: an apt and an rpm source, Flatpak, Snap | Reading the roadmap |
| TOOL-74 | **Each version as a GitHub release:** the installer and the Linux package under file names that never change, so one address always gets the newest, and a checksum for each file. Every test version is marked as a pre-release, so that **latest** is always one meant for everybody; until the first public release all of them are. A public beta is not marked as a pre-release, or **latest** would not find it: that it is a beta stands in its name and its text | The files have both kinds of name, and a workflow that makes a draft release with `SHA256SUMS.txt` is written and has not run | Website |
| TOOL-75 | **How ECADCraft was made:** a checked account from the first commit to the public release. For each stage: what it set out to do, the questions asked, what was decided and why, what was tried and dropped, and what it came to. Each statement is tied to a commit, a brief or a dated decision, and what cannot be shown is left out or said to be from memory. How AI was used is part of it. Written for people to read, with the figures behind it | The commits, and the briefs, designs, reviews and discussions in `docs/archive/`; most of the later briefs are not in the repository | Owner |
| TOOL-31 | The installer signed, if a free signing scheme accepts it, and the downloads put on the website | The installer itself is TOOL-7. Windows Defender reads a program it has not seen before it lets it start: 3.8 to 27 s on one PC, and 0.03 s on later starts. The program is not signed; whether signing shortens that is not known | Review |

**What people see**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-33 | **First a written plan the owner agrees:** what happens to links, tags and open branches, and where the archive of old documents goes (56,000 lines). Then a new repository that starts afresh, and the attribution and licences of all that was carried over. Made between two waves, before the website and the installer point anywhere | The folders are in order (TOOL-3); the repository is still the one that began as a fork. Settled: it is a new repository under the owner's own account, made at a release that ends in `.0`: once the makers' data is in (0.6.0) at the earliest, perhaps after the second screen (UI-4), and before the first public release. The old one gets a last commit that takes the code out and leaves a README that points to the new one, the licences and the notices; its history stays. `dev` goes into `main` before that, every other branch is deleted once nothing stands on it alone, and then it is a read-only archive. GitHub can't detach this one, as it has a fork of its own. Settled: no history goes along. The new one begins with one commit of the code as it stands, which names the old repository and the commit it came from; version numbers go on, and the old tags stay in the archive | Owner |
| TOOL-29 | The GitHub page tidied: its description, a link to the website, and no failed or left-over workflows | Spelling mistakes, no link, red marks from old workflows | Audit |
| TOOL-8 | **The website** put on the web: who it is for, what it does not do, how it differs from other free tools, how AI is used and checked, with a film that shows only what the program has | A first draft, five pages, is written and not on the web. It gets a repository of its own | Owner |
| TOOL-37 | **Three short videos:** a first circuit, a cable and a strip, issuing the PDF. Made once the screens of 0.3.4 stand | None | Owner |
| TOOL-17 | Three outside people draw a page before the first public release | Not done | Owner |

## Release 0.4.0: simulation and the PLC

A control circuit proved before anyone builds it. Does the emergency stop drop both contactors, does it need a reset, does the PLC see the
right input? It runs on the page itself, and changes nothing in the project. It starts from the written page of kinds (SIM-1) and from
symbols that say how they work (SIM-9).

**Built already:** the workspace with its page, cards, graph, tests and results ([Simulation](user/simulation.md)). The kind of a
symbol set in the symbol builder comes with the libraries (SIM-2, in 0.5.0).

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SIM-3 ✓ | **A Simulation workspace** with two tabs. **Live** is the page itself, with **Operate**, **Watch** and **Script** at the right in place of the properties; run, pause, step and reset. A click on a device works it: on, off, trip, press. The drawing can't be changed while it runs, and running changes nothing in the project. **Manage** has the settings, the tests and the results (SIM-11). Design first | Built ([how](user/simulation.md#the-ribbon)): Live and Manage, with a fourth card, **Check**, for what is wrong in the circuit now | Owner |
| SIM-4 ✓ | It never stays silent: a device with no kind stays on the page in grey, with nothing flowing through it, and is listed in Manage where it can be given one | Built ([how](user/simulation.md#tell-it-what-your-own-symbols-are)): such a device is pale, the line over the page names what is dead behind it, and **Give it a kind…** is there and in Manage ▸ Settings | Owner |
| SIM-5 ✓ | **Operate and Watch.** Operate holds what you drive: breakers, switches, buttons, a toggle for each digital PLC output and a slider for each analogue one. Watch holds what answers: PLC inputs with their state or value, contactors, lamps, loads. A right-click on the page adds a device to either, to the graph or to the script. Anything can be forced and let go, with a mark on the page and **Release all** | Built, **Release all** included ([how](user/simulation.md#operate-and-watch)) | Owner |
| SIM-6 ✓ | **The graph,** a panel at the bottom that only a simulation has, hidden until it is asked for: the items you pick over time on one scale, on and off as well as values, with two cursors that read the time between them, and saved as a picture or CSV | Built ([how](user/simulation.md#the-graph)) | Owner |
| SIM-7 ✓ | **Test scripts** of numbered steps: what is done (turn on, off, trip, press, set, ramp, wait) with what must be true under it (on, off, above, below, within a time), written `-K01 = ON`. **Add step** opens a list of ready-made steps; a step is removed, or moved by its grip while nothing runs. A device is typed, or added from the page with **Add to script** in its right-click menu; the step follows the device when its tag changes. The **Script** card at the side is for up to 15 steps; a longer test is built in Manage, and the card follows it with play, pause and stop. A test is in the project only when a person presses **Add to project**: it is kept as an image is, an item of its own in the file, and the history holds its name and the link, never its steps. A run and its result are never stored there. A test and a result are saved to a file as JSON, and a test is loaded from one. A failed step says what was expected and what was found. Agents and the command line run the same scripts. Stores | Built ([how](user/simulation.md#a-test-step-by-step), [design](design/kept-tests.md)): **Add to project** keeps a test, and the settings that the tests share, in the project; an agent has the same with `addtest` | Owner |
| SIM-8 ✓ | Faults to try: **Cut wire**, then a click on any wire, and a click to mend it; a supply lost, whichever you pick; a contact that welds; a breaker that trips. They can be steps of a test too, and show whether the feedback loop and the second channel do their job | Built ([how](user/simulation.md#the-ribbon)): **Cut wire**, **Supply lost** and **Mend all** in the ribbon, the faults of a device with a right-click, and all of them as steps of a test | Owner |
| SIM-10 ✓ | **What flows, drawn on the page:** each potential in its colour while it is live, the way the current goes, and volts and amps on the wires, each switched on and off. The figures come from the supplies and the ratings of the loads: a steady picture, not a wave form, and a figure that is not known is left out | Built ([how](user/simulation.md#what-the-page-shows)): `≥` stands before amps that are at least so much | Owner |
| SIM-11 ✓ | **Manage,** with the tabs Tests, Results and Settings: the tests in a list at the left, many small ones, each with notes, repeats and faults, **Run all**; how each went, with its page, its graph and the runs before it, kept on this computer; how a trial runs (speed, step, how each device stands at the start); and a PDF of the results made by hand, a summary and then a page for each test you tick. A run or a result is never put in the project | Built ([how](user/simulation.md#the-tests-of-a-project), [Results](user/simulation.md#results)). How often a test repeats is typed in its text | Owner |
| SIM-12 ✓ | **What would go wrong, goes wrong.** A breaker, a fuse or a supply that carries more than its rating trips by itself after a time; a device on more voltage than it is made for (400 V on a 230 V motor) breaks; one on too little does not pull in. It flashes on the page and says why in one line, and stays so until it is reset or mended. A test can wait for it. The times are simple to start with, and come from the trip curves once CHK-52 has them | Built ([how](user/simulation.md#check)). Its trip times are round figures, the same for any curve, until CHK-52 has the curves | Owner |
| SIM-19 ✓ | **Names that hide a device:** one name behind two breakers, typed twice by mistake, is told; so is a feeder that goes out to a terminal when no intake is drawn, which the guide explains as well | Built ([how](user/simulation.md#a-name-that-leads-past-a-switch)) | Review of the simulation |
| SIM-20 ✓ | **No note on a right drawing:** a change-over between two intakes, a control transformer with one side of its secondary on earth, and lines of one phase each typed 230 V, which are told to need their place in the three phases | Built ([how](user/simulation.md#the-supply)): a change-over, a transformer with one side on earth and two supplies through a fuse each have no note; lines of one phase each that a load lies between have one | Review of the simulation |
| SIM-21 ✓ | **Currents that divide:** two poles in parallel share the current, a breaker with no rating is told before it is tried, and a trip in one circuit leaves the times of the others alone | Built ([how](user/simulation.md#the-supply)) | Review of the simulation |
| SIM-22 ✓ | **Quick on the largest projects:** a relay that moves works out only the part of the circuit it can reach, and the bar shows when the simulation runs slower than the speed picked | Built ([how](user/simulation.md#when-the-computer-cant-keep-up)): the circuit is cut at its rails, and the volts of a part in which nothing moved are kept. The amps of the live wires and the search for faults go through the whole circuit at each move, so a press costs more on a larger project | Review of the simulation |
| SIM-23 ✓ | **A test that runs the circuit:** each device in turn is opened in random circuits, and what is still live is compared with what was told; the growth of every pass is counted | Built: each device is opened and each wire cut in circuits made by chance, and what is still live is compared with a plain way of working it out | Review of the simulation |
| SIM-24 ✓ | **Test pulses in the simulation:** a pulse goes from the point or the PLC channel that gives it to the input that expects it, by its name, as PLC-55 sets it and Checks reads it, and an input that gets another pulse or a plain supply does not go on | Built ([how](user/simulation.md#test-pulses)) | The simulation |
| SIM-25 ✓ | **A selector with a spring** (I-0-II): it goes back from a position by itself, from one side or from both. Stores | Built ([how](user/simulation.md#a-selector-with-a-spring)): held with the mouse or from its list, and in a test turned and let go. The drawn symbol does not show the spring | Owner |
| SIM-26 ✓ | **The line over the page of a simulation says what matters:** how the simulation stands apart from how the PLC stands, with its address, the names, what is not joined and the button to press, each to be seen at a glance. Design first | Built ([how](user/simulation.md#over-the-page)): the circuit and the PLC each have a tile, and what waits for the person is a row under them | Owner |
| SIM-27 ✓ | **How much time the graph shows** is chosen by the person | Built ([how](user/simulation.md#the-graph)): picked from a list, typed, or made with the wheel | Owner |
| SIM-28 ✓ | **An intake with no name is told.** A supply that comes in without a name, through a contactor or a change-over contact onto the arrow L1, leaves L1 live whatever the contact does | Built ([how](user/simulation.md#two-supplies-onto-one-line)) | Review of the simulation |
| SIM-30 ✓ | **How finely a simulation is worked out** is a setting of this computer, for a slow one: in steps of 5, 10, 20 or 50 ms. Tests keep 5 | Built ([how](user/simulation.md#when-the-computer-cant-keep-up)) | Owner |
| WIR-116 ✓ | **A wire lands on the block it is drawn to.** On a device made by a contact whose numbers were changed, a second block with the numbers the first symbol has by itself (list `21/22 NC, 11/12 NC`: `21/22` drawn first, then `11/12`) stood at the first block too, so a wire drawn to 21 could land on 11 and join two circuits | Built ([how](user/devices.md#place-a-contact-from-the-devices-own-list)): a symbol that lists no points leaves out a point that another symbol of its device lists. A line that was joined to the other contact before is in Checks as drawn away from its point | Using the app |

**The drawing and the PLC program together**

The PLC program runs in its own software, and the simulated drawing plays the machine it is wired to. ECADCraft never writes to a PLC a
person has not approved by name for tests, and no address or login goes in the project file.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SIM-13 ✓ | **The simulation worked from outside:** its PLC outputs set and its PLC inputs read, digital and analogue, by the variable name each channel has. While connected a name is picked from the list the PLC gives, and a pairing is suggested where one matches the drawing; while not connected it is typed, and checked at the next connection. A channel with no name is listed Under **PLC integration** a **Setup** button opens the short how-to, with this computer's own address (its NetId for ADS) to copy and paste into the PLC's route | Built: matched by name or picked from the PLC's own list, one by one or all at once, with **Setup** and **Manage ▸ PLC** ([how](user/simulation.md)) | Owner |
| SIM-15 ✓ | **ADS for TwinCAT, built in, first:** the program keeps its inputs and outputs in a global variable list, its cards are switched off, and ECADCraft writes the inputs and reads the outputs by name. Nothing is written to a PLC that was not approved by name. To try first: a real PLC program with such a list. A PLC that runs slower than real time is noticed and said, with what to do: TwinCAT's user-mode runtime slows down while its window is minimised | Built for Windows, against a TwinCAT program on the same PC. Not tried yet: a PLC on another computer, a lost link, and a program that stops or is changed online; those are tested with a PLC in memory ([how](user/simulation.md)) | Owner |
| PLC-56 ✓ | **The PLC's own names in the PLC workspace:** while connected, the column **PLC variable** offers the names the PLC has, of a fitting type, and marks a name the PLC does not have. **Connect** and **Disconnect** are there too: one link, shared with the simulation. Live values, and switching a channel on or off, stay in the simulation | Built ([how](user/plc.md#the-names-of-your-own-plc)) | Owner |
| TOOL-64 ✓ | **The demo with a start and a stop into its PLC,** so that the pump can be started by hand in Auto; its texts, its tests and the guide follow | Built ([how](user/simulation.md#its-plc)): each of the two buttons has a second contact on an input of its own | Owner |
| SIM-14 ✓ | **OPC UA, built in, after ADS,** for the PLCs of other makers: ECADCraft connects to the PLC's own server. With [`async-opcua`](https://crates.io/crates/async-opcua) (MPL-2.0) from crates.io, used unchanged; the owner has agreed to its licence. **It is switched on for everybody** (the build feature `opcua` of `ecad-desktop`) once the library has released two fixes that are done and not in 0.20.1, so in the release after it: a panic when it decrypts an RSA-encrypted message whose length is not a whole number of key-sized blocks, and a client that checks that the answer to OpenSecureChannel is signed by the certificate of the server the channel was opened to. Nothing else stands before that | Built behind that feature, off by default. Tried with TwinCAT's own server (TF6100) as ADS was: signed and encrypted with a user name and password, not protected with no login, the program of the demo pump with all 11 channels, 3 ms a round, and a stopped program told by its counter after 3 seconds and live again when it runs ([how](user/opc-ua.md#twincat)). Siemens and CODESYS not tried | Owner |

**The 3D link,** beside the rest, where SolidCraft is installed

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-46 ✓ | The SolidCraft plugin's loose ends: **Export** stops and names a part given as rail, trunking or fitted plate that has no body; a cabinet that does not face the front is said so in words; **Make box** makes fitted plates too; a gland plate is found by **Auto locate** | Built ([how](user/panel-3d.md#in-solidcraft)): the cabinet is taken by SolidCraft's Front and Top, whichever way it stands | Building the 3D link |
| PAN-47 ✓ | The SolidCraft plugin tried by a list of steps one person can go through: before a release of ours, and when SolidCraft changes something big or breaks the plugin's interface. Its README says which version it was last tried with | Built: [the list of steps](developer/solidcraft-check.md), and the versions tried in the plugin's [README](../plugins/solidcraft/README.md#versions-of-solidcraft-tried). 0.74.0 is tried on Windows | Building the 3D link |
| PAN-49 ✓ | The 3D link says what happened: a first **Export** never says that views are as before; a device moved only in 3D is not listed as moved on both sides at the first **Update from 3D**; a group's row in **Devices** shows the location its parts were given | Built ([how](user/panel-3d.md#what-the-card-says)) | Trying the 3D link |

## Release 0.4.1: the electrical code in its layers

`ecad-electrical` is the largest part of the program, and simulation, libraries and plugins all stand on it. This release finishes its
division ([plan](design/electrical-modules.md)): what a thing is, then the rules, then the sheets, the checks and the commands, each using only
what comes before it. Nothing changes for the person using it. It starts once 0.4.0 and the open branches are in,
and no new feature goes in beside it.

**In this order:** the symbols out of the code (SYM-69), on a branch of its own from now on, so that they are not moved as code first and as files later;
the fresh look (TOOL-68), as it may change the plan; the moves (TOOL-67). The new crate (TOOL-69) goes with the libraries of 0.5.0.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-68 ✓ | **Is the division the right one?** A fresh look at the layers before the rest is moved | Done ([what was decided](design/electrical-modules.md#the-ten-parts)): Drawing and Sheets are three subjects each, so there are ten parts, not six | Owner |
| SYM-69 ✓ | **The built-in symbols are files, not code:** each with its drawing, connection points, texts, words to find it by and how it works, as readable text in a folder at the top of the repository, with a small crate that brings them in. How a symbol is written is settled first, as the first page of the library file (SYM-4). A test holds every symbol to what it was, to the last line. The rest of what is built in follows with SYM-37 | Built: 254 files in `library/iso` ([how one is written](../library/README.md)). A test holds each to a record of what it was, whole. Placing the first symbol takes about 23 ms where it took 32; start-up and later placings take the same | Owner |
| TOOL-67 ✓ | **`ecad-electrical` in its ten parts:** the 73 names that stand in the wrong file, the check's new table, commands apart from rules, then each part apart from the later ones. The list of what is still allowed is empty at the end, and goes, and so does the note in the crate's README that not all is there yet | Built ([how](design/electrical-modules.md#the-ten-parts)): no file uses a later part, and `cargo xtask layers` refuses one that does, with no list of exceptions. Nothing changed for the person using it | Audit |
| TOOL-70 ✓ | **One answer to one question:** which points make a pole or a contact is worked out in five places, what a wire is called in several, whether a line crosses a box in six. Each becomes one, with a test first that shows where they differ | Poles and contacts are one answer: `devices/poles.rs` of `ecad-electrical` says which points make which, from the sides of the points, then what the symbol states, then what it draws, then the numbers. Loads, checks, test pulses, contact tables and the simulation ask it, and a test holds each to what an electrician would name (`references::poles` in `ecad-mcp`). The outputs of a safety relay and the DC OK contact of a supply pass a load on to the breaker that feeds them. A wire is called by the number it shows: `wires/words.rs` answers each way of asking, and a guard refuses a name read from the number stored on a wire (`wires::wire_names` in `ecad-engine`). Whether a line crosses a box, and which part of it is inside, are `crosses_box` and `part_in_box` of `ecad-model` | TOOL-68 |
| TOOL-63 ✓ | **The program starts quickly on Windows,** the first time after a restart and every time after | Later starts: the first picture comes after about 0.6 s, where it took 2.4 to 3.5 s. They read no work left with no file (FIL-62), and the graphics card is not asked what every one offers. **Left: the first start of a program file that is new to the computer** waits 4 to 27 s before the program's own code begins, while Windows Defender looks at it (TOOL-31) | Building TOOL-43 |
| TOOL-71 ✓ | **Tests leave nothing in a person's own folders:** no test program takes the settings folder of whoever runs it, and a guard fails when one does | Built: a server is handed its settings folder and has none when it is handed none; only the programs look up the person's own, and [a guard](developer/guards.md#the-persons-own-settings-folder) fails for any other file that does, and for a test that starts a program without a folder of its own | Building TOOL-63 |
| FIL-62 ✓ | **A start asks, and does not open:** with work left that is in no file, the program starts on Home, where one banner leads to **Recover**, a page beside Recent, with **Recover** and **Discard**. A start reads none of it | Built ([how](user/projects.md#recent)): the start counts them by the names in the recovery folder, and they are read once **Recover** is opened. One in use elsewhere is said to be. The work of a project whose file was away is kept in the same folder and counts too until it is read | Owner |
| UI-85 ✓ | **No key reaches the drawing unless it can be seen and is not behind a dialog:** with a list or a window in front, Ctrl+C and the tool keys act there or nowhere. With a list beside the page, the keys go to the one clicked last ([the rule](design/keys.md)) | Built ([how](user/drawing.md#other-keys)) | Owner |
| TOOL-72 ✓ | **What follows an edit costs what changed, not the size of the project:** checks, loads and lists after one value is changed | Built: on the largest sample with supplies what follows a value is about 1 ms (it was 1.6 s), and about 17 ms after a symbol or a PLC channel's text. The panel rows are kept by enclosure and the rows about the cover until a change reaches it ([Views](design/views.md#when-a-view-keeps-an-update-map)), and a test counts what one edit goes through. **Left:** the texts of the page edited are read again whole, and all the PLC rows after a change of the PLC: 15 to 65 ms on a full page | Found when measuring TOOL-70 |
| TOOL-73 ✓ | **The kept Checks list says what one made afresh says, after any command** | Built: the five kinds of row that fell behind follow now (a PLC common that a line with no wire joins, the parts without a number when a layout page is made, texts over the frame when a user field is set to print, the nets without a number after a Restore, the count of older built-in symbols), and a sixth that the comparison found: where the rows of a layout page stand when the project gets its first cable or loses its last. Each has [a test](../crates/ecad-engine/tests/all/views/kept_checks.rs), and `ECAD_HOLD_CHECKS=1` holds the two lists against each other after every commit of the tests ([Testing](developer/testing.md#where-tests-go)) | Found when building TOOL-72 |

## Release 0.5.0: library files and symbols

What you draw with comes from libraries anyone can write and share. An `.ecadlib` is one file, built on the same base as a project; its
source is a folder of readable text (small TOML files, CSV for large tables), which a checker reads through ([design](design/library-file.md)).
It holds things and values, never program code. A project keeps its own copy of what it uses. ISO is built in and is laid out as any other
library is; parts live in separate files (EU, US, a company's own). All symbols are independently authored; no standards database is
reproduced. Where each manufacturer's data comes from, and whether it may be shipped, is settled first (SYM-34).

**In this order:** first the library file (SYM-4, SYM-37): the values still in the code move into it, then comes the screen where libraries
are opened and each kind of thing in them is turned on or off (SYM-31), and the layers (SYM-5), on which the US symbols of 0.5.2 stand.
Second the symbol builder (SYM-68) with smart symbols (SYM-67), behaviour (SIM-2) and panel symbols (SYM-27). Third a trial by hand by the
owner. Last, every symbol and every default value is gone through with the owner (SYM-7, SYM-38, SET-19): by then a symbol that is wrong
can be put right in the builder on the spot, and its schematic side, panel side and behaviour are settled together.

**Libraries and symbols**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-4 | **The library file.** Symbols, terminal types, cables, parts, reports, title blocks and styles come from `.ecadlib` files to open, share and update from, with a notice when one has a newer version. ISO is built in; every other is a file you open. Stores | Begun: a library's source folder is checked, made one `.ecadlib` file of, and written out as text again, by commands ([how](agents/libraries.md)). The built-in symbols, terminal types and default values come out of such files inside the program. Others are opened in Library ▸ Libraries (SYM-31), and a symbol placed from one is the project's own copy with its origin | Owner |
| SYM-61 | **Every symbol can be changed:** terminals, PLC slots, reference arrows and cable marks too are edited, copied and drawn from new in the symbol builder, as a contact is. A test goes through every symbol there is, and none is left that can't | Most terminals, the PLC slot terminal, reference arrows and cable marks can't be copied into a project; the program says why | Owner |
| TER-14 W | The terminal types a project **uses**, each kept in the project with the library it came from, so the project says for itself what its terminals are. Which types are offered is each computer's choice ([why](design/library-file.md#14-who-decides-what-a-library-offers)). Stores | Built: [`libraries`](user/scripts.md#library) lists them, and which were edited in the project. What a strip does with a type is still read from the library in the program | Use |
| TER-42 W | A fuse, disconnect or multi-level terminal symbol that is edited keeps its terminal type on the strip | Built: on the strip, in the lists, the strip drawing, the BOM and the 3D link's file. A symbol drawn from nothing says no type, and its terminal is what the strip has there. What a type is (levels, bridges, symbol, ratings, wire sizes) comes from the project's copy, and the command `terminaltype` edits it or makes one of the project's own ([how](user/terminal-strips.md#types)). Left: types picked from an opened library, and a symbol of one's own for a type | Use |
| TOOL-69 | **`ecad-library` holds everything a project draws with and starts from,** once the values have left the code: only then is it known what is left to move | Reads, checks and builds library files. The rest is a layer inside `ecad-electrical` ([plan](design/electrical-modules.md)) | Audit |
| SYM-31 | **Library ▸ Libraries**, a tab to look after library files: open, turn on or off, make a new one, bring in and send out, the version of each and what of it the project uses; an update taken as a whole, once it has shown what changes and which devices it reaches; and **Save to library** on a project's own symbol, title block, cable type or part, to a library of your own or the company's, for every project to take from. The look is agreed | Begun ([how](user/library.md#libraries)): files are opened, offered or not and removed, with what each holds, what the project uses and what is left out; symbols of devices and parts are placed from them. Missing: terminal types, cable types, title blocks, reports and parts from a library, and symbols of terminals, channels and connectors. Grey, with the reason: **Look at update**, **New from this**, **Send out**, **Save to library** | Owner |
| SYM-5 | **Layers:** a neutral base, then ISO or US, then a company's own, picked by name in Settings ▸ Standard; Library ▸ Libraries shows it, with a way there. The standard brings the rest with it, not a setting for each: paper, units, symbols, colours. The base holds only values, and a layer only the values that differ; symbols are whole in ISO, and whole again in US | Built ([how](user/library.md#in-this-project)). Every symbol of a project comes from its standard, also those that the program places by itself. What is left: terminal types, title blocks and reports of a standard, and what is in no library yet: the signs in a contact table and the mark over a cable with more than two cores | Owner |
| SYM-8 | **Symbols that fit both grids,** millimetres and inches, before they are gone through one by one | Built for symbols and the wires at them ([design](design/symbol-builder.md#the-grid)): a step is 0.2 in in an inch project. Left in an inch project: the rows of a PLC slot, the gaps of texts and labels, and what a wire keeps clear of as it is moved still go by millimetre numbers | Owner |
| SYM-73 | **One safety relay symbol put together from blocks:** power, inputs, reset, feedback, and contacts at once, delayed and auxiliary, so that it is an expansion or a delayed expansion too. Later the same for every device with contacts: pick the type, then each contact as NO, NC or change-over. Stores | Not built: the requirements are written, with what is still to be answered ([list of briefs](briefs/README.md)) | Owner |
| SYM-74 | **One smart socket and one smart plug** in place of a symbol for each number of pins | Not built: the program finds the two halves of a connector by a symbol for each number of pins, so the connector commands change with it | Owner |
| SYM-75 | **Tag letters as a plain list from the library:** one made from the symbols of whichever library is loaded, so that a company has its own and nothing is named in the code | Not built: the letter is read from the symbol already, and the code still has an entry with a name for each built-in symbol | Owner |
| SET-20 W | What a standard can't set yet, made part of it: the title block's columns and rows, the sizes of a cover page, the look of the strip drawing, and line weights with their print styles | The sizes of computed pages and their five line weights are values ([list](design/library-file.md#the-sizes-inside-computed-drawings)). So are [the title block](design/library-file.md#the-title-block), with a company's logo and notice, the weight of the lines of symbols, and [the order of the cover's blocks](user/pages.md#the-cover) with the side of its logo. A company's title block from its library file is used on every paper. [Its columns, rows and text styles](user/pages.md#columns-and-rows) are set in the editor. Left: another arrangement for narrow sheets is changed there, and made only by a command ([list of briefs](briefs/README.md)) | Use |
| SIM-1 ✓ | A written page that fixes the **kinds** a thing can be in a simulation, what can be done to each and what it does: passthrough, disconnect, breaker or fuse, button or switch, sensor, coil with contacts, timer, safety relay, supply, load, drive, PLC output and input, digital or analogue. It settles the place this has in library and project files, before the symbols are gone through and long before the file is fixed. Stores | Built: the page is agreed ([list of briefs](briefs/README.md)), and the simulation has its kinds ([how](user/simulation.md#tell-it-what-your-own-symbols-are)). They are stored with a symbol by SIM-9 | Owner |
| SIM-9 ✓ | Every symbol has one of the kinds of SIM-1, if only passthrough, and says what works it and which contacts move and how. Those of the libraries have theirs set; one of your own is given its kind. Kept with the symbol, so that SYM-7 goes through each symbol once. Giving it in the symbol builder and trying it out there come with SIM-2. Design first. Stores | Built ([how](user/simulation.md#tell-it-what-your-own-symbols-are), [what is stored](design/behaviour.md)): the built-in symbols say it themselves, **Give it a kind…** stores it with a symbol of your own in one step, and an agent does the same with `givekind`. A part and a device can say a kind and figures over it, by an agent only: Properties has no field for them yet. A kind for one device given in the form stays with the settings of the trial. Checks has a row where a part and its symbol say different kinds | Owner |
| SIM-2 | **Behaviour in the symbol builder.** What SIM-9 stores, set by picking and not by typing: a coil with its contacts, a delay, a button that latches, a safety relay with two channels, a reset and its feedback. A **Try it** in the builder works the symbol on its own. Kept in the library with the symbol, never built into the program. Design first. Stores | In part: the form **Give it a kind…** with **Try it** works in the simulation ([how](user/simulation.md#tell-it-what-your-own-symbols-are)). What it gives is stored with the symbol (SIM-9), and so are the states of a symbol, by an agent alone. Left: the same in the symbol builder, a place to draw the states, and the page that shows a symbol in the state it is in while the circuit is tried | Owner |
| SYM-34 | Where the data comes from, settled in writing: for each maker its source, and whether it may be shipped with the program; the same for wire-size tables and for what is taken from standards | Not settled | Review |
| SYM-67 | **Smart symbols:** one symbol that is told how many ways, poles or contacts it has, in place of a symbol for each number. What stays the same when the number changes on a page (tag, wires, texts), and how it stands with variants (SYM-60), is settled in the design. Design first. Stores | Begun ([design](design/symbol-builder.md)): in the builder, ready contacts and a drawn part that repeats. Of the ISO symbols 31 draw themselves, and their ready sizes are in no list. Left there: a safety relay, a black box, fuse banks, electronic protectors, connectors and a Pt100 that are told their number, and a switch that starts with one contact and takes more of either kind. The symbol keeps its number, and a placed one its own, with its contacts and where they close, changed in Properties. Left: a look at it with the owner | Owner |
| SYM-68 | **A new symbol builder,** in which smart symbols (SYM-67), every built-in kind (SYM-61) and panel symbols (SYM-27) are drawn. Its look is agreed with the owner first; it is built once SYM-69 is in. Stores | Begun ([design](design/symbol-builder.md)): three sides, Symbol, Panel and How it works, with smart options. The panel side is stored with the symbol, and drawn on a grid at its real scale. Its tools and Save are on the ribbon. Left: every built-in kind (SYM-61), and the rest of the look of every other workspace: Snap, Grid and Ortho on the bottom bar, where they are grey now, its details in cards with sections that fold, and the page's own zoom and mouse | Owner |
| SYM-27 | **Panel symbols** in the symbol builder: a part's front as it stands on the panel, with its real size, its terminals each in their place, how it mounts and the room it needs; terminals, breakers and other everyday parts first. Kept in a library with its schematic symbol and later its manufacturer's part (SYM-20), so a part can be added from its panel symbol as well as from its schematic one. The routing of 0.8.2 starts from it. Design first. Stores | Begun ([design](design/symbol-builder.md)): a symbol keeps its size, mounting, door hole and the place of each terminal, and a layout uses them where the device says nothing. A symbol says which drawing it is made for. Left: a front that is drawn, placing from it, and the everyday parts | Owner |
| PLC-38 | A symbol you draw can say it is a PLC slot; its type is chosen on the slot | Only a symbol made with **Edit symbol** on a built-in; any other is a general device | Found by the PLC lane |
| PLC-58 W | **The networks a device can be on:** Ethernet, and RS-232, RS-422 and RS-485 each by its name in place of Serial; and how the device is connected: RJ45, M12, fibre, terminals or D-sub | Built ([how](user/devices.md#network-connections)): in Properties, in the PLC ▸ Network table, on [the network page](user/plc.md#the-network-page), by command and in the checks of addresses | The symbols of the network switch |
| SYM-13 | Snippets: a saved piece of circuit, such as a motor starter, to place again | Hidden | Design |

**The ISO library, and the review of everything in it**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-37 | **The ISO library,** whose symbols are files since SYM-69, is the first `.ecadlib` there is, made from what is built into the program now: symbols with their panel symbols and how they work, terminal and connector types, tag letters, wire and cable types, title blocks, texts, reports, and every default value. After it, none of this is in the program's code: the library is a folder at the top of this repository with a small crate of its own that brings it in, and it is the default | Begun: the 267 symbols with their tag letters, the 11 terminal types, the 18 glands, the text styles, the 41 connector families, the conductor colours, the core schemes, the supplies, the potentials, the wire sizes, the papers and sheets, the line types, the ready-made reports and every default value are in two library files inside the program, made of `library/iso` and `library/base` by the crate `ecad-iso` and read as any other. 5 kinds of thing on [the list](design/library-file.md#12-what-still-has-to-leave-the-code) are still part of the program | Owner |
| SYM-66 | **The other libraries have a repository of their own,** so each goes at its own pace: US, UK and EU, the Standard Company pattern, and the makers'. Only ISO stays here, and each library lives in one place only. A release names the version of the libraries it was tried with; the program is complete with ISO and made-up test data: the other libraries are more of the same and bring no function of their own. What one needs that the program can't do is built here first, with a made-up sample. A maker's data stays in a private place until SYM-34 is settled for that maker, and a real company's library is that company's own | The app and the installer are ready for them: packing takes them from a list, the installer asks which to install, and the program reads the folder they are in. No library is in the list yet, and the repository is not made | Owner |
| SYM-70 W | **Timer symbols:** on-delay and off-delay coils, each with its delayed contacts, and the coils of a pulse timer, a latching relay and an AC relay. The Basic lesson (UI-36) needs them | Built: on-delay and off-delay coils, an NO, an NC and a change-over contact for each ([how](user/simulation.md#a-timer)), and an example of two pumps. A list of contacts says which are delayed, and they are placed, listed and checked as such. What gives a pulse, flashes or latches has plain contacts. A latching relay with two coils is drawn as two symbols of one device, **Set** (S in the small box) and **Reset** (R), and the simulation runs it ([the three kinds](user/simulation.md#a-latching-relay)) | Website |
| SYM-72 W | **A temperature switch,** normally open and normally closed, in the ISO and the US library, beside the float, flow and pressure switches | In the ISO library; the US one is still to come | Owner |
| SYM-60 | A symbol on a page changed to another variant of it, keeping its tag, its wires and its texts, where the library has one | Not built. The library does not say that one symbol is a variant of another: each of the built-in symbols stands alone, and so does each of a project's. It needs a value on a symbol that names the symbol it is a variant of, and a name for the variant; for a project's own symbol that is stored | Design |
| SYM-1 ✓ | The everyday symbols still missing: emergency stop, safety relay, drive and plain earth | Built ([how](user/library.md#built-in-symbols)), and they work in the simulation. With them a selector with three positions, power supplies with DC OK, and a black box for what has no symbol yet | Review |
| SYM-23 ✓ | An earth rail, and an earth point with several termination points | Built ([how](user/library.md#built-in-symbols)): earth bars with 5, 10 or 20 termination points. There is no coaxial connector, and none is planned | Use |
| SYM-2 ✓ | Search finds a symbol by its everyday name, and by the other names people use for it | Built ([how](user/library.md#the-library-workspace)): many more everyday names, and the words in any order. The names are English in every language | Review |
| SYM-24 | A symbol's text places use the part's names, supplier included, and its default rating is typed | Old names; the rating is kept as text | Review |
| SYM-7 | Symbols built out and reviewed group by group against real drawings, each one's defaults decided then: whether it has polarity and which point is +, pass-through, what a point takes | Not built | Owner |
| SYM-9 | **US symbols and tag letters,** in the library file of their own (SYM-66): the US shapes of coils, contacts, buttons, lamps, breakers and motors, with their own letters (CR, M, PB, LT) | Not built | Owner |
| SYM-71 | **Single-line symbols in the ISO and the US library:** one line for a whole circuit, for the drawings of DRW-24. A symbol says which drawing it is for: schematic, single line or panel. They are placed on a Single-line page (DRW-24) | The ISO ones are built: 29, placed on a Single-line page. The US ones are not | Owner |
| SYM-38 | **Every symbol gone through with the owner, in the finished libraries:** the whole ISO set and the whole US set, each opened as an `.ecadlib` file, every symbol and not only what changed, group by group (contacts, coils, protection, switches and buttons, signals, sensors, power, terminals, connectors, PLC, references, single-line): each at its printed size with its name, group, points and labels, its front, its kind and its defaults. What is agreed is marked in the library, so a later change to it shows. Last, the list is held against what other electrical programs offer, by name and purpose only, to find what is missing | A first pass was made on pictures | Owner |
| SET-19 | **Every default value gone through with the owner:** what it is, what it changes and what it should be, group by group, first for ISO. The result goes into the library. (SET-12 decides which settings a person sees; this decides what each one is) | Each was set as its part of the app was built | Owner |
| SET-21 ✓ | The names of the defaults that stand several to a line on the pages of Settings, and in the full list on **Standard**, read in French and German | About ninety have no message yet, so they show in English: `Snap step`, `Enclosure ambient (°C)`, `Wire label form`. A test should list a default's name with no message | Review |
| UI-82 ✓ | French and German words that are still cut, and the space bar's key cap | In Properties the headings **Articles (nomenclature)** and **Bemessungswerte** give way to the summary beside them, and in the purchase list **Vérifications** and **Prüfungen** are cut by the column's button. The key cap of the space bar says `Space` in every language | Review |
| UI-83 ✓ | The last words cut in a small window (1366x768), and one that reads wrongly | In Settings, on **Gland types**, the button that makes a new one is cut in French and German, and so is **New heat-transfer entry** in English. In the purchase list the last heading is under the Columns button until the list is scrolled. The column **Group** on **Standard** has the verb in French and German, as two messages have the same English | Review |
| UI-84 | **The command that is running is named in the top bar,** whichever it is, with a cross to end it | Only the prompt says it | Owner |
| UI-86 W | **The active place is marked, and Undo asks first** when the last change was made on another screen: it says what it was and where, and the next press undoes it ([the rule](design/keys.md#undo-and-redo)) | Undo works from every screen without a word | Owner |
| UI-87 W | A list to pick from scrolls with the mouse wheel when it is longer than it is high | Built: the list goes to its row when it opens and when the keys move it, and then stays where it is scrolled. The colour picker does the same after a key | Found with the sizes in kcmil |
| UI-88 | **What the check of a library says, in French and German:** each line of **Left out** on Library ▸ Libraries, with what to do about it | They show in English, as the check has each as a finished text. So do a few of the symbol builder's rules, on its panel side, its parts that repeat and its text slots | Found while the builder's other rules were put into French and German |

## Release 0.5.1: parts and their data

A part chosen once fills in everything that hangs on it: ratings, size, terminals, colours, what is bought. The device's own properties
are laid out again here, once there is real data to show.

**First:** SYM-10, then SYM-11; the rest reads from them.

**Parts**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-10 W | **Type a part number you know, and the rest comes with it.** Place a coil, type the number in its properties, and its other symbols (main contacts, auxiliary contacts) are there to place, with its panel symbol, its figures, how it works and its data sheet. The same choice from **Library ▸ Parts**, cables included, where the list starts from what the drawing knows (coil voltage, poles, load, maker). What is typed on a device is its override, and blank is as the part says. Design first | Built: a number typed or picked on a device brings its symbols, ratings, size, contacts and accessories ([how](user/library.md#parts)), and **Library ▸ Parts** lists, filters and places them. Blank is as the part says. A cable takes its type by its number too, and a cable or a wire one that no manufacturer is named for ([how](user/library.md#cables-and-wires)). Still to do: the panel symbol of a part | Owner |
| SYM-15 | Parts and symbols filtered by poles, contact, voltage, standard and maker | Greyed | Design |
| SYM-35 | **A part of your own, made where you are:** a number that no library has is offered as a new part, with the symbol you had drawn linked already. It stays in this project until you press **Save to library**. One editor, in place and in Library: maker and numbers; its kind, which says which figures are asked and how it is simulated; its symbols and its panel symbol, chosen or drawn; and one table of terminals, each line linking the maker's terminal, the point of a symbol and its place on the front, with what is not linked marked. Design first. Stores | Parts are typed on each device; nothing links a part to a symbol or a front | Owner |
| SYM-36 | A part read from its data sheet: an agent proposes the figures and the terminals, each with the page it stands on, and nothing is in the part until you accept it, line by line or all | Not built | Owner |
| SYM-11 W | A part sets its device's ratings and size, and a check shows a typed value that differs ([brief](briefs/README.md)) | Built: a picked part sets its ratings and size, and a typed value that differs is a row in Checks | Owner |
| TER-52 | A connector family is read from the project's copy of its library, as a terminal type is: its pin names, its earth pin, its widest count and its coding. Stores | Read from the program | Building TER-42 |
| TER-51 | **What a terminal part holds:** smallest and largest size, rated current and voltage, width on the rail, torque, and screw, spring or push-in; read by the checks on terminals and wires. Stores | Not built | Use |
| SYM-12 | **What a PLC card holds for each channel:** the current of an output, the resolution of an analogue one, its supply and its heat. Stores | Not built | Use |
| DEV-91 | The Device panel gone through again once a part brings its data: what the part says is read, what you type is an override and looks like one, and nothing is asked twice. Design first | The first half is DEV-88 | Owner |
| SYM-17 | Cordsets: a cable with its connectors as one part. Stores | Not built | Owner |
| SYM-14 | Builders and templates: build a device with its symbols and parts from a few answers | Hidden | Owner |

**Circuits that check themselves from the data**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-49 | A sensor's or a cordset's core colours are held against the pins they land on: brown on +, blue on 0 V, black on the signal, or as the part says | Not built | Audit |
| WIR-107 | Wire sizing works in a new project without typing: a starter wire type for ISO and one for US sizes, with the source of the figures named and their basis shown, yours to change or replace. Which source may be shipped is settled first (SYM-34) | It needs ratings typed or a table brought in; until then a wire is not judged | Audit |

## Release 0.5.2: the US way, and your company's

A project that starts right for the country and for the company. The US way is more than other symbols: it is another kind of drawing.

**In this order:** the US symbols and sheets, then the ladder page, then the US library that holds them; the company's library stands on
either.

**The US way**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-58 | **US sheets:** ANSI A to E, B being the usual one for a control panel, with a plain border whose only zones are the line numbers, and a title block that can be a strip down the right side or a block in the bottom right corner. The corner block is drawn and liked: it starts from the one tried in SET-20. Design first for the rest | The paper sizes are there, with the ISO border and title block | Owner |
| DRW-28 | **Ladder pages,** a kind of page for any project, with US symbols or with ISO ones: potentials as upright lines, symbols across between them, two ladders to a sheet, and motor circuits on parallel lines. The potentials go on to other sheets at both ends. Every line is numbered down the left and the centre of the sheet, used or not (100, 101, and 200 on the next sheet), and that number is the place: no columns. A device takes the line of its coil as its tag (a relay on line 105 is K105), and its wires take theirs from it too. Beside a coil stand what it is for and the lines of its contacts, a normally closed one underlined. A circuit put in moves the numbers below it, and tags, wires and every reference follow by themselves (K105 becomes K107); a tag can be fixed, for when the panel is built. Design first. Stores | Not built | Owner |
| DRW-59 | **A large device on a ladder,** such as a drive or a PLC card, drawn as one box across many lines with its terminals on the lines they serve, broken off and gone on with further down or on another sheet, each part saying where the next one is | A PLC card goes on over further sheets; a drive is one symbol | Owner |
| UI-72 | **Every length typed or read in inches** in a US project: spacing, snap, grid, distances, sizes on the panel | A project already says mm or inches and the drawing follows it in part; the window writes mm in about 25 places | Owner |
| SYM-39 | **The US library,** made and gone through as the ISO one was: the symbols of SYM-9, tag letters, AWG sizes and wire colours, inch papers and title blocks, texts, and a value for every default | Not built. A standard that stands on the base and not on ISO works ([how](design/library-file.md#8-layers)), and the checker lists each value it lacks; the US one itself is not made | Owner |
| WIR-119 W | **Wire sizes in kcmil**, for US wire thicker than 4/0 AWG: 250 to 2000, typed as kcmil or MCM, on wires, cables and potentials, and in what a terminal takes | Built ([how](user/wires.md#the-wire-types-table)): offered in the US series to 1000, listed and compared after 4/0 AWG, and the calculations know its area. They do not know a gauge's | The US library |

**Your company's, and the others**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-40 | **The Standard Company library:** a pattern for a house standard, to copy and fill in. It stands on ISO or on US and holds only what differs: logo, title block and cover, texts and colours, tag rules, preferred parts, reports and revision columns. One is made for a real company, to prove it | A project's own standard, inside that project | Owner |
| SET-1 | **A style to start a project from:** pick ISO, UK, EU, US or your company, add a logo, draw. It is a library file ([brief](briefs/README.md)) | Not built | Review |
| SET-3 | **New projects start on the standard you choose,** with the differences shown before one is applied to a project that has another | Partly: copy another project's | Owner |
| SYM-44 | **The UK and the EU style,** on the ISO library and holding only what differs: wire colours, voltages, tag habits | Not built | Owner |
| REP-31 | A report of your own (its data, columns, headings, filter, sort and group) kept in a library and used in other projects | A report belongs to its project. The ready-made ones are files of the base library ([how one is written](../library/README.md#one-report)) | Owner |

## Release 0.5.3: samples and lessons

Something to open and learn from, made with the libraries and the parts that are there by then.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-19 | **Samples** on Home filled, with a house border: a sample is a file and its entry in `samples/`, no code. The samples are the finished projects of the levels below | The demo, and the finished project of Basic: **Motor, forward and reverse**, 12 sheets with eight tests of its circuit, made from a list of commands (`cargo xtask sample basic`, [how](developer/build.md#profiles)) | Owner |
| SYM-45 | **The made-up maker ECM:** a library with the parts of [the learning path](design/learning-path.md), with sizes, terminals, accessories and, for Expert, simple 3D models of our own. It shows how a maker's library is made, and the program's tests use it | Not built | Owner |
| SYM-46 | **Short lessons that stand alone:** branches and merge, your own PLC program, the link to 3D, a company library with its title block, bringing in lists, an AI agent | Not built | Owner |
| UI-36 | **Basic, the first level of [the learning path](design/learning-path.md):** a control panel for one motor, both directions, with a start warning and an emergency stop, from an empty project to a published book. Its finished project comes first, as a sample on Home with its simulation tests; then the guide, chapter by chapter with a file to start each from, then its videos | Its finished project is a sample. Left: the guide and the videos | Owner |
| UI-75 | **Advanced and Expert, the second and third levels** of [the learning path](design/learning-path.md). Advanced: the motor drives a conveyor, with field devices, a guard, cables, a symbol of one's own, parts from a library, the panel layout and finding a fault; it starts with a new revision. Expert: a PLC and a drive take over, with the network, sizing, a single-line page, the panel in 3D, saved tests and the full pack | Not built | Owner |
| UI-81 | **The US level** of [the learning path](design/learning-path.md): the Basic panel again with US symbols and tags, AWG sizes, US colours and sheets, 480 V power and 24 V DC control, each page beside its ISO page. Drawn in the ordinary layout; ladder pages get a lesson of their own after DRW-28 | Not built | Owner |
| WIR-117 W | **0 V earthed by a plain wire:** 0 V and PE keep their own names, colours and sizes on their own side of the earthing point | Built ([how](user/checks/nets.md#mixed-potentials-in-one-net)): the wire to the earth terminal is the earth's, the rest stays 0 V, a trial sees an earthed 0 V, and Checks notes where the two meet | The Basic sample |
| CHK-66 W | **Required fields ask only for what is missing:** not for the quantity of a strip, the size and colour of a cable's core or a unit that was typed | Built ([how](user/checks.md#required-fields)): a strip is counted by its terminals, a core takes its size and colour from its cable, and a line counted in pieces keeps the word `each` | The Basic sample |
| CHK-67 W | **A motor protection set to its motor's rated current is right:** no row at 85 % of it | Built ([how](user/checks/power.md)): a motor breaker that feeds motors alone is warned of above its setting, not near it | The Basic sample |
| TER-53 W | **The page names a terminal's own part number** where it is not its strip's, as of a PE terminal | Built ([how](user/styles.md#the-texts-beside-a-symbol)): the texts beside the first block of a row say `T4; 5: T4-PE` | The Basic sample |
| WIR-118 W | **A wire's label is as far from its wire on the right as on the left,** and under it as over it | Built: the gap counts from the letters, by what the font draws | The Basic sample |
| DEV-96 W | **A breaker says where its own contact table stands,** which contacts it lists and whether with descriptions, as a coil does. Stores | Built ([how](user/references.md#where-the-table-stands)): every protection with contacts keeps the three choices under the names a switching device has | The Basic sample |

## Release 0.6.0: makers' data

The libraries are filled with the parts people really buy. The project file is [fixed](#when-the-format-is-fixed) last of all, when nothing
planned still moves it.

**In this order:** the review of how the app is built (TOOL-25) while the file may still change; the makers' data (SYM-42 first, then the
makers in the order below and SYM-43, from as soon as 0.5.1 is in); then what is fixed is written down (FIL-19).

**Makers' data**

**The makers, in the owner's order:** Beckhoff, Lapp, RS (tri-rated wire), Rittal, Weidmuller and Wago, Pilz, Puls, Schneider. Each is made on a
branch of its own, in the repository of the libraries (SYM-66), and none goes out before SYM-34 says that its data may. A maker's library holds the parts most used, each with
its symbols, its panel symbol, its kind for simulation, its figures, its terminals and a link to its data sheet. The next makers are in
0.8.0.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-20 | **Makers' pictures and fronts of their devices,** kept with the part and shown in Library and on the panel | Generated fronts | Owner |
| SYM-50 | **Ready-made devices:** a maker's parts that belong together as one, such as a contactor with its auxiliary contacts and suppressor, placed and bought as a set | Not built | Owner |
| PLC-50 | **The Beckhoff library:** the I/O cards first, then the CPUs, the bus couplers and the end terminals, each drawn and looked at sheet by sheet against the maker's own terminals, on the grid of PLC-43 | No card is checked against a manufacturer's | Owner |
| SYM-63 | **The Lapp library:** ÖLFLEX CLASSIC 110 first, then twisted pair cables, with cores, colours, sizes, outside diameter and bending radius (SYM-43) | Not built | Owner |
| SYM-64 | **The RS library:** tri-rated panel wire, by size and colour | Not built | Owner |
| SYM-54 | **The Rittal library:** enclosures with their mounting plates and doors, and rails and trunking (from whichever maker the owner uses) | Not built | Owner |
| SYM-53 | **The Weidmuller library:** terminals of every kind with their end plates, end brackets, cross-connectors and markers, and relays on a rail | Not built | Owner |
| SYM-65 | **The Wago library:** terminals with their end plates, end stops, jumpers and markers | Not built | Owner |
| SYM-55 | **The Pilz library:** safety relays, with their channels, their reset and their feedback loop | Not built | Owner |
| SYM-56 | **The Puls library:** power supplies and DC UPS units, with their input and output figures | Not built | Owner |
| SYM-41 | **The Schneider library:** MCBs, MCCBs and motor breakers first, then contactors with their auxiliary contacts and coils, relays, buttons, lamps and emergency stops | Not built | Owner |
| SYM-42 | **Makers' libraries made by a tool, not by hand:** it reads a maker's own table or data sheets (SYM-36), names what is missing or can't be right, and writes the library with the source and its date. A sample of each is compared by hand with the data sheet before it goes out. A new version is made the same way | Not built | Review |
| SYM-43 | Makers' cables, cordsets and wire: cores with their colours and sizes, outside diameter, bending radius, the glands that fit, and the figures of WIR-109 | Not built | Owner |

**The code and the repository**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-25 | **A series of reviews of how the app is built,** before plugins stand on it (0.7): a fresh look at the whole by a software engineer who asks how it would be built today, then what differs, largest first. It covers (1) what is written by hand in many places, or done twice in different ways; (2) what stands in a circle: crates, modules, and calls that go round; (3) where a known design pattern makes the code simpler. Each finding says what it costs today, such as how many places one change touches; each is joined into one, and kept so by a check. A pattern is a means: one that adds code and saves nothing is left out, with the reason | Not started. The electrical code's circles (TOOL-51) and one's own fields (TOOL-66) are done before it | Owner |
| FIL-61 | A very large project opens with no pause: its lists come in piece by piece after the drawing shows | On the large made sample the window stands still for about 0.7 s as the lists fill (measured on a busy computer) | Building FIL-60 |
| TOOL-61 | `ecad-electrical` reads no file of the app and takes no more of `ecad-file` than it needs: the catalogs of words go to a small crate below both. Then the public functions that only tests name are looked at one by one | About 700 messages are used by both `ecad-electrical` and the app, so the words need a place below both; the hash of a definition goes with the format's records. About 120 such functions are left | Building TOOL-50 |
| TOOL-52 | **The file's repeated code written once,** before the format is fixed: the list of changes and the records are described in one place, and the rest is made from it | The list of changes is spelled out in full in several files, and the records repeat the model's types | Audit |
| TOOL-53 | **The electrical rules read through by an engineer:** each check, how wires, cables and potentials are worked out, and each figure in a rating, beside the standard or the practice it follows. What is wrong is mended, and what is a choice is said in the guide | Tests hold that the program does what was meant, not that the right thing was meant | Audit |
| TOOL-16 | Comments that say what the code does or why, in plain professional words: no filler, no history of who did what when. One pass over all of them, then a check that keeps it so | Not checked | Owner |
| TOOL-24 | An edit made while the reports are worked out off the window's thread costs no more than any other: today it first copies the project, 65 to 115 ms on the large project against 5 | Not built. The time in which it can happen is down from 430 to about 140 ms after an edit | Speed review; looked at in TOOL-25 |

**Single-line drawings**

Needed for the first public release, and before the file is fixed, as they store something new. Built once the symbol builder (SYM-68) is in.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-24 W | Single-line drawings: a page where a device stands as its single-line symbol, one device with two pictures, and one line stands for a cable. It holds no data of its own: its devices, cables and locations are those of the project, so a change in one place shows in both. Stores | Built ([how](user/single-line.md)): **Symbol**, **Supply**, **Feed**, **Busbar** and **Way** on a Single-line page, each device's ratings beside its symbol, **Other picture** both ways, and nothing on it is a wire. A transformer has a vector group and voltages above 1000 V, a current transformer and a meter a ratio, and the supply a fault level | Owner |

**Files and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-4 W | **A file from an older version is brought up to date** when it is opened, with a copy of it kept ([brief](briefs/README.md)) | Built, and tried with a made-up version: no released file is older yet. The file as it was is kept beside the new one ([guide](user/projects.md#a-project-from-an-older-version)) | Owner |
| FIL-3 W | An older file is called older, never damaged | Built: a file from before the first public release, a newer one and a damaged one each have a message of their own, with what to do ([guide](user/projects.md#a-project-that-does-not-open)) | Use |
| FIL-11 W | What happens to words in a file that only a newer app knows, decided: such a file opens safely, or says why not ([brief](briefs/README.md)) | Built: a file of a newer file version is refused, and says which ECADCraft saved it. A drawing shown without what is not understood could be wrong. A word not known in a file of the same version opens it read-only, and is named | Design |
| FIL-52 W | Sample files of each released version kept, opened and compared by every full test | Built, with its place still empty: the first is added when the first public release is tagged ([how](developer/testing.md#a-project-of-each-released-version)) | Design |
| FIL-53 | The way records are written settled for good, with its compression | `json/1`, and a compact form measured beside it | Design |
| FIL-54 W | What is read from a file is checked in the program people use, not only in tests, and a value that can't be read is a row in Checks | Built: the whole project is checked at each opening in every build, and a value that can't be used is a row ([what it means](user/checks/pages.md#stored-value-ecad-cannot-use)) | Design |
| FIL-55 | What a branch and a merge store: fixed on purpose, or marked as not fixed yet | Not decided | Design |
| FIL-63 | **How several people will work on one project at the same time, designed on paper** before the format is fixed, so that the file does not stand in its way: who changes what, what happens when two change one thing, and how the changes reach each other. Nothing is built for it here (FIL-64) | Each change is a step of its own with its author, and branches are merged. Two people at once was never designed | Owner |
| FIL-19 W | A written statement of what is fixed in the file format from this release on, with the words inside the file settled | Written: [what a project file holds, and what we keep](reference/what-the-file-keeps.md). An aim while it is a beta, a promise from 1.0.0. To read by the owner | Design |
| FIL-8 W | A project keeps the look it was made with when the built-in defaults change | Built: a drawing, its lists and its checks read the project's own copy of its libraries ([how](user/styles.md#standards-a-house-style)), and a guard keeps the code to it | Owner |
| FIL-47 | Saving tried by hand on a real network drive: the cable pulled out while drawing and put back, with `Not in the file yet` shown meanwhile and everything in the file after | Tested by program only, on a folder that goes and comes back, and on a Windows share (FIL-2); there is no network drive to try it on | Owner |

**Languages**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-16 | **French** checked on every screen by someone who speaks it, with no English left | A draft | Owner |
| UI-69 | **German,** in the same way | A draft | Owner |
| UI-70 | **The guides** in French and in German | English only | Owner |

## Release 0.7.0: plugins

The app opened to others: a design agreed with the owner first, then how one runs and is installed, then the plugins for one vendor.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-20 | After the first public release, plugins: others can add to the app without its code being changed. A design agreed with the owner comes before any building: what a plugin may reach (only the app's own commands, the folders a person approves, no network), what the person is shown when it is installed, forms and panels drawn by the app, one undo for each run, limits on memory and time | Not designed. The lessons of building one for SolidCraft are the start | Owner |
| TOOL-41 | Plugins: how one runs: only the app's own commands, the folders a person approves, no network, one undo for each run, limits on memory and time | Not built | Owner |
| TOOL-42 | Plugins: installing one, and what the person is shown and asked | Not built | Owner |
| TOOL-45 | Plugins: forms and panels of their own, drawn by the app | Not built | Owner |
| PLC-14 | **A plugin for TIA Portal:** tag tables exchanged in its own format | CSV only | Owner |
| PLC-51 | **A plugin for TwinCAT:** tag tables exchanged in its own format, and later the nodes and slots read from its hardware configuration | CSV only | Owner |
| SYM-62 | **Plugins for a manufacturer:** its online catalogue searched from ECADCraft and a part taken over, and its configurators opened. It needs the network, which plugins do not have as first planned: settled in their design | Makers' libraries are files; their data sheets are links | Owner |
| UI-25 | A ribbon tab of one's own, with the buttons a person picks; looked into with the plugins (TOOL-20), after the first public release | Not built | Owner |

## Release 0.8.0: other systems, and what was waiting

What is wanted and holds up nothing: it may be taken in any order. What outside people
ask for first goes on top.

**More makers**

Made in the same way as those of 0.6.0, by the same tool (SYM-42).

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-44 | **Siemens PLC cards:** each drawn and looked at sheet by sheet against the maker's own terminals, on the grid of PLC-43 | No card is checked against a manufacturer's | Owner |
| SYM-57 | **The Siemens library:** breakers, contactors, motor breakers, relays, buttons and power supplies | Not built | Owner |
| SYM-58 | **The ABB library:** breakers, contactors, motor breakers, relays, drives and safety relays | Not built | Owner |
| SYM-59 | **The Allen-Bradley library:** contactors, relays, buttons, drives and safety relays, with US figures and symbols as well (SYM-39) | Not built | Owner |
| PLC-52 | **Allen-Bradley PLC cards,** in the same way as the Siemens ones | Not built | Owner |
| PLC-57 | **OPC UA: signing in with a certificate,** for a PLC that takes neither no login nor a user name and password | No login, or a user name and password | Building SIM-14 |

**Other systems**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-15 | **The drawing compared with the PLC project:** what differs is listed, and each change is taken or left. Stores | Nothing of an imported table is kept, so nothing is compared | Design |
| FIL-45 | A review of import and export with other CAD systems: which formats, what each brings over and what is lost. First to try: an agent given a PDF of the old drawings draws them again in ECADCraft, so that no format need be read | A title block is read from a DXF, and lists from CSV or Excel; pages go out as PDF and DXF | Owner |
| REP-21 | Take on an old drawing from its PDF, with an agent proposing and you accepting | Not built | Owner |
| TER-43 | A terminal list brought in from CSV or Excel, as device, cable, wire and I/O lists are | Not built | Owner |
| REP-17 | An issued folder with the PDF, the DXF files and a zip of them | Not built | Design |
| REP-39 | A transmittal: a page that says what was sent, to whom, when and at which revision | Not built | Design |
| AGT-10 | **Ask first** as a third choice of what an agent may do: each change waits for your yes | Read only, or Change the drawing with every change undone in one click | Owner |
| SIM-29 | **The PLC link tried on real PLCs:** a lost link, a program that stops or is changed online, and a PLC on another computer | Built, and tested with a PLC in memory; tried by hand with a TwinCAT program on the same computer | Owner |

**Drawing and issue**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-16 | A drawn table that stays a table, from a button. Stores | Command only, drawn as plain lines | Owner |
| DRW-63 | **Flowcharts on a page:** the standard shapes (start and end, process, decision, data, predefined process, document, connector and the rest) in **Annotate**, with their text inside and arrows that stay joined when a shape is moved, to show how a process runs beside its circuit. They are notes: no tag, no wire, not in the parts list. Stores | Not built | Owner |
| REP-30 | A stamp, as a rubber stamp marks a print: **Released for manufacture**, **For review**, **Void** or your own words, with the name and date, on one page or on every page of an issue, chosen in Release ▸ Publish. Stores | Not built. The watermark says only that a page is not released | Owner |
| REP-27 | An easy way to email or share a project or its PDF; how is agreed first | Not built | Owner |
| UI-4 | **A second screen:** a whole workspace in a window of its own, not a list alone, such as the drawing on one screen and Devices or Terminals on the other. Reviewed with the owner before any design. To start the review from: two windows at most, a main one and a second. Only the main one has pages, so Draw, Simulation and Panel open there; the second has any workspace that manages data. **Go to**, and everything else that leads to a page, acts in the main one, wherever it was clicked. Panel beside Draw is left out at first. The main one is the master: closing it closes the program. The second may show small pictures of pages and symbols, to look at and not to draw on. It is opened from the View tab and looks like the main one, with Draw, Simulation and Panels greyed. Ctrl+Shift+number goes to a workspace in it (Ctrl+Shift+0 becomes Release, and the size of the interface is reset by another key). A setting says what it opens on: one of its workspaces, Devices unless changed, or the last one used. To try on UK, French and German keyboards | Not built | Owner |
| UI-37 | A **high contrast** theme | Light, dark and full dark (UI-1) | Owner |
| UI-71 | A **warm** theme with a cream page; the themes people commonly use elsewhere are looked at first, and the colours are our own | Light, dark and full dark (UI-1) | Owner |
| TOOL-49 | **ECADCraft to try in the browser,** on the website, before downloading: the demo project in memory, with nothing saved and no PLC or 3D link. A short trial build first, to answer three things before more is made: whether it builds, how large the download is, and whether the demo runs smoothly. The desktop program stays the product | Desktop only; the core crates that hold the drawing touch no files or network, while saving, history and printing do | Owner |
| TOOL-32 | macOS and a browser looked into: a written answer, with what each would cost to make and to keep, before anything is built. A page to try it in the browser is TOOL-49 | Desktop only, Windows and Linux; the website speaks of a sandbox | Owner |
| SIM-17 | **The machine itself, from a plant simulation,** as a plugin for a program that has physics, such as Gazebo or Unreal: it reads the motors and valves and gives the sensors back, so the circuit, the PLC and the machine run together. ECADCraft gets no physics of its own | The circuit and the PLC run; what the machine does is set by hand or by a test | Owner |
| TOOL-76 | **A plugin for circuit boards:** a board that is part of a cabinet, with its connectors as a device in the drawing, and its order at a maker such as PCBWay. First a look at what a board and a cabinet need to tell each other | Not built | Owner |
| DRW-64 | **Pneumatics and fluid power in the same project:** pages with the symbols of ISO 1219, from a library file, and lines that carry air or fluid and are never read as wires. A solenoid valve is one device on both pages, with one line in the parts list, and the valve and its coil can each have a designation of their own. Stores | Electrical pages only. A device already stands apart from its symbols | Owner |
| FIL-64 | **Several people on one project at the same time,** as FIL-63 designs it | One person writes at a time; others open it to read, or work on a branch and merge it | Owner |

## Release 0.8.1: proof for the finished machine

The figures an inspector asks for, and the sheet filled in at the test. It needs a wire to hold its figures (WIR-110), and nothing else before it.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-3 | **Earth loop:** the loop of each circuit worked out, and whether its breaker clears a fault in time | Not built | Design |
| CHK-51 | **Short circuit:** the largest and the smallest fault current at each point, against what each device can break | Not built | Design |
| CHK-52 | **Trip curves:** of breakers, motor breakers and fuses, from the part or typed, and drawn. Stores | Not built | Design |
| CHK-53 | **Selectivity:** whether the nearest breaker trips first, for each pair in a row | Not built | Design |
| CHK-4 | **Three-phase balance:** the load on each phase, and how far apart they are | Treated as one phase | Design |
| CHK-54 | **The current in the neutral and in the 0 V conductor,** against its size | Not worked out | Design |
| CHK-5 | **Loads worked out from the devices** that stand on a circuit, with nothing typed twice | Not built | Design |
| CHK-55 | **Electronic protection channels** counted as supplies of their own, each with its limit | Not built | Design |
| CHK-56 | **PoE and IO-Link** counted as supplies | Not built | Design |
| CHK-57 | **A guided question for a missing rating:** what is missing, where it stands on the nameplate or data sheet, and a place to type it | Not built | Design |
| SYM-18 | **What a wire or a cable carries, from first principles,** with the standard and the method named | The user's own tables | Owner |
| CHK-58 | **Volt drop from first principles,** reactance included | The user's own tables | Owner |
| CHK-59 | **Large and aluminium cables** in both | The user's own tables | Owner |
| TOOL-27 | A printed test sheet for the finished machine: each circuit with its cable, its breaker and the limit for each test, empty boxes for the readings, and a place to sign | Only the I/O test sheet | Audit |
| REP-20 | **As-built:** a set of drawings marked as built, with who changed what on site. Stores | Not built | Owner |
| REP-38 | **Redlines:** changes marked by hand on a print or a PDF, taken over one by one, with a log of them | Not built | Owner |

## Release 0.8.2: wires on the panel

Every wire takes its way through the trunking, so its length, the fill of each run and the workshop's cut list are known and not guessed.
It needs the panel symbols of 0.5.0, where each terminal has its place.

**In this order:** PAN-36, then PAN-4 and PAN-48 from its routes, then PAN-19 and PAN-50.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-36 | **Auto route** on the panel layout: each device's terminals have their place on the layout first, from its panel symbol (SYM-27), then every wire takes a route through the trunking, shown and changed by hand. Stores | Not built; a device is a box there, with no terminals | Owner |
| PAN-4 | Trunking fill, and the wires inside each run, from the routes of PAN-36 or PAN-19 and never estimated | Taken out: it was guessed from the devices beside a run, since ECAD does not route wires | Owner |
| PAN-48 | A cut list for the workshop: each wire with its length from its route, its size, colour, number, ferrule and strip length at both ends, sorted as a person wires, each ticked off once it is in, and as a file for a cutting machine. Stores | Wiring ▸ Wires has a length you type and the wire type's ferrule; no strip length, and nothing from a route | Audit |
| PAN-19 | **3D route**: wires routed in the 3D model, their routes and lengths brought back to ECAD. Stores | Not built | Owner |
| PAN-50 | **Wiring harness**, shared with the 3D program: ECAD says what connects to what (each wire's pins, connectors, colour, size and cable), the 3D program where it runs, with its branches; the lengths come back, and ECAD draws the harness with its wire list, connector tables and cut lengths. Design first, with the people of the 3D program. Stores | Not built; connectors with mating halves, cables and their lists are there, with a length you type | Owner |
| PAN-39 | Heat position by position along a terminal strip, to show a hot spot, from the figures of each terminal type. Stores | The project holds one heat loss for a whole strip. It needs, for each terminal type, the heat loss at its rated current and that current, and the current through every position, now known for fused ones only | Owner, from PAN-16 |

## When the format is fixed

The project file is fixed in the first public release, most likely 0.6: from then on a release opens every file written by that one or by any after it up to itself. Until
then it may change, and older files need not open. After it a row may only **add** to the file, and never changes what is there. These
will: DRW-16, REP-30 and PLC-15 in 0.8.0, CHK-52 and REP-20 in 0.8.1, PAN-36, PAN-48, PAN-19 and PAN-39
in 0.8.2. No room is kept for them beforehand (FIL-13 stays dropped). It is fixed when FIL-3, FIL-4, FIL-8, FIL-11, FIL-19 and FIL-52 to
FIL-55 are done; they are what is left of [the format release](archive/plans/release-0.2.8.md). A damaged file already opens read-only at
what is sound (FIL-12).

## Deferred

Agreed ideas for after 0.8.2. The owner places them; none is dropped.

**Agents**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| AGT-4 | A chat with an agent inside the app, with forms and choices drawn in it | Not built | Owner |

**Files and history**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-21 | **Checkpoints:** long histories open faster ([brief](briefs/README.md)) | On hold | Design |
| FIL-56 | **Save a Copy As:** a copy that is a project of its own | On hold | Design |
| FIL-57 | **A history that can be made smaller** | On hold | Design |
| FIL-17 | When merging, see the page as on each side and the checks it causes | Not built | Design |
| FIL-58 | Merge into any branch, not only main | Not built | Design |

**Panels and 3D**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-34 | Cabinets bolted together, in one 3D design: each keeps its own location and layout page, and the design is pulled and pushed as one | A design holds one cabinet | Owner |

**Symbols, and the window**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-22 | KiCad: a circuit board as a device | Not built | Design |
| SYM-51 | KiCad symbols brought in | Not built | Design |
| SYM-16 | Symbols that change with their pin count | Not built | Owner |
| SYM-52 | Symbols inside symbols | Not built | Owner |
| UI-15 | Every control named for a screen reader, checked by using one | Partly | Review |

Out of scope on purpose: hazardous areas, functional-safety calculations, and a 3D program of our own. 3D panel layout is done in
SolidCraft, through the panel exchange file. A simulation (0.4.0) shows how a circuit behaves; it is never a proof of functional safety,
and says so.

**Simulation**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SIM-18 | In Manage, steps of a test that run at the same time, and a loop that repeats some of its steps | Only a whole test repeats | Owner |

## Waiting for the owner

Nothing. Answered on 29 December 2026: the order of the releases, with fault protection before routing and plugins after it; the installer
goes out when the app feels right, not by a date (TOOL-7); the new repository comes before the website (TOOL-33); UI-41 and REP-33 go in
first; one's own keys and settings in a file are added (UI-68, SET-18).

## Dropped

Decided against, so nobody builds them again: the drawing's nodes and slots written out as TwinCAT's I/O (SIM-16: more trouble
than it is worth; reading one in is a plugin's job, PLC-51); terminal sides called inside and outside; a "generated on" date in the title
block; a printed book numbered from its first printed page (REP-41: a page prints its own number, or wire numbers and references
would lead to the wrong one); automatic wire numbers by default; Git merge drivers for project files; symbols matched to the reference pack's look; opening older
files before the first public release; a terminal strip bought ready made as one part (TER-40: a terminal is bought like any other part, by unit
and pack); a PLC channel that stores which device it is for (its wires say it); working on
one project together: each field stored as its own change (FIL-9: a merge already goes field by field) and joining two copies of a
project (FIL-16). Branches and their merge stay.

Dropped in the review of 25 December 2026: end plates and brackets on a node as something special (PLC-30: they are accessories, which a node and a
slot take already); a supply's boost time (PAN-15) and cable tray fill (PAN-17); publishing only the changed pages (REP-7), a revision for
each page (REP-15) and more units for a part (REP-22); filters in History (FIL-18); ready-made window layouts (UI-5); a timed comparison with another CAD (TOOL-10); DWG (FIL-20: DXF only); a check on nets saved with two numbers (CHK-13: a join keeps
one and says so); several release lines (FIL-22); references into another book (REP-19); texts in several languages (SET-9); finding a symbol by a
sketch (SYM-21); a report of continuation arrows (WIR-16); a change-over contact drawn in two places (DEV-63); the Share button (UI-17). Power by enclosure, and buttons for what feeds a
source and what it feeds (PAN-14: the list's tree and Properties show those), wait for users to ask. VLANs and
zones, rails and trunking at an angle, extend, offset and break, a separate wire style, and an agent's work on a branch of
its own went from the rows that held them.

Dropped on 27 December 2026: a live link with SolidCraft (PAN-18: files both ways are enough), and room kept in the records for what later
releases store (FIL-13: the file changes freely until 0.6.0), and snapshots kept apart from the program's own types (FIL-6: two copies of every
type to keep in step; looked at again only if old files need it once they have to open).

Reopened on 28 December 2026, once 0.3.0 was in use: one more unit for a part, the pack (it was REP-22, now DEV-92). The rest of the lists
above stands. Decided the same day: no row that only warns of a symbol lying on a wire, as DRW-41 mends it.

## Joined

Items now built as part of another, so their numbers are not used again.

| Item | Now in |
| --- | --- |
| PLC-2 | PLC-1 |
| PLC-29 | PLC-1 |
| DRW-15 | DRW-7 |
| DRW-32 | DRW-14 |
| DRW-10 | DRW-5 |
| DRW-29 | DRW-6 |
| DRW-30 | DRW-21 |
| DRW-25 | DRW-8 |
| SYM-25 | SYM-3 |
| PAN-22 | PAN-6 |
| PAN-20 | PAN-13 |
| PAN-23 | PAN-16 |
| REP-11 | REP-10 |
| REP-14 | REP-10 |
| REP-16 | REP-10 |
| REP-5 | REP-4 |
| UI-8 | UI-10 |
| UI-9 | UI-7 |
| SET-5 | SET-4 |
| SET-10 | SET-4 |
| SET-8 | FIL-36 |
| AGT-5 | AGT-1 |
| AGT-6 | AGT-1 |
| TOOL-9 | TOOL-5 |
| TOOL-11 | TOOL-5 |
| TOOL-12 | TOOL-5 |
| FIL-32 | FIL-5 |
| SYM-6 | SYM-4 |
| PAN-9 | PAN-33 |
| FIL-23 | FIL-39 |
| FIL-24 | FIL-40 |
| UI-18 | TOOL-8 |

## Built

Everything below is done and in `dev`. The rows stay, so that a number found in a commit, a lane's log or a pull request can be looked up.

### Release 0.2.7: full parity

A person through the UI and an agent through MCP can each recreate the reference drawing pack faithfully. Its features are built;
the rest made its drawings trustworthy. Brief: [release-0.2.7.md](archive/plans/release-0.2.7.md).

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-1 ✓ | The full test suite green, the memory the tests use explained, and the reference pack redrawn and compared as circuits ([brief](archive/plans/release-0.2.7.md#before-the-tag)) | Built: the full suite passes on Linux and Windows. The tests kept their windows; they free them, and the largest test program went from 6.1 GB to 0.6. The pack is redrawn by script with no wiring fault; six labels on the BOM differ | Review |

### Release 0.2.8: saving and the file

Work saves itself, and the records settle so the lanes that follow can store what they need. Brief:
[release-0.2.8.md](archive/plans/release-0.2.8.md).

**Files, history and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-26 ✓ | On Windows, saving while another program has the file open does not freeze, and a project opened while another session saves it is not called damaged | Built. The hour on GitHub was the test waiting for itself. The storage engine's own locks have no time limit: a program halted at the instant it holds one would hold up a save until it ends | Review |
| FIL-1 ✓ | No Save button: work goes into the file as you draw, with a way back to where the session started | Built | Owner |
| FIL-2 ✓ | Saving tested on OneDrive and on a network drive, and what works said plainly | Built and tested on the PC, 24 December: a Windows share that goes and comes back, somebody else in the file meanwhile, and an OneDrive folder, nothing lost. Not tried: two computers on a real server, a server that hangs, and whether OneDrive had uploaded the file | Review |
| FIL-7 ✓ | A loaded project is checked in the released app too: the drawing as it opens, the history just after | Built | Design |
| FIL-10 ✓ | Locations inside locations (site, room, cabinet) and functions as trees, with move and merge ([brief](archive/README.md#designs)) | Built | Owner |
| FIL-25 ✓ | Locations and functions lose their unused tag and keep a description per language; with FIL-10 | Built: the tag is gone; each description is kept under its language, typed in Properties, the table or by command, and the drawings show the drawing language's, else the first there is. Two branches that add one code merge into one entry | Review |
| FIL-29 ✓ | A page can be drawn on straight after a branch is made or shown | Built | Found by the saving lane |
| FIL-30 ✓ | The opt-in picture tests look for the sheet's colours of today | Built: they take each colour from the sheet shown, and the drawing's ink from the canvas | Found by the saving lane |
| FIL-12 ✓ | A damaged file opens read-only at what is still sound | Built | Owner |
| FIL-14 ✓ | Each cable slash remembers which cores it shows | Built | Design |
| FIL-15 ✓ | A printed language held by the project, apart from the app's language | Built | Owner |
| FIL-28 ✓ | Images in a project (a logo, now and then a device photo, a nameplate or a switch setting) kept as items of their own in the file, named by a link in the history: each stored once, made smaller when added unless **Keep original** is ticked, read only when its page is shown, listed with size and use, and a **Clean up** for what no page, undo or issue needs; attachments must fit later | Built: images are kept, made smaller, listed in Library ▸ Images, checked and cleaned up; placed on a page by hand or by command, moved, sized and turned there, and drawn in the window, in pictures and in the PDF, each held once; a device's own images are in its panel. With DRW-26 for logos | Owner |
| FIL-31 ✓ | No code kept for old files before 0.5.0: a file of another version is refused with one plain sentence, and the read-only opening of older files, the notes on old formats and the pinned hashes of record versions 2 to 12 go | Built | Owner |
| FIL-35 ✓ | A command costs its edit and nothing you can notice more on a large project, by hand or by an agent, and the window never stands still for it | Built: a command is the edit and its record; Checks follow for what changed; the reports are a step of their own. On the large bench project (500 pages, 25,000 wires): an agent's whole call takes 10 to 12 ms for a wire (was 6.7 s), about 10 ms for a moved device, 0.1 ms for a refusal and 9 ms for the first command of a session (was 6 s); the longest frame of a wire drawn by hand is 14 ms (was 1.5 s), and of an agent's wire 15 ms. What is left of it is the page drawn again. Renumbering every device of the project takes 0.25 s, since it changes them all | Owner |
| FIL-33 ✓ | A drawing from 3D is in the file at once, as an added image is, so a crash in the 2 seconds before the write cannot lose it | Built | Found by the devices lane |
| FIL-34 ✓ | What ECAD says is done is never lost, and no command waits for the file | Built. Adding a picture or a drawing from 3D still waits for the file, because the journal holds no bytes. What a person draws is handed to the system at once, also while the disk is still busy with the change before. To be tried on Windows: a drive that goes away while drawing, and a crash on a busy disk | PC |
| FIL-37 ✓ | A file whose damage stops it being written opens read-only and says so; Save As makes a sound copy | Built: a save is tried in memory at every open (3 ms on the large project), and a lost picture is named. A page that is damaged later makes the project read-only when it is met | Found by the saving lane |
| FIL-38 ✓ | Opening, merging, restoring and changing branch are as quick as in 0.2.7 | Built: a loaded project is still checked every time it is opened, now beside the building of its nets, and both use every core; the nets are compared with a full build only when a step read back, merged or restored can change one. Opening after a crash still costs that one comparison when a wire was among the steps read back: it catches a wrong net. ECAD no longer waits for the list of installed fonts when it draws its first page. Left: merging one location into another still takes about a fifth longer; where that goes is to be measured once the kept reports are rebuilt | PC |

**Checks**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-2 ✓ | A stored value the app cannot read is shown as a check, not quietly replaced | Built | Design |
| CHK-6 ✓ | + and − recorded on connection points, so a reversed supply is caught | Built | Owner |

**Panel, power and 3D**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-1 ✓ | The 3D link names a device that was moved, resized or given another part | Built: **Update from 3D** (PAN-31) lists each before anything changes, and Checks names what is not as in 3D | Use |
| FIL-46 ✓ | **Save As** works beside the drawing: the window goes on, the bottom bar says it is copying, and the new file is confirmed to the disk once, when it is complete | The copy is made on the window's own thread and waits for the disk many times: the window stood still 3 s for a 130 MB project and 45 s for a damaged one of 2 MB on a busy disk | Hand trial of 0.2.8 |

### Release 0.2.9: devices, terminals and wires

The lists you work in all day do the whole job: nothing in them is greyed or shows a dash.

**Devices, parts and the BOM**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DEV-1 ✓ | Leave a device, part, accessory or cable out of the BOM | Built | Owner |
| DEV-2 ✓ | A quantity on the main part, set in the Properties panel | Built | Owner |
| DEV-3 ✓ | Choose each part line's type, beyond main and accessory | Built | Owner |
| DEV-4 ✓ | Add accessories and other part lines to a device in its panel | Built | Owner |
| DEV-5 ✓ | Supplier, description and pack typed on enclosures, rails and trunking | Built | Use |
| DEV-6 ✓ | The parts work reviewed end to end, from typing a part to its BOM line | Built | Owner |
| DEV-8 ✓ | Place a contact that is not drawn yet from the device's contact list | Built | Design |
| DEV-7 ✓ | Place a device, or its next symbol, from the Devices list by click or drag | Built | Owner |
| DEV-9 ✓ | Contact table: used contacts only or all, with change-over contacts listed | Built | Design |
| DEV-10 ✓ | Import a device list or I/O list from CSV or Excel and draw from it | Built | Owner |
| DEV-11 ✓ | Add, duplicate and delete rows from the ribbon in every list, and go to a row's page or its place on the panel | Built | Design |
| DEV-12 ✓ | Your own fields on a device, shown and typed in its panel | Built: five, named in Settings (SET-11) | Design |
| DEV-13 ✓ | Linked devices seen, edited and used | Built: Linked devices in the Device panel, on both devices, clickable; no rule reads a link | Design |
| DEV-15 ✓ | Set the contacts while placing a device | Built | Use |
| DEV-14 ✓ | A breaker's own rated current in the Devices list | Built | Design |
| DEV-16 ✓ | Merge two connectors that each hold one half | Built | Owner |
| DEV-17 ✓ | Printed names accepted everywhere, a connector on its device and a pin included | Built | Use |
| DEV-18 ✓ | Sub-parts follow their device's function as well as its location, and can nest | Built | Use |
| DEV-19 ✓ | A connector's own location, and its plug direction taken from the drawing | Built: each half has its own location, else the connector's; which half a wire is on is where its pin is drawn, and nothing else states it | Use |
| DEV-20 ✓ | A part's fields have the same names in commands and in the file as on the screen: manufacturer, manufacturer part no, supplier, supplier part no, qty, unit, pack size | Built | Use |
| DEV-21 ✓ | Jump from a hand switch's contact block to its lead, and "also drawn on" for a second main symbol | Built | Use |
| DEV-22 ✓ | Turn or swap a wire connector while placing it | Built | Use |
| DEV-23 ✓ | A tag on a loose BOM item (rail, trunking, cable tray, end brackets) | Built | Use |
| DEV-24 ✓ | A part line's kit and what it serves (its `for` list), and a length turned back into pieces, set in the device's panel | Built | Use |
| DEV-25 ✓ | Qty counts its unit, Pack size says how a part is sold (several sizes, reels too), and the BOM says what to order: whole packs of the one size you pick or the part comes in, worked out again when the count changes, or an Order qty you type | Built | Review |
| DEV-26 ✓ | Each connector half has a full part: supplier, quantity and pack included | Built | Review |
| DEV-27 ✓ | The Devices list has a Rating column and a Current drawn column, and motors, lamps, coils and sensors show their current | Built | Review |
| DEV-28 ✓ | A loose BOM item has one description, and its function can be set | Built | Review |
| DEV-29 ✓ | Sensors for pressure, flow, level, light and gas, with 4-20 mA, 0-10 V, RTD, IO-Link and safety outputs and a measuring range | Built: typed values on the device, in a PLC channel's own words; ten plain symbols | Review |
| DEV-30 ✓ | Every stored device and cable value is a typed field, and Type text is renamed or gone | Built: Type text is gone from devices and cables, and a key nothing reads is refused | Review |
| DEV-31 ✓ | Your own fields on cables, enclosures, loose items and pages, and as report columns; with DEV-12 | Built: in the lists, the BOM, the cable list and their CSV, each off until ticked, and on a title block for a page. There is no list of pages with columns to put them in | Review |
| DEV-32 ✓ | A command takes a cable or a wire by its printed tag or number, as it takes a device or a pin | Built | Use |
| DEV-33 ✓ | The Symbol card's header names what is selected | Built | Use |
| DEV-34 ✓ | A single connector pin placed with a rotation (Symbol, or `place`) lies along its wire | Built | Use |
| DEV-35 ✓ | What the connector tool says at the cursor (the wires it cuts) can be read while a line is drawn | Built | Use |
| DEV-36 ✓ | Delete or duplicate several picked rows in one undo step | Built | Use |
| DEV-37 ✓ | Show plan opens Terminals at its strip the first time too | Built | Use |
| DEV-38 ✓ | The BOM has a **Consumables** group for what is cut or used up: DIN rail, trunking, busbar, and any item put there by hand (ferrules, labels, cable ties). A part cut from stock can have a stock length, and the BOM then buys whole pieces with the cut length beside them. Wires and cables stay in the group of WIR-30 | Built | Owner |
| DEV-39 ✓ | A sub-part shows its full name (`-B01 X01`) in Draw's Devices panel | Built | Use |
| DEV-40 ✓ | A strip's undrawn terminals and a PLC slot's undrawn channels are placed from the Devices list, as a contact is | Built | Use |
| DEV-41 ✓ | Main contacts drawn one or two at a time (a two-pole contactor, the fourth pole of a four-pole one) | Built | Use |
| DEV-42 ✓ | While a symbol is placed, the Device panel shows the right function and location: the device's own when it joins one, the page's for a new one; and its header names that device | Built | Use |
| DEV-43 ✓ | A part brings its contacts to the device, and the panel says the list is the part's; it stores | Built | Use |
| DEV-44 ✓ | A sub-part on no page is listed under **Not on a page yet**, and placed from there (the copy **Duplicate** makes of a sensor's plug) | Built | Use |
| DEV-45 ✓ | With PLC cards named by their slot, the Devices lists name a card as the drawing does (`-N01 Slot03`) | Built | Use |
| DEV-46 ✓ | A motor's power, voltage, power factor, efficiency and current: what is missing is worked out from what is typed, whichever way round, marked as worked out, in Power and the Devices list alike; what is typed wins | Built | Owner |
| DEV-47 ✓ | A part on a connector half that is not drawn, while the other half is, is on the BOM | Built | Review |
| DEV-48 ✓ | The parts of a device with no tag (a sub-part taken off its device) are on the BOM, under no tag | Built | Review |
| DEV-49 ✓ | A sub-part drawn where its device is not shows its device's new location at once | Built | Review |
| DEV-50 ✓ | Checks names a connector bought as one part whose halves also have parts; the BOM lists them all | Built | Review |
| DEV-51 ✓ | An accessory just added has no description until one is typed | Built | Review |
| DEV-52 ✓ | A strip's part uses the Qty and Pack size typed for it, and its jumper bars of one part number from two suppliers show both | Built | Review |
| DEV-60 ✓ | The tick **Consumable** on a strip's accessories, an enclosure's part and a gland type's part, as other parts have it | Built | Review |
| DEV-61 ✓ | Paste onto another page than the one copied from: a symbol, a wire, a text or an image | Built | Found by the devices lane |
| DEV-62 ✓ | Make an accessory the main part, and the main part an accessory, in one step | Built | Found by the devices lane |
| DEV-64 ✓ | The reference to a connector's other half stands clear of the half's pin numbers | Built: beside the half where its pins are below, and none on two halves drawn together | Found by the format lane |
| DEV-66 ✓ | Which half of its connector an accessory is for is picked in the panel | Built | Found by the devices lane |
| DEV-67 ✓ | A Qty a strip's part takes from the project shows greyed in its empty field, as its other fields do | Built | Found by the devices lane |
| DEV-68 ✓ | Two terminal strips merge into one, with the terminals, jumper bars and parts of both | Built: numbers in common are numbered on, and the answer names a part not kept | Found by the devices lane |
| DEV-69 ✓ | A device merged into a terminal strip keeps its part as an accessory | Replaced by DEV-72: the two do not merge | Found by the devices lane |
| DEV-70 ✓ | The tests of refusal words say what `ecaddelete` and `bomitem` answer now | Built | Found by the devices lane |
| DEV-71 ✓ | Contacts that come from several parts read added up: `3P+2NO+1NC`, not `3P+1NO+1NO+1NC` | Built | Use |
| DEV-72 ✓ | A device merged into a strip does not turn its own points (A1, A2) into terminals the BOM then buys | Built: a strip and a device that is none do not merge, and the refusal says what to do | Found by the devices lane |
| DEV-65 ✓ | Merging two devices keeps the parts of the one merged away, or says they go | Built: a part both have is bought once, and a second main part becomes an accessory | Found by the format lane |
| DEV-73 ✓ | Every part has two web addresses, **Datasheet** (the manufacturer's page) and **Link** (the company's own place), each with a button that opens it in the browser: on devices, accessories, enclosures and cables, and on the wire, cable and terminal types. Only the address is kept, never the document; web addresses only, opened by a person's click and never by an agent | Built | Owner |
| DEV-74 ✓ | A device offers only the rating fields it takes: the list and the command go by one table | Built | A panel drawn on the PC |
| DEV-75 ✓ | A motor circuit breaker takes its trip class, rated voltage, rated current and poles, and a power supply its input frequency, as other devices take theirs | Built: in Properties, by command and in the rating text | Found building DEV-74 |
| DEV-76 ✓ | The tests of the refusal words know the Datasheet and Link fields: `the_output_commands_keep_their_rule_words` and `the_cable_manager_commands_refuse_input_uniformly` list them for `bom` and `cablenew` | Built | Found building REP-13 |
| DEV-77 ✓ | The label files' **Qty** column, the `labels` command and the guide use the name docs/reference/fields.md gives it | Built | Found building REP-8 |
| DEV-78 ✓ | The test that places every starter symbol passes with a PLC slot's terminal among them: `a_bridge_to_an_unknown_key_is_refused` | Built: a slot's terminal placed with no slot named starts a new slot, so the test names none | Found building REP-6 |
| DEV-79 ✓ | The test that gives every project setting a value gives the logo one: `the_project_its_settings_and_its_standard` | Mended: the test gives a logo, and two different ones are asked about | Found building PAN-21 |
| DEV-81 ✓ | The agent test of a supply and a rated voltage always finds its Checks row | Mended: the test wired the motor's first point, which is its earth in one run of four, and an earth has no supply. The list was right; a test puts it in between any two edits and finds every row | Found building AGT-2 |
| DEV-83 ✓ | The inspector's test of every change knows the output sets: `every_op_kind_renders_raw_and_readable` | Mended: the output set and report changes each have a case, and the test looks at what Readable says of them and that Raw is the same record. The views were right | Found building DRW-22 |
| DEV-84 ✓ | The inspector's test of a dropped file waits while its Verify is `running` | `a_dropped_file_replaces_the_open_one_and_its_verify_is_the_new_files` fails: it waits for the word `current_drawn`, which a rename put there | Found building REP-10 |
| DEV-85 ✓ | The test of Quick start's merge step waits for the save, not for the clock: `quick_start_5j_merge_cancel_merge_and_update_by_clicks` | Mended: the test holds the write of the file back until Merge, and a second test covers a branch that is in the file already. The app was right: it says a branch was saved only when it had to save it; the guide says so now | Found in wave 5 |
| DEV-86 ✓ | A page of the device list shows its Size and Mounting columns | Built: off until they are ticked, on the page and in its CSV and Excel files | Found building PAN-3 |

**Terminals**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TER-1 ✓ | Edit a strip in its table: new strip, insert, delete, move up and down, renumber | Built | Owner |
| TER-2 ✓ | Reorder a strip by dragging, and swap a terminal's top and bottom | Built | Owner |
| TER-3 ✓ | Type or paste terminals from a spreadsheet | Built | Design |
| TER-4 ✓ | Add jumpers and accessories from the table | Built | Owner |
| TER-5 ✓ | Turn a terminal into a level of its neighbour and back, and a fuse terminal back into a device | Built | Design |
| TER-6 ✓ | End stops, end plates and dividers placed by rule, with a check for a strip that has none | Built | Owner |
| TER-7 ✓ | Test plugs, shield clamps and other rail parts on a strip | Built | Design |
| TER-8 ✓ | A part typed for one terminal, and the project's usual strip parts set in the app | Built | Design |
| TER-9 ✓ | "Join it" on an open terminal in the table | Built | Design |
| TER-10 ✓ | Choose where a long terminal plan starts a new sheet | Built | Use |
| TER-11 ✓ | Hide a jumper lane by right-click | Built | Use |
| TER-12 ✓ | Wires on each side of every level, and on a third clamp | Built | Use |
| TER-13 ✓ | A terminal plan printed as a table as well as a drawn strip | Built | Owner |
| TER-18 ✓ | The Reports window's Accessory menu in French and German: the command it runs is translated, so nothing is placed | Built | Use |
| TER-19 ✓ | A jumper bar that joins two potentials (L1 to L3, say) stands out in Checks | Built | Use |
| TER-20 ✓ | Terminals placed on wires that run across the page are turned with the wire, and their numbers print clear of it | Built | Use |
| TER-16 ✓ | A strip's tag printed clear of the wires, left of its first terminal | Built | Use |
| TER-17 ✓ | A part line that is for some terminals follows them when one is renumbered by typing its number | Built | Use |
| TER-21 ✓ | Each terminal is kept as an item of its strip, in order, with its type, fuse, marker and labels, and so is each end stop, end plate, partition and strip label; before TER-2, TER-3, TER-5, TER-8 and TER-14 | Built | Review |
| TER-41 ✓ | A terminal not drawn yet has any number or name (`N`, `PE1`, 20 after a gap), typed or pasted | Built | Use |
| TER-44 ✓ | The strip tests know a jumper bar's dot is one filled line: `bar_clamps_on_the_demo`, `bridge_clamps_on_the_demo` and `strip_page_on_the_demo` find it by its shape and its size, so a dot that is missing, too small or elsewhere fails them | Built | Found by the words lane |
| TER-22 ✓ | The stored and command names say jumper bar and bridge as the screens do: the command `jumperbar`, the strip part `jumper_bar`, the check `strip-not-joined`, `stripplan`'s `bridge` | Built | Review |
| TER-23 ✓ | A strip's parts typed under a heading per item, with supplier, pack and description; terminal type and part number as two columns in the plan | Built | Review |
| TER-37 ✓ | A table plan of one strip is titled by its strip in the Book and the title block, as the drawn strip's sheets are | Built | Use |
| TER-38 ✓ | The release's terminal plan CSV has a cable and core for each clamp, and an accessory's part number in a column of its own | Built | Use |
| TER-36 ✓ | On the printed terminal plan table a cable core with no wire number leaves the number empty, as the graphic plan does | Built | Use |
| TER-35 ✓ | On the printed terminal plan a cable's bracket is drawn on both sides of the strip | Built | Use |
| TER-32 ✓ | A bridge drawn on a page between two clamp 2 points of fuse or disconnect terminals runs below them | Built | Use |
| TER-33 ✓ | A jumper bar on whole multi-level terminals placed on wires that run across the page is drawn from one terminal to the next | Built | Use |
| TER-34 ✓ | A jumper bar typed on another level (`1.2-3.2` over `1-3`) moves to it | Built | Use |
| TER-28 ✓ | A wire bridge on a fuse terminal shows its clamp on the strip page, and a bar typed back to clamp 1 moves there | Built | Use |
| TER-29 ✓ | A whole multi-level terminal (level All) placed on wires that run down the page is turned with them | Built | Use |
| TER-31 ✓ | A PE terminal whose number is hidden shows one earth mark | Built | Use |
| TER-30 ✓ | The number of a terminal drawn one level at a time is clear of its circle, and a jumper bar is clear of a PE terminal's earth mark | Built | Use |
| TER-24 ✓ | The small arrow after "jumper bars" and "bridges" on a strip page prints as an arrow | Built | Use |
| TER-39 ✓ | A one-strip page's title follows its strip when the strip's tag changes | Built | Use |

**Wires and cables**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| WIR-1 ✓ | A ferrule on each wire end, and wire length, in the Wires table | Built. Length is typed in the table. A wire type names its ferrule, once; the table and the wire's Properties show it, and the BOM buys two for each wire of the type, with the Consumables | Design |
| WIR-2 ✓ | A cable referenced across more than two pages, or twice on one page | Built | Use |
| WIR-3 ✓ | Renumber wires from the Wires table | Built | Design |
| WIR-4 ✓ | Other wire-numbering styles: point to point, or the customer's own | Built | Owner |
| WIR-5 ✓ | Choose what a wire label and a cable tag show | Built | Use |
| WIR-6 ✓ | Import a cable or wire list | Built | Design |
| WIR-7 ✓ | Add to cable lets you choose the cable | Built | Design |
| WIR-8 ✓ | A warning when a moved wire leaves its cable | Built | Design |
| WIR-9 ✓ | Cable screens: a shield per pair or group, which end is earthed, a drain tick, one mark round several cores | Built. Which cores share a shield, where each shield is earthed, the drain tick, and one screen round a group or the whole cable | Owner |
| WIR-10 ✓ | Cable text and stubs: move the length text, a stub for each core, one label per route, a cable mark button | Built. A stub is drawn for each core a cable takes to another page | Use |
| WIR-11 ✓ | Potentials table: line pattern, the load against its supply, and the name at open ends | Built. Line pattern read from the wire type, the load of each source from Power, and Name at open ends on the page | Design |
| WIR-12 ✓ | Continuation arrows take the new name when a potential is renamed | Built | Use |
| WIR-13 ✓ | A connection point's side (supply or output) kept in a symbol of your own, so every copy starts with it | Built. Set in the symbol builder and kept when a symbol is made from a device; an updated symbol moves the side of its copies unless one was set on the device | Design |
| WIR-15 ✓ | Volt drop added up from the incoming supply to each load, starting again at a power supply or transformer | Built: **From the supply** in the Rating section, `at least` with what is missing. Above the first breaker Power gives no current: WIR-68 | Use |
| WIR-18 ✓ | Joining two numbered wires keeps the same number every time, and says which | Built | Use |
| WIR-19 ✓ | A wire's number shown at more than one place on a page, and a plain answer when it can't print where asked | Built | Use |
| WIR-20 ✓ | A cable screen drawn as a tee listed with its own two ends in the wire list | Built | Use |
| WIR-21 ✓ | A net split into two equal halves gives the same half its old number every time | Built | Use |
| WIR-22 ✓ | Merging two potentials takes everything with it: a wire type into a potential that has none, and lines with a free end | Built | Use |
| WIR-23 ✓ | The Cables table keeps the same cable picked when a rename or a deletion moves the rows | Built | Use |
| WIR-24 ✓ | Add to cable takes the core picked, not only the cable | Built | Use |
| WIR-25 ✓ | A cable's drain core listed as its drain in the core table and the cable list | Built | Use |
| WIR-26 ✓ | A cable slashed only on the line between an arrow and a T gives its core both ends | Built | Use |
| WIR-27 ✓ | Renaming a potential renames the wire numbers made from its name: `24V-07` becomes `24VDC-07`; a typed number stays | Built | Review |
| WIR-28 ✓ | Wire type said everywhere: on the screens, in lists, checks and CSV, in the commands and in the file. How its line and label look stays part of it | Built | Review |
| WIR-29 ✓ | A cable has one type, picked or made from what you type: a name the Cables table does not know offers to make the type | Built | Review |
| WIR-30 ✓ | Wires and cables on the BOM as a group of their own: premade cables, all or none, and wire in metres when you turn it on, by typed length with the allowance for the rest; replaces WIR-17 | Built. An order length apart from the run length is the row's Order qty (DEV-25). | Review |
| WIR-31 ✓ | A cable's supplier and pack typed in the app; its **Designation** field goes, as it is another name for its tag | Built | Owner |
| WIR-32 ✓ | Rated voltage, sheath and approval on a cable type, checked against the supply | Built. A warning when the supply is above a cable type's rated voltage, traced back through breakers and contacts | Review |
| WIR-33 ✓ | Rating inputs kept apart for wires and cables, and "protected by" able to name any fused terminal; after TER-21 | Built | Review |
| WIR-34 ✓ | A merge says when two people changed a wire's length or protection | Built. Both values are shown, in the conflict and in the list of changes | Review |
| WIR-35 ✓ | A potential's kind is asked for when it is made, and its supply has one name; with WIR-11 | Built. Add potential asks for the kind, a blank one says line (not set), and the supply is Supply everywhere in the table | Review |
| WIR-36 ✓ | Take one wire off its cable, from the wire's wheel and by command | Built | Use |
| WIR-37 ✓ | Moving the end of a core's line keeps its wire along that line when a drain lands on it | Built | Use |
| WIR-38 ✓ | Hover cards, refusals and command answers never show part of an internal id for a wire, line or cable with no number | Built | Use |
| WIR-41 ✓ | A gland is a type with fields, as a cable type has its Outer diameter and a breaker its current: **Gland size** (`M20`, `PG16`), **Cable diameter** from and to, two ticks, **For shielded cable** and **For armoured cable**, and the part fields. A cable type says the same of the cable: its Shield, and a new **Armoured** tick. The standard sizes come with the app, M12 to M63 and PG7 to PG48, each with the diameters every maker compared takes. Each cable end picks one or has it chosen for the cable's Outer diameter, by diameter, shield and armour. Checks warns when a gland does not suit its cable, and changing a cable or its type says so at once: a cable changed to a shielded one with its standard gland left on is the usual mistake, found only when building. A cable end can be marked **Shield connected inside**, and a standard gland is then right for a shielded cable. Glands with a part are on the BOM. Replaces the typed list of WIR-14, and covers WIR-39 and WIR-40 | Built | Owner |
| WIR-42 ✓ | A wire carries the current of the loads past it, not its whole net's: a feed looped from terminal to terminal | Built | Use |
| WIR-46 ✓ | The load against the breaker says when it is only the loads whose current is known: the **Load** row, and the check of the load against the device's rating | Built | Use |
| WIR-45 ✓ | A cable's current rating counts its loaded conductors (two or three) from what its loads are connected to, as its volt drop does | Built | Use |
| WIR-43 ✓ | A cable's volt drop assumes nothing either: no 400 V three-phase for a single line with no neutral core, no current that leaves out loads with none given | Built | Use |
| WIR-47 ✓ | A cable's voltage and system typed in its Rating section | Built | Use |
| WIR-48 ✓ | The volt drop of a cable with three lines and a neutral that feeds single-phase loads, by its worst line | Built | Use |
| WIR-49 ✓ | The larger size offered for a volt drop stays within what is worked out | Built | Use |
| WIR-50 ✓ | A net on a second way to a load, through other contacts, carries that load's current | Built | Use |
| WIR-51 ✓ | A fuse terminal counts a load fed through another fuse or disconnect terminal of its own strip | Built | Use |
| WIR-52 ✓ | Contacts in parallel with a net's own wire carry a share of what that wire carries | Built: the share depends on the resistances, which are not known, so **In parallel** says the most it can be (`up to 5 A`) beside the load | Use |
| WIR-53 ✓ | A wire between fuses or supplies that feed each other in a loop says that a draw is left out | Built | Use |
| WIR-54 ✓ | A load fed through two poles of one breaker in series counts in the wire between the poles and in all that feeds the breaker | Built | Use |
| WIR-57 ✓ | A ring closed through arrows of one name counts as a ring | Built | Use |
| WIR-56 ✓ | A load fed by two fuses in parallel counts once in what feeds both | Built | Use |
| WIR-55 ✓ | A split-phase cable that feeds loads to the neutral and loads between its two lines has a volt drop, line by line, as a three-phase cable has | Built | Use |
| WIR-58 ✓ | A lead to one pole of a breaker reads what that pole feeds, also when another pole of it is fed from the same net | Built | Use |
| WIR-59 ✓ | The flag of a cable that goes on to another page is sized for the text in it, whatever height References are set to | Built | Review |
| WIR-60 ✓ | Power names the loads that no source reaches | Built | Use |
| WIR-61 ✓ | A wire that feeds a fuse with a contact round it reads only what can come through it | Built | Use |
| WIR-62 ✓ | A load past a change-over contact's second way out, a sensor's output or a PLC output counts in what feeds it | Built, for a PNP sensor and a slot's digital outputs, a relay's by the common its slot's terminals name. An analogue output, and a slot with two supply points of different names, still say `at least` | Use |
| WIR-63 ✓ | A built-in gland type has a size only (`M20`, `PG16`), as that is the standard; its cable diameters come from the manufacturer's part or are typed, and without them the fit is not checked | Built | Owner |
| WIR-64 ✓ | A **Description** on each potential, in its table (`55-0-55, centre tapped`) | Built | Owner |
| WIR-65 ✓ | **Custom** on the lists that pick a cable type, a wire type or a gland type: its own values are typed there, and **Save as type** keeps it for the next one; what is left blank gives no result, never a refusal or a warning | Built | Owner |
| WIR-66 ✓ | The next core a wire takes is never one marked **Spare** | Built | Use |
| WIR-67 ✓ | A continued cable's type, under its tag, keeps clear of the number of its top core | Built | Review |
| WIR-68 ✓ | The wires above the first breaker have their current and their phases from the loads below them | Built. A panel wire that feeds single- and three-phase loads has its phases when the wires of the other lines run beside it, from device to device | Use |
| WIR-69 ✓ | A cable that goes out to a contact and comes back through the same cable has its volt drop counted once in the drop from the supply | Built | Found joining wave 3 |
| WIR-70 ✓ | A point given twice in a row to `wire` counts once, so its line lands on the same side of a terminal as without it; points all in one place are refused | Built | Found mending CHK-18 |
| WIR-71 ✓ | Continuing a cable onto another page takes time that grows with its cores, not with their square | Built: 6 ms for 125 cores, 12 for 250, 24 for 500 and 53 for 1,000. The square seen from 250 cores on was the tests' own check of the whole project after the command | Use |
| WIR-72 ✓ | An edit on a page with a large net (0V, PE) takes time that grows with the net, not with its square: the net is read once for each redraw, not once for each wire | Built: one wire on a page of 300 landed terminals takes 17 ms, 107 ms before | Use |
| WIR-73 ✓ | The same lines give the same wires, whatever order they are drawn in, with no more on a terminal than it takes where another landing can carry the next one; and a terminal that has too many names the wires on it | Built: wired along the lines from one point to the next, from the power supply, transformer or protective device that feeds them where one does; the row in Checks names each wire on the terminal | A panel drawn on the PC |
| WIR-74 ✓ | A line that goes out in one cable and comes back in another counts one way of each in the drop from the supply | Built, where the devices at the ends say it: the same device or the same location | Found building WIR-69 |
| WIR-75 ✓ | The order a net is wired in is seen and changed: **Show wire order** on the ribbon numbers the run at each device on the page, and Properties lists it (`-G1 → -K1 → -K2`); drag a device up or down the list, or press **Turn** on the ribbon and click a T, to wire it another way. An order somebody chose stays when things move, until **Automatic** puts it back. A terminal that then has too many wires is a warning, never a refusal | Built: **Wire order** and **Turn** on Draw, the list in the Properties of a wire, and `wireorder` for an agent | Owner |
| WIR-76 ✓ | A T is drawn as a **Dot** or as an **Angle** that says which way the wire turns: a project setting, dots in a new project, with a button on the ribbon to change over | Built: **Dot / Angle** on Draw, and **T's drawn as** in the settings | Owner |
| WIR-77 ✓ | A potential has a **Minimum size** for its panel wires, set in the project or the company's standard: a new wire is no smaller, and a smaller one gets a warning that offers the size. A wire past a contact goes by the potential that feeds it. Cable cores are left out; blank is no minimum | Built | Owner |
| WIR-78 ✓ | Finding which cable screens touch a line takes one look for each line, not one for each screen on the net; and a device's texts on a page are worked out once for a redraw | Built: one wire on a page of 200 terminals, a fifth of them screens, with wire numbers shown takes 12 ms, 15 ms before; of 400, 38 ms, 44 before | Found building WIR-72 |
| WIR-79 ✓ | A wire of another size than its wire type's, typed or raised to a minimum, is bought by the wire type of its size, colour and insulation; with none, or several, it is listed by size, colour and length with no part. Its ferrules go by the same type | Built | Found building WIR-77 |
| WIR-80 ✓ | A wire of another size or colour than its wire type's is not bought by the type's part: it takes the part of the type with its size, colour and insulation, else none. Types that name the same part count as one. Its ferrules go by its size, and are counted with no part when no type has one | Built | Found building WIR-79 |
| WIR-81 ✓ | A copy of a wire's number at another place is one click from the wire (its wheel, and a button on the Draw ribbon) and is told from the number itself by its colour: blue unless Settings says another | Built: **Copy number**, in Draw ▸ Schematic ▸ Number and on a wire's wheel; the colour in Settings ▸ Wire labels | Owner |
| WIR-82 ✓ | A wire's number moves like any other text: drag it, or pick it and press M, or **Move** on its right-click; it follows the mouse along the straight of its wire until the click, never round a corner. Its right-click offers only what works on a wire's number | Built: the three ways are one tool. **Show or hide** works on a number too, and **Position** is only on a device's texts | Owner |
| WIR-83 ✓ | One wire's number, or all those selected, changes between above the wire and inline from its right-click and the ribbon. The setting stays the default for the rest | Built | Owner |
| WIR-84 ✓ | **Align** tags, wire tags and device tags alike: pick one, then the others, and each slides until it lines up with the first, a wire's along its own wire, a device's straight up and down or left and right. On the ribbon beside Number wires, and on the right-click of a tag | Built | Owner |
| WIR-85 ✓ | **Scoot**: slide a device, a terminal, a continuation arrow, a cable's mark or a wire's number along the wires it stands on, up and down or left and right. The wires on both sides lengthen and shorten with it and no connection changes. It stops at a corner and at the next thing on the wire. On the ribbon beside Move and Grab, and on the right-click of each | Built, on the ribbon straight after Move. A number the program places finds its place again after a slide; one placed by hand stays | Owner |
| WIR-86 ✓ | **Multi-wire**: several parallel wires drawn in one go. The number of wires and their spacing are picked at the start and can be changed while drawing: 3P, 3P + N, 3P + N + PE, 1P + N + PE, or **Other** with any number (PLC channels). They turn a 90 degree corner together, with a switch for which side leads. From a device or a PLC card they start on its next points, and each lands on its own point at the end | Built, on the ribbon straight after Wire. Wires' numbers line up on a straight run and are staggered on a Z bend | Owner |
| WIR-87 ✓ | **Number wires** on the ribbon, in Draw and in Wiring: one press numbers the wires that have none, of those picked or else of the project; its list has this page only, renumber all, edit a number, fix or free it, and take numbers off. Right-click on a wire or its number has edit, fix and free | Built | Owner |
| WIR-88 ✓ | The Cables list sorts every cable by the column clicked, over all its pages | Built: every cable is sorted, as on its report page, and one page bar under the table turns the pages | Found building REP-10 |
| WIR-89 ✓ | In the cable types list, a type's manufacturer, part number and supplier are the ones its cables agree on, and it says when they differ | Built: the cell reads `differ: Copperline, Fieldbus Co`; a cable that names none does not count | Found building REP-10 |
| WIR-90 ✓ | A wire's number never stands on a symbol, a continuation arrow or another text while its wire has a free place: on either side of it, further along it, or on another straight of the line | Built. Where nothing is free it takes the place that covers least. An inline number with no room on its wire is written beside it. One moved by hand stays | Building WIR-87 |
| WIR-91 ✓ | An inline number on a wire of two colours has its gap in both of them | Built. The number and its gap lie over the second colour's dashes, on screen and in print; so does the cover of a T | Found building WIR-90 |
| CHK-14 ✓ | The supply a load gets is traced back through a fuse bank's way to the bank's own feed, and through a fuse terminal to its own other side | Built | Review |

**Checks**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-7 ✓ | A check for one connector pin drawn on two pages with different wires | Built | Use |
| CHK-8 ✓ | Every check can be turned off in Settings ▸ Checks, for the company or the project, and every row in Checks has **Ignore**, with a reason if wanted. An ignored row leaves the counters and does not stop a release; it stays listed under **Ignored**, where it can be put back, and it comes back by itself when what it was about changes | Built | Owner |
| CHK-9 ✓ | The circuit checks reach further: a supply with every pole left open, loads with more than two points, strips that feed only sensors or PLC cards, a dead end on a line that also feeds a load, a pole bypassed through another device, and joined outputs on a supply with more than two | Built where a fault can be told from a drawing not finished: a coil or winding of a load with more points, a main pole left open on a line that also feeds a load, strips that feed the + and - of sensors and PLC slots, and a + joined to a - or all outputs joined. Left out, as they can't be told apart: every pole open (its points are notes already), a pole bypassed through another device (a start button is held in that way) and an auxiliary contact on a shared line | Use |
| CHK-10 ✓ | Checks say Note, not Info, and their words match the settled names | Built, in the lists, the commands' answers and the release files | Review |
| CHK-11 ✓ | Two lines joined by a plain wire (L1 to L3, no terminal strip) stand out as they do at a jumper bar | Built: an error, or a warning where they may be one supply | Use |
| CHK-12 ✓ | The Release button's error and warning counts are those of the Checks screen | Built: one list keeps both, the PLC rows and the arrows' rows with them | Review |
| CHK-16 ✓ | The release window's **? parts** line counts what has no part | Built: the groups are of check kinds, not of words, so one that does not exist cannot be asked for | Found by the devices lane |
| CHK-17 ✓ | A row for joined potentials names them in the order a person reads: `L1, L3` | Built | Found by the devices lane |

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-15 ✓ | Every release is timed the same way against a [recorded list](reference/benchmarks.md): each step by itself, an agent's whole call and a wire by hand, on the medium and the large project. The recorded figures are the targets, and a higher one needs the value it brings written down and the owner's yes | Built | Owner |
| TER-45 ✓ | **Copy** (Ctrl+C) on the rows of a terminal strip takes the rows as cells, for a spreadsheet or another strip, and **Paste** takes them back | Built: as they stand on screen for a spreadsheet, and as terminals with their types, labels, jumper bars and accessories for a strip. Every other table copies its picked rows as cells | Hand trial of 0.2.8 |

### Release 0.2.10: PLC, network and tests

A PLC described as it is built, the network drawn from it, and the panel tested from the same data.

**First:** PLC-26 (wrong terminal numbers on paper), then PLC-18 and PLC-25.

**PLC and network**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-1 ✓ | A network connection (network, address, ports) on any device, slots included, and several on one. A drive or a valve block is a device with a connection; a networked box you wire field devices to is a node with one slot | Built | Owner |
| PLC-3 ✓ | A channel marked not used, with a default text, that quiets its checks | Built | Owner |
| PLC-17 ✓ | Slots tagged by their node and number (`N01S05`) in a new project; it stays a setting | Built | Owner |
| PLC-18 ✓ | The commands' names, their keys and the file say node, slot, `plc_type` and PLC variable as [PLC](design/plc.md) does (not `rack`, `card`, `function` and `tag`); stores, so with the format | Built | Owner |
| PLC-20 ✓ | A slot added by its PLC type, a node by its CPU or coupler; an undrawn slot's type can change and keeps its channel count; Make its page draws a node | Built | Review |
| PLC-21 ✓ | The printed I/O list shows the PLC variable, signal, safe state and output address; slot and node headings show the manufacturer, location and network, on the page and in the CSV | Built | Review |
| PLC-22 ✓ | One rule for slots used and for channels used, reserved and spare, on screen, page and CSV; one name for the head's place | Built | Review |
| PLC-19 ✓ | Safe state shown as its word (Off, On, Hold), and what the part fixes not changeable; Safety never a false empty tick: blank, or the slot's own value | Built | Review |
| PLC-23 ✓ | Each node has one CPU: its own, or the one it names; addresses and PLC variables are checked across all the nodes of a CPU, and tag tables go in and out per CPU | Built | Review |
| PLC-24 ✓ | A slot has one stated PLC type, and each channel its direction and signal; every list, address and command reads them; before PLC-4 to PLC-7 | Built | Review |
| PLC-25 ✓ | A CPU or a coupler is a slot like any other: its PLC type says what it is, and it has its own number, part, terminals and channels. A node is only the collection: tag, location, function and slots. A slot prints its full tag (`N01S00`); a setting leaves the first slot's number off the drawing, never out of the file | Built | Owner |
| PLC-26 ✓ | A slot's terminals, commons and supply groups from its library entry, printed on the slot and in the I/O list, undrawn channels too | Built, for terminals typed or pasted once for each part. Each is a point a wire lands on, a shared one once in the project | Review |
| PLC-27 ✓ | IO-Link and wide analogue addresses right: separate input and output starts, letter and data type by width, and a tag table that comes back the same | Built | Review |
| PLC-28 ✓ | Required PLC fields count only real gaps, and fields nothing can set are removed | Built | Review |
| PLC-35 ✓ | A slot that draws nothing from the backplane (a power feed) says 0 mA; today only more than 0 is taken, so its node's sum always reads `at least`; stores, so with the format | Built | Use |
| PLC-40 ✓ | **Add PLC Slot** reads in the language chosen: its command was renamed and its message was not | Built | Review |
| PLC-41 ✓ | An agent can place the PLC slot terminal (`chterm`) as it places any other symbol | Built: with no slot named it starts a new slot, in the node there is; while a slot has terminals left to draw it still asks which slot | Found with DRW-23 |
| PLC-36 ✓ | **None** for a slot's node in Properties works in German and French; the translated word is taken for a node's tag and refused | Built | Use |
| PLC-37 ✓ | A slot with a supply current of its own, fed by a power supply, is not said to be fed by two sources: its node's backplane is counted as the second | Built | Use |
| PLC-31 ✓ | A slot's signal changed by a command shows in the PLC workspace at once | Built | Use |
| PLC-32 ✓ | The PLC racks CSV has the PLC type in its Type column, and the description in one of its own | Built | Review |
| PLC-33 ✓ | A slot stated to be safety-rated in its Properties | Built | Use |
| PLC-4 ✓ | Safety on each channel, starting from its slot | Built | Owner |
| PLC-5 ✓ | Scaling on each analogue channel: minimum, maximum and unit | Built | Owner |
| PLC-6 ✓ | A signal for each channel, by its exact name: 4..20 mA, 0..10 V, Thermocouple K, Pt100, Pt1000 | Built | Owner |
| PLC-7 ✓ | More PLC types: CPU, coupler, mixed, communication, position, drive, measurement, safety logic, strain gauge, and your own; RTD and thermocouple are signals of an AI slot | Built | Owner |
| PLC-39 ✓ | The button of each PLC check says what it does, and a PLC variable given twice or with characters a PLC does not take goes to its cell | Built | Found by the PLC lane |
| PLC-8 ✓ | A node's slot limit and backplane current set, and checked against its slots | Built | Owner |
| PLC-9 ✓ | A colour for each PLC type, in the PLC settings | Built | Owner |
| PLC-10 ✓ | Addresses given to a whole node in one go, and the slot's address style in its panel | Built | Design |
| PLC-11 ✓ | A node drawn with your own symbol placed in one step, with its terminals numbered right from the start | Built | Use |
| PLC-12 ✓ | Slot tags printed under the slots | Built | Use |
| PLC-13 ✓ | The network page: the ports, the cables between them and the topology drawn from them, with address checks | Built | Owner |
| PLC-34 ✓ | A slot's channel count set in its Properties: today it is set when the slot is added by command, or by `setprop` on `plc.channels` | Built | Owner |
| PLC-43 ✓ | One sheet for each PLC slot, counted in terminals, not channels, on one grid: every terminal is 20 mm from the next, supplies and commons too, whatever the card. What changes is the dividing line, which goes between channels only, and the channel's symbol in the middle of its terminals: one for an input, a contact between a relay output's two, one over an analogue input's four. So a card of 16 terminals and two supplies is 360 mm wide, in the middle of an A3 sheet (380 mm at most), and its wires line up with those of every other card. Inputs have their points on top and outputs at the bottom, and **Flip** on the slot's right-click wheel puts it the other way; the project's setting says which a new one takes. Over the points the sheet keeps room for the wire's number, size and colour, and those stand in one row at one distance from the card, whatever the wires' lengths: a setting, on at first, and a number moved by hand or by Align stays where it was put. More than 16 terminals go on to a further sheet, a channel never split: the frame has a break mark on the side it goes on, with the channels there and their page and place inside the frame. A card's own two power terminals take the last two places when a wire lands on them; when the power comes from the slot beside it through the rail, the card says so with that slot's tag and place, and the node's page shows the whole chain. | **Flip** keeps a wire on its terminal, but one whose other end is still at the side the terminals were on runs through the slot's box, which Checks says; it is not led round. The stored supply groups cannot say that a slot with supply terminals of its own is fed through the rail all the same, nor that two groups of different names are one supply. | Owner |

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-2 ✓ | A printed test sheet for the I/O: each channel with its terminal and wire, a box to tick and a place to sign | Built | Owner |

### Release 0.2.11: drawing and pages

Every drawing tool a page, a symbol or a title block needs, the same in all three.

**First:** DRW-33, DRW-34, DRW-1 and DRW-4, which are met all day.

**Drawing and pages**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-1 ✓ | Grab: move a symbol and its wires stay joined and follow | Built; square and round other symbols, seen while dragging. A move of more than 10 mm can change which terminal comes next in a wire order | Design |
| DRW-2 ✓ | Mirror top to bottom in one click | Built; about the middle of what is selected, wires stay joined | Design |
| DRW-3 ✓ | Mark a connection point not used, so it is not reported as open | Built | Design |
| DRW-4 ✓ | Duplicate a page | Built; cables, continuation arrows and location boxes stay behind, as when pasted, and a panel layout page is refused | Design |
| DRW-5 ✓ | Notes and text with several lines, and find and replace in them | Built; the lines wrap at a width if one is set, and are aligned left, centre or right | Owner |
| DRW-6 ✓ | Fills: solid, 45 degree lines or dots, on shapes, trunking and cut-outs, and a choice of what lies on top | Built for shapes drawn on a page (rectangle, closed polyline, circle) and for trunking and cut-outs on a panel layout page: fill, colour, spacing, Bring to front and Send to back, the same on screen, in PDF, print and DXF. Missing: a symbol made from filled shapes has no fill | Owner |
| DRW-7 ✓ | The everyday edit tools: trim, align, array, match properties, and fillet and chamfer for the symbol builder; a symbol locked in place or changed to another variant | Built, but for variants: on a page Trim, Extend, Align in a row or a column, Array and Match properties are in the Modify button's list and work on wires and symbols; the symbol builder has them with Fillet and Chamfer; Lock in place is on the wheel and in the card. Changing a symbol to another variant is not built: the symbol library holds no variants of one symbol yet. The title block editor has them all | Owner |
| DRW-8 ✓ | The same drawing tools on pages, in the symbol builder and in the title block editor, with title blocks and frames built from ready elements (revision, field, notice, logo) | Built. The tools are one set: the symbol builder and the title block editor run the page's own commands. Fields, the revision table, a notice and a logo are placed from one list, moved and sized. The page grid's letters and numbers come from **Frame** | Owner |
| DRW-9 ✓ | Measure a distance or an area | Built: View ▸ Distance (Q) and Area (Shift+Q), read out beside the pointer and in the bottom bar, true size on a panel layout; areas can be added up and taken off; nothing is recorded | Owner |
| DRW-11 ✓ | Draw a potential as a line you hang things from | Built | Design |
| DRW-12 ✓ | Show a whole potential, all open ends or a device's other symbols on the page | Built | Design |
| DRW-13 ✓ | Selection filters, and zoom to what is selected | Built; symbols, wires, texts, shapes and cables, in the bottom bar; Shift+F zooms to the selection | Design |
| DRW-14 ✓ | One box for function and location, drawn by dragging, and an outline box for a device or PLC. A location and a function each have a **Tag** (`+CP1`, IEC 81346) and a **Description** (Main room), named so everywhere; a box shows its tag, its description or both, by project setting and per box | Built. The outline is a drawing aid that names its device, so it adds no symbol; it is not checked against what stands inside it | Design |
| DRW-17 ✓ | A symbol dropped on a wire's free end joins it | Built; placed, moved, grabbed or copied, and on a T or a corner of a wire too. On a straight piece of a wire only a terminal joins | Use |
| DRW-18 ✓ | Double-click a reference to follow it, and see the other page when hovering | Built | Owner |
| DRW-19 ✓ | Show which way the wires run at a T | Built | Design |
| DRW-20 ✓ | Text and references: move one contact reference on its own, one arrow's style by right-click, unlink from the wheel, ratings placed like other text | Built | Use |
| DRW-21 ✓ | Shorter, cleaner wire routes on a crowded page, and labels that keep clear of wires, symbols and each other | Built: tags keep clear of references, contact tables and drafted text and slide along their symbol to a free place; a terminal's or a pin's number keeps off the wires of its own symbol; an arrow at the sheet's edge has its references inside the frame; a new or moved wire keeps 2.5 mm from its neighbours, with no jog. **Tidy wires**, in the Modify list, draws the picked wires again and leaves the circuit as it is. With descriptions and wire ends all shown, a dense relay page still has more text than room: it goes where it covers least | Use |
| DRW-22 ✓ | A heading over a group of pins on a black-box device, such as **Encoder** over five of them, with a line across the group | Built: given in Properties ▸ Symbol ▸ Connection points or by `pointheading`, drawn on the page, in PDF and in DXF, and moving with the pins. It belongs to the device's points; the symbol builder does not set one | Use |
| DRW-23 ✓ | Three-pole symbols that line up | Built: symbols with as many poles have them at the same places, 5 mm apart, so a breaker, a contactor, an overload relay and a motor placed at one x are joined by straight wires | Review |
| DRW-26 ✓ | PNG and JPEG logos | Built: the project's logo, chosen in Settings ▸ Project info, is on the cover and in every empty logo box; a title block can have a logo of its own. Fitted with its shape kept, and in the file and the PDF once | Owner |
| DRW-27 ✓ | Portrait and A4 sheets, and the US sizes: Letter, Legal, Tabloid and ANSI A to E, each with a frame and a title block that fit, on screen, in the PDF and in print | Built: every size either way up, in the settings, page types and title blocks, and mixed in one PDF with each page at its own size. Generated pages lay out to their sheet. On A4, Letter and Legal portrait the title block has no revision table, only the Rev box; on A4 and Letter landscape a graphic strip page leaves out the text of a cable's far end | Design |
| DRW-31 ✓ | Page kind and Page type defined and shown in full; a drawn page called drawn | Built: Page kind is where a page's content comes from (Drawn, Panel layout, or what is generated), Page type how it looks and which rules it follows. Both show by those names in every page's properties, a drawn page's too, which showed neither. Agents read `drawn` for the kind; Schematic is only the name of a page type | Review |
| DRW-33 ✓ | The grid lies under the drawing: its dots no longer cover lines, texts and wire end marks | Built; the dot of a T is filled at every zoom, on screen, in print and in a DXF | Found by the format lane |
| DRW-34 ✓ | What a tool says beside the pointer (`-> 3 wires`, `-> refused: ...`) can be read | Built; the typing box, what the tool says, the snap and the tracking path each have a place of their own | Found by the format lane |
| DRW-35 ✓ | A cable's own texts and marks keep clear of each other | Built with WIR-67: the ring and the error disc of a cable reference stand just past the point of its flag, not on its first character | Found by the format lane |
| DRW-36 ✓ | The cover's wire colours print in their colours | Built: in a colour print, a PDF and a DXF each swatch of the legend is the colour its wire prints in; in black and white it is the grey of that colour, with the colour's name beside it | Found with DRW-26 |
| DRW-37 ✓ | The words of Compare Revisions and of the network page in French and German | Built, with the other words added since that had no French or German; all are drafts nobody has checked. On the network page a device with no description of its own is named in the language of the drawings | Found with DRW-26 |
| DRW-40 ✓ | On a panel layout drawn to scale, every length shown or typed is the real one | Built for every tool: before, `500` typed for a line, a move or a distance at 1:10 gave 5000 mm on the plate, and only a rail or a trunking run took it as 500. The boxes beside the pointer, the lengths a tool offers and X and Y are the plate's own too. A text's height and a line's thickness stay the printed size | Found with DRW-9 |

**Libraries and symbols**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-3 ✓ | Connector builder, called that: more families, hoods and housings, pin descriptions, saving a type | Built: a type saved in a project is picked first there; sharing one between projects is SYM-4 | Design |

### Release 0.2.12: panel, power and 3D

A panel laid out, checked for power and heat, and cut from its drawing.

**First:** PAN-2 and PAN-5.

**Panel, power and 3D**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-2 ✓ | A door and plate drawing at true size, so its holes measure right ([how](user/panel-layout.md#drilling-drawing)) | Built: a tick on a page of one view, with the corner the holes are measured from; every hole has its place, size and tag, and prints at 1:1 where the sheet holds it | Review |
| PAN-3 ✓ | Size and Mounting columns in the Devices list ([how](user/devices.md#find-and-list-devices)) | Built: two columns, off until ticked, each edited in place as one undo step. A part has no size of its own, so none is shown as the part's | Design |
| PAN-33 ✓ | A cabinet has all its sides ([design](design/panel-side-views.md)). In five parts, each useful by itself: (1) **walls by hand**: the door, both sides, the top and the bottom, outside and inside, and the outside of the back, each a view to tick for a page, with its rails, trunking, cut-outs and devices; (2) **fitted plates** on them, for glands, connectors or mounting, with a part on the BOM, that take along what stands on them; (3) **the depth view and its check**: the plate and the door from the side, worked out from sizes, with a row when the shut door does not clear; (4) **walls from 3D**, both ways; (5) **true outlines** from 3D in the depth view. Parts 1 to 3 need no 3D | Part 1 is built ([how](user/panel-layout.md#sides)): twelve sides, ticked per page, holes seen from both sides, and a check for a side on no page. Part 2 is built ([how](user/panel-layout.md#fitted-plates)): gland, connector and side mounting plates with a part on the BOM, that take along the rails, trunking, cut-outs and devices put on them. Part 3 is built ([how](user/panel-layout.md#depth-does-the-door-shut)): the cabinet cut open from the left and the right, with the smallest gap, and a check for what meets with the door shut. Part 4 is built ([how](user/panel-3d.md#other-sides)): all twelve sides, fitted plates, the room in front of the plate and the depth behind of a device go to 3D and come back; the plugin locates each device, rail, trunking run and fitted plate on one of the twelve. Part 5 is built ([how](user/panel-3d.md#outlines-from-the-side)): a depth view draws each device on the plate and the door with its outline from 3D, from the right mirrored, and its box while none fits. Tried by hand in SolidCraft with a real cabinet | Owner |
| PAN-5 ✓ | Delete an enclosure from the app, with a question first ([how](user/panel-layout.md#delete-an-enclosure)) | Built: the ribbon, the right panel, the wheel on its outline and Delete on its page in the Browser all ask, with counts; one undo brings it back | Design |
| PAN-6 ✓ | Comb busbars and notes on a panel from a button. A comb busbar is the same one in the circuit, on the panel and in the 3D file, and is counted once ([how](user/panel-layout.md#comb-busbars), [design](design/panel-items.md)) | Built: Layout ▸ Mount ▸ **Comb busbar** lays the circuit's own device across the devices on a rail, from end to end of its runs or between two devices clicked, with one row on the BOM; Layout ▸ Annotate ▸ **Note**. The 3D file carries it, and SolidCraft leaves it where ECAD puts it | Use |
| PAN-7 ✓ | Dimensions edited in the right panel ([how](user/panel-layout.md#dimensions)) | Built: its two ends, direction, offset and text, one undo step each; a text typed over the length is said to be, with a button back to the measured one | Design |
| PAN-8 ✓ | Copy or array devices, rails and cut-outs ([how](user/panel-layout.md#draw-by-clicks)) | Built: Copy and Array on panel in Layout ▸ Modify, one undo step each. A device's copy is a new device with the next free tag, asked for by name first; devices are copied one at a time. Copy's place on the wheels is left to the wheels' own row | Design |
| PAN-10 ✓ | Real device shapes from typed sizes, and pins in their printed order ([how](user/panel-layout.md#shape), [design](design/panel-items.md)) | Built: a device is a plain box, round, stepped or made of blocks, and its terminals stand along each edge as printed, or Auto. The depth view and its check go by the steps. The 3D file carries both | Use |
| PAN-12 ✓ | A location added from the Panels ribbon, and conflicts shown when a merge puts two panels in one place ([how](user/history.md#one-panel-on-both-branches)) | Built: **Location** goes to Devices ▸ Structure to type it. A merge asks whose stays where each branch gave a location its own enclosure or layout page, placed one device in two places, or put two devices in one place; the words name the panel, the face and the devices | Use |
| PAN-13 ✓ | Heat and temperature typed in one place, the enclosure's Properties: ambient, maximum inside, and other loads. The inside temperature worked out from them and the devices is used by the wire ratings, and said. Power groups, on at once, the warning level and heaters set in the app ([how](user/power.md#heat-of-an-enclosure)) | Built: one section, Heat, wherever Properties shows the enclosure; it says what the temperature rests on and that the panel wires take the higher of it and the one typed, as a wire's Rating does. Diversity groups are in Settings, the group, a fan's airflow and a heater's power on the device | Owner |
| PAN-16 ✓ | Fans, heaters, air conditioners and heat exchangers as devices that count in the heat, and the diversity group kept on the device | Built ([how](user/power.md#coolers-and-heaters)): each is what a device is, with its figures typed on it and Custom for any other; the enclosure's Heat names what it counted and what it left out for a blank figure, with the cooling running all the time. A load's diversity group is on the device. Heat along a strip is PAN-39 | Design |
| PAN-21 ✓ | Power words that mean one thing: Capacity, Current drawn, Load (%), Heat loss, Inrush and Boost | Built: each word is in the glossary with its unit, and the screens, checks, Help, commands, lists, CSV and Excel heads use it. The button **Peak** on the Power ribbon is left to the ribbon's own work | Review |
| PAN-35 ✓ | A device on a panel with pictures from 3D moves at once, also on a panel of 500 devices | Built: 0.06 s for one move at 150 devices, 0.12 s at 300 and 0.2 s at 500, and as long to undo; 0.5, 1.7 and 3.6 s before. The labels beside the devices took most of it: each place tried for one was compared with every device, line and text on the page | Timed joining the 3D link |
| PAN-37 ✓ | A note on a page of several panel views keeps to its own view: by its hole or beside the view, its leader across no other view, no figures and no device it can miss ([how](user/panel-layout.md#views)) | Built: the door's hole notes were led to the page's left margin, across the plate. The overall height of a page of one view is written at the left, where its room is kept | Use |
| PAN-38 ✓ | A drilling drawing of one fitted plate by itself, at true size from its own corner, as a side has (PAN-2) ([how](user/panel-layout.md#a-fitted-plate-by-itself)) | Built: made and opened from the plate's wheel, its Properties and Page ▸ Views; the same figures, sizes, names, corner and scale choice; the side's drawing names its page, and it is deleted with its plate | Building PAN-33 |
| PAN-40 ✓ | Show row on the wheel of a fitted plate goes to its part in the Parts list ([how](user/panel-layout.md#draw-by-clicks)) | Built: one way for every panel item that has a part; an item that is not bought, a cut-out or a dimension, has no Show row | Building PAN-38 |
| PAN-24 ✓ | Trunking type instead of style, and an IP rating and description on an enclosure ([how](user/panel-layout.md#the-right-panel), [design](design/panel-items.md#types-pan-24)) | Built: Type has Custom with a name; IP rating is typed, on the BOM and in the Panels list; Description is the location's, typed in the enclosure's Properties too. The files shared with 3D carry the type, one of your own too, and the IP rating | Review |
| CHK-21 ✓ | A wire fed from a power supply with no breaker between is judged by the supply's own output current, and one with no rating is named | Built | A panel drawn on the PC |
| CHK-22 ✓ | Two lines joined on a strip, each from a fuse bank of its own, are a short circuit when only the banks' minus is common | Built | Found building CHK-14 |
| CHK-23 ✓ | A wire is sized for what is upstream of it, whatever feeds it: a transformer on the page by its rated secondary current, a DC power supply by its output current. One exception, always said in a note: short wires inside the panel from a DC power supply to breakers or electronic circuit protectors and nothing else are judged by those added up. Wires in parallel share the current | Built. | Owner |
| CHK-24 ✓ | The incoming supply says what it is protected at (`32 A`), and every wire and cable from it up to the first protective device drawn is sized for that, in full | Built | Owner |
| CHK-25 ✓ | Every check has a topic in Help: what it means and why it matters, the rule it goes by, its exceptions and what it leaves out, an example that is fine and one that is not with the figures worked, how to put it right, and the settings that change it. A **?** on a row in Checks opens it, and a check with no topic fails the build | Built: the **?** on a row and in its menu, the checks in Help's list and search, a page of topics for each group, and a check with no topic fails a test | Owner |
| CHK-26 ✓ | An electronic circuit protector is a device of its own: a tag, its channels, and a rated current for each that can be set | Built: one tag, a feed and 2, 4, 8 or any number of channels, whole or each where its load is; each channel is set to a current, which sizes what follows it and limits it in Power | Found building CHK-23 |
| CHK-27 ✓ | Power uses the current and phases typed on a transformer, and a wire from a transformer or the incoming supply that has no rating is counted with the unrated ones | Built: Power, the ratings and the device list go by one rated secondary current; a transformer typed as three-phase is held by its lines | Found building CHK-23 |
| CHK-28 ✓ | A wire on a breaker's auxiliary contact is not sized for the breaker | Built: what a breaker, fuse, fuse bank or motor circuit breaker protects is what is on its poles' output side, a side each point has of its own; a contact of one is a contact, and the trace and Power go on through it. A device with no side on its points takes them from its symbol, else Checks reports it and offers the usual pairs | Found building CHK-26 |
| CHK-29 ✓ | The volt drop from the supply to the load, all wires and cables on the way added up, is held against a limit of its own | Built: one row for each load above 5 %, or the limit in Defaults, with the total and the wire or cable that drops the most; **at least** where a length or a load is missing | Found writing the Help topics |
| CHK-30 ✓ | A wire that two protective devices feed at once is sized for both added up | Built: what breakers, fuses or supplies feed together, in parallel or joined at a terminal, is sized for the sum, and the row names them all. Devices on different potentials are not added up. Ways that are never closed together count as if they were | Found writing the Help topics |
| CHK-31 ✓ | A motor past a contactor, an overload relay or terminals is compared with the supply that feeds it | Built: its supply is traced back through terminals, plugs, cables, contacts, overload relays, breakers and fuses. A drive, a soft starter with or without a bypass, and an inverter end the way back and nothing is compared | Found writing the Help topics |
| CHK-32 ✓ | The return (0 V, N) of a supply is sized as its line is | Built: for the protective device of its circuit, or for all that share it, never more than the supply gives; on three phases for its largest line. The volt drop to a load counts the way back by its own size and length where all of it has them | Found writing the Help topics |
| CHK-33 ✓ | Panel wires are rated at the temperature the heat calculation gives, where that is higher than the one typed | Built: at the temperature Heat gives the enclosure either end is in, where its heat transfer is given; the Rating section and the location box say so | Found writing the Help topics |
| CHK-34 ✓ | A DC motor is a type of its own | Built: the symbol Motor, DC, with the fields its plate has; its current is worked out with no power factor. An AC motor on DC keeps its warning, and a DC motor on AC has one | Found writing the Help topics |
| CHK-37 ✓ | A wire between two cabinets that is in no cable is listed in Checks: what runs between cabinets is a cable. A door or a mounting plate counts as its cabinet | Built: a warning that names the wire, both ends with their enclosures, and what to do. An end in no known enclosure is not judged, nor one on a busbar or on a connector half with no location of its own | Owner |
| CHK-35 ✓ | Three checks say what is right: two DC lines of one voltage are a warning whether a bar, a wire or an arrow joins them; a - point belongs on a line whose supply is typed as negative; the row for a colour that can't be drawn says why. A motor's figures take no voltage from before a soft starter | Built | Found writing the Help topics |
| CHK-36 ✓ | Five checks say only what is so: a location used by symbols that are in none is not called unused; a PLC text that is too high is not called too wide; no row for a missing address where the project gives none on purpose; the style limits row names no limit that nothing counts; a mounting plate as large as its enclosure gets a row | Built, each with its Help topic | Found writing CHK-25 |
| CHK-38 ✓ | The currents of many breakers fed one from the next on one supply are worked out in a time that grows with their number, not faster | Built: 0.02 s for 500, 0.04 s for 1000, 0.09 s for 2000. Each net, strip and connector is read once, not once for every breaker or load, and the loads on a wire are added to those of the wires past it. The same for many terminals on a strip and many loads on a breaker, and for the load tree, the returns and the volt drop. Contacts in series still take the square of how many are in one chain | Found building CHK-32 |
| CHK-39 ✓ | A file with a thousand breakers or more in true series, each on the load side of the last, is worked out or refused in words | Built: worked out, with the same answers. The sums, the current in each wire and the volt drop are held to 5,000 in series | Found building CHK-38 |
| CHK-15 ✓ | A potential says what it is: DC with a signed voltage (`+24`, `0`, `-10`), AC (L1, L2, L3 or N) or earth, filled in from its name and free to change. A + point belongs on a higher voltage than its - point; two different voltages joined are a short circuit, one voltage from two supplies a warning; a blank voltage is not checked | Built. There already: line, return or earth with a supply, whose DC voltage may be negative (`-15 V DC`); two lines of one DC voltage joined a warning, of two an error. New: the kind and the DC voltage are filled in from the name (`24V`, `-10V`, `0V`, `L1`, `PE`), and a + on a lower voltage than the - is reversed between two lines too. Which line an AC one is (L1, L2 or L3) is its name, not a field | Owner |

### Release 0.2.13: reports, issue and share

What a small team does with a finished drawing.

**First:** REP-13, REP-8 and REP-12.

**Reports and issue**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| REP-1 ✓ | Compare two revisions, as a list and marked on the pages | Built | Owner |
| REP-2 ✓ | Clouds that name their revision, and clouds round everything changed since the last release | Built | Owner |
| REP-3 ✓ | Drawn, checked and approved, each with a name and a date, filled in when you release and printed in the title block. Nothing is blocked | Built | Owner |
| REP-4 ✓ | Print from the app, with paper size, scale and grey, quick enough for the whole book | Built: Ctrl+P, File, a page's wheel and Publish open one window. On Windows the computer's PDF program prints, with no choice of printer | Design |
| REP-6 ✓ | Output sets (workshop, customer, site), each keeping its pages and settings | Built | Design |
| REP-8 ✓ | PDF bookmarks, and references you can click | Built | Design |
| REP-9 ✓ | DRAFT watermark on pages not released, and a print date in the footer: set in Publish, on screen and in print | Built | Design |
| REP-10 ✓ | Report generator: choose data, columns, headings, filter, sort and group, for one location or rolled up a level, and make a page of it. A connector plan is one of its ready-made reports | Built: the wire list, the wires between cabinets, the cable schedule, the cable types, the wire types, the fuses, the connector plan, the parts list, the purchase list, the devices, the terminals and the PLC channels, for their page, its export and a release: each from the list on screen by **Add to project** and **Update page**, all on the page's Properties or by command. A tick for each report says whether a release writes it. Keeping one for other projects is REP-31 | Owner |
| REP-12 ✓ | Export lists to Excel | Built | Design |
| REP-13 ✓ | Labels exported for wires, terminals and devices, for the ferrule and label printer | Built | Owner |
| REP-18 ✓ | DXF: symbols exploded on request, tags as attributes, no doubled card edges | Built | Design |
| REP-24 ✓ | The wire list and its CSV leave the wire number of a cable core empty while the project numbers no cores | Built | Use |
| REP-23 ✓ | Manufacturer on the fuse list, function and pack size in the BOM's CSV, plain headings in the release's terminal plan CSV | Built | Review |
| REP-25 ✓ | An item's location and function as fields in Properties, beside its part | Built | Use |
| REP-26 ✓ | A function or location that only an item uses is counted in its list, cannot be deleted, and moves with Merge | Built | Use |
| REP-28 ✓ | A book of any size prints in one go, as one PDF; the project can set how many sheets a file holds | Built | Found building REP-8 |
| REP-29 ✓ | The Rev box shows its star with the first change after an issue, also when that change is a move | Built | Found building REP-1 |
| FIL-43 ✓ | A merge of branches keeps a device's part and accessories, and a cable's part and length, when both branches changed that device or cable | Built: field by field, accessories one by one, and a question where both branches changed one value differently | Found building REP-1 |
| FIL-44 ✓ | A save gets its turn however busy the file is read: whoever starts reading while a save waits goes after it | Built: whoever holds a view of the file may open another meanwhile, and nobody waits longer than a quarter of a second for a save that is waiting itself | Found in a check |

### Release 0.2.14: the window, settings and first impression

The app looks and feels finished to someone who opens it for the first time.

**First:** UI-31, UI-32, UI-33, UI-2, UI-10 and UI-20.

**Window and Home**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-31 ✓ | The ribbon looked at tab by tab with an electrical engineer, Draw ▸ Schematic first: which buttons stand on it, which go in the group's list below it, how they are grouped, and in what order they come. What stands on it fits at 1920 x 1080 with no group folded, and a new tool names the place it takes | **Draw ▸ Schematic** is done: each group has a row that fits at 1920 x 1080 and a panel with the rest, and Wire and Move stay at any width. **The other tabs** have one order (Rows, Go to, their own, Show, Data, Report), no button that never does anything there, and what is used now and then in the panels under the group names; every tab shows its whole row at 1920 x 1080 in the three languages. **Panels ▸ 3D** is as the 3D link left it, and **Library ▸ Parts** waits for SYM-10 | Owner |
| UI-32 ✓ | Every command is checked against the ribbon and the right-click wheels: a person finds it where they look for it, and never in the search alone. The wheel keeps the same places for every object: **Properties** at the bottom, which opens the panel when it is closed or hidden; the other fixed places are agreed with UI-31. A terminal's wheel turns it between one wire number through it and a new number after it | Built. A test fails on a command with no place to click, or on a wheel alone. Not on the wheels yet: the wires in a trunking (PAN-4) | Owner |
| UI-33 ✓ | The arrow that carries a wire or a cable to another page is called **Reference** everywhere: the ribbon, the wheels, Help and the messages. The search also finds it as cross-reference, continue and off-page | Built. Files, commands and settings keys keep `continuation` | Owner |
| UI-35 ✓ | **Add reference** and **Go to reference**, the same two for a wire and a cable. Adding one asks for To or From, what it is linked to (an end still waiting, one there is, or none yet) and its place; the link shows in Properties and can be changed there. Going to one shows the other end | Built: one command, `addreference`. The app joins two ends only by the link the person chose | Owner |
| UI-34 ✓ | A dimension's **Centre**, **Offset** and **Point** use the messages the catalog already has | Built | Found building REP-10 |
| UI-1 ✓ | Three themes done properly, light, dark and full dark, every colour from the theme and its contrast checked, and Auto, which follows the computer's light or dark; prints and PDFs stay as they are ([how](user/drawing.md#themes)) | Built: the page goes with the theme, white in Light and Dark and dark in Full dark. The bottom bar lists every theme and Auto; the button at the top right switches between the default light and dark, which Settings sets and Auto uses | Owner |
| UI-2 ✓ | No dead buttons: what is not built is not shown, and its own row brings it back. A button is greyed only when it does not apply just then, and says why. On a report page, **Row of this line** opens the list at the line picked | Built. The ribbon, Home, the left panels, the wheels and the title bar show nothing that waits for a later release, and a test fails on a ribbon entry that runs nothing. A line of a report page lights when pointed at, a click picks it, and **Row of this line** (the ribbon, the wheel, a double-click) opens its list at that row. No message anywhere says that a thing comes later, and a test fails on one that does | Review |
| UI-3 ✓ | Step to the next or previous check from the ribbon, and pages in a long Checks table | Built | Design |
| UI-7 ✓ | Home: the projects in a list at the left, each with a small picture, its folder and when it was last worked on, and the picked one at the right with a large picture of the page it was left on, its checks and **Carry on drawing**. A star keeps a project at the top, fifty are listed, work a crash kept out of its file is named, and a file that has moved can be found again or taken off the list. Samples stays; Help stands under What's new and About ECAD at the bottom | Built. **Samples** lists the projects given with the program: **Open** shows one read only, **Use** makes a project of one's own from it; the first is SYM-19 | Owner |
| UI-10 ✓ | Ctrl+N, Ctrl+O and Ctrl+, for New, Open and Settings; Ctrl+Space alone for search, in the app and the guides; a project file dropped on the window opens | Built | Design |
| UI-11 ✓ | Panel sections stay pinned after a restart | Built | Use |
| UI-19 ✓ | The right panel starts closed, as the left ones do, showing only its rail; it starts open only when one of its panels is pinned, and a pin is kept after a restart | Built | Owner |
| UI-20 ✓ | Picking a row in a list leaves Draw's Device panel as it was | Built | Review |
| UI-22 ✓ | **Draw ▸ Check ▸ This page** lists the checks of the page shown | Built | Found building UI-3 |
| UI-24 ✓ | **View ▸ Panels** lists every side panel with a tick: off, it is gone from the screen; on, it is back as it was. `[` folds the panels that stand on the left and `]` those on the right | Built | Owner |
| UI-26 ✓ | Everything a person can do has a place to click: a ribbon button or its object's wheel, never the search alone. A guard fails on a new one | Built: **Copy number**, **Make busbar**, **Link symbols**, **Symbol from drawing**, **Make strip position** and **Show hidden text** on the ribbon; **Rename pin** and **Make main symbol** on the wheel. The guard's list names where each other action is clicked | Owner |
| UI-27 ✓ | The keyboard goes back to the page when a menu closes: after **File**, **Workspace**, **Help** or the search box and Esc, W starts a wire. Enter in **New project** creates it | Built: a tool key counts with the pointer over the title bar too, where Esc leaves it, and Esc closes the search | Hand trial of 0.2.8 |
| UI-28 ✓ | What the hand trial found to read: a project put back after a crash says only how many changes were put back; a message uses the empty room of the bottom bar and is named for what it is about; the page numbers in the bar are this project's; no tooltip shows an object's id; the **New project** box lines up and offers no template before there is one | Built. **New project** offers no start at all until there are templates | Hand trial of 0.2.8 |
| UI-29 ✓ | The side panels are made wider or narrower by dragging their edge: one drag sets every panel on that side, in every workspace, and the width is remembered on this computer | Built. **Reset layout** is new, in View ▸ Panels | Owner |
| UI-30 ✓ | After an update a banner on Home says so, with a button to **What's new**; it goes when it is read or closed. The list of changes under the recent projects goes, as What's new has its own page | Built | Owner |
| UI-12 ✓ | Reads clearly at 1920 x 1080, the smallest size it is made for, with nothing overlapping | Built: a picture of every tab and dialog looked at. A folded ribbon group opens again where the room allows, and a short panel's buttons never lie on its rows. What is a matter of taste is with the owner | Review |
| UI-13 ✓ | Report a problem that goes somewhere | Built: **?** ▸ **Report a problem** shows the whole text first, with nothing of the project in it but what is typed, and opens it as an issue on GitHub or copies it | Review |
| UI-14 ✓ | Guides with pictures and links between them | Built: a link in Help opens the guide it names at its heading, and **Back** returns; the quick start, drawing, wires, references, connectors and panel layout guides have pictures, all retaken by one command. The other guides are still text alone, and their command lines still stand among the words | Design |
| UI-21 ✓ | Checks shows its **Show** filter once, and its Page column is wide enough for a reference | Built | Use |

**Settings**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SET-2 ✓ | A short everyday settings list, with the rest behind Advanced | Built: **Everyday** holds fifteen settings, each the one of its own page; a search finds every setting; Settings opens where it was left. A project's length unit cannot be chosen anywhere yet, so it is not in the list | Review |
| SET-4 ✓ | Project details that print: title, site, company, customer and project number, each with one name, one box and a place in the title block, where you see and choose what fills each field | Built: a picture of the title block in **Settings ▸ Project info** with each field lit where it prints | Design |
| SET-11 ✓ | User fields: up to five for each type of object (device, cable, enclosure, loose item, page), named in Settings for the company or the project, and filled in on each object | Built. Wires and locations have none | Owner |
| SET-6 ✓ | Which fields are required, set in Settings, Checks | Built, the project's own details too; **Require none** turns them all off | Design |
| SET-7 ✓ | Every built-in look editable as a default: title block rows, cover sizes, strip look, line weights | Built: the title block's rows and columns, the cover, report tables, strip pages, and the lines of cables, busbars and junction dots, for the project or the company. The boxes of the network and PLC node pages and the lines on panel pages are still fixed | Owner |
| FIL-36 ✓ | ECAD keeps a copy of each project, one a day, for the last seven days it was opened, in its own folder on this computer; a file that cannot be read offers them, with their dates, and opens one as a new file | Built | Owner |

**Agents**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| AGT-1 ✓ | One editor at a time: while an agent works it has control and you look on, until you press **Take back control** | Built: control passes with its first change, and comes back when it is done, quiet for a minute or gone | Owner |
| AGT-2 ✓ | An agent gets typed replies, and a refusal as a kind as well as a sentence | Built: a failed call has a kind from a closed list of eight beside its sentence, and every command offered has the schema of its reply. A rule that has only a sentence is `not_allowed` | Design |
| AGT-3 ✓ | An agent can recover unsaved work of more than one change | Built: it is put back by itself when the project opens | Use |
| AGT-7 ✓ | A command line for scripts, under the same rule: one program writes at a time | Built: `ecad-mcp --script` runs a list of commands from a file or stdin, answers in JSON lines, and its exit code says how it ended | Owner |

**Files, history and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-39 ✓ | New projects go in an ECADCraft folder in your Documents, on Windows, Linux and macOS alike; a setting changes it | Built | Owner |
| FIL-40 ✓ | Project files end in `.ecadproj`; libraries stay `.ecadlib` | Built. PTC Creo Schematics uses the ending before it for wire lists | Owner |

### In parallel: the 3D link

Work of its own beside the releases, one after the other, on the machine that has SolidCraft.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-32 ✓ | In the 3D program, three steps: **Pull** the devices and tags from ECAD, as data, into the design of a finished cabinet, again whenever ECAD changes, without touching what is in 3D; **Assign** a tag to a 3D component, one of your own or from its library; **Push** the drawing, with where each stands, its size and its part, for ECAD's **Update from 3D** (PAN-31) | All three are there. **Import/Refresh** brings the data and draws nothing; again, it brings it up to date and names what is new or gone. **Assign/Unassign** gives a part to a device, the mounting plate, the door or the enclosure, one at a time or all that are called as in ECAD, and **Make box** makes a box for a device with no model. The list does not follow an undo or an opened design by itself, as SolidCraft gives such a run too little time: Import/Refresh does. Going to a part inside the cabinet hides the door and the enclosure, which is a step to undo, as SolidCraft has no other way for a plugin. **Export** writes the drawing as a file that **Update from 3D** takes, with what is left out by name. The first update asks once for each rail and trunking run ECAD has already whether 3D's takes its place. A panel stays in SolidCraft's list until its file is deleted by hand, and a copy of a project made with Save As shares the original's subfolder | Owner |
| FIL-41 ✓ | A panel laid out in 3D arrives as ordinary panel items: each device's place, its rails, trunking, plate and door, and one view for each part, stored once. An update records only what changed, so every old step can be shown and nothing is dropped. No drawing is kept. Dimensions, tags and notes are added in ECADCraft. **Detach** leaves a normal layout. A DXF placed by hand stays, as a plain background with no link to devices | SolidCraft writes all of it to a file (**Export**) and the command `panelfrom3d` takes it into the project; `paneldetach` leaves a normal layout. A layout page draws each device with its view, and the window does all of it. It is the only way back from 3D. A DXF is placed by hand on any page, from the window, by command or by an agent, and is a background only. Tried on a panel of 12 devices: 0.05 MB once, then about 110 bytes for a device moved. A door device's cut-out is drawn at the middle of its box, which for some makers' models is not the axis of the button: 0.7 mm beside it on two tried | Owner |
| PAN-31 ✓ | **Update from 3D**, one button: it reads the drawing and what changed in 3D, brings the moves across to the panel in ECAD, shows a changed size or part to accept (they change the BOM), asks which side to keep where both changed, does it all in one undo step and then runs the checks. Only when pressed, never by itself | Built, in the window and as commands, with the checks | Owner |
| PAN-11 ✓ | Drawing back from 3D: hover and click a device, go to it from its symbol, tags on or off, dimensions, export again ([brief](archive/README.md#designs)) | Built, all of it on the ordinary layout page: a device drawn from 3D is hovered, clicked, labelled and dimensioned as any other, the wheel goes from its symbol to its place on the panel and back (a terminal's goes to its strip plan), and **Export for 3D** takes the layout out again. From a device drawn on several pages the wheel goes to the first other one; **On panel** in the lists always goes to the panel | Owner |

### Release 0.3.0: the app mostly complete

A real job from the first page to an issued book and a tested panel, with no half-built parts and no new features. It is ready when:

- every item of the 0.2.x releases above has its `✓`, or was moved by the owner;
- the reference pack is redrawn once more, and the full test gate passes. The owner's full trial, a real job from start to finish, follows the tag;
- every step still slower than its [recorded figure](reference/benchmarks.md) has been reviewed with the owner (TOOL-18);
- the branch that leaves CADCraft is merged, and the repository is reorganised once: no seam, ECAD at the root, without the CADCraft
  workspace or its documents, licence and copyright notices kept. Full testing follows;
- the project file is converted to its compact form (FIL-5). It may still change after that, and an older file need not open, until
  [the format is fixed](#when-the-format-is-fixed) in 0.6.0.

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-3 ✓ | ECAD stands on its own: the branch that leaves CADCraft merged, and the repository reorganised once ([brief](archive/README.md#briefs)) | Built | Owner |
| TOOL-4 ✓ | Every README read and brought up to date, with new screenshots and diagrams | Built: the texts, the diagram of the crates and the pictures are up to date | Owner |
| TOOL-5 ✓ | Code follow-ups: typed errors in every crate, the crates kept apart ([brief](archive/README.md#briefs)), the agent server's window tests free their window, the wheel's screenshot helper runs again | Built: every library crate's errors are typed, or are words that a caller only shows; the seed of a new branch is passed in; a closed window's context goes with it, also when an agent worked in it; pictures of a test run are taken one at a time, as the graphics loader crashed otherwise; tests draw a cable's second end with `addreference`. The hash of a symbol definition stays in ecad-file | Design |
| TOOL-6 ✓ | A licence check on every dependency | Built: `cargo xtask licences` checks every package for Linux and Windows, and the notices of what is copied. Three exceptions stand in `licenses/allowed.json` with the owner's yes; the SolidCraft plugin's packages are not checked | Design |
| TOOL-13 ✓ | The field reference lists every stored field and the settled words, and a test keeps the two together | Built: `docs/reference/fields.md` gives each field's word in the project file, and a stored field without a line, or a line without a field, fails the tests | Review |
| TOOL-14 ✓ | A Restore or a merge is known in the history by a kind of its own, not by the words of its label | Built: a Restore is recorded as `restore`, beside `merge`, and an undo or redo is known by the step it goes back to | Design |
| TOOL-18 ✓ | The speed of the whole program reviewed with the owner: each step slower than its recorded figure is mended, or stands with its reason and the owner's yes | Built. On the large project, against 0.2.7: of 248 steps 81 are clearly faster. The I/O list read after a change went from 12 to 440 ms, because every report was worked out again; it now reads the PLC model alone, 24 ms, and all the reports together take 141 ms. Two are slower and accepted: the terminal strips built on opening 112 to 153, one wire taken off a net of 25 000 wires 48 to 119 | Owner |
| TOOL-19 ✓ | The tests of the agent's link to the window wait for the answer itself, not for 10 s of the clock | Built: only something that hangs meets the limit, 4 minutes. Why the group takes about five times as long on Windows as on Linux is not known | Use |
| TOOL-21 ✓ | GitHub's check builds and tests the SolidCraft plugin when it changes | Built: a pull request that changes the plugin builds, checks and tests it and makes its package. The end-to-end tests need SolidCraft, so they still run by hand | Found on the PC |
| TOOL-22 ✓ | `cargo xtask` works on the checkout it is run in and names that folder, also when two checkouts share a build folder; outside a checkout it refuses | Built | Found on the PC |
| TOOL-23 ✓ | The build steps in the guides are right: Quick start and the build guide no longer go into an `ecad` folder, which is gone, and `cargo xtask` with no command lists `readme-shots` and `guide-pictures` and names the localization guide | Built | Found reading the READMEs |

**Files, history and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-5 ✓ | The project file is converted from readable records to a compact form that is not read by eye ([brief](archive/README.md#briefs)). Several encodings and compressions are measured on the large project, for size, opening and saving, and the best is taken. The inspector's Raw and Readable views still show everything in the file, with the size of each part before and after | Built. Steps, snapshots and the recovery journal are in a compact form of ECAD's own ([file format](reference/file-format.md#the-compact-form)), and old steps are packed together, 64 to a block: the large project's file is 16.8 MB, 134.7 at the start. The inspector's Raw and Readable views show every record, each with its two sizes, and [a table](developer/debugger.md#what-a-file-is-made-of) says what a file is made of, in the file and as JSON | Owner |
| FIL-42 ✓ | A step in the history stores only the fields it changed, with their old and new values, for every kind of object. Undo, compare, merge and the inspector's Raw and Readable views work as before. Measured before and after on the large project, with FIL-5 | Built. On the large project the changes of objects take 8.1 MB of the file, 20.8 before (as readable text 9.4 and 40.6); the whole history takes 99.0 MB, 107.2 before. What is left is objects made and removed, and one record for each step. The file on the disk is as large as before (134.7 MB): what is saved is free room in it. Verify and a merge's first preview take longer; the figures are in [the benchmarks](reference/benchmarks.md#the-project-file-by-kind-of-record) | Owner |
| FIL-48 ✓ | Undoing and redoing over a thousand steps after a power cut is as quick as it was | Built: each undo and redo searched the history again for the edit it is about, to tell a Restore or a merge from an edit; now each older step is read once. On the large project, reopened after 5,000 undos, a redo and the undo after it took 0.4 s each; now only the first step does, and those after it about 0.05 ms, 62 ms at worst. That first one took 0.2 ms before a Restore had a kind of its own | Found building FIL-42 |

**Wiring and reports**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| REP-32 ✓ | Changing a field of a part, such as its supplier, leaves everything else on the strip that uses it: its end plates, brackets and other part lines stay on the BOM | Built: a field set on the part of a terminal, a terminal type or an accessory took the strip's own part lines off, and said nothing | Use |
| WIR-92 ✓ | Where several cables' screens or cores join at one shell or pin, the wire list and every other list give each the two ends its own cable has, and the label on each side of the joint names the cable that runs there | Built: they were paired in an order of their own, so a screen could be listed to a connector its cable does not go to, and the label on both sides of a joint named one cable. Two cables' screens between the same two shells, and cables in a ring, are still one short, as a net has one wire fewer than its points | Use |

**Built with 0.3.0, from later releases**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-42 ✓ | The network page prints in the drawing's language | Built | Found building FIL-36 |
| UI-38 ✓ | One top bar, on Windows and on Linux: the line with ECAD, File, the project, the search and Help is the window's own top bar, with minimize, maximize and close at its right end, and the near empty bar above it goes. To check: snapping to the screen's edges and the Snap menu, resizing at every edge, a taskbar that hides, two screens of different scale, a second window and the dialogs, closing while saving; on Linux also a tiling desktop, where the desktop keeps its frame | Built on Windows and on Linux ([how](user/workspace.md)), with resizing at every edge and corner. A tiling desktop on Linux keeps its frame. Not tried by hand yet: a tiling desktop, KDE, and two screens of different scale | Hand |
| FIL-27 ✓ | Merging two branches that each drew the same connector pin, its mate drawn, works out the nets right | Built | Use |
| PAN-27 ✓ | A supply derated by a worked-out inside temperature says when that temperature rests on the known loads only | Built | Use |
| PAN-30 ✓ | Labels on a panel layout from the ribbon: **Tag**, **BOM ref** (the number of the device's row on the BOM, which gets an **Item** column) and **Auto place** for all devices; each inline, with a leader or in a balloon, dragged by hand and then left where it is. No part number on the panel page. Stores where a label was put ([design](design/panel-labels.md)) | Built | Owner |
| PAN-25 ✓ | Power counts a breaker's loads by its poles: the most loaded line against its rating | Built | Use |
| PAN-26 ✓ | Heat says when it rests on the known loads only | Built | Use |
| CHK-18 ✓ | A terminal drops off **Unconnected** as soon as a wire lands on any side of it | Built, with those a jumper bar joins to it, and an open line takes the name of a wire landed where it starts | Review |
| CHK-19 ✓ | Erasing a symbol a wire lands on takes its net off the count of nets with no number | Built: an edit tried and taken back leaves the nets as they were kept, so Checks still knows them | Review |
| WIR-44 ✓ | On **Wiring ▸ Potentials**: a **Check** tick per potential, on unless cleared, leaves that potential out of the checks on supplies and joins (its short circuits, voltage and volt drop), and the table shows which are left out. And a split-phase supply (120/240 V 60 Hz, Japan's 100/200 V, the 110 V site supply of 55-0-55 V) typed, read and among the usual ones, so a load between its two lines has a volt drop. And whether a potential follows the incoming supply is kept as such, not read from its voltage being the same | Built | Owner |
| SYM-26 ✓ | The number of a normally closed contact's upper connection point prints clear of the contact | Built | Use |

## Released

### v0.3.3, December 2026

Tagged `ecad-v0.3.3` on `dev`; the build reports `0.3.3`. It holds 0.3.1, 0.3.2 and 0.3.3, all that has a `✓` under those three headings.
Record version 18. The slow tests, the full set on Windows and a trial by hand were not done before the tag.

### v0.3.0, December 2026

Tagged `ecad-v0.3.0` on `dev`; the build reports `0.3.0`. The app mostly complete: all that has a `✓` under the 0.2.8 to 0.3.0 headings above.

- **The file:** saving is automatic, with a recovery journal; project files end in `.ecadproj` and are kept in a compact form, about an eighth
  of the size on a large project. Opening, editing and the lists are quick on a project of 25,000 wires.
- **Drawing and wiring:** the ribbon gone through tab by tab, multi-wire, cables and their screens, terminals and connectors by type, PLC cards with
  an I/O list and an I/O test sheet.
- **Panels and 3D:** every side of the enclosure, fitted plates, drilling drawings, the depth view, and Update from 3D with the SolidCraft plugin.
- **The app:** one top bar on Windows and Linux, Home with pictures, light and dark themes, the guides in Help.
- **The code:** ECADCraft stands on its own, without the CADCraft workspace.
- **Format:** record version 15. Files of earlier versions do not open.

### v0.2.7, December 2026

Tagged `ecad-v0.2.7` on `dev`; the build reports `0.2.7`. Full parity with the reference pack, for a person and for an agent.
[Brief](archive/plans/release-0.2.7.md).

### v0.2.6, December 2026

Tagged `ecad-v0.2.6` on `main`; the build reports `0.2.6`. [Brief](archive/plans/release-0.2.6.md).

- **Drawing:** wires that carry their data (potentials, sizes, colours, a wire panel), orthogonal wires that go
  round symbol bodies, movable tags, drawings at printed density, the isolator and motor-breaker symbols, the
  grid, snap, ortho and connection-point toggles.
- **Data:** cables made up in their cores, terminal clamps, the locations and functions editor, PLC racks and
  cards from the table, panel layout footprints.
- **Pages and files:** reports as pages of the book, system file dialogs, Home with a standard on New, a sample
  project, and the Saving guide in Help.
- **Format:** record version 11.

### v0.2.5, December 2026

Tagged `ecad-v0.2.5` on `main`; the build reports `0.2.5`. [Brief](archive/plans/release-0.2.5.md).

- **Features:** a recovery journal for unsaved work; typed agent reads, `connectpoints` and dry runs; the panel
  layout page (enclosure, plate, door, devices at size); DXF export; power, enclosure heat and the potentials editor;
  the SolidCraft link (export for 3D, drawing from 3D) and the SolidCraft plugin that builds the panel; French and
  German; the agent panel and its status in the app.
- **UI:** a new title bar and Home, a ribbon per workspace, nine workspaces (Ctrl+1 to Ctrl+9), Settings as a
  floating panel and built-in Help.
- **Format:** record version 6.

### 0.2.1 to 0.2.4

Built on `dev` on the way to 0.2.5: the device-first model, page types, front pages and the title block editor, the PLC signal
list, rating checks, the cable manager, and two tidy-up releases.

### v0.2.0, 14 November 2026

Tagged `ecad-v0.2.0` on `main`. That build still reports `0.1.0-dev`; versions follow the tag from 0.2.5.

- **Engine:** a live MCP bridge, so an agent can draw in the running app; multi-level terminal blocks;
  connector devices with mating halves; PLC racks, cards, channels and an I/O list; graphical terminal-strip
  pages; a complete BOM; the symbol builder; continuation references; the style model with wire types.
- **UI:** a calm shell with one bar at each edge, panels that pin or float, inspector tabs, a page well,
  and the Draw, Project, Library and Publish workspaces.
- **Measured:** recreating a real 43-page drawing pack went from 12 to 34 recognisable pages.
