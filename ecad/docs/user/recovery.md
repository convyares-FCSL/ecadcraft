# Recovering unsaved work

ECAD keeps your unsaved changes safe in a **recovery journal** while you work, so a crash, a power
cut or a killed program does not lose what you did since the last save. You do nothing to turn it
on.

## Unsaved work after a crash

1. Open the project again as usual (**Project menu ▸ Open project…**, or `ecad-desktop <project.ecad>`).
2. If the last session ended without saving, ECAD asks **Recover unsaved work?** It says how many
   changes there are and names the last one, for example `The last: WIRE`.
3. Click **Recover**. The changes are applied as you made them, with their undo history, and the
   project shows **Unsaved changes (n)**.
4. Save (Ctrl+S) to keep them in the file.

Click **Discard** instead to open the project as it was last saved. Nothing is deleted: the
journal is kept beside the file with `.discarded` added to its name (only the latest one is kept).

Until you choose, nothing else in the project can be changed, and closing the question does not
choose: no edits, no undo, no Save As, and no new branch or switch to another one.

**A project that had no file yet.** Work in a new project you never saved is journalled too, in
ECAD's settings folder. If ECAD ends without saving it, the next start of `ecad-desktop` (with no
project named) asks the same question: **Recover** opens the recovered project, still without a
file, and **Discard** keeps its journal aside and starts a new project. Save As gives it a file.

## What you can expect

- **Up to about 2 seconds lost.** Changes are written to the journal in batches: after 2 seconds,
  or at once when 20 are waiting. Everything older is safe.
- **A clean save leaves no journal.** Save empties it; closing the project deletes it, whether you
  saved or chose **Discard** in the close question.
- **Damage is cut, not guessed.** Each change in the journal is checked against the file it
  continues (the same hash chain as the file's history) before anything is offered. If part of
  the journal is damaged, only the changes before the damage are offered, and the question says
  why. A change the project's own checks refuse ends the recovery there, and the reply says how
  many could not be recovered; the journal as it was offered is copied aside with `.refused` added
  to its name first.
- **A journal that cannot be used** (another project's, a file saved elsewhere since, or not a
  journal at all) is never applied. It is renamed with `.refused` added to its name, the project
  opens as saved, and the open message says why.
- **A journal that cannot be read right now** (another program has it open, or you may not read
  it) is left exactly where it is and offered the next time you open the project. The open message
  says so; save to keep the work of this session.
- **Read-only opens** (another session is editing the file, or the file is damaged) never read or
  change the journal: it belongs to the session that can save.

## The files

| File | What it is |
| --- | --- |
| `<name>.ecad.journal` | Unsaved changes of the project, beside its file; gone after Save |
| `<name>.ecad.journal.discarded` | The journal you last chose **Discard** for |
| `<name>.ecad.journal.refused` | A journal that could not be used, or the changes a recovery could not apply, kept for inspection |
| `recovery/<project ID>.journal` in the settings folder | Unsaved changes of a project with no file yet; the `recovery` folder goes when its last file does |

Leave them where they are while ECAD runs. A `.discarded` or `.refused` file can be deleted at any
time.

## From the command line and agents

The open message says what was found, for example
`This project has unsaved work from a session that ended without saving: 3 changes, the last: WIRE.`
Then:

- `recoverjournal {}` recovers it. The reply gives `recovered` and `refused` counts. The recovered
  changes keep the author they were recorded with.
- `discardjournal {}` discards it. The reply gives `kept_as`, the journal's new path.

Both change the project or its files, so an agent runs them only with writes on. An agent's call records
at most one change, so an agent can recover a single change. With more, `recoverjournal` is refused before
anything is applied and the offer stays: recover it in ECAD, or discard it.

## Limitations

- A journal is the work of one branch. Switching branches saves first, so the journal starts again.
- If the journal cannot be written (a full disk, a folder you cannot write to), the command line says
  `Unsaved work is not being kept safe: …` once; save the project to keep your work. What the journal
  already holds stays, and writing goes on after it when the disk lets it.
- The journal holds at most 1,000,000 changes or 256 MB; when it is full the same message asks you to
  save. What it holds stays and is still offered after a crash; nothing more is added until you
  save, and then a new journal starts.
