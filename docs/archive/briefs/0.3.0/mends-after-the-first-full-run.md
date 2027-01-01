Historical record (2026-12-26). Not current; see [developer/testing.md](../../../developer/testing.md).

# Mends after a full run of the tests

A guard is never weakened: a test changes only where what it expects is out of date, and it goes
on proving the same thing.

1. The ribbon, the one real fault: at 1920 wide, **Text (T)** and **Location (L)** fold away, since Wire order, Turn and Dot / Angle joined Connect (shell::frame::the_frame_shows_its_buttons..., panel::first_location::a_location_box...). Those three become
   a group of their own, **Wire order**, that folds first when room is short, then Number; Text, Location and the drawing tools fold last. Don't touch these two tests. Check the other ribbons for a much-used group that folds before a rare one. Picture at 1920 and 1366.
2. canvas::revision_cloud: it takes the new filled dots (small closed polylines) for clouds. Tell clouds by what they are (the map), not by their shape.
3. terminal_strips::bar_lines_on_the_demo (4 tests): a bar's dot is now a filled closed polyline: read its centre.
4. ecad-bench the_plc_steps_run_to_their_end, "no slot was added": the bench's PLC steps are from before a CPU was a slot (PLC-25). Mend the bench's steps, and see that what is timed is still the same work.
5. ecad-mcp agents::demo::the_demo_nets_and_wire_numbers: the list of the demo's checks differs. Find which change of this wave causes each difference; if it is right by its row in docs/roadmap.md, take the new list, and say why for each; if not, mend the app.
6. Run alone: ecad-widgets table::ten_thousand_rows_sort_and_filter_within_a_generous_bound (257 ms against 200 while the machine was full) and ecad-file container::salvage::a_file_that_opens_for_writing_can_be_written (300 s limit). Give their times alone. If
   the second takes over 60 s alone, find what it spends them on, and make it quicker without testing less.
