# Saving

There is no Save button. ECAD puts your work into the project's `.ecadproj` file by itself, and nothing asks you to
save, also when you close. This guide says how your work is kept and how to get back to an earlier state.

## How your work is kept

- Every change is kept on the disk at once, in a **recovery journal** beside the file. If ECAD or the computer
  stops, the next open puts it back ([Recovery](recovery.md)).
- No command waits for the file. Only closing, a release, a branch, and adding a picture, a background or an update from 3D do.
- The changes go into the `.ecadproj` file about **2 seconds after your last change**, and at least every
  **30 seconds** while you keep working. Copy the file a moment after you stop and the copy has everything.
- Closing the project or the window writes what is left first. When the disk is busy the window says **Saving** and the
  project's name until the file has everything, and then closes by itself. **Cancel** there goes back to the project.
- The file keeps the whole history of the project, not only its last state.

### A new project

- **New project left as its dialog offers it** (nothing typed or chosen) has no file until you change something. The first
  change makes `Untitled.ecadproj` in the folder for new projects, and the bottom bar says its name. Close it unchanged and it
  leaves nothing.
- **One you give anything in the dialog**, such as a name, a project number or a language, and one made from a sample, has its file at once.
- A name that is taken gets a number, `Untitled 2.ecadproj`. No file is ever replaced.

## The save state

It is at the left of the bottom bar. Rest the pointer on it for the whole sentence.

| It says | It means |
| --- | --- |
| **Opened hh:mm** | nothing has changed since you opened the project |
| **Saving…** | your last changes are on their way into the file |
| **Saved hh:mm** | the file has everything since that time |
| **Copying to** *name*… | **Save As…** is making the new file; go on working |
| **Not in the file yet** | the file cannot be written just now; the reason is in its text |
| **No file yet** | nothing in the new project has been changed yet, and the first change makes its file. After a change: the file could not be made; your changes are kept in ECAD's settings folder, and ECAD tries again every few seconds |
| **Read-only** | the file cannot be changed from here ([Projects](projects.md), "Read-only projects") |

**Ctrl+S** says the same in the bottom bar, `All changes are saved.` or what is wrong. It writes nothing.

## When the file cannot be written

Go on working. Your changes stay in the journal, and ECAD tries again every few seconds: when the disk has room
or the drive is back, the bar says **Saved** again. Click **Not in the file yet** for **Save As…**, which makes a new file.

- **You moved, renamed, deleted or replaced the file while it was open.** ECAD never writes to a file it did not
  open. Put it back, or use **Save As…**.
- **The folder cannot be reached**: its drive is away, or the folder was moved or deleted. The bar says so within a few seconds,
  and ECAD keeps trying.
- **A network drive went away and is back.** ECAD opens the file again by itself and writes your changes. If somebody else
  has opened the file meanwhile, it waits until they close it. If they changed it, the bar says that the file **was changed
  by somebody else while its drive was away**: ECAD does not write to it any more, and **Save As…** keeps your work as a
  copy. The two are not joined.
- **You use Save As… while the drive is away.** The new file holds the drawing as it is, without its earlier history, and
  ECAD says so. The history is still in the old file.
- **You close while it still cannot be written.** The changes stay in the journal, and are put back when you open the
  project again.
- ECAD asks before closing only when closing would lose work: the project is read-only and you changed it, somebody
  else has the file since its drive was away, or neither the file nor the journal can be written. **Save As…** keeps the changes, **Close without them** drops them, **Cancel**
  goes back.

## Getting back to an earlier state

- **Undo** (Ctrl+Z) takes back the last change, and Redo (Ctrl+Y) brings it again. Undo still works after you
  close the project and open it again. It stops at the new project: its creation is never taken back.
- **Undo and Redo ask first when the change was made on another screen.** A line under the two buttons says what it was and where, such as
  `Last change: Edit cable: -W01, in Wiring ▸ Cables. Press again to undo it.` Nothing has changed yet; press again and it is undone, and you stay where you are. Several
  from that same screen then go one by one without another question. Do anything else, such as a click or Esc, and the question is gone; the wheel and zooming leave it.
- **Going back and forth** over the steps you have just undone or redone asks nothing. What takes you to another screen, such as a page added in PLC and shown in
  Draw, counts as made on the screen you end on.
- **A change by an agent, or from before you opened the project,** is asked about too.
- **Point at Undo or Redo** to read what it would take back or bring back, and where.
- **Back to the start of this session** in History puts the project back as it was when you opened it. It is one
  new step, so Undo takes it back.
- **Restore** in History makes the project as it was at a change or checkpoint you select. It is one new step too
  ([History](history.md)).
- **A branch** is a place to try something without touching the main work: make one in History, and merge it or
  leave it ([History](history.md), "Work on a branch").
- **Show** in History opens an earlier state read-only, to look without changing anything.

## A copy

**File ▸ Save As…** writes the project under a new name, with its full history, and you go on in the new file. The
old one stays as it was.

The new file is made while you go on drawing, and has its name only when it is complete.

- **What you draw meanwhile** goes into the new file, not into the old one. Should the computer stop before the new file is
  there, your changes come back when you open the old one.
- **If it cannot be made** (the disk is full, the folder is gone or may not be written to), ECAD says why. You are still in the
  old file, with every change, and nothing half made is left.
- **Closing, opening another project or a second Save As** waits until the copy is made. The window says so; **Cancel** goes
  back to the drawing, and the copy goes on.
