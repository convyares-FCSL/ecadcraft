# Design tokens

The one table of ECAD's interface: every colour, size, radius, line weight, type style and icon name. The code
is the `tokens` module of `ecad-widgets`, which also builds the egui style and the components from it. Nothing
in ECAD's interface is styled locally: ECAD UI code takes colours, sizes and fonts only from
`ecad_widgets::tokens` (`cargo xtask layers` checks it). A space, stroke or size passed as a plain number is
refused too: it is a token here, or a named constant in the one file that draws it.

**These tables are checked.** A test in `ecad-widgets` (`tests/all/tokens/doc_sync.rs`) reads every table under
"Tokens" below (the screen's look) and compares each row's name and value with the constant of the same name,
both ways: a row without a constant, a constant without a row, or a different value fails. A test in
`ecad-model` (`tests/all/palette/doc_sync.rs`) does the same for the tables under "Drawing style" (the canvas
palette). Change the constant and the row together. The canvas tokens (`ecad.*`) after them are not checked.

Design notes refer to a token by its name here (`shell.text_2`, `sheet.connection_point`, `size.control`).
The page view (`ecad-canvas`) has no colours of its own: the app gives it the marks on the page from the sheet's row and
the boxes by the pointer from the shell's (`view::theme::Colours`).

# Tokens

## Shell colours

One set of names with one set of values for each theme: Light, Dark and Full dark, the list
`ecad_widgets::tokens::THEMES`. Each is a table that also says its name, whether it is a light or a dark theme, and
the page it goes with. Nothing in the code asks for a theme by name, so a further theme is one more table. The person
picks the theme in the bottom bar or in Settings ▸ Look, or picks Auto, which follows the computer between the
person's light theme and their dark one, each any of the themes. Code reads the one in use through `ecad_widgets::SHELL`.

| Token | Light | Dark | Full dark | Use |
| --- | --- | --- | --- | --- |
| `shell.bg` | `#F1F3F5` | `#141820` | `#08090A` | Window ground |
| `shell.panel` | `#FFFFFF` | `#1B202A` | `#0E0F11` | Panels and bars |
| `shell.raised` | `#FFFFFF` | `#242A36` | `#181A1D` | Fields, buttons, cards, chips |
| `shell.hover` | `#ECEEF1` | `#2A3140` | `#1F2125` | Hovered row or button |
| `shell.active` | `#E1E5EA` | `#333B4C` | `#2A2D32` | Pressed button, selected row, open tab |
| `shell.line` | `#D5D9E0` | `#2E3543` | `#26292E` | 1 px hairlines between regions and rows |
| `shell.line_strong` | `#828A96` | `#6F788B` | `#686D76` | The edge of a field, a tick box, a switch, a dialog and a popover (3:1); key caps, badges |
| `shell.text` | `#15181C` | `#E8E9EB` | `#E4E5E7` | Primary text |
| `shell.text_2` | `#454C57` | `#B1B5BC` | `#B0B3B8` | Secondary text; values read from the drawing |
| `shell.text_3` | `#5C6470` | `#989DA7` | `#8F949C` | Field labels, hints, placeholders (never text on a pressed control) |
| `shell.accent` | `#1E5CCB` | `#3570E4` | `#3570E4` | Primary button, active tool, the open ribbon tab (white text 4.5:1 or more) |
| `shell.accent_text` | `#1A51B3` | `#86B4FF` | `#86B4FF` | Selected outline, focus ring, links |
| `shell.accent_soft` | `#1E5CCB at 12 %` | `#3570E4 at 22 %` | `#3570E4 at 24 %` | Selected row |
| `shell.ok` | `#136B41` | `#55D68B` | `#55D68B` | Saved, check passed |
| `shell.warning` | `#8A5300` | `#F2B84B` | `#F2B84B` | Warning |
| `shell.error` | `#B8261B` | `#FF7B6E` | `#FF7B6E` | Error, delete |
| `shell.provisional` | `#B21A68` | `#FF7AB8` | `#FF7AB8` | Provisional and pending values |
| `shell.agent` | `#4A7200` | `#B9E34A` | `#B9E34A` | Agent presence and agent-made changes |
| `shell.cable` | `#6A35C8` | `#B48CFF` | `#B48CFF` | Cable names in lists |
| `shell.connect` | `#066A6E` | `#45CFD3` | `#45CFD3` | Links and connection points in lists |
| `shell.on_accent` | `#FFFFFF` | `#FFFFFF` | `#FFFFFF` | Ink on the accent and on a filled status ground (primary button label, a ticked box) |
| `shell.ai_ink` | `#FFFFFF` | `#14180A` | `#14180A` | Ink on the agent's colour: the `AI` chip's letters |
| `shell.backdrop` | `#DDE3EC` | `#232B3B` | `#020303` | The canvas behind the sheet, under every floating panel; no text sits on it |
| `shell.backdrop_dot` | `#AEB9C9` | `#3F4A60` | `#1E2125` | The backdrop's dot grid |
| `shell.shadow` | `#000000 at 18 %` | `#000000 at 45 %` | `#000000 at 60 %` | The shadow under a dialog, a popover and the sheet |
| `shell.word` | `light` | `dark` | `full-dark` | The theme's word in a command and in what is kept |
| `shell.dark` | `light` | `dark` | `dark` | Which it is: the value a hue, a wire or a core shows on it |
| `shell.page` | `white` | `white` | `dark` | The page it goes with ("Drawing style" below); on screen only, a print is always white |
| `shell.pill` | `12 %` | `18 %` | `18 %` | Opacity of a pill's ground in a status tone |

Every word reaches 4.5:1 on the grounds it is used on (`Shell::text_pairs`) and every line that says something 3:1
(`Shell::line_pairs`), tested in every theme: `text`, `text_2` and `accent_text` on every ground; `text_3` and the status
and list colours on every ground but `active`, a picked row and a pill's own ground included; `on_accent` on `accent`;
`ai_ink` on `agent`; `line_strong` and `accent` on `bg`, `panel` and `raised`. `line` only parts one region from the next
and is faint on purpose.

How strong a colour is that is drawn faded (`ecad_widgets::tokens::fade`). A fade that is one drawing's own is a named
constant in its file; a plain number is refused.

| Token | Value | Use |
| --- | --- | --- |
| `fade.tint` | `12 %` | A tint that only marks where something is: a warning's ground, a place to drop on |
| `fade.soft` | `18 %` | A tint that says "this one": the card or page being dragged over |
| `fade.half` | `50 %` | What is held back: unused, being dragged, under something else |
| `fade.quiet` | `70 %` | Ink a little quieter than its neighbours |

## Hues

The colours a person can give a kind of thing, such as a PLC type (`ecad_widgets::tokens::hue`). A hue is a mark beside
words, never text and never the only sign of what a thing is. Each reaches 3:1 on `panel`, `raised`, `hover` and `active`.

| Token | A dark theme | A light theme | Use |
| --- | --- | --- | --- |
| `hue.blue` | `#5B9BFF` | `#1D5FC4` | Blue |
| `hue.green` | `#4CC38A` | `#1E7F47` | Green |
| `hue.teal` | `#3FC1C9` | `#0B747A` | Teal |
| `hue.yellow` | `#E6C84A` | `#8A6A00` | Yellow |
| `hue.orange` | `#F0954A` | `#B45309` | Orange |
| `hue.brown` | `#C49A78` | `#7B4F2C` | Brown |
| `hue.purple` | `#B48CFF` | `#7440C9` | Purple |
| `hue.grey` | `#9AA3B2` | `#667085` | Grey |
| `hue.moved` | `#FF6FC0` | `#C2187A` | A contact that moved while its circuit is tried, on the page. Never offered, so that nothing else has it |

## UI type

IBM Plex Sans, px at 100 % UI scale (`ecad_widgets::tokens::ui_type`). egui family `ui`, and the first
face of `Proportional`.

| Token | Size / line | Weight | Use |
| --- | --- | --- | --- |
| `ui_type.caption` | `11 / 14 px` | `600` | Section labels, badges, key caps |
| `ui_type.small` | `12 / 16 px` | `400` | Tables at density, status bar, hints |
| `ui_type.body` | `13 / 18 px` | `400` | Everything else |
| `ui_type.body_emphasis` | `13 / 18 px` | `500` | Emphasis in body text |
| `ui_type.title` | `15 / 20 px` | `600` | Panel and card titles |
| `ui_type.object` | `20 / 26 px` | `600` | The selected object's name, screen titles |
| `ui_type.display` | `26 / 32 px` | `600` | The title of a guide in Help, the version in What's new |
| `ui_type.micro` | `9 / 12 px` | `400` | Point keys and slot labels on symbol drawings in the Library |
| `ui_type.lead` | `14 / 20 px` | `400` | An empty screen's hint |

## Spacing and sizes

px at 100 % UI scale (`ecad_widgets::tokens::space`, `ecad_widgets::tokens::size`).

| Token | Value | Use |
| --- | --- | --- |
| `space.xxs` | `2 px` | Spacing step |
| `space.xs` | `4 px` | Spacing step |
| `space.s` | `6 px` | Spacing step |
| `space.m` | `8 px` | Spacing step |
| `space.l` | `12 px` | Spacing step |
| `space.xl` | `16 px` | Spacing step |
| `space.xxl` | `24 px` | Spacing step |
| `space.panel_padding` | `12 px` | Padding inside a panel |
| `size.control_small` | `24 px` | Small control height |
| `size.control` | `28 px` | Default control height: buttons, fields |
| `size.search_field` | `32 px` | Search field height |
| `size.row_list` | `28 px` | List row |
| `size.row_table` | `30 px` | Table row |
| `size.row_group` | `32 px` | Group row |
| `size.title_bar` | `34 px` | Title bar: ECAD, Home, File, undo, redo, project and page, the buttons at the right |
| `size.ribbon` | `100 px` | The ribbon in two rows: tabs, tools and the groups' captions |
| `size.ribbon_one_row` | `64 px` | The ribbon in one row: tabs over tools with their labels beside the icons |
| `size.ribbon_tabs` | `28 px` | The ribbon's tab row |
| `size.ribbon_caption` | `16 px` | The ribbon's group captions |
| `size.workspace_tile` | `88 px` | The workspace tile at the ribbon's left |
| `size.panel_header` | `36 px` | Panel header |
| `size.status_mark` | `6 px` | A status mark beside a state's words: the agent icon, the Agent panel's pill, Settings ▸ Agent |
| `size.status_bar` | `36 px` | Bottom bar: status, page well, view, on one floating line |
| `size.float_inset` | `10 px` | How far the floating bottom bar and Properties sit in from the window's edges |
| `size.tool_button` | `44 px` | Tool button height |
| `size.tool_button_w` | `54 px` | Tool button width: an icon over a label |
| `size.tool_strip` | `56 px` | Tool strip width; the inspector's collapsed rail |
| `size.tool_icon` | `18 px` | Icon in a tool button |
| `size.tool_label` | `10 px` | Label under a tool button's icon |
| `size.page_well` | `880 px` | The bottom bar's page well |
| `size.icon_button` | `28 px` | Icon button outside the tool strip |
| `size.icon` | `16 px` | Icon grid |
| `size.label_column` | `96 px` | The label column of a panel's value rows (inspector, Project panel) |
| `size.chevron` | `16 px` | A section header's fold chevron |
| `size.dialog_s` | `400 px` | A small dialog's content width: a question, a name to type |
| `size.dialog_m` | `560 px` | A dialog's usual content width: a short form, a list to choose from |

## Radii

px (`ecad_widgets::tokens::radius`). A pill is fully rounded: half its height.

| Token | Value | Use |
| --- | --- | --- |
| `radius.chip` | `4 px` | Chips |
| `radius.keycap` | `4 px` | Key caps |
| `radius.badge` | `4 px` | Badges |
| `radius.field` | `5 px` | Fields |
| `radius.button` | `6 px` | Buttons |
| `radius.tool` | `8 px` | Tools |
| `radius.tile` | `8 px` | Tiles |
| `radius.popover` | `10 px` | Popovers |
| `radius.card` | `10 px` | Cards |
| `radius.row` | `4 px` | A row's hover or selection ground, a small button's hover |
| `radius.check` | `4 px` | Check boxes |
| `radius.segment` | `5 px` | The selected segment in a segmented control (button less its 1 px inset) |
| `radius.inset_card` | `6 px` | A card inside a panel section (inspector part cards) |
| `radius.pill` | `full` | Pills |

## Line weights

UI lines in screen px (`ecad_widgets::tokens::line`). Canvas lines are in mm on paper: they are part of
the drawing style ("Line weights on the page" below), and `line.screen_floor` is the thinnest a
canvas line is drawn on screen.

| Token | Value | Use |
| --- | --- | --- |
| `line.hairline` | `1 px` | UI hairline |
| `line.icon_stroke` | `1.5 px` | Icon stroke on a 16 px grid, round caps and joins |
| `line.focus_ring` | `2 px` | Focus ring, `shell.accent_text` |
| `line.selected` | `1.5 px` | Outline of a chosen card, chip or row, `shell.accent` |
| `line.emphasis` | `2 px` | A line drawn to stand out: a branch lane, a drop marker, a selection on a preview |
| `line.current_bar` | `3 px` | The bar at the left of a picked row, and beside the current item of a list, `shell.accent_text` |
| `line.screen_floor` | `1 px` | Thinnest canvas line on screen |

## Wheel and shadow

The wheel widget's sizes (`ecad_widgets::tokens::wheel`); the one shadow style is for dialogs, popovers
and the sheet only (`ecad_widgets::tokens::shadow`), in the theme's `shell.shadow`.

| Token | Value |
| --- | --- |
| `wheel.outer_radius` | `94 px` |
| `wheel.inner_radius` | `32 px` |
| `wheel.slots` | `8` |
| `wheel.slot` | `43 deg` |
| `wheel.gap` | `2 deg` |
| `shadow.offset` | `0 8 px` |
| `shadow.blur` | `24 px` |
| `shadow.scrim` | `#000000 at 45 %` |

## Icons

Painted in code by `ecad-widgets` (`ecad_widgets::icons::paint`) from lines, arcs and circles on a 16 px
grid, 1.5 px stroke, round caps and joins. Each is original; none is traced from any product.
Tool icons echo the schematic.

| Token | Label | Drawn as |
| --- | --- | --- |
| `icon.select` | Select | An arrow pointer |
| `icon.wire` | Wire | A line between two end rings |
| `icon.place` | Place | A symbol box with a connection point ring on a lead |
| `icon.cable` | Cable | A slash across three lines |
| `icon.draw` | Draw | An arc over a line |
| `icon.box` | Box | A dashed box |
| `icon.text` | Text | A letter T |
| `icon.workspace_draw` | Draw workspace | A page with a wire on it |
| `icon.workspace_lists` | Lists workspace | Rows with bullets |
| `icon.workspace_library` | Library workspace | Shelves of symbols |
| `icon.workspace_release` | Release workspace | A printer with a sheet coming out |
| `icon.search` | Search | A lens |
| `icon.checks` | Checks | A tick in a ring |
| `icon.agent` | Agent | A ring with two eyes |
| `icon.history` | History | A clock arc with hands |
| `icon.pages` | Pages | Stacked sheets |
| `icon.devices` | Devices | A component box with two leads |
| `icon.collapse` | Collapse | A bar and an arrow into it |
| `icon.close` | Close | A cross |
| `icon.chevron_left` | Chevron left | A chevron |
| `icon.chevron_right` | Chevron right | A chevron |
| `icon.chevron_up` | Chevron up | A chevron |
| `icon.chevron_down` | Chevron down | A chevron |
| `icon.delete` | Delete | A bin with a lid (an action) |
| `icon.go_to` | Go to | An arrow leaving a box (an action) |
| `icon.show_row` | Show row | Rows, the middle one marked (an action) |
| `icon.edit` | Edit | A pencil (an action) |
| `icon.properties` | Properties | A list in a box (an action) |
| `icon.rotate` | Rotate | An open circle with an arrow head (an action) |
| `icon.mirror` | Mirror | Two triangles about a dashed axis (an action) |
| `icon.duplicate` | Duplicate | Two overlapping boxes (an action) |
| `icon.connect` | Connect | A lead into a ring (an action) |
| `icon.disconnect` | Disconnect | A lead apart from a ring (an action) |
| `icon.number` | Number | A hash (an action) |
| `icon.move` | Move | A cross with four arrow heads (an action) |
| `icon.paste` | Paste | A sheet on a board with a clip (an action) |
| `icon.new_page` | New page | A sheet with a plus (an action) |
| `icon.line` | Line | A diagonal with end points (an action) |
| `icon.polyline` | Polyline | A bent line (an action) |
| `icon.rectangle` | Rectangle | A rectangle (an action) |
| `icon.circle` | Circle | A circle (an action) |
| `icon.arc` | Arc | A half circle with its centre (an action) |
| `icon.terminal_block` | Terminal | A block with a screw ring between two leads (an action) |
| `icon.junction` | Junction | A dot where a line meets a line (an action) |
| `icon.cloud` | Revision cloud | Scallops round a box (an action) |
| `icon.eye` | Show or hide | An eye (an action) |
| `icon.lock` | Locked | A closed padlock (a preview's bar) |
| `icon.workspace_simulation` | Simulation workspace | A triangle in a ring |
| `icon.play` | Play | A triangle (the ribbon) |
| `icon.pause` | Pause | Two bars (the ribbon) |
| `icon.step` | Step | A bar and a triangle (the ribbon) |
| `icon.stop` | Stop | A square (the ribbon) |
| `icon.flow` | Flow | An arrow head on a line (the ribbon) |
| `icon.connector` | Connector | A socket's cup over a plug's pin, each on its lead (Place ▸ Connector) |
| `icon.new_symbol` | New symbol | A symbol box on two leads, a plus at its top right (Library ▸ New symbol) |
| `icon.connection_point` | Connection point | A hollow ring at a lead's end (the builder's C tool) |
| `icon.text_slot` | Text slot | A dashed box with an anchor dot (the builder's S tool) |
| `icon.origin` | Origin | A cross with a ring at its centre (the builder's O tool) |
| `icon.book` | Book | An open book (the Book panel) |
| `icon.plc` | PLC | A card with a grid of six channels (the PLC group) |
| `icon.snap` | Snap | A cross hair on a dot (the Snap toggle) |
| `icon.grid` | Grid | A hash of four lines (the Grid toggle) |
| `icon.ortho` | Ortho | A right angle with a square corner mark (the Ortho toggle) |
| `icon.moon` | Dark theme | A crescent (the light/dark switch) |
| `icon.sun` | Light theme | A ring with eight rays (the light/dark switch) |
| `icon.help` | Help | A question mark in a ring (the top bar) |
| `icon.folder` | Page group | A folder with a tab (a page group in the well) |
| `icon.star` | Favourites | A five-pointed star |
| `icon.chevrons_left` | Previous group | Two chevrons (the page well) |
| `icon.chevrons_right` | Next group | Two chevrons (the page well) |
| `icon.fit` | Fit | Four corner marks (the view group) |
| `icon.minus` | Zoom out | A dash (the view group) |
| `icon.plus` | Zoom in | A plus (the view group) |
| `icon.pencil` | Draw tools | A pencil (the Draw group) |
| `icon.pin` | Device tools | A body on a lead (the Device group) |
| `icon.terminal_block_pin` | Terminal tools | A lead through a ring with a slash (the Terminal group) |
| `icon.wire_bend` | Wire tools | A wire bending up from one end ring to another (the Wire group) |
| `icon.wire_set` | Several wires | Three lanes round one bend (Multi-wire) |
| `icon.cable_bundle` | Cable tools | Three leads tied by two strokes (the Cable group) |
| `icon.location_box` | Location tools | A dashed box with a marked corner (the Location group) |
| `icon.device_grid` | Device browser | Three squares and a plus |
| `icon.share` | Share | An arrow rising out of a tray (the top bar) |
| `icon.home` | Home | A house (the title bar's home page) |
| `icon.save` | Save | A disk with its label |
| `icon.undo` | Undo | An arrow curving back to the left (the title bar) |
| `icon.redo` | Redo | An arrow curving on to the right (the title bar) |
| `icon.gear` | Settings | A gear (the title bar's Preferences) |
| `icon.bug` | Report a problem | A beetle with six legs (Home) |
| `icon.power` | Calculations | The power symbol (the Calculations workspace) |
| `icon.minimize` | Minimize | A bar (the window buttons) |
| `icon.maximize` | Maximize | A square (the window buttons) |
| `icon.restore` | Restore | Two overlapping squares (the window buttons) |
| `icon.filter` | Filter | A funnel (the ribbon) |
| `icon.table` | Table | A grid with a header row (the ribbon) |
| `icon.cube` | 3D | A cube in three faces (the ribbon) |
| `icon.image` | Image | A framed landscape, two hills under a sun (a picture on a page) |
| `icon.info` | About | An i in a circle (what something is and how it is used) |

# Drawing style

How a page is drawn and printed: sheet and canvas colours, wire colours, markers
and line weights on the page. The code is the canvas palette, `ecad_model::palette` (Core), which the
engine, `ecad-widgets` and the app all read; a test in `ecad-model` (`tests/all/palette/doc_sync.rs`)
checks these tables the same way as the screen tokens above. Text heights and fonts are the text
styles, not a table here.

## Sheet colours

The white sheet (`ecad_model::palette::sheet::PAPER`: what prints) and the dark sheet (`DARK`),
the same meanings in a second set. Which one a page is shown on is part of the theme (`shell.page`). Ink prints; overlay never does, except the missing-data warning
(`sheet::prints`). Markers are drawn at a fixed screen size and do not scale with zoom.

| Token | White | Dark | Prints | Marker |
| --- | --- | --- | --- | --- |
| `sheet.sheet` | `#FFFFFF` | `#141619` | no | none |
| `sheet.ink` | `#16191D` | `#E4E6E9` | yes | none |
| `sheet.ink_2` | `#5A616B` | `#9299A3` | yes | none |
| `sheet.grid` | `#C9CDD4` | `#34383F` | no | none |
| `sheet.connection_point` | `#0A8F94` | `#45CFD3` | no | ring, 8 px |
| `sheet.wire_end_attached` | `#17A05B` | `#55D68B` | no | dot, 5 px |
| `sheet.loose_end` | `#7C8591` | `#8B94A1` | no | square, 7 px |
| `sheet.cable` | `#7A3FE0` | `#B48CFF` | yes | slash |
| `sheet.error` | `#D7281E` | `#FF6B5E` | no | disc |
| `sheet.warning` | `#A86400` | `#F2B84B` | no | triangle |
| `sheet.missing_data` | `#A86400` | `#F2B84B` | yes | triangle |
| `sheet.provisional` | `#CF1F7A` | `#FF7AB8` | yes | dotted underline |
| `sheet.jumper_bar` | `#0A8F94` | `#45CFD3` | yes | dashed bar |
| `sheet.place` | `#C81010` | `#FF6B6B` | yes | none |
| `sheet.selection` | `#1F6FEB` | `#5B9BFF` | no | outline |
| `sheet.placement_preview` | `#1F6FEB` | `#5B9BFF` | no | outline |
| `sheet.agent_write` | `#5F8F00` | `#B9E34A` | no | dashed outline |

The selection is filled at 12 % (`sheet.selection_fill`), the placement preview at 8 %
(`sheet.preview_fill`). Page thumbnails and the page menu's previews are drawn on the theme's
sheet, in `sheet.ink_2`.

| Token | Value |
| --- | --- |
| `sheet.selection_fill` | `12 %` |
| `sheet.preview_fill` | `8 %` |

## Wire colours

Colours of the wires of the potentials a project starts with (`ecad_model::palette::wire`), changeable in the potentials table. A
wire or core of two colours is drawn in both: the first solid, the second laid over it as dashes. One of three has a dash of the
second, a dash of the third and then the first showing, each `wire.dash_on` or `wire.dash_off` long.

| Token | Paper | Dark |
| --- | --- | --- |
| `wire.power` | `#16191D` | `#E4E6E9` |
| `wire.dc_24v` | `#23408F` | `#8FB0FF` |
| `wire.pe` | `#2F8F3A with #E3B800 dashes` | `#6FD67A with #F2D34B dashes` |

| Token | Value |
| --- | --- |
| `wire.dash_on` | `2 mm` |
| `wire.dash_off` | `2 mm` |

## Line weights on the page

Canvas lines in mm on paper, scaling with zoom with a floor of `line.screen_floor` on screen
(`ecad_model::palette::line`).

| Token | Value | Use |
| --- | --- | --- |
| `line.symbol` | `0.35 mm` | Symbol outline |
| `line.control_wire` | `0.4 mm` | Control wire |
| `line.power_wire` | `0.6 mm` | Power wire, PE |
| `line.frame` | `0.5 mm` | Frame |
| `line.rule` | `0.2 mm` | Title block and table rules |
| `line.mechanical_link` | `0.25 mm` | Mechanical link |
| `line.mechanical_link_dash` | `1.2 mm` | Mechanical link dash |
| `line.mechanical_link_gap` | `1 mm` | Mechanical link gap |
| `line.cable_slash` | `0.5 mm` | Cable slash |
| `line.jumper_bar` | `0.6 mm` | Jumper bar |
| `line.jumper_bar_dash` | `1.8 mm` | Jumper bar dash |
| `line.jumper_bar_gap` | `1.4 mm` | Jumper bar gap |
| `line.selection` | `0.5 mm` | Selection outline |
| `line.agent_write` | `0.6 mm` | Agent's last write outline |

# Canvas tokens (`ecad.*`)

What ECAD draws through drawing entities (computed drawing, overlays, generated pages) uses AutoCAD Color
Index (ACI) colours and the sizes below. Code names each value by its token in a doc comment next to the
constant. These rows are not checked by a test; the sheet colours, markers and line weights under "Drawing
style" are the checked set. A row stays here only while code names its token.

## Canvas colours

Colours on the drawing are ACI colours so that they read as CAD and survive the canvas's own colour handling.
Colour 7 is black on a white page and white on a dark one, and the dark grey 8 is as light on a dark page as it is dark on
a white one; the others are the same on both.

| Token | ACI | RGB | Used for |
| --- | --- | --- | --- |
| `ecad.terminal` | 4 (cyan) | `#00FFFF` | Connection point markers on the canvas (kept: the `ecad-widgets` doc-sync test names this row) |
| `ecad.attach-preview` | 3 (green) | `#00FF00` | "Will attach" ring and name while a command runs; the preview text that says what will happen |
| `ecad.cable` | 6 (magenta) | `#FF00FF` | Cables: crossing dots where a slash crosses its members, the reserved layer `ECAD-CABLES` and everything computed on it: label box, trunk, spine, bends, tails, core labels, wire numbers and reference flags |
| `ecad.refuse-preview` | 1 (red) | `#FF0000` | "Will be refused" ring and text while a command runs (a slash across a wire already in a cable) |
| `ecad.reference` | 6 (magenta) | `#FF00FF` | A linked cable reference: its ring and its derived text; the colour of `ECAD-CABLES`, so the text is ByLayer |
| `ecad.orphan` | 1 (red) | `#FF0000` | A cable reference with no other end (ring and `?` text), the `?` of a reference arrow that waits, contact mirror rows beyond the offer, a net in a wire-number error |
| `ecad.wire-label` | 7 (white), ByLayer on the wire label layer | `#FFFFFF` | Wire labels: wire number, cross-section, colour |
| `ecad.check-warning` | 2 (yellow) | `#FFFF00` | Checks warning ring; the ring on a symbol inside a location box that holds another value |
| `ecad.provisional` | 30 (orange) | `#FF7F00` | Provisional tags on the sheet, provisional wire labels (`24V-?`), provisional text in lists, fields and the Renumber preview |
| `ecad.references` | 7, ByLayer on `ECAD-TAGS` | `#FFFFFF` | Device references: contact mirror table labels, a connector's other half. The place of a coil or a contact, and the place beside a reference arrow, is in `sheet.place`. Its text is reference text (the `Reference` text style), never a size of its own |
| `ecad.xref-spare` | 8 | `#414141` | Spare rows of a contact mirror table |
| `ecad.title-red` | 1 (red) | `#FF0000` | A title block field set to Red (house style: the status) |

Drawn geometry (rectangles, wires, symbol graphics, cable slashes) keeps its own layer colour: ECAD does not
recolour stored objects. Computed drawing that is not stored (the fan view of a cable) is drawn in `ecad.cable`
so it reads as a view, not as editable geometry.

## Sizes and line weights

Glyph sizes are in **screen pixels** at 100 % UI scale and do not change with zoom (a glyph is the same size at
every zoom). They scale with the UI scale like the page view's snap markers.

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.bold` | 2 px | Stroke of the attach-preview ring and of a cable reference ring |
| `ecad.crossing-size` | 5 px diameter, filled | Crossing dot of a cable slash on a member wire |
| `ecad.ref-size` | 12 px diameter | Ring on a cable reference point, stroke `ecad.bold` |
| `ecad.preview-ring` | 20 px diameter | Ring around the target reference in the read-only preview, stroke `ecad.bold`, colour `ecad.reference` |

## Drawing-unit sizes

Sizes of computed drawing: in **drawing units**, so they scale with zoom and plot as drawn, unlike the
screen-pixel glyphs above. Values given in millimetres are divided by 25.4 in an inch project.

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.label-gap` | 1.0 drawing unit (0.4 × label height) | Gap between a bend and the first label, between labels, after the last |
| `ecad.tail-min` | 20 drawing units | Shortest tail of a core in fan view |
| `ecad.bend-radius` | 2.5 drawing units, capped at half the core pitch | Bend where a core leaves the spine |
| `ecad.box-line-pitch` | 1.5 × label height | Line spacing in the cable label box |
| `ecad.box-pad` | 0.5 × label height | Padding in the label box and the reference flag |
| `ecad.ref-stub-spacing` | 5 mm | Spacing between continued wire stubs, and the gap between a reference point and its text |
| `ecad.preview-span` | 160 mm | Width of drawing the read-only preview shows when opened on a reference |
| `ecad.symbol-grid` | 5 mm | Connection point grid of the built-in symbols; snap and grid spacing of ECAD pages |
| `ecad.mirror-row` | 4.0 mm | Row pitch of a contact mirror table (2 mm more before the first auxiliary row) |

## Sheet frame and title block

Drawn on the reserved layer `ECAD-FRAME`; sizes in millimetres.

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.frame` | ACI 7 (ByLayer on `ECAD-FRAME`) | Frame, grid labels, ticks, title-block lines and values |
| `ecad.frame-label` | ACI 8 | Title-block box labels |
| `ecad.sheet-edge` | ACI 8 | Paper edge line |
| `ecad.revision-bar` | `cad.chrome_dark` fill, 3 px `cad.accent` left bar | Read-only bar shown while an issued revision is open |

## Line weights of computed drawing

Entity lineweights, always carried to plots and exports. Thick is the cable section, thin the wire section.

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.cable-weight` | 0.70 mm (lineweight code 70), built-in; Settings ▸ Wires and cables ▸ Wires | Trunk and spine |
| `ecad.wire-weight` | 0.25 mm (lineweight code 25) | Bends, tails, label box frame, reference flag, frame lines |

## Panels and text

| Token | Value |
| --- | --- |
| `ecad.preview-text` | `ecad.attach-preview`, monospace, 12 px screen height |

## History graph

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.history-lane` | `cad.text_dim`, 1 px | History graph lines (kept: the `ecad-widgets` doc-sync test names this row) |
| `ecad.history-current` | `cad.accent`, 2 px | The current branch's lane and its ancestry |

## Location and function boxes

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.location-box` | ACI 7, ByLayer on `ECAD-LOCATIONS`, linetype `DASHED`, lineweight `ecad.wire-weight` | Location boxes and devices' outlines |
| `ecad.function-box.linetype` | `DASHDOT`, our own definition | Outline of a box that carries a function (a function box, or a box with both a function and a location) |

## Reports

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.generated` | ACI 7, layer `ECAD-GENERATED` (locked) | Tables and text of generated pages |
| `ecad.table-row` / `ecad.table-header` | 5 mm / 7 mm | Generated table rows (built-in; Settings ▸ Sheets) |
| `ecad.flagged` | `ecad.check-warning` | `?` values on screen and in Reports |

## Print

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.flagged-print` | ACI 7 | A missing value's `?` and its box when printed with screen colours |
| `ecad.missing-box` | `ecad.wire-weight`, inset 0.5 mm, colour of its `?` | The box round a missing value in a generated table |

## Text styles

Text sizes and weights come from the project's text styles.

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.text-tag` | 2 mm, bold | Device tags (kept: the `ecad-widgets` doc-sync test names this row) |
| `ecad.hidden-text` | ACI 8, on `ECAD-HIDDEN-TEXT` | Hidden derived texts while Show Hidden Text is on; never printed |

## Multi-level terminal blocks

| Token | Value | Used for |
| --- | --- | --- |
| `ecad.dot-size` | 0.5 mm radius | A connection dot on a terminal strip page |
| `ecad.level-box` | `cad.text_dim`, 1 px on screen; 0.25 mm on generated pages | The position box spanning a position's level rows in the terminal plan |

## Wire codes

`ecad.wire_colour.<code>`, IEC 60757 codes, paper and dark (`library/base/conductor_colours.csv`, `ConductorColour::drawn`):

| Code | Paper | Dark |
| --- | --- | --- |
| BK | ink `#16191D` | ink `#E4E6E9` |
| BN | `#8A4B1F` | `#C9895A` |
| RD | `#C62828` | `#FF7A70` |
| OG | `#D96800` | `#FFA34D` |
| YE | `#E3B800` | `#F2D34B` |
| GN | `#2F8F3A` | `#6FD67A` |
| BU | `#23408F` | `#8FB0FF` |
| VT | `#7B3FA0` | `#C392F0` |
| GY | `#7C8591` | `#A3ABB6` |
| WH | `#B9B4A6` | `#F2F3F5` |
| PK | `#D9528F` | `#FF9CC8` |
| GD | `#A8851C` | `#E3C463` |
| TQ | `#14948F` | `#54D3CC` |
| SR | `#98A0A8` | `#C9CED4` |

GN, YE and BU equal the wire colours of PE and 24V.

## Terminal strip pages

All ink (ACI 7): a terminal strip page prints in mono like every generated page.

| Token | Value | Use |
| --- | --- | --- |
| `ecad.strip.pe` | green and yellow (ACI 3 and 2), 45° stripes of four 0.35 mm strokes each, a clear channel for the number | PE levels |
| `ecad.strip.accessory` | ink, solid fill | End stops, end plates, partitions |
| `ecad.strip.lane-gap` | 2 mm jumper bars, 2.5 mm cable bars | Lane spacing (built-in; Settings ▸ Terminals and connectors ▸ Strip pages) |

Also used there: `ecad.dot-size`, `ecad.level-box`, `ecad.cable-weight`, `ecad.missing-box`, `ecad.flagged-print`.

## Panel layout

A panel layout page is drawn from its records on the locked layer `ECAD-PANEL` at the page's scale
(`ecad_engine::panel::draw`); its labels are on a layer of their own. Everything here is ink and prints; a quiet page is a finished page. Offsets,
ticks and the hatch pitch are paper millimetres, the same at every scale.

| Token | Value | Used for | Prints |
| --- | --- | --- | --- |
| `ecad.panel.face` | `sheet.ink`, `ecad.wire-weight` (0.25 mm) | Plate and door outlines | yes |
| `ecad.panel.rail` | `sheet.ink_2`, 0.13 mm, centre line `ECAD_DASHDOT` | Rails | yes |
| `ecad.panel.trunking` | `sheet.ink_2`, 0.13 mm, hatch 45° at 10 mm; its size (`60×80`) along it in the Description style, the hatch kept half a text height off it; on a blank area that hides the plate | Trunking | yes |
| `ecad.panel.footprint` | `sheet.ink`, 0.35 mm, on a blank area that hides what is behind it | Footprints: the outline of its picture from 3D, else a rectangle | yes |
| `ecad.panel.picture` | `sheet.ink`, 0.13 mm | The inner lines of a picture from 3D, down to 1:5 unless the page's Device detail says otherwise | yes |
| `ecad.panel.label` | Tag style, 0.5 text heights clear of every line on its device, 0.2 where there is no more room; its line and circle `sheet.ink`, 0.13 mm, the circle 2.8 text heights across or wider for its number; `?` in `sheet.missing_data`; on the layer `ECAD-PANEL-LABELS`, which is not locked | Tags and BOM refs | yes |
| `ecad.panel.cutout` | `sheet.ink`, 0.25 mm, `ECAD_DASHED`, centre cross 0.13 mm | Cut-outs, drawn or from the datasheet of a device in a door or wall, on the side they are on and mirrored on the other | yes |
| `ecad.panel.fittedplate` | `sheet.ink`, 0.25 mm, solid on the side it is on, `ECAD_DASHED` and mirrored on the other; behind what stands on it; its name over its left end in the Description style | Fitted plates | yes |
| `ecad.panel.dimension` | `sheet.ink_2`, 0.13 mm, oblique ticks 1.5 mm; text in the Description style | Dimensions; the overall sizes 8 mm outside a face | yes |
| `ecad.panel.caption` | `sheet.ink`, Description style, 16 mm under the face | `Mounting plate 530 × 730`, `Door (outside) 600 × 800`; on two lines under a view narrower than that | yes |
| `ecad.panel.depth` | The cabinet `sheet.ink`, 0.25 mm, its plate a bar 2.5 mm thick, its door 0.35 mm; the devices as footprints; the room 6 mm above its foot as a dimension; caption lines 1.6 text heights apart, what meets and what is not checked in `sheet.missing_data` | Depth views | yes |
| `ecad.panel.depth-unknown` | `sheet.missing_data`, `ECAD_DASHED`, 40 mm deep (less in a shallow cabinet), with `depth?` | In a depth view, a length nobody typed | yes (missing data) |
| `ecad.panel.placeholder` | `sheet.missing_data`, `ECAD_DASHED`, with `size?` | A footprint with no size | yes (missing data) |
| `ecad.panel.orphan` | `ecad.orphan`, `?` at the end that is still there | A dimension that lost an end | yes |

## Underlay

A background drawing is drawn from its kept DXF on the locked layer `ECAD-UNDERLAY`, under the page's own content
(`ecad_engine::underlay::draw`). Each DXF layer maps to one token by its name (case ignored); everything prints.

| Token | Value | Used for | Prints |
| --- | --- | --- | --- |
| `ecad.underlay.visible` | `sheet.ink`, 0.35 mm | Layer `VISIBLE` | yes |
| `ecad.underlay.hidden` | `sheet.ink_2`, 0.13 mm, `DASHED` | Layer `HIDDEN` | yes |
| `ecad.underlay.text` | `sheet.ink`, 0.13 mm | Layer `TEXT` | yes |
| `ecad.underlay.fill` | `sheet.ink_2`, 0.13 mm | Layer `FILL` | yes |
| `ecad.underlay.thin` | `sheet.ink_2`, 0.13 mm (`DASHED` on layer `DASHED`) | Layers `THIN`, `DASHED` and every other layer | yes |

## Symbol builder

| Token | Value | Use |
| --- | --- | --- |
| `ecad.builder-grid-minor` | 2.5 mm, `sheet.grid` dot 1 px | Builder grid |
| `ecad.builder-grid-major` | 5 mm, `sheet.grid` dot 2 px | Point grid |
| `ecad.builder-origin` | `sheet.ink_2`, 4 mm arms, 0.18 mm | Origin cross |
| `ecad.slot-anchor` | `sheet.placement_preview`, 2 px dot | Text slot anchor |

## Front pages

Overlay on screen, never printed.

| Token | Value | Use |
| --- | --- | --- |
| `ecad.front.derived` | ACI 5 (blue), dashed | Outline of a derived cover page block |
| `ecad.front.typed` | ACI 30 (orange), dashed | Outline of the Notes block |

## PLC visuals

| Token | Value | Use |
| --- | --- | --- |
| `ecad.plc.tile_width` | 196 px | Tile width in Lists ▸ PLC |
| `ecad.plc.square` | 13 px | Channel square |
| `ecad.plc.square_gap` | 4 px | Between squares |
