# ECAD roadmap

**The one list of what is planned, open or put off.** If work is not here, it is not planned. A brief in [briefs/](briefs/README.md)
says how an item is built; it never holds an item this page does not.

## How this page is kept

- **Every item has a number that never changes,** also when it moves to another release. Lanes, commits and pull requests name it.
- **The mark after an item's number says how far it is:** none, not started; `W`, built and in the current wave, not in `dev` yet;
  `✓`, done and in `dev`. The row stays, and the user guide says what the app now does. Half built has no mark: the "Today" column
  says what is missing. An item built as part of another is under
  [Joined](#joined), and one decided against under [Dropped](#dropped). Items finished before 24 December 2026 are not listed.
- **When something is put off, found missing or asked for, it is added here the same day,** in a release or under
  [Deferred](#deferred). A "later" note in a brief, a lane's log or a pull request does not count.
- **A release is not tagged while it has rows without a `✓`.** Each is built, or moved to a named release by the owner.
- A button that is greyed in the app has a row here, or it goes.
- **From** says where an item came from: the owner, the approved design, using the app (tests, reference drawings, hand trials), or the
  review of December 2026. A new number is the next free one of its area.

## In progress

**0.3.0** is built: every item up to its heading below has its `✓`. The owner's full trial comes next, then a review of what it finds and
of this page; the work after it starts with 0.4.0. The live list of work is the
[open pull requests into `dev`](https://github.com/convyares-FCSL/ecadcraft/pulls?q=is%3Apr+is%3Aopen+base%3Adev). Releases are
tagged on `dev`. To take an item on, ask in Discussions › Proposals first.

## The plan at a glance

| Release | What it finishes |
| --- | --- |
| 0.2.7 | Drawings you can trust |
| 0.2.8 | Saving, and the file |
| 0.2.9 | Devices, parts and the BOM; terminals; wires and cables |
| 0.2.10 | PLC, network and the I/O test sheet |
| 0.2.11 | Drawing tools, pages and title blocks |
| 0.2.12 | Panel layout, power and heat |
| 0.2.13 | Reports, revisions, printing and sharing |
| 0.2.14 | The window, settings, Home and the themes |
| 0.2.15 | Kept free for what real jobs find |
| **0.3.0** | **The app mostly complete: the alpha** |
| 0.4.0 | Libraries, parts and standards |
| 0.5.0 | Manufacturer data, and the first public release: the beta |
| 0.6.0 | Looked into then: ECADCraft on macOS and in a browser |
| [Deferred](#deferred) | Agreed ideas for after 0.5.0 |

**What decides where an item goes:** would the app feel unfinished at 0.3.0 without it? Then it is in a 0.2.x release. Libraries, parts and
makers' data have releases of their own, also when they add to the file.

### What runs at the same time

A wave takes up to four lanes, each in a release of its own, because each release is one part of the code. A lane works down its release in
order, and one that finishes takes the next release. What touches the whole app goes first and alone.

| When | What |
| --- | --- |
| First, alone | The move of the repository, then what is left of 0.2.9 and the renames (WIR-28, PLC-18) |
| Then side by side | 0.2.10 PLC; 0.2.11 drawing; 0.2.12 panel; 0.2.13 reports |
| As lanes come free | 0.2.14, then 0.3.0 |
| Beside them | The 3D link, then the website |

- **New stored fields go through the format lane.** A lane says what it must store; the format lane adds it all, and the record version moves
  once per release. Until then the lane builds its items that store nothing new.
- **Shared files** (the ribbon table and the app's texts) are changed in small commits and merged daily.
- **Agree the look first** with the owner for a new screen or tool, a few at a time, so lanes do not wait in a queue at the end.

## Settled

These hold until the owner changes them here. A review, a lane or a new idea does not reopen them; it adds an item below, and agreed work keeps
its place.

- **The order:** the releases above, with 0.3.0 as the app mostly complete, 0.4.0 for libraries and 0.5.0 for makers' data. The first public
  release is most likely 0.5.0.
- **The name** is ECADCraft.
- **An independent, open source app** under MIT or Apache-2.0. It works alongside SolidCraft through the panel exchange file, and does not become
  a plugin or a part of another app.
- **ECAD leaves CADCraft beside the 0.2.x releases,** and the repository is reorganised once, at 0.3.0.
- **No backward compatibility before the first public release,** and always after it.
- **Parts and symbols come from library files,** never built into the program.
- **The reference pack shows what the app must be able to do;** it is not the standard, and the app is never made worse to match it.

## Who it is for

A small production team, or one electrical designer, who has to design and release a panel without the resources a
mechanical department has. The promise: a small panel, drawn, checked and issued in a day, with a drawing the
workshop can trust. Draw first and choose the parts later; one file; no database and no server.

What follows from it:

- **Right before broad.** A drawing that is wired wrong and looks right is the worst fault the app can have. Circuit
  checks are a main feature.
- **Real jobs lead.** The owner draws real jobs in it, and what slows them down goes to the top of this list.
- **The first public release is most likely 0.5.0**, once the libraries hold the common manufacturers' parts and
  cables. From that release on, every version opens the files of every earlier public one. Before it there is no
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

## Release 0.2.7: full parity

A person through the UI and an agent through MCP can each recreate the reference drawing pack faithfully. Its features are built;
the rest made its drawings trustworthy. Brief: [release-0.2.7.md](archive/plans/release-0.2.7.md).

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-1 ✓ | The full test suite green, the memory the tests use explained, and the reference pack redrawn and compared as circuits ([brief](archive/plans/release-0.2.7.md#before-the-tag)) | Built: the full suite passes on Linux and Windows. The tests kept their windows; they free them, and the largest test program went from 6.1 GB to 0.6. The pack is redrawn by script with no wiring fault; six labels on the BOM differ | Review |

## Release 0.2.8: saving and the file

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

## Release 0.2.9: devices, terminals and wires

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

## Release 0.2.10: PLC, network and tests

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

## Release 0.2.11: drawing and pages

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

## Release 0.2.12: panel, power and 3D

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

## Release 0.2.13: reports, issue and share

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

## Release 0.2.14: the window, settings and first impression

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

## In parallel: leaving CADCraft

ECAD's life as a CADCraft fork ends here ([brief](archive/README.md#briefs)). ECAD has a canvas crate of its own, based on
CADCraft's work: the drawing, snaps, grips, selection, the command prompt and the editing commands ECAD uses, and nothing else. DXF,
PDF and printing are on the shared `craft-libs` crates, and CADCraft's code is out of the repository. What is left:

- **The repository is put in order,** once: the folders moved, a README in each, then a new repository with ECAD's history.
- **Attribution and licences** of everything carried over are kept.

## In parallel: the 3D link

Work of its own beside the releases, one after the other, on the machine that has SolidCraft.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-32 ✓ | In the 3D program, three steps: **Pull** the devices and tags from ECAD, as data, into the design of a finished cabinet, again whenever ECAD changes, without touching what is in 3D; **Assign** a tag to a 3D component, one of your own or from its library; **Push** the drawing, with where each stands, its size and its part, for ECAD's **Update from 3D** (PAN-31) | All three are there. **Import/Refresh** brings the data and draws nothing; again, it brings it up to date and names what is new or gone. **Assign/Unassign** gives a part to a device, the mounting plate, the door or the enclosure, one at a time or all that are called as in ECAD, and **Make box** makes a box for a device with no model. The list does not follow an undo or an opened design by itself, as SolidCraft gives such a run too little time: Import/Refresh does. Going to a part inside the cabinet hides the door and the enclosure, which is a step to undo, as SolidCraft has no other way for a plugin. **Export** writes the drawing as a file that **Update from 3D** takes, with what is left out by name. The first update asks once for each rail and trunking run ECAD has already whether 3D's takes its place. A panel stays in SolidCraft's list until its file is deleted by hand, and a copy of a project made with Save As shares the original's subfolder | Owner |
| FIL-41 ✓ | A panel laid out in 3D arrives as ordinary panel items: each device's place, its rails, trunking, plate and door, and one view for each part, stored once. An update records only what changed, so every old step can be shown and nothing is dropped. No drawing is kept. Dimensions, tags and notes are added in ECADCraft. **Detach** leaves a normal layout. A DXF placed by hand stays, as a plain background with no link to devices | SolidCraft writes all of it to a file (**Export**) and the command `panelfrom3d` takes it into the project; `paneldetach` leaves a normal layout. A layout page draws each device with its view, and the window does all of it. It is the only way back from 3D. A DXF is placed by hand on any page, from the window, by command or by an agent, and is a background only. Tried on a panel of 12 devices: 0.05 MB once, then about 110 bytes for a device moved. A door device's cut-out is drawn at the middle of its box, which for some makers' models is not the axis of the button: 0.7 mm beside it on two tried | Owner |
| PAN-31 ✓ | **Update from 3D**, one button: it reads the drawing and what changed in 3D, brings the moves across to the panel in ECAD, shows a changed size or part to accept (they change the BOM), asks which side to keep where both changed, does it all in one undo step and then runs the checks. Only when pressed, never by itself | Built, in the window and as commands, with the checks | Owner |
| PAN-11 ✓ | Drawing back from 3D: hover and click a device, go to it from its symbol, tags on or off, dimensions, export again ([brief](archive/README.md#designs)) | Built, all of it on the ordinary layout page: a device drawn from 3D is hovered, clicked, labelled and dimensioned as any other, the wheel goes from its symbol to its place on the panel and back (a terminal's goes to its strip plan), and **Export for 3D** takes the layout out again. From a device drawn on several pages the wheel goes to the first other one; **On panel** in the lists always goes to the panel | Owner |

## Release 0.3.0: the app mostly complete

A real job from the first page to an issued book and a tested panel, with no half-built parts and no new features. It is ready when:

- every item of the 0.2.x releases above has its `✓`, or was moved by the owner;
- the reference pack is redrawn once more, and the full test gate passes. The owner's full trial, a real job from start to finish, follows the tag;
- every step still slower than its [recorded figure](reference/benchmarks.md) has been reviewed with the owner (TOOL-18);
- the branch that leaves CADCraft is merged, and the repository is reorganised once: no seam, ECAD at the root, without the CADCraft
  workspace or its documents, licence and copyright notices kept. Full testing follows;
- the project file is converted to its compact form (FIL-5). It may still change after that, and an older file need not open, until
  [the format is fixed](#when-the-format-is-fixed) in 0.5.0.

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

## Release 0.4.0: libraries, parts and standards

What you draw with comes from libraries anyone can write and share. `.ecadlib` is readable text (a folder of small TOML files, CSV for
large tables), validated by a checker and versioned by content; a project keeps its own copy of what it uses. Parts live in separate files
(EU, US, a company's own), never built in. All symbols are independently authored; no standards database is reproduced. Where each
manufacturer's data comes from, and whether it may be shipped, is settled first.

**First:** SYM-4, SYM-5, then the symbols group by group (SYM-1, SYM-7); the rest is built on them.

**Libraries and symbols**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-4 | Symbols and terminal types come from library files (`.ecadlib`) to open, share and update from, with a notice when one has a newer version; the program ships none of its own. A project lists the terminal types it offers, and an edited terminal symbol keeps its type on the strip. A library also holds cables, manufacturers' parts, reports and styles: the ISO, the US and a company's own standard are each built this way | In the code | Owner |
| SYM-5 | Layered standards: a neutral base, then IEC or US, then a company's own, picked by name in Settings. The standard brings the rest with it, not a setting for each: IEC is mm, A sizes and IEC symbols; US is inches, US paper sizes and US symbols; a company's is what it chooses. Every length typed or read on a page follows: spacing, snap, grid, distances | IEC only. A project's file already says mm or inches and the drawing follows it in part; the window writes mm in about 25 places | Owner |
| SET-1 | A UK, an EU, a US or a company style to start a project from: pick one, add a logo, draw. It is a library file (SYM-4), with the differences shown before it is applied ([brief](briefs/README.md)) | Not built | Review |
| SYM-7 | Symbols built out and reviewed group by group against real drawings, each one's defaults decided then: whether it has polarity and which point is +, pass-through, what a point takes | Not built | Owner |
| SYM-9 | US style: symbols and tag letters, a grid right in both inch and millimetres, and ladder pages (two rails, numbered rungs, references by line number) | Not built | Owner |
| SYM-10 | The parts catalogue: choose a part, cables included, and its data fills in (manufacturer, supplier, description, pack sizes, links); filtered by poles, contact, standard and manufacturer. What is typed on a device is its override, and blank is as the part says | **Library ▸ Parts** lists the parts the project uses | Owner |
| SYM-11 | A part sets its device's ratings and size, terminal types and PLC channels included, and a check shows a typed value that differs ([brief](briefs/README.md)) | Not built | Owner |
| REP-31 | A report of your own (its data, columns, headings, filter, sort and group) kept in a library and used in other projects | A report belongs to its project | Owner |
| REP-33 ✓ | Comparing two revisions names every value of a device that changed, with what it was and what it is: a breaker's poles, current, curve and breaking capacity, a coil's voltage, a motor's power, a connector's pins | Built: a changed value was listed as "Type", with nothing under Was and Now | Use |
| SYM-13 | Snippets: a saved piece of circuit, such as a motor starter, to place again | Hidden | Design |
| SYM-14 | Builders and templates: build a device with its symbols and parts from a few answers | Hidden | Owner |
| SYM-17 | Cordsets: a cable with its connectors as one part | Not built | Owner |
| SYM-19 | A house border and five example projects, opened from **Samples** on Home: a motor with its safety circuit first, then power with drives, 24 V with UPS, PLC, safety | None yet. A sample is a file and its entry in `samples/`, no code | Owner |
| PLC-44 | Every PLC card of the library drawn and looked at sheet by sheet against the manufacturer's own terminals, Siemens and Beckhoff first, on the grid of PLC-43 | No card is checked against a manufacturer's | Owner |
| PLC-38 | A symbol you draw can say it is a PLC slot; its type is chosen on the slot | Only a symbol made with **Edit symbol** on a built-in; any other is a general device | Found by the PLC lane |
| SYM-1 | The everyday symbols still missing: emergency stop, safety relay, drive, plain earth, earth rail, earth point with several screws, coaxial connector. Each is found by its everyday name, its text places use the part's names, and its default rating is typed | Not built | Review |
| PAN-34 | Cabinets bolted together, in one 3D design: each keeps its own location and layout page, and the design is pulled and pushed as one | A design holds one cabinet | Owner |

**The code**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-16 | Comments that say what the code does or why, in plain professional words: no filler, no history of who did what when. One pass over all of them, then a check that keeps it so | Not checked | Owner |
| TOOL-26 | GitHub's checks give no warning about an old Node.js: `actions/checkout` moves to a current version, and every other pinned action is looked at. Before each release, a full run's warnings are read and any old action is updated. Straight after 0.3.0 | `actions/checkout` v4 asks for Node.js 20, which GitHub is retiring; it runs on 24 with a warning | Owner |

**The browser and page numbers**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-39 | The browser's head on one line: the search beside its three icons, and no **Renumber pages** button there | The search has a line of its own under the icons, and the # renumbers | Owner |
| UI-40 | One standard question, **Are you sure?** with **Yes** and **No**, before any command that changes a lot at once. **Renumber pages** is the first to ask it; others join as they are found | One press renumbers every page | Owner |
| UI-41 ✓ | Only the person changes workspace. Draw and Panels each keep a page of their own: picking a page of the other one, stepping the pages, adding or deleting a page, undo and an agent never switch. A workspace with no page to show has its empty screen ([how](user/workspace.md#the-workspaces)) | Built. **Go to**, a link and Search commands go to the workspace of what they show | Owner |
| PAN-41 | The folder for the 3D link is a setting, beside the folders for projects in **Settings ▸ Projects and copies** and set the same way, with today's folder as the default. The card in **Panels ▸ 3D** goes on showing it, with **Copy**. When it changes, ECAD says that SolidCraft has to approve the new one: remove the plugin, install it again | The folder is always `ECADCraft/3D link` in the home folder; some want another drive | Owner |

**The website, the videos and the icon**, straight after 0.3.0; the owner is asked first about the web page and the icon

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-8 | A one-page website (who it is for, what it does not do, how it differs from other free tools, how AI is used and checked), three short videos (a first circuit, a cable and a strip, issuing the PDF), and the app's icon | Not built | Owner |

## Release 0.5.0: manufacturer data and the first public release

Real makers' data, and the app given to people we don't know, marked as a preview.
It also holds what is wanted later and has no release yet: such a row says so, and the first public release does not wait for it.

**PLC and network**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PLC-42 ✓ | The network page prints in the drawing's language | Built | Found building FIL-36 |
| PLC-14 | Tag tables exchanged with TIA Portal and TwinCAT in their own formats, and the drawing compared with the PLC project: what differs is listed, and each change is taken or left | CSV only; nothing of an imported table is kept, so nothing is compared | Owner |
| PLC-16 | Nodes and slots built from a PLC hardware configuration; AutomationML, which TIA Portal and TwinCAT both write, is the format to read first | Not built | Design |

**Libraries and symbols**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-20 | Manufacturers' parts, cables, device templates and device pictures | Generated fronts | Owner |
| SYM-27 | **Panel symbols** in the symbol builder: a part's front as it stands on the panel, with its real size, its terminals each in their place, how it mounts and the room it needs. Kept in a library with its schematic symbol and its manufacturer's part (SYM-20), so a part can be added from its panel symbol as well as from its schematic one | A device on a layout is a box of its size, with a generated front or a picture from 3D, and no terminals; the builder makes schematic symbols only | Owner |

**Project and tests**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-7 | An installer built on GitHub and tried on a PC with no developer tools, with nothing of the builder's machine in it, the Microsoft runtime it needs included, every licence listed and in the package (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `licenses/`, the fonts' own; SolidCraft's notice in the plugin's package), and signed if a free signing scheme accepts it | A release build command | Review |
| UI-16 | French and German checked by people who speak them, guides included, with no English left on the screens | Drafts | Owner |
| TOOL-17 | Three outside people draw a page before the first public release | Not done | Owner |
| TOOL-20 | After the first public release, plugins: others can add to the app without its code being changed. A design agreed with the owner comes before any building: what a plugin may reach (only the app's own commands, the folders a person approves, no network), what the person is shown when it is installed, forms and panels drawn by the app, one undo for each run, limits on memory and time | Not designed. The lessons of building one for SolidCraft are the start | Owner |
| UI-25 | A ribbon tab of one's own, with the buttons a person picks; looked into with the plugins (TOOL-20), after the first public release | Not built | Owner |
| UI-36 | A learning path: short lessons in the app, one after the other, from a first circuit to a finished panel, on the sample projects (SYM-19) | Not built; Quick start and the guides | Owner |
| UI-37 | More themes: high contrast, and a warm one with a cream page; the themes people commonly use elsewhere are looked at first, and the colours are our own | Light, dark and full dark (UI-1) | Owner |
| UI-4 | An editor in its own window, for a second screen: the drawing on one, and Devices, Terminals or any other list on the other | Not built | Owner |
| UI-38 ✓ | One top bar, on Windows and on Linux: the line with ECAD, File, the project, the search and Help is the window's own top bar, with minimize, maximize and close at its right end, and the near empty bar above it goes. To check: snapping to the screen's edges and the Snap menu, resizing at every edge, a taskbar that hides, two screens of different scale, a second window and the dialogs, closing while saving; on Linux also a tiling desktop, where the desktop keeps its frame | Built on Windows and on Linux ([how](user/workspace.md)), with resizing at every edge and corner. A tiling desktop on Linux keeps its frame. Not tried by hand yet: a tiling desktop, KDE, and two screens of different scale | Hand |
| FIL-45 | A review of import and export with other CAD systems: which formats, what each brings over and what is lost. First to try: an agent given a PDF of the old drawings draws them again in ECADCraft, so that no format need be read | A title block is read from a DXF, and lists from CSV or Excel; pages go out as PDF and DXF | Owner |

**Routing**

One after the other. It needs more of the panel layout than there is today, so none of it is wanted before the first public release.

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-36 | **Auto route** on the panel layout: each device's terminals have their place on the layout first, from its panel symbol (SYM-27), then every wire takes a route through the trunking, shown and changed by hand | Not built; a device is a box there, with no terminals | Owner |
| PAN-19 | **3D route**: wires routed in the 3D model, their routes and lengths brought back to ECAD | Not built | Owner |
| PAN-4 | Trunking fill, and the wires inside each run, from the routes of PAN-36 or PAN-19 and never estimated | Taken out: it was guessed from the devices beside a run, since ECAD does not route wires | Owner |
| PAN-39 | Heat position by position along a terminal strip, to show a hot spot, from the figures of each terminal type | The project holds one heat loss for a whole strip. It needs, for each terminal type, the heat loss at its rated current and that current, and the current through every position, now known for fused ones only | Owner, from PAN-16 |

**Files, history and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-4 | Older and newer files: an older one is called older, never damaged, and is brought up to date; one from a newer app opens safely or says why not ([brief](briefs/README.md)). Sample files of each released version are kept to test it | Not built | Owner |
| FIL-19 | A written statement of what is fixed in the file format from this release on, with the words inside the file settled | Not built | Design |
| FIL-8 | A project keeps the look it was made with when the built-in defaults change ([brief](briefs/README.md)) | Not built | Owner |
| FIL-49 | **New project from an existing one**: its pages, standard and devices in a project of its own, with no history or revisions of the old one. What is emptied (job number, customer, dates) is agreed first | New project copies another's standard only; a file saved under another name stays the same project to ECAD | Owner |
| FIL-47 | Saving tried by hand on a real network drive: the cable pulled out while drawing and put back, with `Not in the file yet` shown meanwhile and everything in the file after | Tested by program only, on a folder that goes and comes back, and on a Windows share (FIL-2); there is no network drive to try it on | Owner |

**Reports and issue**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| REP-27 | An easy way to email or share a project or its PDF; how is agreed first | Not built | Owner |
| REP-30 | A stamp, as a rubber stamp marks a print: **Released for manufacture**, **For review**, **Void** or your own words, with the name and date, on one page or on every page of an issue, chosen in Release ▸ Publish | Not built. The watermark says only that a page is not released | Owner |
| DRW-24 | Single-line drawings: a page where a device already in the schematic stands as its single-line symbol, one device with two pictures. **From schematic** places it, **Busbar** draws one, **To schematic** and **Its row** go to the device on its page and in Devices | A Single-line page can be made and drawn on with the ordinary tools; nothing joins it to the schematic | Owner |
| TER-43 | A terminal list brought in from CSV or Excel, as device, cable, wire and I/O lists are | Not built | Owner |

**Checks**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-20 | A signal between two devices whose supplies do not share a 0 V is reported: a PLC input on one supply and its sensor on another reads nothing until the two are joined | Not built | Owner |

## When the format is fixed

From 0.5.0, the first public release, the project file is fixed: a release opens every file an earlier release from 0.5.0 on wrote. Until
then it may change, and older files need not open. It is fixed only when every item of
[the format release](archive/plans/release-0.2.8.md) is done:

- the codec decided and settled (`json/1` with its Zstandard setting, or `bin/1`);
- migration: an upcast layer, and a golden corpus of every released version that opens and verifies;
- snapshot chunks apart from the live model types, or declared a rebuildable cache with its own number;
- the invariant check of a loaded snapshot run in release builds, always or in the background;
- [versioned built-in defaults](briefs/README.md), and unparsable stored values shown as Checks
  rows;
- field-level modify ops as the stored form of typed fields; branches and merge fixed deliberately or marked
  experimental;
- [forward compatibility of stored words](briefs/README.md) decided;
- the salvage test: a file with damaged redb pages opens read-only at what verifies, or is refused, and never
  crashes;
- one written statement of what is fixed: records and ops, chunks, meta and the `.ecadlib` seams.

## Deferred

Agreed ideas for after 0.5.0. The owner places them; none is dropped.

**Agents**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| AGT-4 | A chat with an agent inside the app, with forms and choices drawn in it | Not built | Owner |

**The code**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| TOOL-25 | A full review of how the app is built: each job done in one place by one shared function or factory. Code written at different times often made its own version of the same thing; each is found, joined into one, and kept so by a check | Not started | Owner |
| TOOL-24 | An edit made while the reports are worked out off the window's thread costs no more than any other: today it first copies the project, 65 to 115 ms on the large project against 5 | Not built. The time in which it can happen is down from 430 to about 140 ms after an edit | Speed review; looked at in TOOL-25 |

**Files, history and format**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| FIL-21 | Checkpoints, Save a Copy As, and history that can be made smaller ([brief](briefs/README.md)) | On hold | Design |
| FIL-27 ✓ | Merging two branches that each drew the same connector pin, its mate drawn, works out the nets right | Built | Use |
| FIL-17 | When merging, see the page as on each side and the checks it causes, and merge into any branch | Not built | Design |

**Panel, power and 3D**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| PAN-27 ✓ | A supply derated by a worked-out inside temperature says when that temperature rests on the known loads only | Built | Use |
| PAN-30 ✓ | Labels on a panel layout from the ribbon: **Tag**, **BOM ref** (the number of the device's row on the BOM, which gets an **Item** column) and **Auto place** for all devices; each inline, with a leader or in a balloon, dragged by hand and then left where it is. No part number on the panel page. Stores where a label was put ([design](design/panel-labels.md)) | Built | Owner |
| PAN-25 ✓ | Power counts a breaker's loads by its poles: the most loaded line against its rating | Built | Use |
| PAN-26 ✓ | Heat says when it rests on the known loads only | Built | Use |

**Checks**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| CHK-3 | Fault protection: earth loop, short circuit, trip curves and selectivity | Not built | Design |
| CHK-4 | Three-phase balance, and the current in the neutral or 0 V conductor | Treated as one phase | Design |
| CHK-5 | Loads worked out from the devices, electronic protection channels, PoE and IO-Link counted as supplies, and a guided rating prompt | Not built | Design |
| CHK-18 ✓ | A terminal drops off **Unconnected** as soon as a wire lands on any side of it | Built, with those a jumper bar joins to it, and an open line takes the name of a wire landed where it starts | Review |
| CHK-19 ✓ | Erasing a symbol a wire lands on takes its net off the count of nets with no number | Built: an edit tried and taken back leaves the nets as they were kept, so Checks still knows them | Review |

**Wires and cables**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| WIR-44 ✓ | On **Wiring ▸ Potentials**: a **Check** tick per potential, on unless cleared, leaves that potential out of the checks on supplies and joins (its short circuits, voltage and volt drop), and the table shows which are left out. And a split-phase supply (120/240 V 60 Hz, Japan's 100/200 V, the 110 V site supply of 55-0-55 V) typed, read and among the usual ones, so a load between its two lines has a volt drop. And whether a potential follows the incoming supply is kept as such, not read from its voltage being the same | Built | Owner |

**Reports and issue**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| REP-20 | As-built and redline change log | Not built | Owner |
| REP-21 | Take on an old drawing from its PDF, with an agent proposing and you accepting | Not built | Owner |
| REP-17 | An issued folder with DXF, a zip and a transmittal | Not built | Design |

**Libraries and symbols**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| SYM-22 | KiCad: a circuit board as a device, and KiCad symbols brought in | Not built | Design |
| SYM-26 ✓ | The number of a normally closed contact's upper connection point prints clear of the contact | Built | Use |
| SYM-16 | Symbols that change with their pin count, and symbols inside symbols | Not built | Owner |
| SYM-18 | Current rating and volt drop from first principles, large and aluminium cables included, and a review of what standards data may be built in | The user's own tables | Owner |

Out of scope on purpose: hazardous areas, functional-safety calculations, 3D and automatic wire routing. 3D panel layout is done in
SolidCraft, through the panel exchange file.

**Drawing and pages**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| DRW-16 | A drawn table that stays a table, from a button | Command only, drawn as plain lines | Owner |

**The window**

| # | What you get | Today | From |
| --- | --- | --- | --- |
| UI-15 | Every control named for a screen reader, checked by using one | Partly | Review |

**PLC and network**

| # | What you get | Today | From |
| --- | --- | --- | --- |

## Waiting for the owner

Nothing. Answered on 25 December 2026: where new projects go (FIL-23, now FIL-39), the file's ending (FIL-24, now FIL-40), and the
app's icon (UI-18, now with TOOL-8).

## Dropped

Decided against, so nobody builds them again: terminal sides called inside and outside; a "generated on" date in the title
block; automatic wire numbers by default; Git merge drivers for project files; symbols matched to the reference pack's look; opening older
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
releases store (FIL-13: the file changes freely until 0.5.0), and snapshots kept apart from the program's own types (FIL-6: two copies of every
type to keep in step; looked at again only if old files need it once they have to open).

## Joined

Items now built as part of another, so their numbers are not used again.

| Item | Now in |
| --- | --- |
| PLC-2 | PLC-1 |
| PLC-29 | PLC-1 |
| PLC-15 | PLC-14 |
| DRW-15 | DRW-7 |
| DRW-32 | DRW-14 |
| DRW-10 | DRW-5 |
| DRW-29 | DRW-6 |
| DRW-30 | DRW-21 |
| DRW-25 | DRW-8 |
| SYM-25 | SYM-3 |
| SYM-2 | SYM-1 |
| SYM-23 | SYM-1 |
| SYM-24 | SYM-1 |
| PAN-22 | PAN-6 |
| PAN-20 | PAN-13 |
| PAN-23 | PAN-16 |
| REP-11 | REP-10 |
| REP-14 | REP-10 |
| REP-16 | REP-10 |
| REP-5 | REP-4 |
| UI-8 | UI-10 |
| UI-9 | UI-7 |
| SET-3 | SET-1 |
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
| TER-14 | SYM-4 |
| TER-42 | SYM-4 |
| SYM-15 | SYM-10 |
| SYM-12 | SYM-11 |
| SYM-8 | SYM-9 |
| DRW-28 | SYM-9 |
| FIL-3 | FIL-4 |
| FIL-11 | FIL-4 |
| PAN-9 | PAN-33 |

## Released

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
