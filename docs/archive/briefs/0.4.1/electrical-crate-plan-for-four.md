Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md), [developer/guards.md](../../../developer/guards.md).

# The electrical crate untangled: a plan for four side by side

Roadmap rows: TOOL-67.

## How to work so that nobody touches another's file

- **Each has whole folders** of `crates/ecad-electrical/src`. Every pair is given to the one who has the file that *gives something up*:
  - **the used goes down:** the thing used moves to an earlier part, into a file of the owner's own folder (a new one, or one that is there). The owner of the *used* file does it.
  - **the user goes up:** the function that uses it moves to a later file of its own folder, or into its `commands`. The owner of the *using* file does it.
  - Either way the old place keeps a `pub use` (a door, which the check does not count), so no file of another group changes. Path lines elsewhere stay as they are.
- **Shared by all four, and nothing else:** `tools/xtask/src/electrical_layers.rs` (a line for a new file), `.../allowed.rs` (its lines and the number), `src/lib.rs`, the README and the docs. Leave
  these to the joining: each brings its own lines out in its last commit, one branch is joined at a time, and whoever joins sets `ALLOWED_PAIRS` to what the check says.
- Move only. No test's expectation changes. First what points at `commands` (43 of the 102 pairs), then the rest.

## The groups, and what I changed in them

Moved between groups against the page's step 2, so that they are more even and further apart: `symbols`, `connectors`, `locations` to A; `panel`, `title_blocks`, `properties` to C;
`styles`, `defaults` to D. Before that, 66 pairs lay inside a group (13, 21, 4 and 28) and 36 crossed; now each pair has one owner, and nine are left for step 3.
`commands`, `lists`, `language`, `template.rs`, `merge.rs` and the single files at the top have no pair and belong to nobody.

| | Pairs | To take apart | Lines to move, about | Folders' files | Folders' lines |
| --- | --- | --- | --- | --- | --- |
| A. Wires and cables | 21 | 1 | 567 | 129 | 45,222 |
| B. Devices and PLC | 26 | 7 | 862 | 80 | 26,889 |
| C. Circuits, checks and the enclosure | 21 | 1 | 727 | 131 | 51,149 |
| D. Strips, lists and pages | 25 | 5 | 991 | 136 | 45,920 |
| After them | 9 | 2 | | | |

**How the lines were counted.** By a script, from the text: for "down", the thing and all it needs of its own file, taken only where nothing of that needs a still later part; for "up", the
function and all in its file that calls it, taken only where nothing in an earlier part calls that. The shorter of the two is given. Lines two pairs share are counted once in the
group's total. It is a guide: a method is not seen, and which way is right is a judgement about the subject, not about the number.

**"To take apart"** (14 pairs in the groups, 2 after them): neither way is a plain move. The figure for "down" or "up" is the size of all that would come along.

## Three knots to settle before or while they start

1. **The kept PLC model (group B, 5 pairs):** `plc/kept.rs::Plc` is in Lists, but addresses, tiles, the texts of a slot and `plc/mod.rs` read its nodes, slots and address blocks. Those are facts
   (Equipment); its check rows, its test sheet and its marks are not. One struct holds both. Taking it in two is a real change, not a move: it needs a yes first, and a test. The pair with
   `checks/marks.rs` in step 3 goes with it.
2. **The plan of a strip (group D):** `strip_model.rs` (Lists) builds its rows from the reports. `rule.rs` holds a whole command (`impl Generic`): moved to `commands`, it takes its five pairs with it.
   The rows' types (`BlockRow`, `StripData`) are a second question: `jumper_bars.rs` works on them.
3. **What a generated page tells the reports (group D, 3 pairs):** `reports/kept` holds laid out sheets (`Laid`, `StripPages`) and a check of the page numbers. It would hold rows only, and the Book the
   sheets: also a real change.

### A. Wires and cables

Folders: `wires`, `cables`, `references`, `continuations`, `numbering`, `symbols`, `connectors`, `locations`. 129 files, 45,222 lines. 21 pairs in 19 files; about 567 lines to move and 1 pair to take apart.

