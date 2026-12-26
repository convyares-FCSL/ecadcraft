# Panel layout in 3D

An enclosure's panel can be laid out in a 3D program: ECAD writes the enclosure and its devices to a **panel
exchange file**, the 3D program builds the panel from it, and what you laid out there comes back onto the panel's layout page. ECAD
itself draws nothing in 3D.

Words used here are in the [glossary](../reference/glossary.md). The file's contents are in the
[panel exchange file](../reference/panel-exchange.md) reference.

## Export for 3D

**Panels ▸ 3D** is where a panel goes to 3D and comes back. Its card shows the three steps, the state of the link and the **folder for the
3D link**. There is nothing to fill in: **Export for 3D**, in the ribbon, writes the panel to that folder, and
[**Update from 3D**](#update-from-3d) reads what the 3D program sent from it.

### The folder for the 3D link

There is one, for all your projects: `ECADCraft\3D link` in your home folder (`C:\Users\<you>\ECADCraft\3D link` on Windows).
ECAD makes it when you first open **Panels ▸ 3D** and never deletes it.

- **Approve it once in SolidCraft**, when you install the plugin. **Copy** on the card puts its path on the clipboard. A new
  project needs no new approval.
- Each project has a subfolder of its own, named for its title and part of its id (`Pump station 0a1b2c3d4e5f`). Two projects of the same
  title never share one, and a renamed project keeps the one it has, under the old title. A copy of a project made with **Save As** is
  the same project here and shares the subfolder: export again from the one you are working on.
- You may delete a project's subfolder; the next export makes it again. A panel is in SolidCraft's list as long as its file is there.
- **"Permission denied" on everything in SolidCraft** means that the approved folder itself has gone. Open **Panels ▸ 3D** or click
  **Export for 3D**: ECAD makes the folder again in the same place, and the approval holds as before.

### By command

A command names the file to write:

`panelexport {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.panel.json"}` writes enclosure `+CP1` to the file
and records nothing:

`Wrote +CP1 for 3D: 3 devices, 1 rail, 1 trunking run (1 without a size, no depth for -K01, 1 not in panel yet), C:/Panels/Line 3 +CP1.panel.json.`

A device whose size has no depth (typed from a front view) is named: the 3D program needs its depth. The file leaves its
size out, as for a device with none.

The file holds the enclosure, its plate and door, its rails, trunking and cut-outs, and every device of `+CP1`
and the locations under it (`+CP1+DOOR`) except those mounted elsewhere, each with its id, its own location, tag, part,
datasheet values and footprint. A device not in
panel yet, or with no size, is exported all the same; the message counts them. Rails and trunking runs have the same
names in both programs (`Rail 2`). Exporting again with nothing changed writes the same bytes, with the same **fingerprint** (the reply's `fingerprint`).

A relative `path` is read from the project's folder. Without `path`, the reply holds the file's content (`exchange`): the form an agent uses, since agents name no
files.

Ctrl+K finds it as `export 3d`, which opens the command line with the command and its fields to fill in.

Refusals of the command: `+CP1 has no enclosure; add its panel layout page first.`, `+CP9 is not in the project's location
list.`, `Cannot write C:/…: <reason>.`

## In SolidCraft

ECAD ships a SolidCraft plugin, **ECAD Panel**, that builds the panel from the file and sends it back as you laid it out. Building
and installing it is in its [README](../../plugins/solidcraft/README.md). At install, approve [the folder for the 3D link](#the-folder-for-the-3d-link)
for reading and writing (the plugin reads and writes only there) and its **File** commands. No SolidCraft setting has to be changed.

Its commands, **Import a panel from ECAD** and **Send to ECADCraft**, are in SolidCraft's Plugins menu, in the Plugins group of
the Model tab, and in a workspace of their own, **ECAD**, in the switcher beside Design and Render. There the first button reads **Import panel**, and
its form's button is **Apply**, elsewhere **Run**. The panel **ECAD Panel**, in that workspace, lists the panels waiting and shows what the last run did.
Below the design, the panel **ECAD Devices** lists [every device and the part it is](#which-part-is-which-device).

1. In a new SolidCraft design, open the workspace **ECAD**. **ECAD Panel** lists the panels you exported, newest first: project, panel,
   number of devices and when exported. Pick one and press **Import selected**, or double-click it. The list is read when the workspace
   opens, if it holds no more than about 14 panels; otherwise, and after an export made since, press **Refresh**. An empty list says to run Export for 3D in ECAD. The import builds the enclosure, the mounting plate, the door, the rails and trunking, and
   one box per device at its footprint, named by tag (`-K01`), with the device's part number and its ECAD id
   (the property `ecad.device`). Each also carries its own location (`ecad.location`, `+CP1+DOOR`) and its cabinet, so
   you make and rename locations in ECAD only and never type one in SolidCraft:

   `Built panel +CP1 of project Pump station with 3 devices: 2 in place, 1 not in panel yet (set beside the enclosure), 2 drawn as 50 mm placeholders (no datasheet size). 1 cut-out is not built in 3D.`

   A device with no size is a 50 mm cube marked `ecad.placeholder`; a device not in panel yet stands in a row
   on the enclosure's floor line, 20 mm right of it. Each rail and trunking run is a part of its own. The cut-outs you drew on the plate and the
   door are holes in them. A device's own cut-out, from its datasheet, is not made, as the hole would stay behind when you move the
   device; the message counts those. A file whose ids, rails or sizes are not as ECAD writes
   them is refused in words. So is a file from an older ECAD, and a drawing of a panel imported from one: export the panel
   again and import it into a new design. The view is fitted to the panel when it is built.

   **When ECAD changes**, run Export for 3D again and import the panel into the same design. [What you laid out stays](#import-again).

   **Import a panel from ECAD** in the menus does the same without the list: with its one field empty it takes the panel exported last, and
   says which project and panel that was. The field takes another panel's file from the folder (`Pump station 0a1b2c3d4e5f/+CP1.panel.json`).
   When there is none, the message gives the full path of the folder looked in: it should be the one ECAD's card shows; if not, install
   the plugin again and approve that one.
2. Lay the panel out in 3D: move, replace or reshape the boxes as needed. A device ECAD had not placed is laid out the
   same way: move it onto the plate or to the door. To put a maker's model in place of a box, activate the device's component
   (`-G1`), insert the model there and delete the box; the model is then `-G1`. While both are there, only the
   model counts. Or use a part of your own as it stands: [assign it](#which-part-is-which-device). A maker's plate or door goes in the component `Mounting plate` or `Door` the same way; the walls can be
   replaced freely.
3. Run [**Send to ECADCraft**](#send-to-ecadcraft), then press [**Update from 3D**](#update-from-3d) in ECAD. It goes back to the project the panel came
   from, whatever else is waiting. Each device is where it stands now, on the face it stands on now, and the message names every device that was left out,
   with the reason.

   A design keeps no record of where it goes back to when an agent imported its panel as text. It is refused, and so is any other design
   without that record: export the panel again in ECAD and import it from the list into a new design.

   A device is on the plate or the door when it is in front of that face and touches it, or is within 20 mm of it (it may
   stand on a rail, or go through the door). One on a raised rail, up to 60 mm off the plate and well clear of the door, is
   on the plate. One that reaches both is on the face ECAD has it on. One that stands clear of both, and of the walls, is not guessed: move it and
   send again. The full rule is in the plugin's [README](../../plugins/solidcraft/README.md#which-face-a-device-is-on).

### Which part is which device

The panel **ECAD Devices**, in the workspace **ECAD**, lists every device of the imported cabinet: tag, description, part number, location and
its **3D part**, the component it is linked to, and how [**Send to ECADCraft**](#send-to-ecadcraft) draws it. Devices with no part come first. Above the list is the count, `9 of 12 linked`, and
what the last click did. The import links every device by itself; the panel is for changing that.

- **Go to a part:** click its row. The part is selected and the view goes to it. A device with no part says so.
- **Assign:** select the part in 3D, click the device's row, press **Assign**. Any component will do: imported, from your own library or drawn by
  hand, however it is turned. While such a part is selected, a click on a row leaves it selected; a double-click goes to the row's part.
- **Reassign:** the same on a device that has a part. The old one keeps its shape and its name and is no device any more: delete it if
  you do not need it. While it stands in the cabinet, a send names it as `not placed: -K01 (has no device of this panel assigned)`.
- **Unassign:** click the row, press **Unassign**. The part stays as it is.

Each is one undo step, and changes no shape, name or part number. **Send to ECADCraft** then sends the part you assigned, where
it stands. A part that lies on its side is the device turned, when that is nearer its size in ECAD.

**Press Refresh after an undo, in a design you have just opened, and after you add, copy or delete a part.** SolidCraft does not give the
plugin enough time to follow those by itself. A click on a row, Assign, Unassign and an import bring the list up to date too.

What needs your attention is said above the list or in the row:

| It says | What to do |
| --- | --- |
| `not linked` | The device has no part: assign one |
| `on 2 parts: …` | A copy pasted as a new component (**Paste New**) keeps the tag. Select the right part and press Assign: the other loses the tag |
| `…, placed 2 times` | One component is in the design twice: delete one, or make it independent |
| `(not in the export)`, `(of another cabinet)` | The part carries a device that is not in this panel's export, for example one deleted in ECAD. Assign it to a device, or unassign it |
| `nothing is selected in 3D`, `2 parts are selected` | Select one part, then press Assign |
| `the body selected is in no component` | SolidCraft keeps a tag on a component: make one of the body first |

A face or a body you click stands for its component. In a part that is a device already it stands for the whole device, and in a linked
design for that design. Where it is one piece of a larger assembly, the message says which: to link all of it, select the assembly in the browser.

### Send to ECADCraft

**Send to ECADCraft** writes how the panel stands in 3D: where each device is, the rails, trunking, plate, door and cut-outs as what they
are, and one view of each different part. In ECADCraft, [**Update from 3D**](#update-from-3d) takes it. The file is `+CP1.panel-drawing.json`, beside the panel's other files
([what is in it](../reference/panel-drawing.md)); a very large one goes on in `+CP1.panel-drawing.2.json` and so on. It needs the plugin's **File**
commands.

- **Your design is as it was**, with your drawings: the views are made in a drawing that is undone at once. The first run, and one after a part
  changed shape, keeps the new views in the design and is one undo step. It may take a minute; it shows its progress and can be cancelled.
- **A part is drawn again only when its shape has changed.** Moving it, or turning it by a quarter, is no change of shape.
- **`Nothing was sent yet: it cannot be told whether … changed shape`** comes for a part with some thousands of faces, which SolidCraft does not
  let the plugin read. A form asks: draw it again, or send the last drawing. It asks each time you send.
- **On the door** you get what you see with the door shut: what stands in front of it. You may leave the door open on its hinges. Behind it,
  a wider body does not show, and a device with nothing in front is named as left out.
- **On a side, the top or the bottom** of the enclosure a device is sent too, when it touches the wall. A device not in panel yet that still
  stands beside the enclosure is named as left out.
- **A device still at the 50 mm cube** of the import, with no 3D model and not resized, is sent by its place alone, and the message names it: its
  size is not known, so none is sent. Give the cube its real size, or link the device to a component, and its size and view are sent.
- **A cut-out you moved** in 3D is found by its shape. When two holes could be it, or none, the message says so and it is not sent.
- **A rail or trunking you drew yourself** is sent when it is a body or a part in `Rails and trunking` (`Door rails and trunking` for the door).
  One that is copied is a new one. Do not rename a loose body there: it would count as another run.

**Detailed or outline.** Each device is drawn with every line seen from the front, and the plate, the door, rails and trunking as plain outlines.
To change that, pick one or several rows in **ECAD Devices** and press **Outline** or **Detailed**; the column **Drawn** shows it. The plate and
the door have a row each at the end of the list. It is kept in the design and is one undo step.

A part with too many lines to pass to the plugin at once is sent as its outline, and the message names it. To have its lines, choose **Send to
ECADCraft with options** in the Plugins menu and give the exchange folder there.

### Limits and refusals

**Limits.** Import handles a panel of up to about 1,300 devices and refuses a larger one before building anything.

**Approvals.** Import needs only the folder, though without the **File** commands a missing file is refused without the folder's path. **Send to
ECADCraft** also needs the **File** commands, as SolidCraft writes the views itself.
To approve them later, install the plugin again. In SolidCraft's window, **Run** stays off while something the plugin asks for is
not approved.

**When a file cannot be written**, for example because another program has it open, the run fails. ECAD takes a drawing only when all of it is there,
so what ECAD shows stays as it was. Send again.

**A plate or door that is gone.** Places are measured from both. With no body in `Mounting plate` or `Door` nothing is sent: put its model back.

## Import again

Import a panel into the design that holds it already whenever ECAD has changed. It is one step to undo, and the message says what it did:

`Brought panel +CP1 up to date, and moved nothing that is laid out: -K06, -K07 are new; -K07 has no place in ECADCraft yet and stands beside the enclosure; -K02 is -K12 now; -K03 was moved in ECADCraft and stays where it is here.`

| In ECAD | In the 3D design |
| --- | --- |
| A new device, rail, trunking run or cut-out | Made at its place, or beside the enclosure when it has none |
| A new tag or location | The part takes it, with its model. A component you named yourself keeps that name |
| A rail or trunking run with another number | It is called that (`Rail 1 is Rail 2 now`), with its place as it was. One you named yourself keeps that name |
| A place moved | The part stays. Only a box still waiting beside the enclosure goes to its place |
| A new size | A plain box takes it, about its middle. A model stays, and is named |
| Another part number | Written on the part, and named so that you check its model. One you typed in 3D stays |
| Deleted | The part stays and is named: delete it if it should go |
| The enclosure, plate or door with another size | Stays, and is named |

A part you deleted in 3D is not made again; it is named. Another panel's export is refused: one design holds one cabinet.

## Update from 3D

Press **Update from 3D**. What **Send to ECADCraft** wrote becomes the panel layout itself: places, sizes, rails, trunking and cut-outs, each
device drawn as it looks in 3D. You name no file: it takes the last one sent for that enclosure. It happens only when you press, never by
itself, and it is one undo step.

The button is on the card and in the ribbon of **Panels ▸ 3D**, in Properties of the layout page once a drawing waits
(**3D design**), and on the [Checks](checks.md#panel-not-as-in-3d) rows it puts right. Ctrl+K finds it as `update from 3d`.

- **Nothing to decide:** the panel is updated, its layout page is shown, and one line says what changed, what stayed as ECAD has it and how
  many things in 3D were not placed: `+CP1 updated from 3D: 12 devices moved, 2 rails added, 1 in 3D not placed`.
- **Something to decide:** one dialog lists it, each line with both values and an answer already chosen. Change the ones you disagree with and press
  **Update**. **Cancel** changes nothing.

| The dialog asks about | What the answer does |
| --- | --- |
| **Values to accept**: a size, a part, a length | **As in 3D** changes the device itself, and so the parts list (BOM). **As in ECAD** keeps yours |
| **Moved on both sides** | You moved it here and in 3D: choose the place that is right |
| **No longer on the panel in 3D** | **Take off** removes it from the page. A device stays in the project and on the BOM. **Keep** leaves it where it is |

Below the questions, folded, is what is taken without asking, what else is drawn otherwise than before (new pictures, which come in whatever you
answer), what you changed only here and so stays, and what is left out, with the reason.
What was left out stays listed on the card and in Properties until the next update.

If the project changes, or 3D sends again, while the dialog is open, it says so and makes the list again. Your answers stay where the question is
still the same.

### What the card says

| It says | It means |
| --- | --- |
| `Nothing sent from 3D yet` | In SolidCraft, run **Send to ECADCraft** |
| `A drawing from 3D is waiting, sent at 14:05` | Press **Update from 3D**. One sent more than a day ago says how many days |
| `Up to date with 3D` | The last drawing sent was taken |
| `Detached from 3D` | Updates do not reach this panel |
| `The drawing from 3D cannot be used` | The file is not whole, or not of this project. The reason is below it. Send again |

### Detach

**Detach from 3D**, in the ribbon of **Panels ▸ 3D** or in Properties, leaves the panel as it is: an ordinary layout that you change here. Updates no longer
reach it, and Checks no longer compares it with 3D. **Follow 3D again** takes updates again; the next one shows every difference.

### Device detail

A device that came from 3D is drawn with its lines. In Properties of the layout page, under **Page**, **Device detail** is **Automatic** (lines
down to a scale of 1:5, outlines alone when the page is smaller), **On** or **Off**. It is kept for each page
(`pageprops {"page":"<id>","device_detail":"off"}`).

### By command

An agent, or you on the command line, does the same:

| Command | Does |
| --- | --- |
| `panelfrom3dinfo {"location":"+CP1"}` | Says what an update would do and what it would ask (`+CP1: 0 changes, 14 new pictures, 0 questions`). Changes nothing |
| `panelfrom3d {"location":"+CP1"}` | Updates the panel, in one undo step. When something needs an answer it changes nothing and returns the questions |
| `paneldetach {"location":"+CP1"}` | The panel stays as it is, and updates are refused |
| `panelfollow {"location":"+CP1"}` | Updates are taken again. The next one shows every difference |

It asks about a changed size or part, which changes the BOM; about a place changed on both sides; and about a device gone from 3D. Answer with
the `drawing` and each `question` as they came: `ecad` keeps ECAD's value and `in3d` takes 3D's:

`panelfrom3d {"location":"+CP1","drawing":"<as returned>","answers":[{"question":{"of":{"device":"<id>"},"what":"size"},"answer":"in3d"}]}`

- **`No drawing of +CP1 came from 3D yet`**: run **Send to ECADCraft** in SolidCraft first.
- **`part 2 of it is missing`** or **`they are of two sendings`**: SolidCraft was still writing, or stopped. Send again.
- **`sent again from 3D since these questions were asked`**: the answers were for the drawing before. Look at the new one.

[Checks](checks.md#panel-not-as-in-3d) then says where the panel is not as in 3D, and what was left out.

An agent with no files passes `panelexport`'s `exchange` to the plugin's `import-text`. That builds the panel; to send it back, the design has to come
from a file in the folder.

A DXF from any program can also lie on a page as a plain [background](background-drawing.md). It says nothing of the panel.

## Limits

- An enclosure with more than 10,000 devices, runs or cut-outs is refused, with no partial file.
- A panel is laid out in one 3D design, and one design holds one cabinet.
