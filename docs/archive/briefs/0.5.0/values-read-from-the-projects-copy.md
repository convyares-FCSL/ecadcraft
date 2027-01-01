Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [design/defaults.md](../../../design/defaults.md).

# The values are read from the project's own copy

Roadmap rows: FIL-8.

1. Every default value, field of a style, check switch and list a drawing is read by comes from the project's layers, nearest first; then the program's value, only for a key no copy has. A group that is off is skipped. One function answers this, and nothing else asks the built-in values when a project is at hand; a guard holds it.
2. While the copies are those of the program's own libraries the ready-made values are used, so the normal case costs what it does now. An edit that touches no library works nothing out again. Measure, release, no window, by turns: open the demo, an edit, a page drawn, a new project, the large supplied project's edit. More than 3 ms worse: find a cheaper way first.
3. The proof of FIL-8, a failing test first: a project whose copy says another value than the program does is drawn, listed and checked by its own value (a tag letter, a text height, a conductor colour, a check, a group off). And nothing seen changes by default: the demo's PDF, checks, BOM and wire list byte for byte.
4. What has no project at hand (a new project's dialog, the library's own pictures) uses the program's libraries.
