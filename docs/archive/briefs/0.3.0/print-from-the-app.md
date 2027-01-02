Historical record (2026-12-27). Not current; see [user/publish.md](../../../user/publish.md).

# Print from the app

Roadmap rows: REP-4.

The PDF that `printbook` and the output sets write is the only thing that is ever printed. No second way to draw a page.

What a person gets: **Print** where it is greyed today (find every place: ribbon, File, a page's menu, Ctrl+P) opens one window: which pages (this page, the ones ticked, an output set, the whole book), the printer (those the system has, its default first), paper size (each page's own size, or A4/A3/... for all with the pages fitted, and the scale it comes to said, such as "A3 on A4: 71 %"), scale (true size, fit to the paper, or a percentage), grey or colour, copies, both sides. What does not fit on the paper at true size is said before printing, never cut in silence. The last choice is remembered on this computer. A preview is not needed: the pages are on the screen. Then one line says what went where ("24 sheets sent to the printer"), and an error of the printer's own system is shown as it says it.

How:

- Scaling and paper: done in the PDF the app makes (its page size and one transform), so every system prints the same and it can be tested in the PDF's own units. True size stays the default and is exact.
- Sending: no new dependency and no print library. Linux and macOS: `lp`, with the printers from `lpstat`, each argument given by itself, never through a shell. Windows: look at what a plain call can do without a new dependency (the shell's print verb needs a PDF program on that computer). If only that is possible, then on Windows the window has no printer list and says that the computer's own PDF program prints it; and where no way to print is found, it writes the PDF and opens it, and says so. Say in the guide what each system does.
- The PDF for a print goes in the system's temporary folder and is removed afterwards, once it is safe.
- Off the UI thread, with progress and Cancel. "Quick enough for the whole book": what is drawn is drawn once for each page.
- The agent's side: a print command that says what it would send, and sends only when asked to; commands carry no checks.
The guide (docs/user/publish.md), the row and what's new in the same commit.
