Historical record (2026-12-29). Not current; see [user/checks.md](../../../user/checks.md), [user/reports.md](../../../user/reports.md).

# One busbar tag on two rails is a warning

Roadmap rows: REP-40.

1. **REP-40.** One comb busbar tag whose runs are on two rails counts the length of the rail it lies on only, and nothing says so: the BOM is short. The design stays: one busbar lies in one place, and two places are two tags. Add a Warning in Checks where a busbar's runs (or the devices it joins) are on another rail than its own: it names the busbar, the rail that is counted and the one that is not, and says to give the other piece its own tag. A jump to it. No question and no refusal while drawing. Worked out from what the edit touched only, as the other panel checks are. A test that fails without it; the guide's topic (`docs/user/checks/`), words in en, de and fr.
2. **Checks list.** A column's line runs through the group headings: a heading is one row across, with no column lines in it. In every list with group headings, from the one place that draws them.
3. **`cable_slash_screenshots`** (`tests/all/cables/slash.rs`) looks for one exact red that the dark theme no longer has. It takes the theme's own error colour (and its good colour for the green), and keeps asking for as many pixels.
