## Files and Home

- **Home shows your projects as pictures.** Each project on the list has a small picture, its folder and when you last worked on
  it, and the one you pick shows the page it was left on, its pages and its checks. It opens at that page.
- **A project file is much smaller**, above all one with a long history: a large test project of 170,000 changes went from 135 MB to 17 MB. Nothing is left out of it.
- **A star keeps a project at the top** of Home, and fifty projects are listed.
- **Home says when work was kept out of a file**, for example by a power cut, and opens the project to put it back.
- **A project whose file has moved can be found again** from Home, or taken off the list. ECAD checks that it is the same project.
- **Samples: Open and Use.** Open shows a sample to look round in, with nothing in it changed. Use makes a project of your own
  from it.
- **A project file ends in `.ecadproj`**, so no other program takes it for one of its own. The ending is added when you leave it out.
- What's new shows each change in full, and Help has its own place under it.
- **Open** and **Save As** use your system's own file dialogs; Save As can make a new folder.
- **Open** keeps the project you have open until you choose another file; **Cancel** keeps it.
- Every path you give (exports, Background, CSV and DXF imports, a copied standard) is chosen with **Choose…** in the system's dialog, never typed.
- After Save As the command line says **Saved to** and the file.
- DXF files are named by the project, the page number and description (`demo 01 Supply.dxf`), so they sort in book order.
- Publish writes into an `export` folder beside the project unless you choose another.
- Opening a project no longer holds the window: Home says **Opening** and the file's name until it is open.
- **There is no Save button.** Your work goes into the file by itself about 2 seconds after your last change, and closing asks nothing. The bottom bar shows how it is kept.
- After a crash, the next open puts your last changes back by itself.
- **Back to the start of this session** in History undoes a whole session in one step, which Undo takes back.
- **ECAD keeps a copy of a project for each of the last seven days you opened it**, and offers them when the file cannot be read. The number of days and the folder are in Settings ▸ Projects and copies.
- **New projects go in an ECADCraft folder in your Documents** on every system; Settings ▸ Projects and copies sets another folder. A project you have stays where it is.
- **New project** always makes the project's file; a name that is taken gets a number.
- A file saved by an older or a newer ECAD in another file version is refused with one sentence that says which. It no longer opens read-only.
- **A damaged file is found in every project you open.** ECAD checks the drawing as it opens and the file's history just after, and a damaged project becomes read-only, with the file left as it is.
- **A damaged file opens at what is still sound.** Where such a file was refused before, it now opens read-only at the newest state that can be proved, says when that was and how many changes are missing, and Save As makes a sound new file from it.
- **Saving on a network drive.** New and Save As work on a Windows share, and when the drive was away and is back, ECAD goes on writing to the file by itself. If somebody else changed the file meanwhile, it is left alone and Save As keeps your work as a copy.
- **What ECAD says is done is never lost.** An agent's change is on the disk before the agent is told it is done, and a background drawing or an update from 3D is in the file as soon as it is there.
- **No command waits for the file**, also on a busy disk. Closing, Save As, a release, a branch, and adding a picture, a background or an update from 3D still do.
- **What you draw survives a crash of ECAD also while the disk is busy.** Closing says **Saving** when the file takes longer than a moment, and closes by itself when it is done.
- **A damaged file that could no longer be written says so when you open it**, instead of keeping your work out of the file. Save As makes a sound copy, and the message names a picture that is lost.
- When a network drive goes away, the bottom bar says so within a few seconds, and no longer that the file was replaced.
- A project opened read-only says how many changes its file does not have yet, and shows them.
- Enter in **New project**'s name creates the project.
- After a crash ECAD says only how many of your last changes were put back, in a message that goes by itself. A project that another window has open says so in the same way.
- After **New project** the bottom bar shows the new project's own pages.
- After an update Home says so once, with a button to What's new. The list of changes under the recent projects is gone.
- After **Save As** the old file's recovery journal always goes. Now and then it was left beside the old file, which then got back changes made for the new one when it was opened.
