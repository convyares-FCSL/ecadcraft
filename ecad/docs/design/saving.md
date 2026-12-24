# Saving: work goes into the file by itself

There is no Save. Every change is kept as it is made, and written into the project's `.ecad` file shortly after.
Nobody has to remember anything, and nothing asks. How it looks to a person is in
[../user/saving.md](../user/saving.md); what a write puts in the file is in
[../reference/file-format.md](../reference/file-format.md), "Saving".

## What is kept, and when

A change is in one of three places, each safer than the one before:

| Place | When | What is lost if ECAD or the computer stops there |
| --- | --- | --- |
| memory | the moment the change is made | that change |
| the journal, `<name>.ecad.journal` | at once: a thread writes and flushes it straight after the change | nothing |
| the file | 2 s after the last change, and at least every 30 s while work goes on | nothing |

The journal is the short buffer: it holds only what the file does not have yet, and it is deleted when the file has
everything. A copy of the `.ecad` made a moment after work stops is complete.

- **A write is one step for the file.** Either all of it is there or none (one redb write transaction). A change
  is taken out of the journal only after the file is known to hold it, so there is no moment when it is in
  neither.
- **Some things write at once**, because they need the file to be right: closing, quitting, Save As, issuing or releasing a
  revision, and every branch action (new, switch, merge, rename, archive).
- **Closing asks nothing.** It writes what is left. A change that is not wanted is undone, or left on a branch.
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

## When the file cannot be written

Work goes on. The changes stay in the journal, the bottom bar says **Not in the file yet** with the reason and
offers Save As, and ECAD tries again every 5 s. When a write works again the bar goes back to **Saved**. There is no
dialog, and it is said once.

| What happened | What ECAD does |
| --- | --- |
| The disk is full | tries again; the write that failed left the file as it was |
| The file is read-only or locked by another program | tries again |
| The file was moved, deleted or replaced by another | never writes to a file it did not open; Save As makes a new one |
| The folder is gone, or its drive is | tries again, in case the drive comes back |

- **A second place for the journal.** When the folder of the file cannot be trusted (the file is not there any
  more, or the journal beside it cannot be written), the journal goes to ECAD's settings folder,
  `recovery/<project ID>.journal`. The next open of the project, wherever its file is then, finds it.
- **Closing while the file cannot be written** keeps the journal and asks nothing: the changes are put back when the
  project is opened again.
- **ECAD asks before closing only when closing would lose work**: neither the file nor a journal can be written, or
  the project was opened read-only and changed.
- **A journal that does not follow the file** (the file was replaced by an older copy or a copy that went another way) is
  never applied. It is kept beside, with `.refused` added to its name, and the open says so.

## A file that is damaged

Every open checks the file, in the released app as in a test build, and a damaged one is opened read-only and left as
it is. What is checked, and when, follows from what it costs. Measured on the large bench project (135 MB, 170,000 steps
before its snapshot), on a busy 14-core computer (load 13 to 18):

| Check | When | Cost |
| --- | --- | ---: |
| the steps opening reads, and the snapshot's parts, against their hashes | while opening | part of reading them |
| the drawing against the model's rules | while opening | 0.09 s |
| the steps before the snapshot, and whether they give the snapshot | in the background, once the project is shown | 9 s |
| the indexes and nets, tag numbers and undo stacks against fresh ones | only in **Verify** | 0.4 s and more |

- **The background check holds nothing up.** It runs on the background pool, and work goes on. A write that falls due
  meanwhile waits for the answer, with the changes safe in the journal, so a damaged file is not written to. What needs the
  file at once (closing, Save As, a release, a branch action) does not wait: it is what the person asked for.
- **When it finds damage** the project becomes read-only and says so once, in one sentence. Save As keeps the drawing
  in a new, sound file, without the history.
- **The last row is not for the released app.** Those are worked out by the program from the drawing, and opening builds the
  indexes and nets afresh, so a difference would be a fault of the program in a sound file.

## A new project

New asks for a name and a folder, and the file is made there and then. The folder shown first is the default one,
and a name that is taken gets a number. So a project always has a file, and there is no first save to ask about.

If the file cannot be made, the project opens all the same. Its changes are journalled in the settings folder,
the bottom bar offers Save As, and the next start brings it back.

## Agents and runs without a window

- `ecad-mcp` writes after each call that changed something, and what is left when its input ends.
- The `save` tool stays, for one need: an agent that hands the file to another program must know that the file has
  everything. It answers once it has.
- In the window there is no such command. Ctrl+S shows how the work is kept, and writes nothing.

## How it is built

A write has three parts (`ecad-file`): `prepare_save` reads the project and makes the rows; `DiskSave::write` checks
that the file is still the one opened, writes the rows, and lets go of the file; `finish_save` marks the changes as
written. The first and last are short and run where the project is changed. The middle one touches nothing of the project,
so work goes on meanwhile. Only one write is made at a time: anything that needs the file waits for the one under way first.
The file may be read while it is written: `ecad-store` keeps its handle until no read is open on it. What the steps
not yet in the file change in the branches (closed by a merge, open again by its undo) is worked out when they are read.