| Uses | Used | What | How | Lines |
| --- | --- | --- | --- | --- |
| `cables/asked.rs` (On the sheet) | `cables/commands/cables.rs` (Commands) | BadReason, bad_value, refuse_taken | the user goes up | 23 |
| `cables/asked.rs` (On the sheet) | `numbering/commands.rs` (Commands) | plural | the used goes down | 3 |
| `cables/hover.rs` (Equipment) | `cables/layout.rs` (On the sheet) | reference_text | the user goes up | 37 |
| `cables/hover.rs` (Equipment) | `references/cables.rs` (On the sheet) | all | the used goes down | 4 |
| `cables/layout.rs` (On the sheet) | `cables/cable_marks.rs` (Commands) | screen_joins | the used goes down | 169 |
| `cables/mod.rs` (Equipment) | `cables/slash.rs` (On the sheet) | slashes | the user goes up | 13 |
| `checks/bought.rs` (Checks) | `symbols/starter_update.rs` (Commands) | stale | the used goes down | 37 |
| `connectors/mod.rs` (Equipment) | `reports/commands/parts.rs` (Commands) | with_field | the user goes up | 53 |
| `devices/next_symbol.rs` (On the sheet) | `connectors/commands.rs` (Commands) | join_names | the used goes down | 15 |
| `locations/outlines.rs` (Equipment) | `devices/commands/place.rs` (Commands) | project_target | the user goes up | 15 |
| `locations/outlines.rs` (Equipment) | `reports/commands/boxes.rs` (Commands) | Shape, rectangle | the user goes up | 12 |
| `plc/channels.rs` (Equipment) | `cables/slash.rs` (On the sheet) | Crossing | the used goes down | 19 |
| `references/cables.rs` (On the sheet) | `cables/commands/cables.rs` (Commands) | assign_cores, too_many | the used goes down | 41 |
| `references/devices/classify.rs` (Equipment) | `references/cables.rs` (On the sheet) | is_reference | the used goes down | 4 |
| `wires/cut_words.rs` (On the sheet) | `wires/commands/through.rs` (Commands) | Through, ThroughSymbol | the user goes up | 19 |
| `wires/hover.rs` (Equipment) | `references/cables.rs` (On the sheet) | route_pages | the used goes down | 5 |
| `wires/joining.rs` (On the sheet) | `wires/commands/potentials.rs` (Commands) | potential_ref | the used goes down | 49 |
| `wires/routes.rs` (Equipment) | `wires/joining.rs` (On the sheet) | end_index, end_point | the used goes down | 15 |
| `wires/scoot.rs` (On the sheet) | `symbols/commands.rs` (Commands) | shifted | the used goes down | 14 |
| `wires/scoot.rs` (On the sheet) | `symbols/lock.rs` (Commands) | stayed | the used goes down | 20 |
| `wires/words.rs` (Equipment) | `wires/draws.rs` (Circuits) | wire_draw | has to be taken apart | 193 down, 37 up |

### B. Devices and PLC

Folders: `devices`, `plc`. 80 files, 26,889 lines. 26 pairs in 22 files; about 862 lines to move and 7 pairs to take apart.

