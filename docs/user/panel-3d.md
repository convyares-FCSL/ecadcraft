# Panel layout in 3D

An enclosure's panel can be laid out in a 3D program. ECAD writes the enclosure and its devices to a **panel exchange file**. In 3D you have
the finished cabinet, with the makers' models in it, and say of each part which device it is. What stands there then comes back onto the
panel's layout page. ECAD itself draws nothing in 3D.

Words used here are in the [glossary](../reference/glossary.md). The file's contents are in the
[panel exchange file](../reference/panel-exchange.md) reference.

## Export for 3D

**Panels ▸ 3D** is where a panel goes to 3D and comes back. The layout page stays in view there, as in **2D Layout**, and a card over its top right corner
shows the state of the link. The card's **i**, or **About the link** in the ribbon, adds the three steps and the **folder for the 3D link**. There is nothing to fill in: **Export for 3D**, in the ribbon, writes the panel to that folder, and
[**Update from 3D**](#update-from-3d) reads what the 3D program wrote there.

### The folder for the 3D link

There is one, for all your projects: `ECADCraft\3D link` in your home folder (`C:\Users\<you>\ECADCraft\3D link` on Windows).
ECAD makes it when you first open **Panels ▸ 3D** and never deletes it.

**Another folder,** on another drive for example: **Settings ▸ Folders and copies ▸ 3D link**. It is used at once, for all your projects, and
kept for this computer; **Use ECAD's folder** goes back to the one in your home folder. SolidCraft has to approve the new one:
remove the ECAD plugin there, install it again and restart SolidCraft. What is in the folder before stays there, so export each panel
again.

- **Approve it once in SolidCraft**, when you install the plugin. **Copy**, behind the card's **i**, puts its path on the clipboard. A new
  project needs no new approval. To approve another folder, [install the plugin afresh](#install-the-plugin).
- Each project has a subfolder of its own, named for its title and part of its id (`Pump station 0a1b2c3d4e5f`). Two projects of the same
  title never share one, and a renamed project keeps the one it has, under the old title. A copy of a project made with **Save As** is
  the same project here and shares the subfolder: export again from the one you are working on.
- You may delete a project's subfolder; the next export makes it again. A panel is in SolidCraft's list as long as its file is there.
- **"Permission denied" on everything in SolidCraft** means that the approved folder itself has gone. Open **Panels ▸ 3D** or click
  **Export for 3D**: ECAD makes the folder again in the same place, and the approval holds as before.

### What is exported

The export changes nothing in the project, and says what it wrote:

`Wrote +CP1 for 3D: 3 devices, 1 rail, 1 trunking run (1 without a size, no depth for -K01, 1 not in panel yet), C:/Panels/Line 3 +CP1.panel.json.`

A device whose size has no depth (typed from a front view) is named: the 3D program needs its depth. The file leaves its
size out, as for a device with none.

The file holds the enclosure, its plate and door, its rails, trunking and cut-outs, and every device of `+CP1`
and the locations under it (`+CP1+DOOR`) except those mounted elsewhere, each with its id, its own location, tag, part,
datasheet values and footprint. A device not in
panel yet, or with no size, is exported all the same; the message counts them. Exporting again with nothing changed writes the same bytes, with the same **fingerprint**.

A relative `path` is read from the project's folder. Without `path`, the reply holds the file's content (`exchange`): the form an agent uses, since agents name no
files.

Ctrl+Space finds it as `export 3d`, which opens the command line with the command and its fields to fill in.

It refuses with: `+CP1 has no enclosure; add its panel layout page first.`, `+CP9 is not in the project's location
list.`, `Cannot write C:/…: <reason>.`

### Other sides

The file has every [side](panel-layout.md#sides) of the cabinet, outside and inside, with its devices, rails, trunking, cut-outs and [fitted plates](panel-layout.md#fitted-plates). With them go the **room** in front
of the plate and the **depth behind** of a device in the door or a wall, where you typed them. An update from 3D brings all of it back. It never adds a side to a page: when something came to a side that no page
shows, [Checks](checks/panel.md) says so, with a button that adds it.

## In SolidCraft

ECAD ships a SolidCraft plugin, **ECAD**. It brings the tags and data of your devices into the design of the cabinet, keeps which part is which
device, and exports the panel back as it stands. It draws nothing by itself. Its buttons are a group **ECAD** in three of SolidCraft's tabs.

| In the tab **Assemble** | What it does |
| --- | --- |
| **Import/Refresh** | [Brings the devices in](#import-the-panel), or what is newer in ECAD, and reads the design again |
| **Export** | [Writes the panel for ECADCraft](#export-back-to-ecadcraft) as it stands in 3D |
| **Assign/Unassign** | [Gives the row clicked its part](#say-which-part-is-what), or takes it off |
| **Location** | [Says where the device of the row clicked is](#where-a-device-is-located): on the plate, or on the outside or the inside of the door or a wall |
| **Detail/Outline** | Has the part of the row clicked exported in detail, or as an outline |
| **Put on rail** | [Seats a device on a rail](#put-a-device-on-a-rail), along which it then slides |
| **Auto assign** | Assigns every device whose name a part has |
| **Auto locate** | [Measures which side every device is on](#where-a-device-is-located) and sets its location |

| In the tab **View** | What it does |
| --- | --- |
| **Show inside/outside** | [Changes over](#say-which-part-is-what) between the inside of the cabinet and the outside |
| **Devices** | Shows or hides the list you assign from: the parts of the cabinet, then the devices |
| **Rails** | Shows or hides the list of the rails assigned |
| **Messages** | Shows or hides the panel **Messages**, with all that the last button said. It is open at first |
| **Tags** | Shows or hides [the tag of each device in 3D](#see-the-tags-in-3d) |

| In the tab **Insert** | What it does |
| --- | --- |
| **Make box** | Makes a box for a device or a fitted plate with no part |

### Install the plugin

1. **Copy the folder's path.** In ECADCraft open **Panels ▸ 3D**, which makes [the folder for the 3D link](#the-folder-for-the-3d-link), and press
   **Copy** behind the card's **i**.
2. **Install the plugin.** In SolidCraft open **Preferences ▸ Plugins**, choose **Install from URL…**, paste `cvonayres/ecadcraft-solidcraft` and choose
   **Review package**. If SolidCraft finds no release there, choose **Install plugin…** and pick the file `ecad-panel.zip`; how to make that file is in
   the plugin's [README](../../plugins/solidcraft/README.md#build).
3. **Approve it.** Paste the path as the folder, allow reading and writing and the **File** commands, and press **Install**. The plugin reads and writes
   in that folder only. No SolidCraft setting has to be changed.

- **A new version:** SolidCraft offers it on the plugin's card in **Preferences ▸ Plugins**. Press **Update to …**, then **Update**. The folder stays
  approved. A version before 0.2.19 does not know where its updates are: remove it and install again, as for another folder.
- **Another folder:** Remove the ECAD plugin first, then Install, then restart SolidCraft. Installed over the old one, SolidCraft keeps the folder
  approved before.

Your designs keep what is assigned in them. What the plugin holds from others, with every licence, is in `licences.txt` in its package.

### Import the panel

Open the design of the cabinet, with its parts in place. In the tab **View** press **Devices**, which opens the list you assign from. Then press **Import/Refresh** in the tab **Assemble**. The devices come into the design as
data: tag, description, part number, size, location and place. Nothing is drawn, moved or renamed, and it is one step to undo.

`Imported panel +CP1 of project Pump station with 12 devices. Nothing was drawn. For each part: select it in 3D, click what it is in the list, press Assign/Unassign.`

- **One panel waiting** is imported at once. Of several, **Devices** shows panel, project and number of devices, newest first: click one, then press the button again.
  Once a panel is imported the list holds its cabinet and devices, and the button takes that panel again.
- **`No panel is waiting in C:/…`** names the folder that was looked in. It must be the one ECAD's card shows behind its **i**. If it is, press **Export for 3D** in
  ECAD. If it is not, [install the plugin afresh](#install-the-plugin) and approve that one.
- **Import a panel from ECAD**, in the Plugins menu, does the same with a field for the file (`Pump station 0a1b2c3d4e5f/+CP1.panel.json`). Left empty,
  it takes the panel exported last.
- One design holds one cabinet: the export of another panel is refused. So is a design built by an earlier version of the plugin, which drew boxes of its
  own: open the cabinet as it was before that, or copy its parts into a new design, and import there.
- **`This design has its panel as an earlier ECADCraft exported it`**: press **Export for 3D** in ECADCraft and then **Import/Refresh**. What you assigned stays. What you had set with **Location** by hand is as ECAD
  has it again: press **Auto locate**.

### Import again

When ECAD has changed, press **Export for 3D** there and **Import/Refresh** here. The data is brought up to date and every part keeps its device. Nothing in 3D is
moved, made or renamed. The message names what is new, what is gone and what has another tag:

`Panel +CP1 is brought up to date, with 13 devices. Nothing in 3D was changed. New in ECADCraft: -K6. No longer in ECADCraft: -F4. Another tag: -K2 is -K12.`

With nothing newer in ECAD the button only reads the lists again: nothing changes and there is nothing to undo, unless [a tag in 3D](#see-the-tags-in-3d) had to be put right. When it says `the export of panel +CP1 was not found`, the lists are
still read again; press **Export for 3D** in ECAD.

A part whose device is gone from ECAD is in the group **Not in export**, last in **Devices**: unassign it, assign it to another device or delete it.

### Say which part is what

You assign everything in one panel, which the button **Devices** opens. Its columns are the tag, the part number and where the device is. `- - -` stands where a row has no location. The row of a group, and **Rails** and **Trunking**,
show the location that all in them have, or `various` when they differ.

- **Cabinet** comes first: the enclosure, the door and the mounting plate, and the rows **Rails** and **Trunking**, for the [rails and trunking](#rails-and-trunking). These rows are always there. Beside each stands the name of its part, or how many: `2 parts, 5 rails`.
- **All devices** says how many are assigned, `3 of 12`. Below it is a group for each letter code: **-F**, **-K**, **-Q**. Click a group to open or close it; it stays so until you click it again. Each says how many of it are assigned, `1 of 3`.

The button **Rails** opens a second list, which you do not need for assigning: every rail assigned, by the name ECAD gives it, `Rail 1`, `Rail 2`: from top to bottom, then from left to right, and after the plate's those of the door and of the sides. Beside each stand
profile and length, `35 × 7.5, 440`, and where it is. Click one [to see it](#say-which-part-is-what). [**Put on rail**](#put-a-device-on-a-rail) seats devices on them. They are no devices: **Assign/Unassign**, **Detail/Outline** and **Make box** refuse them.
It opens on the left the first time, under the panel that is first there. Drag it where you like: SolidCraft keeps the place.

The row you clicked last, in either list, is blue, and it is the one the buttons mean.

The columns are always equally wide, so make the panel wider for long names; a click on a row says the part number in full. If you closed a panel with its ×, press its button once or twice and it is back.

| Circle | On a device | On a group |
| --- | --- | --- |
| ○ | Not assigned | None assigned |
| ◐ | Needs a look: click the row to read why | Some assigned, or one needs a look |
| ● | Assigned | All assigned |

The hexagon beside the circle, like a cube seen from its corner, says how **Export** draws the part: filled in detail, empty as an outline. A row without one is not drawn.

SolidCraft's notice, top right, says in full what a button or a click did. The panel **Messages** keeps the last one, and is open until you close it. A long message takes as many lines as the panel's
width needs; scroll when the panel is too low for them. Drag a panel to the
size you like: SolidCraft keeps it.

1. Select the part in 3D or in the Browser.
2. Click its row.
3. Press **Assign/Unassign**. The message says what was done: `-F2 assigned to …`.

Then the next one: the lists are up to date after each.

- **Any part will do**: a maker's model, one from your own library or one drawn by hand, however it is turned. Its shape, its name and its part number
  stay as they are.
- **The mounting plate comes first in importance.** Every place is measured from it, so **Export** needs it. A cabinet may have no door;
  without the enclosure, nothing on its sides is found or exported.
- **Auto assign** assigns at once all that is still open and whose name a component has: `-F1`, or `-F1:1` as the Browser shows a placement, and
  `Enclosure`, `Door` and `Mounting plate`. Where two components fit, or none, it leaves the device alone and names it. It is one step to undo, and
  never happens by itself.
- **Another part for a device:** click its row, select the other part, press **Assign/Unassign**. The old one is no device any more; delete it if you do not need it. While it stands in the cabinet, an
  export names it as not placed.
- **To unassign:** click the row of a device that has a part, which selects that part, and press **Assign/Unassign**: `-F2 unassigned`. The part stays as it is.
- **Pressed again, it takes that back**: a part just taken off is assigned again, and one just assigned is taken off. For another part, click its row first.

#### Rails and trunking

Rails and trunking get no tag, and any number of parts can be either. Select the component that holds the rails, or several of them, click
**Rails** in **Devices**, and press **Assign/Unassign**; the same with **Trunking**.

- **Each body in the component is one rail or one piece of trunking**, so all the 50 × 50 trunking can be one component, and all the rails another. A component inside it is one too, whatever it is
  made of.
- **To add more**, select them, click the row and press again. **To take one off**, select it alone after a click on the row and press. A click on the row selects all it has, so a press then
  takes all of them off.
- **A loose body** is refused, as SolidCraft keeps what is assigned on a component: right-click it, choose **Create Components from Bodies**, and assign that. So are rails and trunking in one component:
  they need one each.

#### Fitted plates

A gland plate, connector plate or side mounting plate of ECAD has a row of its own under **Trunking**: `Gland 1`, `Conn. 1` or `Side 1`, for ECAD's `Gland plate 1`, `Connector plate 1` or `Side mounting plate 1`. Assign its part as you do the
door's; **Auto assign** takes a part with ECAD's full name. There are such rows only when ECAD has the plates: draw a new one in ECAD first.
**Make box** makes one of the width and height ECAD has, 2 mm thick, at its place on the wall. It has no holes: the message says how many cut-outs ECAD has in it, for you to cut.

**Make box**, in the tab **Insert**, is for a device with no part: click its row and press it. It makes a box of the size ECAD has, at the device's place there, and assigns it. One in the door or a wall goes through it as far as ECAD's **Depth behind** says. With no place
in ECAD at the last import, or with the plate, the door or the enclosure it goes on not assigned, the box stands beside the cabinet. Move it to its place before you export, or ECAD has the device beside the plate too. For a device with no size it says so and makes none: give it a size in ECAD,
export and import again.

### Put a device on a rail

**Put on rail** seats a device on a DIN rail with a joint: from then on you drag it along the rail with the mouse, and it stops at the rail's ends. Its
form shows the move while you fill it in. Click a field, then pick in 3D.

| Field | What to give |
| --- | --- |
| **Seat** | The face of the device that lies against the front of the rail |
| **Top, if any** | The flat face of the device that rests on the rail's top edge. On an upright rail, on its right edge |
| **Bottom, if any** | The flat face of the device that rests on the rail's bottom edge. On an upright rail, on its left edge |
| **Rail** | Click the rail where the device is to go: its middle goes there, and at an end of the rail it stops. Left empty, it is the rail the device stands at, and the device stays where it is along it |
| **Height offset** | Plus is up. On an upright rail, plus is to the right |
| **Depth offset** | Plus is off the rail, towards the front: for a device whose clip holds it some millimetres off |
| **Keep open** | Tick it to try values one after the other |

**Top or Bottom sets the height**, and one of them is enough: often one side of the slot in a device slopes, and that one you leave empty. With both, the middle between them is level with the rail. With neither, it is the
middle of the device.

**The first device of a type:**

1. The seat is hidden behind the device. Hold the left button still on the device, about where the rail is: SolidCraft lists all that lies under the pointer. Choose the back face.
2. Press **Put on rail**. The face is in **Seat** already.
3. For the height, click **Top** or **Bottom** and pick its face in the same way. To move the device along the rail or to another one, click **Rail** and then the place on the rail where it is to go.
4. With **Preview** ticked, the device moves as you type an offset. Its tag follows when you press **OK**.
5. Press **OK**: `-F1 on Rail 1: 2.6 down.`

**To try several values**, tick **Keep open**. After **OK** the form opens again with the same values, and its button is **Apply**. Tick its **Preview**, which is off at first, to see the device move. **Cancel** closes the form and keeps what you applied
last. If you drag the device in between, pick its faces again.

**To change a device that is on a rail:** click it, or its row, and press **Put on rail**. The form shows the offsets it has. An offset of 0 is none.

**The next one with the same part number:** click any face of it that you can see, press **Put on rail**, and **OK**; if it does not stand at its place yet, click **Rail** and then the place on the rail. Seat, Top, Bottom and offsets are remembered for the part number,
in every design. A seat picked anew takes the place of all that was remembered. A Top or a Bottom picked takes the place of both, and an offset given of that one only. An offset left empty is as remembered.

- **Any part will do**, assigned or not. One with no part number works too and is not remembered. With no face picked it is the device whose row you clicked last.
- **It stays where it is along the rail.** One beside the rail goes to the nearest place on it. Other devices are not moved; one that it overlaps is named.
- **The rails are held in place** the first time, or a drag could take them along. To move them, right-click them in the Browser and choose **Unground**. The rails on the door are left free, so that they swing with it.
- **To take a device off the rail**, delete its joint in SolidCraft, `-F1 on Rail 1`. While it has one, **Move** does not move it off the rail. **Put on rail** with another **Rail** moves it there.
- Each **OK** and each **Apply** is one step to undo, and the device's tag goes along. What was remembered stays remembered.

| It says | What to do |
| --- | --- |
| `would move 16 mm in depth … A wrong face, most likely` | A device at a rail is not moved by more than 10 mm in height or depth. Pick the right face, or give an offset of about that size if it is meant so |
| `the face picked is not flat or does not look at the rail` | Pick the back. A device that stands turned has to be turned first: it is only moved, not turned |
| `the face picked for Top has to be a flat one …` | That side of the slot slopes, or is the other side. Pick another face, or leave **Top** empty and pick **Bottom** |
| `would move 12 mm in height … Pick its Top` | The middle of this device is not level with its rail. Pick **Top** or **Bottom** |
| `the faces remembered for … are not on -F2 as they were` | It is another model with that part number, or stands turned. Pick **Seat** again, and **Top** or **Bottom** |
| `is held by the joint …` | That joint is your own and is left alone. Delete it, then press **Put on rail** again |

**Go to a part:** click its row. The part is selected and seen from the front, with the half of the cabinet it is in: for a part inside, the door, the enclosure and all that is [located](#where-a-device-is-located) on the outside of them are
hidden; for one of those, the inside is, with the mounting plate. The message says which. **Show inside/outside**, in the tab **View**, changes over between the two and
leaves the view where it is. Each is a step to undo, as SolidCraft gives a plugin no
other way to look inside. A click on a rail does the same, with all of the rail and the devices on it in view, and names those devices. While a part that is no device is selected, a click keeps it selected for **Assign/Unassign**; a double-click goes. A part you have just unassigned does not count: a click on another device that
has its own part goes to that.

**Press Import/Refresh after an undo, in a design you have just opened, and after you add, copy or delete a part.** SolidCraft does not give the
plugin enough time to follow those by itself.

| It says | What to do |
| --- | --- |
| `It is on 2 parts` | A copy pasted as a new component (**Paste New**) keeps the tag. Click the row, select the right part and press Assign/Unassign: the other loses it |
| `… is in the design … times` | One component is in the design twice: delete one, or make it independent |
| `Not in export` | A part in this group carries a device that is not in this panel's export. Assign it to a device, or unassign it |
| `Nothing is selected in 3D`, `2 parts are selected` | Nothing was changed. Select one part, then press Assign/Unassign |
| `-K1 was dealt with just now` | You selected another part and pressed Assign/Unassign without clicking its row first |
| `… is the part of -K1 and still selected from before` | Select the part that the row you clicked is |
| `the body selected is in no component of its own` | SolidCraft keeps a tag on a component: make one of the body first |
| `is assigned as Rails` | The part holds rails. Click **Rails**, select the part and press Assign/Unassign to take it off there first |

A face or a body you click stands for its component. In a part that is a device already it stands for the whole device, and in a linked
design for that design. Where it is one piece of a larger assembly, the message says which: to assign all of it, select the assembly in the Browser.

### See the tags in 3D

Each assigned device has its tag at its part, `-F1`. A design assigned with an earlier version of the plugin gets them at the next **Import/Refresh**. To take them away, press **Tags** in the tab **View**: the message says `Tags off.` The design keeps
what you chose: they stay off there until you press it again.

- **After you move a part**, click any row but a group in the lists, or press **Import/Refresh**: every tag goes to its part. The buttons that change something do the same, and a device with a new tag in ECAD shows that one.
- **With the door shown you see only the tags of the outside**, and with it hidden those of the inside. **Show inside/outside**, or a click on a device in its list, goes from one to the other. Hide the door or a part yourself and the tags follow at the next click in a list.
- Tags lie over the parts, also over one in front. From far off those of narrow devices side by side cover each other: zoom in.
- They are SolidCraft notes. Your own notes are left alone. A tag you edit or delete comes back at the next **Import/Refresh**; to be rid of them, press **Tags**.
- They are not in what goes to ECAD.

### Where a device is located

Each device is on the **Plate**, or on the outside or the inside of the door, the left or right side, the top or the bottom, or on the outside of the back: the same twelve [sides](panel-layout.md#sides) as in ECAD. The list shows it in short,
`Left out` for the outside of the left side and `Left in` for its inside, and **Export** writes the device there. A device starts where ECAD has it; one with
no place in ECAD starts on the plate. A fitted plate has a location as a device has.

- **To set one:** click its row, press **Location**, choose, and press Run. What you set by hand stays, whatever ECAD or **Auto locate** says.
- **To set all of them:** press **Auto locate**. It measures where each device stands and names those it could not place, which keep the location they have.
  When the enclosure, the door or the plate is not assigned, a form asks for it: pick any face of each and press Run. It assigns them in the same step. Leave empty what the cabinet has not got.
- **Rails and trunking** have one location for all that is in a component, so those on the door or a wall need a component of their own. Click **Rails**, **Trunking** or one rail, then press **Location**. With several components, select the
  one you mean after the click on its row; else all of them are set.
- **After you move a device to another face**, press **Auto locate** or set its location. **Export** does not guess: it names what `stands well off` the face it is located at, and exports it there.

Auto locate takes a device to be on the plate when it stands in front of it and touches it or is within 20 mm of it, as on a rail, or up to 60 mm on a raised one. It is on the door or a wall when it goes through it, touches it or, inside, is within
20 mm of it: on the outside when it stands more than 1 mm out of it, else on the inside. One that is near two of them, as a device on the plate beside a side wall, is where ECAD has it. So is a gland plate that lies in the opening
of a wall: outside or inside, as in ECAD. The full rule is in the plugin's [README](../../plugins/solidcraft/README.md#measuring-the-locations).

### Export back to ECADCraft

**Export** writes how the panel stands in 3D: where each device is, the rails, trunking, plate, door and cut-outs as what they
are, and one view of each different part. In ECADCraft, [**Update from 3D**](#update-from-3d) takes it. The file is `+CP1.panel-drawing.json`, beside the panel's other files
([what is in it](../reference/panel-drawing.md)); a very large one goes on in `+CP1.panel-drawing.2.json` and so on. It needs the plugin's **File**
commands.

- **Your design is as it was**, with your drawings: the views are made in a drawing that is undone at once. The first run, and one after a part
  changed shape, keeps the new views in the design and is one undo step. It may take a minute; it shows its progress and can be cancelled.
- **A part is drawn again only when its shape has changed.** Moving it, or turning it by a quarter, is no change of shape.
- **`Nothing was exported yet: it cannot be told whether … changed shape`** comes for a part with some thousands of faces, which SolidCraft does not
  let the plugin read. A form asks: draw it again, or export the last drawing. It asks each time you export.
- **On the outside of the door or a wall** you get what you see from there: what stands in front of it. Behind it,
  a wider body does not show, and a device with nothing in front is named as left out. You may leave the door open on its hinges; the room in front of the plate is measured with the door shut only.
- **Each device is exported on the face it is [located](#where-a-device-is-located) at**. One that stands well off that face is named: move it, or set its location. A device with no part is
  named as not placed.
- **A device's size is its part's.** Where ECAD has another, or none, **Update from 3D** asks. A part that lies on its side is the device turned, when
  that is nearer its size in ECAD.
- **A cut-out of ECAD** is found by its shape among the holes in what it is cut in: the plate, the door, a wall or a fitted plate. When two holes could be it, or none, the message says so and it
  is not exported.
- **Rails, trunking and fitted plates need a body.** When a component you assigned as one of them is empty, nothing is exported and the message names it. Put a body in it, or take it off its row.
- **Rails and trunking** are what is [assigned as such](#rails-and-trunking). When there are none, the message says so and how to assign them. The first update asks once for each
  of ECAD's at the same place whether 3D's takes its place, with yes chosen. A copy is a new one. Do not rename a body in them: it would count as another run.
- **Back to its project.** The drawing goes to the project the panel came from, whatever else is waiting. A panel an agent imported as text has no such
  place, so an export is refused: import it from the folder.

**Detailed or outline.** Each device is drawn with every line seen from the front, and the door, the plate, rails and trunking as plain outlines.
To change that, click a row in **Devices** and press **Detail/Outline**: the filled hexagon becomes an empty one, or the empty one a filled one. It is kept with
the device in the design and is one undo step.

A part with too many lines to pass to the plugin at once is exported as its outline, has the empty hexagon whatever you chose, and the message names it. To have its lines, choose **Export to
ECADCraft with options** in the Plugins menu and give the exchange folder there.

### Limits and refusals

**Limits.** A design of more than about 3,900 components is refused.

**The version of SolidCraft.** The plugin needs SolidCraft 0.72.0 or newer; an older one refuses to install it. Newer ones usually work: the plugin's [README](../../plugins/solidcraft/README.md#versions-of-solidcraft-tried) says which was tried
last. When a message says that `this SolidCraft and the ECAD plugin … do not fit together`, update the older of the two.

**Approvals.** Import needs only the folder, though without the **File** commands a missing file is refused without the folder's path. **Export**
also needs the **File** commands, as SolidCraft writes the views itself.
To approve them later, [install the plugin afresh](#install-the-plugin). In SolidCraft's window, **Run** stays off while something the plugin asks for is
not approved.

**When a file cannot be written**, for example because another program has it open, the run fails. ECAD takes a drawing only when all of it is there,
so what ECAD shows stays as it was. Export again.

**No mounting plate, or a door that stands open.** Places are measured from the plate: with none assigned nothing is exported, and the message says to assign it.
What is on a wall is measured from the enclosure, and what is on a door from the door, which must lie flat in the front or stand open on its hinges.

**SolidCraft's Front view has to show the front of the cabinet.** The cabinet may stand any way round in the design, or lie: only tell SolidCraft which side is which. Look straight at the door, right-click the axes in the corner of the view and choose
**Set as ▸ Front**. When the top of the cabinet is not up, look straight at it and choose **Set as ▸ Top**. SolidCraft moves no cabinet that is grounded, so press **Ground** first when you turn one. Then press **Import/Refresh**. A new design needs neither when the cabinet faces the Front view already. When the mounting plate does not lie across the front,
**Export**, **Auto locate** and **Make box** do nothing and say so. A Front that is wrong by half a turn is not noticed, and left and right are then the wrong way round: **Set as Front** puts it right.

## Update from 3D

Press **Update from 3D**. What **Export** in SolidCraft wrote becomes the panel layout itself: places on every side, sizes, rails, trunking, fitted plates, cut-outs and the room in front of the plate, each
device drawn as it looks in 3D. You name no file: it takes the last one written for that enclosure. It happens only when you press, never by
itself, and it is one undo step.

The button is on the card and in the ribbon of **Panels ▸ 3D**, in Properties of the layout page once a drawing waits
(**3D design**), and on the [Checks](checks/panel.md#panel-not-as-in-3d) rows it puts right. Ctrl+Space finds it as `update from 3d`.

A device in the door or a wall has its depth from 3D in two: what stands out of it, and the rest as its **Depth behind**. Both are one question with its size,
`-S1: 40 × 46.2 × 81.5 → 40 × 46.2 × 42.2, and 39.3 behind the door`, so an answer never mixes the two programs. **As in 3D** is chosen already when your size has the whole depth and
Depth behind is blank. A fitted plate that moved in 3D takes along what stands on it in ECAD.

- **Nothing to decide:** the panel is updated, its layout page is shown, and one line says what changed, what stayed as ECAD has it and how
  many things in 3D were not placed: `+CP1 updated from 3D: 12 devices moved, 2 rails added, 1 in 3D not placed`.
- **Something to decide:** one dialog lists it, each line with both values and an answer already chosen. Change the ones you disagree with and press
  **Update**. **Cancel** changes nothing.

| The dialog asks about | What the answer does |
| --- | --- |
| **Values to accept**: a size (with the depth behind, of a device through a door or a wall), a part, a length | **As in 3D** changes the device itself, and so the parts list (BOM). **As in ECAD** keeps yours |
| **Moved on both sides** | You moved it here and in 3D: choose the place that is right |
| **In another place in 3D** | It stands somewhere else in 3D than here, and no update has settled yet which place is right, as at the first one, or you kept ECAD's place before. **As in ECAD** is chosen already |
| **No longer on the panel in 3D** | **Take off** removes it from the page. A device stays in the project and on the BOM. **Keep** leaves it where it is |

Below the questions, folded, is what is taken without asking, what else is drawn otherwise than before (new pictures and outlines from the side, which come in
whatever you answer), what you changed only here and so stays, and what is left out, with the reason.
What was left out stays listed on the card and in Properties until the next update.

If the project changes, or 3D sends again, while the dialog is open, it says so and makes the list again. Your answers stay where the question is
still the same.

### What the card says

| It says | It means |
| --- | --- |
| `Nothing sent from 3D yet` | In SolidCraft, press **Export** |
| `A drawing from 3D is waiting, sent at 14:05` | Press **Update from 3D**. One sent more than a day ago says how many days |
| `Up to date with 3D` | The last drawing sent was taken |
| `Detached from 3D` | Updates do not reach this panel |
| `The drawing from 3D cannot be used` | The file is not whole, or not of this project. The reason is below it. Export again |

### Detach

**Detach from 3D**, in the ribbon of **Panels ▸ 3D** or in Properties, leaves the panel as it is: an ordinary layout that you change here. Updates no longer
reach it, and Checks no longer compares it with 3D. **Follow 3D again** takes updates again; the next one shows every difference.

### Device detail

A device that came from 3D is drawn with its lines, and one with a [shape](panel-layout.md#shape) with a line at each step. In Properties of the layout page, under **Page**, **Device detail** is **Automatic** (lines
down to a scale of 1:5, outlines alone when the page is smaller), **On** or **Off**. It is kept for each page.

### Outlines from the side

**Export** sends one more picture of each device on the plate and the door: its outline from the cabinet's left. A
[depth view](panel-layout.md#depth-does-the-door-shut) draws the device with it, from the right mirrored, and shows of one that goes through the door both
what is before the door and what is behind it. An outline has no lines inside, so **Device detail** changes nothing there.

A box of the device's size stands in for its outline when:

- 3D has sent none: the device has no part in 3D, or its part was last sent by an older plugin. Press **Export** and **Update from 3D** once more;
- you changed its depth, depth behind, height or turn in ECAD since;
- its depth is blank in ECAD.

Smallest gap and Checks go by the sizes in ECAD, with an outline as without.

### When an update is refused

An update asks about a changed size or part, which changes the BOM; about a place changed on both sides, or not settled by an update yet; and about a device gone from 3D.

- **`No drawing of +CP1 came from 3D yet`**: press **Export** in SolidCraft first.
- **`part 2 of it is missing`** or **`they are of two sendings`**: SolidCraft was still writing, or stopped. Export again.
- **`sent again from 3D since these questions were asked`**: the answers were for the drawing before. Look at the new one.

[Checks](checks/panel.md#panel-not-as-in-3d) then says where the panel is not as in 3D, and what was left out.

An agent or a script does the same with [commands](scripts.md#panel-layout-in-3d).

A DXF from any program can also lie on a page as a plain [background](background-drawing.md). It says nothing of the panel.

## Limits

- An enclosure with more than 10,000 devices, runs, cut-outs or fitted plates is refused, with no partial file.
- A panel is laid out in one 3D design, and one design holds one cabinet.
