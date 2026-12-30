# Saving: work goes into the file by itself

There is no Save. Every change is kept as it is made, and written into the project's `.ecadproj` file shortly after.
Nobody has to remember anything, and nothing asks. How it looks to a person is in
[../user/saving.md](../user/saving.md); what a write puts in the file is in
[../reference/file-format.md](../reference/file-format.md), "Saving".

## What is kept, and when

A change is in one of four places, each safer than the one before:

| Place | When | What is lost if ECAD or the computer stops there |
| --- | --- | --- |
| memory | the moment the change is made | that change |
| the journal, `<name>.ecadproj.journal`, written | at once: a thread writes it straight after the change | nothing when ECAD is killed or crashes; the change when the power goes |
| the journal, flushed | as soon as the disk allows: a second thread flushes it | nothing |
| the file | 2 s after the last change, and at least every 30 s while work goes on | nothing |

The journal is the short buffer: it holds only what the file does not have yet, and it is deleted when the file has
everything. A copy of the `.ecadproj` made a moment after work stops is complete.

- **A command is the edit and its record.** Nobody waits for the file, an agent no more than a person: a write under way
  goes on beside the work, and what is changed meanwhile goes in the next.
- **An agent is answered once the journal has its change, flushed**, so what was answered survives a kill or a power cut.
  Where no journal can be written, neither beside the file nor in the settings folder, the change goes into the file before
  the answer. When that fails too, the answer says that the change is only in memory.
