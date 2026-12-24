## Files and Home

- **Open** and **Save As** use your system's own file dialogs; Save As can make a new folder.
- **Open** keeps the project you have open until you choose another file; **Cancel** keeps it.
- Every path you give (exports, Place drawing, CSV and DXF imports, a copied standard) is chosen with **Choose…** in the system's dialog, never typed.
- After Save As the command line says **Saved to** and the file.
- DXF files are named by the project, the page number and title (`demo 01 Supply.dxf`), so they sort in book order.
- Publish writes into an `export` folder beside the project unless you choose another.
- Opening a project no longer holds the window: Home says **Opening** and the file's name until it is open.
- **There is no Save button.** Your work goes into the file by itself about 2 seconds after your last change, and closing asks nothing. The bottom bar shows how it is kept.
- After a crash, the next open puts your last changes back by itself.
- **Back to the start of this session** in History undoes a whole session in one step, which Undo takes back.
- **New project** always makes the project's file; a name that is taken gets a number.
- A file saved by an older or a newer ECAD in another file version is refused with one sentence that says which. It no longer opens read-only.
- **A damaged file is found in every project you open.** ECAD checks the drawing as it opens and the file's history just after, and a damaged project becomes read-only, with the file left as it is.
- **A damaged file opens at what is still sound.** Where such a file was refused before, it now opens read-only at the newest state that can be proved, says when that was and how many changes are missing, and Save As makes a sound new file from it.
- **Saving on a network drive.** New and Save As work on a Windows share, and when the drive was away and is back, ECAD goes on writing to the file by itself. If somebody else changed the file meanwhile, it is left alone and Save As keeps your work as a copy.
- A project opened read-only says how many changes its file does not have yet, and shows them.