| Uses | Used | What | How | Lines |
| --- | --- | --- | --- | --- |
| `checks/nets.rs` (Checks) | `devices/commands/point_not_used.rs` (Commands) | stands_open | the used goes down | 17 |
| `devices/beside.rs` (On the sheet) | `devices/commands/symbol_links.rs` (Commands) | follows | the used goes down | 4 |
| `devices/device_list.rs` (Equipment) | `devices/next_symbol.rs` (On the sheet) | Next, next | has to be taken apart | 277 down, 182 up |
| `devices/hover.rs` (Equipment) | `devices/texts.rs` (On the sheet) | TextOf, all_texts_measured | the user goes up | 120 |
| `devices/hover.rs` (Equipment) | `references/devices/read.rs` (On the sheet) | contact_lines, head_lines, main_symbol_lines | the user goes up | 8 |
| `devices/json.rs` (Equipment) | `circuits/motor_figures.rs` (Circuits) | Figures, of | the user goes up | 130 |
| `devices/json.rs` (Equipment) | `circuits/paths.rs` (Circuits) | Paths | the user goes up | 58 |
| `devices/merge.rs` (On the sheet) | `devices/commands/device_links.rs` (Commands) | repoint_ops, unlink_ops | the used goes down | 23 |
| `devices/merge.rs` (On the sheet) | `devices/commands/devices.rs` (Commands) | delete_devices_ops, off_the_panel | has to be taken apart | 32 down, 121 up |
| `devices/ratings/mod.rs` (Equipment) | `circuits/trace.rs` (Circuits) | amps_of | the user goes up | 11 |
| `devices/texts.rs` (On the sheet) | `plc/kept.rs` (Lists) | Plc | has to be taken apart | 835 down, 342 up |
| `devices/type_letters.rs` (Equipment) | `devices/commands/devices.rs` (Commands) | BUSBAR_KEY, CABLE_KEY, prefixes | the used goes down | 19 |
| `pages/printed_texts.rs` (Book) | `devices/commands/point_heading.rs` (Commands) | headings_on_page | the used goes down | 139 |
| `plc/address.rs` (Equipment) | `plc/kept.rs` (Lists) | Plc | has to be taken apart | 835 down, 26 up |
| `plc/addressing.rs` (Equipment) | `plc/tagtable.rs` (Lists) | key_of | the user goes up | 61 |
| `plc/kept.rs` (Lists) | `plc/commands/nodes.rs` (Commands) | AddressRange, NodeEntry, NodePlan, SlotPlan | the used goes down | 78 |
| `plc/mod.rs` (Equipment) | `devices/texts.rs` (On the sheet) | DerivedText, PageText, TextOf, kind_of | the used goes down | 86 |
| `plc/mod.rs` (Equipment) | `plc/commands/channel.rs` (Commands) | Plcchannel, PlcchannelParams | the user goes up | 27 |
| `plc/mod.rs` (Equipment) | `plc/commands/nodes.rs` (Commands) | Plcslot, PlcslotParams | the user goes up | 27 |
| `plc/mod.rs` (Equipment) | `plc/draw/marks.rs` (On the sheet) | Shift | the used goes down | 6 |
| `plc/mod.rs` (Equipment) | `plc/kept.rs` (Lists) | Plc | has to be taken apart | 835 down, 272 up |
| `plc/overview.rs` (Equipment) | `plc/iolist.rs` (Lists) | rep_place | has to be taken apart | 650 down, 59 up |
| `plc/overview.rs` (Equipment) | `plc/kept.rs` (Lists) | Plc | has to be taken apart | 835 down, 307 up |
| `plc/sheets.rs` (On the sheet) | `plc/kept.rs` (Lists) | Plc | the user goes up | 101 |
| `plc/signals.rs` (Equipment) | `plc/iolist.rs` (Lists) | Target | the used goes down | 12 |
| `wires/cut_words.rs` (On the sheet) | `devices/commands/place.rs` (Commands) | CutWire, InLineWire | the used goes down | 20 |

### C. Circuits, checks and the enclosure

Folders: `properties`, `circuits`, `checks`, `views`, `required_fields`, `releases`, `images`, `panel`, `title_blocks`. 131 files, 51,149 lines. 21 pairs in 16 files; about 727 lines to move and 1 pair to take apart.

