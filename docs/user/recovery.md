# Recovery after a crash

A crash, a power cut or a killed program does not lose your work. You do nothing to turn this on, and nothing asks.

## After a crash

Home says at the next start that there is work to recover, and **Go to Recover** shows it. **Recover** opens the project; you can also open it as usual. What was not yet in the file is put back, change by change, with who made it and
with its undo history. A message over the page says how many changes were put back,
and goes by itself. If you do not want them, undo them.

**A project that had no file yet** is in **Recover** too. Nothing opens until you choose. **Recover** opens it and gives it a file in the folder for new projects, `Untitled.ecadproj` or the next free name, and a message
says where. When it is still open in another window or program, ECAD says so. **Discard…** asks first; after it, the project is not offered
again.

## What you can expect

- **Nothing you had finished is lost when ECAD crashes or is ended.** Each change is written to the **recovery journal** as
  soon as it is made, within a millisecond as a rule, also while the disk is busy.
- **After a power cut** at most the last moment is missing: the disk has a change about a millisecond after it is made on a
  quiet computer. While other programs keep the disk busy that can take seconds.
- **The journal is short-lived.** It holds only what the file does not have yet, and is deleted when the file has
  everything.
- **Damage is cut, not guessed.** Each change in the journal is checked against the file it continues (the same
  hash chain as the file's history). If part of the journal is damaged, the changes before the damage are put back,
  the message says why, and a copy of the journal is kept with `.refused` added to its name.
- **A journal that does not fit the file** (another project's, or the file was replaced by an older copy) is never
  applied. It is kept with `.refused` added to its name, and the open message says why.
- **When the project file itself is damaged**, it opens read-only at the newest state that can be proved
  ([A damaged file](projects.md#a-damaged-file)). The journal's changes are put on top only when they go on from exactly
  that state. Otherwise the message says so, and the journal is left as it is.
- **When only one place of the file is damaged**, all of the drawing may still be there, and yet nothing could be written to the
  file any more. ECAD finds that as it opens: the project is read-only from the start, and the message names a
  picture that is lost. **Save As** makes a sound file with everything else.
- **A journal that cannot be read right now** (another program has it open) is left where it is and read the next
  time you open the project. The open message says so.
- **Opened read-only**, a project shows what its journal holds too, and the message says how many changes are **not in the
  file yet**. The journal is left as it is. This goes for a second window, and for an agent that may not write. The journal
  in the settings folder is found only on the computer that made it.
- **After Save As** the changes you make are in the new file's journal, never in the old one's.

## Daily copies

ECAD keeps a copy of a project for each of the last seven days you opened it, in a folder of its own on this computer.

- **The copy is made after the project is open**, once a day, and nothing waits for it. It holds what the file held then. It
  is checked before the oldest copy goes.
- **When a file cannot be read**, because it is damaged, empty or gone, ECAD shows the days it has copies of. The one you
  choose opens as a new file beside the old one, `Panel A (copy of 2026-12-25).ecadproj`, or in the folder for new projects when
  that folder cannot be written. The old file is never changed.
- **When only part of a file is lost**, the rest opens read-only as before, and the copies are offered too.
- **Settings ▸ Folders and copies** sets how many days are kept, 3, 7, 14 or 30, and the folder. Copies already made stay in the
  folder they are in.
- ECAD deletes only copies that it made there itself. In your own folders it deletes nothing.
- A copy that cannot be made, for example on a full disk, is said once at the command line. The project is not affected.

Limits: a project opened read-only is not copied, and neither is one that has no file yet. The copies belong to the file's
place: after you move or rename a project, new copies are made for the new place and the earlier ones are not offered there. A copy
is on this computer only, so it does not replace a backup of your disk.

## The files

| File | What it is |
| --- | --- |
| `<name>.ecadproj.journal` | Changes on their way into the file; gone when the file has them |
| `<name>.ecadproj.journal.refused` | A journal, or a part of one, that could not be used, kept for inspection |
| `recovery/<project ID>.journal` in the settings folder | The same for a project with no file yet, or whose folder cannot be written or whose drive is away |
| `recovery/<project ID>.journal.let-go` in the settings folder | The work of a project with no file that you let go of on Home. ECAD does not read or delete it |
| `pictures/<number>.png` in the settings folder | The picture [Home](projects.md#recent) shows of each project on its list; gone when the project is taken off it |
| `copies/<name>-<number>/<date>.ecadproj` in the settings folder | The [daily copies](#daily-copies) of one project, with `copies.json`, the list of them |

Leave them where they are while ECAD runs. A `.refused` file can be deleted at any time.

## Agents

An agent's work is put back the same way, however many changes there were, with the agent as their author. The open
message says how many. An agent is told that a change is done only once it is in the journal, on the disk; if it can be
written nowhere, the answer says so.

## Limitations

- If the journal cannot be written (a full disk, a folder you cannot write to), the command line says so once. ECAD
  still writes your changes into the file.
- The journal holds at most 1,000,000 changes or 256 MB. That is only reached when the file cannot be written for a
  very long time; the command line says so.
