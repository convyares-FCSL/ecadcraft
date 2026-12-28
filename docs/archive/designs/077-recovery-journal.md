Historical record (2026-12-01). Not current; see [user/recovery.md](../../user/recovery.md).

# Recovery journal: design

Status: Approved (overseer, 2026-12-01), in review. Item 1 of [release 0.2.5](../plans/release-0.2.5.md). The user guide is
[Recovering unsaved work](../../user/recovery.md).

Unsaved transactions live only in the ledger in memory until Save writes them to the `.ecad` file, so a crash
loses everything since the last save. The journal is a side file that holds those transactions until Save
does. **No `.ecad` format change and no new op**: each journal entry is the transaction record Save would
write (`record::tx_value`, canonical form, `chain::tx_hash`), byte for byte.

## Where it lives

- A project with a file: beside it, `<name>.ecad.journal`, like the writer lock `<name>.ecad.lock`. Only the
  session holding the writer lock writes or reads it; a read-only open (another session editing, writes off,
  damaged file) never touches it.
- A project with no file yet: `<settings folder>/recovery/<project id>.journal` (the per-user folder cable
  views use), held under a lock file of its own so a second running ECAD never offers it. With no settings
  folder there is no journal.

## What is written, and when

- A header line: `ecad-journal/1`, project ID, branch ID, and the **base**: the file's head `seq` and chain
  value when the journal started (the seed for a project with no file).
- Then one frame per transaction after the base: length, the canonical record, its chain value, CRC-32C of the
  frame. Undos and redos are transactions, so they are journalled like edits.
- After each commit the engine sends a copy of the new transactions over a channel to one journal thread per
  open project (a plain thread, not the rayon pool, whose stale jobs are dropped). The commit path does no
  encoding, hashing or I/O. The thread encodes and appends a batch when **2 s** have passed since the first
  unwritten transaction or **20** are waiting, whichever comes first, then `sync_data`. A crash loses at most
  that window. A failed write is reported once in the status line; editing goes on and the next batch is
  written after the bytes confirmed before it (the journal is never re-created). A full journal, or a
  transaction that does not encode, keeps what it holds and takes nothing more until the next save.

## Opening: the offer and the check

When a journal exists and the session holds the lock, the open checks it before anything is applied:

1. Header: project and branch match the file's; the base is a step of the file's branch (`seq` ≤ head, the
   chain value equals the file's at that `seq`).
2. Each frame: within the size caps, CRC matches, `record::decode_tx` (its hostile-input limits) accepts it,
   `seq` follows the previous one, and `tx_hash(prev ‖ record)` equals the stored chain value. Entries at or
   below the file's head must equal the file's chain there (work saved after the journal started).
3. The first frame that fails ends the check: the **valid prefix** is what can be recovered. A torn last
   frame is the normal crash case and is not called damage.

The project opens at the file's head, then the app asks **Recover unsaved work?**, with the number of changes
and the last one's label. **Recover** applies the
prefix through the ledger like any commit (its checks run; a transaction they refuse ends the recovery there),
leaves the project unsaved, and writing resumes in the same journal after what was kept (anything after it is
cut off first). **Discard** renames the journal to
`<name>.ecad.journal.discarded` (one kept, replaced next time) and opens the file as saved. Headless, the open
summary says what was found, and two session commands, `recoverjournal` and `discardjournal`, do the same
(edit access, with their MCP contract tests); no other edit is allowed until one is chosen. Each recovered
change is a transaction, so an agent (one transaction per call) recovers a single change; with more,
`recoverjournal` is refused before anything is applied and the offer stays for the person to answer.

## Clean save, close, Save As

- A confirmed Save tells the journal thread the new base (through the same channel, so nothing is lost
  between); it deletes the journal, and the next commit starts a new one from that base.
- Close after Save: nothing to do. Close choosing not to save: the journal is deleted. The thread is joined on
  close (it flushes first only if the project is kept).
- Save As: the new file starts a fresh journal; the old file's (or the untitled one's) is deleted once the new
  file is confirmed.

## A damaged or hostile journal

Refused, never a crash, never applied in part beyond the valid prefix:

- Caps: header 4 KiB, one frame 16 MiB, at most 1 000 000 frames, the whole journal 256 MiB. A larger file is
  refused without being read in full.
- Any read error, a bad header, or a project or branch that does not match: nothing is offered; the journal is
  renamed `<name>.ecad.journal.refused` and the open summary says why. The file itself is never changed by it.
- The chain is unkeyed SHA-256, like the file's: it catches damage, mix-ups and journals from another project
  or an older base, not deliberate forgery. A forged journal can only offer edits that the ledger's own checks
  accept and the person sees and can undo, the same reach as editing the `.ecad`.
- The reader is in `ecad-file` under its no-panic, no-indexing lints.

## Where the code goes

- `ecad-file::journal`: the format, the frame writer and the checked reader (Core, no threads; its file
  calls go through `ecad_store::disk`, including the new `AppendFile`).
- `ecad-engine` `project/journal.rs`: the thread, the channel from commit and save, `recoverjournal` and
  `discardjournal`.
- `ecad-app`: the Recover / Discard dialog. User guide: `docs/user/recovery.md`.
- Tests: an edit, a killed session (journal written, no save), reopen and recover; a torn, flipped-byte,
  oversized and foreign journal each refused or cut to their valid prefix; a clean save leaves no journal. A
  medium bench of commits with the journal on and off.

## Decided

1. The side-file format `ecad-journal/1`, holding unchanged `.ecad` transaction records: yes (overseer).
2. The session commands `recoverjournal` and `discardjournal`, no new op: yes (overseer), with a test of a
   commit landing between Save and the journal thread taking the new base.