| Uses | Used | What | How | Lines |
| --- | --- | --- | --- | --- |
| `cables/apart.rs` (Equipment) | `checks/places.rs` (Checks) | connection_point_place | the used goes down | 22 |
| `checks/check.rs` (Equipment) | `circuits/rows.rs` (Circuits) | is_rating_kind | the used goes down | 30 |
| `checks/check.rs` (Equipment) | `panel/checks.rs` (Checks) | PanelFix | has to be taken apart | 46 down, 356 up |
| `circuits/power_checks.rs` (Circuits) | `circuits/heat_command.rs` (Commands) | enclosure_tag | the used goes down | 5 |
| `circuits/rows.rs` (Circuits) | `checks/places.rs` (Checks) | conductor_place | the user goes up | 235 |
| `connectors/mod.rs` (Equipment) | `checks/places.rs` (Checks) | connection_point_place | the used goes down | 22 |
| `devices/hover.rs` (Equipment) | `required_fields/mod.rs` (Checks) | heading | the used goes down | 7 |
| `devices/supply.rs` (Circuits) | `checks/choice.rs` (Checks) | carries_left_out | the used goes down | 6 |
| `panel/checks.rs` (Checks) | `panel/commands/items.rs` (Commands) | item_name | the used goes down | 17 |
| `panel/exchange.rs` (Panel) | `panel/commands/enclosure.rs` (Commands) | location_of_code | the used goes down | 9 |
| `panel/heat_facts.rs` (Circuits) | `circuits/heat_command.rs` (Commands) | enclosure_tag | the used goes down | 5 |
| `panel/mod.rs` (Equipment) | `panel/layout.rs` (Panel) | rails_window | the user goes up | 26 |
| `panel/notes.rs` (Panel) | `panel/commands/items.rs` (Commands) | item_name | the used goes down | 17 |
| `plc/iolist.rs` (Lists) | `checks/marks.rs` (Checks) | Row | the used goes down | 2 |
| `releases/clouds.rs` (Book) | `releases/compare.rs` (Checks) | Mark, Outline, Row | the user goes up | 59 |
| `releases/compare.rs` (Checks) | `panel/commands/labels.rs` (Commands) | labelled_box | the used goes down | 19 |
| `reports/kept/mod.rs` (Lists) | `required_fields/mod.rs` (Checks) | renamed | the used goes down | 10 |
| `reports/kept/orders.rs` (Lists) | `checks/bought.rs` (Checks) | object_of | the used goes down | 10 |
| `reports/kept/report.rs` (Lists) | `required_fields/mod.rs` (Checks) | renamed | the used goes down | 10 |
| `symbols/poles.rs` (Equipment) | `circuits/trace.rs` (Circuits) | pair | the used goes down | 25 |
| `views/mod.rs` (Checks) | `properties/view.rs` (Commands) | PropsFeed, PropsScope | the used goes down | 245 |

### D. Strips, lists and pages

Folders: `terminal_strips`, `reports`, `styles`, `defaults`, `pages`. 136 files, 45,920 lines. 25 pairs in 19 files; about 991 lines to move and 5 pairs to take apart.

