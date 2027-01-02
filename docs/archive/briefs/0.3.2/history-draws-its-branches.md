Historical record (2026-12-29). Not current; see [user/history.md](../../../user/history.md).

# History draws its branches

Roadmap rows: FIL-50.

The look was agreed with the owner first. The code is `crates/ecad-app/src/history/`; what the steps are is `ecad-store` and `ecad-file`, which you read and do not change.

1. **Branches and merges as lines** beside the steps, in the History panel: where each left, where it came back, the one you are on plainly marked. Lines stay in their column from start to end, so an eye can follow one. A branch has its name where it leaves.
2. **A merged branch is one line** until it is opened: its name, how many steps, who and when. Opened, its steps stand in their own column.
3. **A step says what was done,** never "Revision" alone: the words the command gave (its label), with the page or the tag it touched; a revision says its number and its description. Where a step has no words, find why and give it its words where the command is made; no word is guessed from the content.
- What the panel can do today (go to a step, compare, branch, merge, revision, undo to here) works from the same places, by mouse and by keyboard, with a branch open or closed.
- **Cost:** a project has thousands of steps. The lines are worked out once for a change of the history and only the shown rows are drawn; O(n) once, never on each frame. Add a counted test on a few hundred steps, no clock. Long lists go through `ecad_widgets::paging`.
- Nothing new is stored. If the parents of a merge or a branch's name are not in what is stored, say so and stop at what can be shown truly; draw no line that is a guess.
- Tests on a project with: one branch merged, two branches side by side, a branch off a branch, one not merged.
- **Also, a small commit of its own:** the card and the tool for a cable are headed "Cable slash"; the button says **Cable**. One name on the screen: Cable, in all three languages. The command's id stays.
