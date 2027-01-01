Historical record (2026-12-27). Not current; see [reference/file-format.md](../../../reference/file-format.md), [user/history.md](../../../user/history.md).

# What a project file is made of

Roadmap rows: FIL-5.

1. **For the person:** the inspector says what a project file is made of: for each kind of thing in it (steps, snapshots, names, the journal beside it, free room), how many there are, the size they take in the
   file, and the size the same records have written out as JSON. A total. In plain words, one small table, where the file's facts already are; sorted by size. On a picked step, chunk or journal record, Raw and
   Readable say their own two sizes. Nothing is worked out when the file is opened: only when the table is shown, off the window's thread, with the large project in mind (say how long it takes there).
2. The same figures from `ecad-bench --part sizes` (one place works them out, both use it) and from the inspector's command line, if it has one.
3. A test: the sizes add up to the file; every kind of record is counted; a damaged file shows what can be read and says what cannot.
4. Papers: `file-format.md` says enough for someone else to write a reader (read it once as that person); EEP-0003 to the archive; the brief's Status; the guide of the inspector; what's new; the row marked `W`.
Format: nothing changes (15).