| Uses | Used | What | How | Lines |
| --- | --- | --- | --- | --- |
| `cables/mod.rs` (Equipment) | `styles/custom.rs` (Circuits) | shield_unsaid | the used goes down | 41 |
| `checks/check.rs` (Equipment) | `pages/page_types.rs` (Book) | PageFix | the used goes down | 33 |
| `connectors/saved.rs` (Equipment) | `styles/commands/styles.rs` (Commands) | STYLE_NEEDS_NAME | the used goes down | 1 |
| `plc/terminals.rs` (Equipment) | `terminal_strips/commands/terminal_strips.rs` (Commands) | definition_for | the used goes down | 18 |
| `references/devices/watch.rs` (On the sheet) | `pages/page_types.rs` (Book) | checks_changed | the used goes down | 50 |
| `releases/release.rs` (Checks) | `reports/commands/report.rs` (Commands) | in_order | the used goes down | 6 |
| `reports/kept/mod.rs` (Lists) | `pages/generated.rs` (Book) | continuation_checks | has to be taken apart | 893 down, 212 up |
| `reports/kept/mod.rs` (Lists) | `terminal_strips/pages.rs` (Book) | StripPages | has to be taken apart | 226 down, 212 up |
| `reports/kept/report.rs` (Lists) | `pages/generated.rs` (Book) | Laid | has to be taken apart | 848 down, 657 up |
| `reports/kept/report.rs` (Lists) | `reports/commands/report.rs` (Commands) | in_order | the used goes down | 6 |
| `reports/main_part.rs` (Lists) | `reports/commands/parts.rs` (Commands) | node_takes_no_part | the used goes down | 11 |
| `reports/mod.rs` (Lists) | `terminal_strips/checks.rs` (Checks) | fix_commands | the user goes up | 49 |
| `terminal_strips/accessories.rs` (Equipment) | `reports/accessories.rs` (Lists) | fold, keyed | the user goes up | 344 |
| `terminal_strips/accessories.rs` (Equipment) | `reports/bom.rs` (Lists) | renumber_for_ops | the user goes up | 21 |
| `terminal_strips/accessories.rs` (Equipment) | `reports/mod.rs` (Lists) | same_text | the used goes down | 4 |
| `terminal_strips/accessories.rs` (Equipment) | `terminal_strips/strip_model.rs` (Lists) | BlockRow | the used goes down | 186 |
| `terminal_strips/jumper_bars.rs` (Equipment) | `terminal_strips/strip_model.rs` (Lists) | BarSide, strip | has to be taken apart | 1037 down, 420 up |
| `terminal_strips/mod.rs` (Equipment) | `terminal_strips/strip_model.rs` (Lists) | BlockRow, PlanItem, StripData | the user goes up | 25 |
| `terminal_strips/parts.rs` (Equipment) | `terminal_strips/commands/accessories.rs` (Commands) | JumperBarParam, JumperParams, Jumperbar, WordsParam | the user goes up | 55 |
| `terminal_strips/parts.rs` (Equipment) | `terminal_strips/commands/strip.rs` (Commands) | Strip, StripParams, Strippart, StrippartParams | has to be taken apart | 369 down, 194 up |
| `terminal_strips/rule.rs` (Equipment) | `commands/run.rs` (Commands) | Cx, Generic, Outcome | the user goes up | 55 |
| `terminal_strips/rule.rs` (Equipment) | `reports/kept/mod.rs` (Lists) | ReportModels | the user goes up | 55 |
| `terminal_strips/rule.rs` (Equipment) | `reports/mod.rs` (Lists) | PageCx | the user goes up | 55 |
| `terminal_strips/rule.rs` (Equipment) | `terminal_strips/commands/accessories.rs` (Commands) | strip_op | the used goes down | 9 |
| `terminal_strips/rule.rs` (Equipment) | `terminal_strips/strip_model.rs` (Lists) | BlockRow, strip_data | the user goes up | 159 |

## After the four: 9 pairs

| Uses | Used | What | How | Lines |
| --- | --- | --- | --- | --- |
| `panel/from_3d/rows.rs` (Panel) | `checks/mod.rs` (Checks) | CheckSource, Scope | waits for the 3D link |  |
| `panel/from_3d/step.rs` (Panel) | `pages/commands/page_types.rs` (Commands) | plan_deletepage | waits for the 3D link |  |
| `panel/from_3d/step.rs` (Panel) | `pages/commands/sheets.rs` (Commands) | NUMBER_WORDS, new_page_at, next_number, page_title | waits for the 3D link |  |
| `panel/from_3d/step.rs` (Panel) | `pages/erase.rs` (Book) | erase_pages | waits for the 3D link |  |
| `panel/from_3d/step.rs` (Panel) | `panel/commands/page.rs` (Commands) | PanelPage, plan_panel_page, stamp_panel_page | waits for the 3D link |  |
| `panel/from_3d/step.rs` (Panel) | `panel/commands/plates.rs` (Commands) | middle, shift, stays_on | waits for the 3D link |  |
| `panel/mod.rs` (Equipment) | `panel/from_3d.rs` (Panel) | same_front | waits for the 3D link |  |
| `plc/kept.rs` (Lists) | `checks/marks.rs` (Checks) | Marks | has to be taken apart | 184 down, 808 up |
| `wires/label_places.rs` (On the sheet) | `pages/printed_texts.rs` (Book) | but_wire_labels | has to be taken apart | 107 down, 302 up |
