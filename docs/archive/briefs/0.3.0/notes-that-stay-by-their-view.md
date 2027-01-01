Historical record (2026-12-27). Not current; see [user/panel-layout.md](../../../user/panel-layout.md), [user/history.md](../../../user/history.md).

# Notes that stay by their view on a panel page

Roadmap rows: PAN-3, PAN-12.

Three commits, in this order.

1. **Labels and dimensions on an ordinary layout page.** Two faults:
   - With the plate and the door on one page, the notes of the door's holes and cut-outs ("M5", "Fan with filter") are led to the left margin of the whole page, right across the plate. A leader never crosses another view: a view's notes stand beside or under that view, or by the hole where there is room, and nothing is written over something else.
   - On a page of one door or wall view, the overall height is written at the right while room is kept only at the left (seen in the code, not checked). Check it; mend it if so.
   Reproduce each in a test first. Look at the page with 1, 2 and 6 views, with devices and holes, and judge it as the technician who builds from it.
2. **PAN-3.** Size and Mounting columns in the Devices list: edited in place, each the `setprop` key of that name, in the list's column choice (off at first if the list is already full at 1920). A size from the part is shown as the part's, and typing over it is said, as other fields do it.
3. **PAN-12.** Adding a location is built. Check what a merge does when both sides put a device in the same place on a panel, or both gave one location an enclosure: is it a conflict the person sees and settles in the merge window, in words that name the panel and both devices? Build what is missing with the merge's own way of showing conflicts; add no second one. If all of it works, a test for each case and the row says so.
