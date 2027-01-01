Historical record (2026-12-27). Not current; see [user/projects.md](../../../user/projects.md), [user/workspace.md](../../../user/workspace.md).

# Home as agreed

Roadmap rows: UI-7.

It follows [how Home should look](how-home-should-look.md).
The owner's answers:

1. **A.** The left column, top to bottom: New project, Open project; Recent, Samples, What's new, **Help**; at the foot Settings, Report a problem, **About ECAD last**.
2. The picture is of the page the project was left on.
3. A star, and fifty in the list: yes.
4. Templates: later, a row of its own (FIL-49). Not built, not mentioned on Home.
5. Lay out the panel, Release a revision and the Pages and Checks columns leave Home.
6. **Samples stays on Home**: sample projects are coming soon, a motor with its safety circuit first (SYM-19). The view lists what there is, each opened as a copy so the sample stays as it was. With none on this computer it says so in one plain line for the person, and nothing about building or ecad-demo. Adding a sample must be adding a file and its entry, no code.
Also here, as they are in the same code:

- What's new cuts a change off after its first line in the file and shows links as raw text (`shell/whats_new.rs`, `parse`).
- "Changed" becomes "Last worked on", true to its name, with the time of day in local time.
Rules that hold: Home draws at once from ECAD's own settings; no project file is opened to draw it; pictures and marks come in the background, only for the rows on screen; an absent drive never holds the window. Pictures lie in ECAD's settings folder on this computer, owner-readable only, never in the project; taking a project off the list deletes its picture. **Find the file** checks that it is the same project. The crash line never says "nothing is lost" unless that is so.
Taking a project off the list touches the list and its picture only, never the project.
**Changed by the owner afterwards (wins over answer 6):** a sample has two buttons: **Open** (read only, the file never written to) and **Use** (a new project of the person's own, new project ID, name and folder asked, to test on or start from).