- **The window never waits for the disk.** The change is handed to the journal's thread in the same frame, and the thread
  hands it to the operating system straight away, also while an earlier flush is under way
  ([The journal on the disk](#the-journal-on-the-disk)). An agent working in the window gets its answer when its change is
  flushed, while the window goes on.

- **A write is one step for the file.** Either all of it is there or none (one redb write transaction). A change
  is taken out of the journal only after the file is known to hold it, so there is no moment when it is in
  neither.
- **Some things write at once and wait for it**, because they need the file to be right: closing, quitting, issuing
  or releasing a revision, and every branch action (new, switch, merge, rename, archive). So does what brings bytes of its
  own: a picture added or replaced, a background drawing placed, an update from 3D.
- **Closing asks nothing.** It writes what is left. A change that is not wanted is undone, or left on a branch.
- **Closing waits for the file**, though the journal has everything: whoever copies the file, or opens it again or on another
  computer, once ECAD is gone must find it whole and free. The write and its flushes run beside the window. When they take
  longer than a tenth of a second the window says **Saving** and the project's name, with **Cancel** to stay, and closes by
  itself when the file has everything. When the file cannot be written, closing waits for the journal's flush instead, and
  does not try the file again and again.
- **Opening asks nothing.** Work found in a journal is put back, with its authors and its undo history, and the
  command line says how many changes there were.
- **Back to where the session started** is one entry in History. It is an ordinary restore step, so Undo takes it
  back.

## Why these times

Measured on the large bench project (134 MB; `ecad-bench --write large churned`, then
`ecad-bench --saves <file>`), milliseconds. Each figure is the middle one of three runs on a busy 14-core computer (load
18 to 21), so a quiet one should do no worse:

| Changes in one write | making it (drawing thread) | the whole write | the journal |
| ---: | ---: | ---: | ---: |
| 1 | 0.3 | 4 | 0.5 |
| 10 | 0.6 | 5 | 1.7 |
| 100 | 3 | 8 | 4 |
| 1,000 | 59 | 117 | 57 |

- The whole write of a few changes is usually 3 to 8 ms, was 21 ms in one of the runs, and can be seconds when
  another program holds the disk. That is a stutter, so only the making of it is on the drawing thread. The writing is on a
  thread of its own.
- The size of a write hardly matters up to 100 changes, so waiting longer would save little. **2 s** is short
  enough that copying the file after stopping gets everything, and long enough that a run of quick changes is one
  write.
- **30 s** keeps the journal short during steady work, and keeps a write well under the 1,000 changes where
  making it would be felt.
- The journal takes about half a millisecond for a change, so it does not wait to collect them.
- **An image, a background drawing and an update from 3D are written at once**, without the wait: the journal holds steps, not their bytes, so
  only the file can bring them back after a crash. These are the commands that wait for the file.

**The flush is the journal's whole cost**, and it is the disk's: about a millisecond as a rule on an NVMe disk, but while
other programs write a lot to the same disk one flush in some twenty can take over 100 ms, and now and then one takes
seconds. That tail is the disk's queue, and no order of ECAD's own writes takes it away. An agent waits for the flush all the
same, because an answer that a power cut can undo is not an answer. The window goes on, and what is drawn while a flush is slow
is with the operating system already: only a power cut in that time loses it.

**Closing costs eight flushes of the file**, one after the other: the storage engine marks the file as in use, writes the
change in two steps, and marks it as closed. On a quiet disk that is 10 to 40 ms; on a busy one any of them can take
seconds.

## The journal on the disk

A write hands bytes to the operating system, which keeps them when ECAD ends in any way. A flush puts them on the disk, where
they outlive a power cut. The two run on a thread each, so a flush that is stuck holds up no write.

- **The order.** The journal is only ever added to at its end. One flush runs at a time and covers all that was written before
  it began; what is written meanwhile goes in the next. So everything up to the last flush that ended is on the disk whole,
  and of what came after it any part may be: some of it, none, or a later part without an earlier one.
- **Reading it back** needs nothing more in the format. Each change has its length, its checksum and its link to the change
  before, so reading takes the changes from the first to the last whole one and stops there. That is always a state the
  project was in, with at least everything flushed. Some systems leave zeros where a write never reached the disk: a change
  that runs into zeros up to the end counts as torn, as one cut short does, and not as damage.
- **When a flush fails**, nobody can say what of the bytes since the last good one is on the disk. The changes are kept in
  memory until they are flushed, so they are written again from there: the same bytes at the same place, or all of them in
  the settings folder. What was there stays until it is written over.
- **When a write itself is held up** (the disk's own journal is full, a drive went away), nothing can be handed over until it
  ends. What is drawn meanwhile is in memory only, and is written the moment it does. No frame waits for that either. On
  Linux it is rare, but it happens: the longest measured was two seconds.
- **On Windows** calls made through one handle run one after the other, so the flush has a handle of its own, opened on the
  same file. ECAD relies on this: `FlushFileBuffers` flushes the file, also what was written through another handle; and
  a write goes on while another handle of the file is being flushed. If the second does not hold on some drive, a
  write waits for the flush, and nothing else changes. A journal deleted while its flush runs keeps its name on a share until
  that flush ends; the next change then goes to the settings folder.

Drawing 300 changes 50 ms apart on a disk that other programs keep busy, the time from a change until the journal has it,
before and after the two were taken apart, in ms:

| Until | Order | Middle | 1 in 10 over | 1 in 100 over | Longest | Over 16 ms |
| --- | --- | --- | --- | --- | --- | --- |
| the system has it (safe from a crash of ECAD) | a write waits for the flush before it | 0.19 | 6.5 | 688 | 842 | 29 of 300 |
| | taken apart | 0.17 | 2.5 | 207 | 364 | 7 of 300 |
| it is flushed (safe from a power cut) | a write waits for the flush before it | 1.1 | 46 | 741 | 894 | 37 of 300 |
| | taken apart | 1.2 | 75 | 748 | 903 | 42 of 300 |

What still takes long waits behind a write that the system holds up: one such write in a run, and what is drawn behind it.

## When the file cannot be written

Work goes on. The changes stay in the journal, the bottom bar says **Not in the file yet** with the reason and
offers Save As, and ECAD tries again every 5 s. When a write works again the bar goes back to **Saved**. There is no
dialog, and it is said once.

It is said within a few seconds, also while someone draws without a pause: when the journal beside the file cannot be
written, the file is tried at once, whatever else is waiting. A fault of the file alone (moved, or locked by another
program) shows at its next write, 30 s away at most.

| What happened | What ECAD does |
| --- | --- |
| The disk is full | tries again; the write that failed left the file as it was |
| The file is read-only or locked by another program | tries again |
| The file was moved, deleted or replaced by another, and its folder is there | never writes to a file it did not open; Save As makes a new one |
| The folder cannot be reached: its drive is away, or it was moved or deleted | says that, never that the file was replaced, and tries again ([A network drive](#a-network-drive)) |

- **A second place for the journal.** When the folder of the file cannot be trusted (the file is not there any
  more, or the journal beside it cannot be written), the journal goes to ECAD's settings folder,
  `recovery/<project ID>.journal`. The next open of the project, wherever its file is then, finds it.
- **Closing while the file cannot be written** keeps the journal and asks nothing: the changes are put back when the
  project is opened again.
- **ECAD asks before closing only when closing would lose work**: neither the file nor a journal can be written,
  the project was opened read-only and changed, or somebody else has the file or changed it while its drive was away
  (there is a journal, but it does not fit their file).
- **A journal that does not follow the file** (the file was replaced by an older copy or a copy that went another way) is
  never applied. It is kept beside, with `.refused` added to its name, and the open says so.

- **A project opened read-only** (a second window, an agent with writes off, a damaged or write-protected file) shows
  the work a journal has and the file does not, and says how many changes that is. It changes no journal.

## A network drive

A network drive differs from a disk in two ways.

**It may not flush a folder.** New and Save As write a file under a temporary name, flush it, rename it and flush the
folder, so that the name is there after a power cut too. A Windows share cannot do the last step. Where the system
says so (error 1 or 50), the file is flushed once more under its new name and counts as saved. Any other error
still means that the save is not confirmed.

**It goes and comes back**, and nothing says so. Every handle on it is then dead for good, and the server has let
go of the lock, so another session may open the file and write it. So:

1. **Every write asks for the lock first**, also when nothing seemed to happen. The journal beside the file is made,
   opened again or deleted only under the lock too.
   On a disk of this computer the lock file is only compared; elsewhere it is flushed too, which asks the server.
2. **Each new try opens the file again**: the lock first, then the file on a new handle, then three questions. Is it the
   same project? Is its head one this session wrote? Does the journal beside it hold only this session's changes?
   Nothing is written before the answers.
3. **Yes to all three**: the changes are written, the journal comes back from the settings folder, and the bar says
   **Saved**.
4. **Another session has the lock**: nothing is written, the bar says so, and ECAD tries again until that session closes
   the file.
5. **Somebody changed the file, or took the journal and went on**: this session never writes to it again. The bar says so
   in one sentence, the changes stay in the journal in the settings folder, and Save As makes a copy with all of them.
   ECAD never joins the two by itself.

- **Between the questions and the write** nobody else can come in, because the lock is held. If the drive goes again just
  then, the handles die with the lock. The branch head is checked once more inside the write transaction.
- **A save whose answer got lost** when the drive went may be in the file or not. Both heads are known, so
  either counts as this session's own.
- **The journals.** The one beside the file stays behind when the drive goes, and a whole one is made in the settings
  folder. When the file is this session's again, the first is written over or deleted, and then the second goes.
- **Save As while the drive is away** cannot copy the history, which is in the file. The new file holds the drawing as it is,
  and ECAD says that the history is not in it. The same goes when the file there is no longer the one this session knew.
- **After Save As** the journal is beside the new file as soon as that file is there, also when that file is not confirmed yet. The old file's
  journal is deleted when the new file is confirmed. When it cannot be deleted, ECAD says so.

This is tested with a simulated drive (`ecad_store::dev::drive`).

## Save As

The new file is made on a thread of its own, and work goes on (`ecad_engine::project::save_as`).

- **What it has.** The project as it was when Save As was chosen, with what was not in the old file yet. The old file is not
  written from then on, so it stays as it was.
- **One wait for the disk.** The copy goes to a temporary file beside the target. None of the engine's own flushes is waited for
  while it is made: nobody has the file yet, and one that a crash leaves half made is not used. When it is whole it is flushed
  once, renamed, and its folder is flushed. So no other program sees half a file.
- **What is drawn meanwhile** is kept like any change the file does not have, in the journal. The journal is in the settings
  folder until the new file is there: it names the project, which both files are, and it continues a step both have. After a
  crash it comes back with whichever of the two is opened. Then it goes on beside the new file, and the changes are
  written there as after any other edit. Without a settings folder it stays beside the old file.
- **A failure** changes nothing. The project stays in the old file with every change, which is then written there as usual.
- **What needs the file waits for the copy**: closing, a branch, a release, a picture, a second Save As. For a close and a
  second Save As the window says what it waits for; the others hold it up, as they do while they write.
- **A damaged or read-only project keeps no journal**, so what is drawn while its copy is made is on the disk only once the new
  file has it.
- **Agents and runs without a window** get their answer when the new file is whole.

## A file that is damaged

Every open checks the file, in the released app as in a test build, and a damaged one is opened read-only and left as
it is. What is checked, and when, follows from what it costs. Measured on the large bench project (135 MB, 170,000 steps
before its snapshot), on a busy 14-core computer (load 13 to 18):

| Check | When | Cost |
| --- | --- | ---: |
| the steps opening reads, and the snapshot's parts, against their hashes | while opening | part of reading them |
| the drawing against the model's rules | while opening | 0.09 s |
| whether a save could be written to the file | while opening | 0.003 s |
| the steps before the snapshot, and whether they give the snapshot | in the background, once the project is shown | 9 s |
| the indexes and nets, tag numbers and undo stacks against fresh ones | only in **Verify** | 0.4 s and more |

- **The background check holds nothing up.** It runs on the background pool, and work goes on. A write that falls due
  meanwhile waits for the answer, with the changes safe in the journal, so a damaged file is not written to. What needs the
  file at once (closing, Save As, a release, a branch action) does not wait: it is what the person asked for.
- **A write waits for it 10 s at most.** The large project's check ends within that on a local disk. Over a slow network
  it can take minutes, and work that stays out of the file that long is a greater risk than one more write to a file that
  may be damaged already: a write only adds. So the check stops and the write is made. The check starts again, from the
  beginning, once the file has everything and nothing has been changed for 60 s.
- **The day's copy reads the file too** (`ecad_engine::copies`, [Recovery](../user/recovery.md#daily-copies)), and makes way for a
  write in the same way. It copies the rows into a file of its own, and from then on it is the copy that is checked, whole, so
  the project's file is free after the copying.
- **Whether the file can be written is tried, not guessed.** A damaged page can leave the whole drawing readable and still stop
  every save. So opening writes one: a change, a snapshot and the file's own rows, through the storage engine as
  ever, but what it writes stays in memory and is dropped. Then it goes to each picture, drawing part and snapshot, where the
  next one may come to stand beside it, and reads the place and not the content. That takes 1.4 ms on the medium project and
  2.8 ms on the large one. A file that fails is damaged, as if part of the drawing did not read. A file that was not
  closed cleanly is read whole by the repair and is not asked again.
- **When it finds damage** the project becomes read-only and says so once, in one sentence. So it does when a page turns out
  damaged later, by an undo or a picture shown: a storage engine that stopped at one does nothing more with the file, so
  waiting and trying again would be no help. Save As then reads the file again, row by row, as for one found damaged
  at opening, and keeps the history if what is left of it proves the drawing. Otherwise the new file has the drawing alone.
- **The last row is not for the released app.** Those are worked out by the program from the drawing, and opening builds the
  indexes and nets afresh, so a difference would be a fault of the program in a sound file.

**What is shown of a damaged file** is the newest state that can be proved: every hash and chain value in it agrees and the
drawing keeps the model's rules. ECAD never shows a guess.

1. The branch shown last, from its newest snapshot that is whole and the changes after it as far as the chain holds; else
   from an older snapshot; else from the first change. Another branch is shown only when that one gives nothing, and the
   message names both.
2. One sentence says which state it is: when its last change was made, and how many changes after it are missing, or
   that this is not known. A background whose kept DXF is lost is named by its page. A picture whose bytes are damaged
   makes no file read-only: it is found when it is shown, Checks and Library ▸ Images name it, and **Replace** mends it.
   The first page of a picture is the exception: it also holds the picture's place in the file, so nothing more could be
   written there. The project opens read-only, the sentence names the picture, and in the file made by Save As
   everything else is there and **Replace** puts the picture back. Part views of a panel from 3D are counted: they have no
   name of their own.
3. The rest follows from the project being read-only: the file is never written, not even by the storage engine's own repair,
   which is tried on a copy in memory. Its journal is put on top only when it goes on from exactly the state shown;
   otherwise it stays where it is, and that is said.
4. **Save As** makes a new file with the history, and checks the whole of it before it takes the name. When the history has a
   gap, the new file holds the drawing alone, and the command line says so.

**A file is called damaged only when it was read at one moment.** Another session may save while it is read, and the pages of
two moments do not hold together. So the project is read through one view, and a file that seems damaged but was saved
meanwhile is opened again; if that happens every time, it is refused as open in another session.

How the rows are read is in [File format](../reference/file-format.md), "Damage and Verify". There is no repair in place and no
page-level repair tool: a file of which nothing can be read is refused, in one sentence that says what to do.

## A new project

New asks for a name and a folder. The folder shown first is the default one, and a name that is taken gets a number.

- **The dialog answered as it stood**: the file is made at the project's first change, so one nobody changed leaves nothing. The file
  is made as Save As makes one, on a thread, and the journal in the settings folder has the changes until it is there. Closing, a
  release, a branch and a picture wait for it.
- **A name, a folder, a standard or a sample was chosen**: the file is made there and then.
- The new file takes its name only where no file has it, also one that came while it was written. Two windows get two files.

So a changed project always has a file or is getting one, and there is no first save to ask about.

If the file cannot be made, the project opens all the same. Its changes are journalled in the settings folder,
the bottom bar offers Save As, and the next start brings it back. A file due at the first change is tried again every few seconds.

Between the new file taking its name and the journal in the settings folder being deleted there is a moment. A program killed in it
has the project twice at the next start: in its file, and brought back from the journal in another. Nothing is lost.

## Agents and runs without a window

- `ecad-mcp` keeps the same times as the window, also between calls, and writes what is left when its input ends.
- The `save` tool stays, for one need: an agent that hands the file to another program must know that the file has
  everything. It answers once it has.
- In the window there is no such command. Ctrl+S shows how the work is kept, and writes nothing.

## How it is built

A write has three parts (`ecad-file`): `prepare_save` reads the project and makes the rows; `DiskSave::write` checks
that the file is still the one opened and its lock still held, writes the rows, and lets go of the file; `finish_save` marks the changes as
written. The first and last are short and run where the project is changed. The middle one touches nothing of the project,
so work goes on meanwhile. Only one write is made at a time: anything that needs the file waits for the one under way first.
The file may be read while it is written: `ecad-store` keeps its handle until no read is open on it. What the steps
not yet in the file change in the branches (closed by a merge, open again by its undo) is worked out when they are read.
