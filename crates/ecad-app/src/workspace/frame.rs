//! The data workspaces' tables (Devices, Terminals, PLC, Wiring's Wires and Cables, Calculations'
//! Power and Release ▸ Reports), the workspace's ribbon tab picking the table: each a full-width table
//! under one head (its name and count at the left; filter, Import, Export and "Open beside the page"
//! at the right) and over one foot (what the colours mean, and the table's counts). The right panel shows only the
//! selected item ([`crate::workspace::detail`]).
//!
//! UI only: every view is an existing one (the tables, the PLC list, the reports).
//!
//! **Update map.** Each tab's view keeps its own (named in its module); the head's counts are
//! taken with Reports' tab counts, only when the report models' revision changed. The workspace
//! itself reads nothing from the project.

use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{line, radius, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::commands::ribbon::TableExport;
use crate::shell::app::App;
use crate::shell::{ListsView, in_rect};

/// The head's height (the tab strip and the actions), px.
pub const HEAD: f32 = 48.0;
/// The foot's height, px: none (the counts are at the head's right).
pub(crate) const FOOT: f32 = 0.0;

/// The tabs, in the tool strip's order; a divider after PLC and after Power.
pub const TABS: [ListsView; 11] = [
    ListsView::Devices,
    ListsView::TerminalBlocks,
    ListsView::TerminalList,
    ListsView::Plc,
    ListsView::IoList,
    ListsView::Wires,
    ListsView::Cables,
    ListsView::Connectors,
    ListsView::Power,
    ListsView::Reports,
    ListsView::PurchaseList,
];

/// The head's buttons.
pub const IMPORT: &str = "Import";
pub const EXPORT: &str = "Export";
/// Add to project: a generated page of the open area's kind (never added by itself).
pub const ADD_TO_PROJECT: &str = "Add to project";
/// Project ▸ Cables opens as a list; Details opens the selected cable below it.
pub const DETAILS: &str = "Details";

pub(crate) const LEGEND_READ: &str = "read from the drawing, go to its page to change it";

/// How the head's three parts share its rows: the tabs, Power's Current | Heat switch, and the
/// actions. Each part keeps its natural width; a part that does not fit beside the one before it
/// goes to the next row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HeadRows {
    /// Tabs, switch and actions on one row.
    #[default]
    One,
    /// Tabs and switch, then the actions.
    ActionsBelow,
    /// The tabs, then the switch and the actions.
    SwitchBelow,
    /// The tabs, the switch, the actions: a row each.
    Three,
}

impl HeadRows {
    /// The rows that hold parts `tabs`, `switch` (0 when there is none) and `acts` wide in `room`.
    pub fn plan(room: f32, tabs: f32, switch: f32, acts: f32) -> Self {
        let gap = space::L;
        let beside = |a: f32, b: f32| if a == 0.0 || b == 0.0 { a + b } else { a + gap + b };
        if beside(beside(tabs, switch), acts) <= room {
            HeadRows::One
        } else if beside(tabs, switch) <= room {
            HeadRows::ActionsBelow
        } else if switch == 0.0 || beside(switch, acts) <= room {
            HeadRows::SwitchBelow
        } else {
            HeadRows::Three
        }
    }

    fn count(self) -> f32 {
        match self {
            HeadRows::One => 1.0,
            HeadRows::ActionsBelow | HeadRows::SwitchBelow => 2.0,
            HeadRows::Three => 3.0,
        }
    }
}

/// The head, the body and the foot of `main`, the head `rows` rows high.
pub fn layout(main: Rect, rows: HeadRows) -> (Rect, Rect, Rect) {
    let head = Rect::from_min_size(main.min, vec2(main.width(), (HEAD * rows.count()).min(main.height().max(0.0))));
    let foot = Rect::from_min_max(pos2(main.left(), (main.bottom() - FOOT).max(head.bottom())), main.max);
    let body = Rect::from_min_max(pos2(main.left(), head.bottom()), pos2(main.right(), foot.top()));
    (head, body, foot)
}

/// A quiet button.
fn button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(prim::Button::new(label).small()).clicked()
}

/// The grip's width at the table card's head.
pub(crate) const TABLE_GRIP_W: f32 = 22.0;

/// The table's counts, laid out right to left at the head's right, a warning in its tone.
fn counts_at_right(ui: &mut egui::Ui, counts: &[(String, prim::Tone)]) {
    let s = ecad_widgets::SHELL;
    for (i, (text, tone)) in counts.iter().enumerate().rev() {
        let ink = if *tone == prim::Tone::Neutral { s.text_2 } else { tone.text() };
        let sep = if i == 0 { "" } else { " \u{b7} " };
        ui.label(egui::RichText::new(format!("{sep}{text}")).size(ui_type::SMALL.size).color(ecad_widgets::color(ink)));
    }
}

impl App {
    /// Whether the project can be written now (fixes and edits are offered).
    pub(crate) fn project_writable(&mut self) -> bool {
        let h = self.header();
        h.name.is_some() && !h.read_only && self.panel.revision.is_none()
    }

    /// Show `v` in the Project workspace, keeping the view it reads in step.
    pub fn show_project_tab(&mut self, v: ListsView) {
        self.show_list(v);
    }

    /// The tabs' counts for the strip (`None`: not known yet).
    fn project_counts(&self) -> Vec<(ListsView, Option<usize>)> {
        let devices = Some(self.panel.devices.list.entries.len());
        let t = self.dialogs.reports.as_ref().map(|r| r.tab_counts);
        // A plain list is counted while it is shown.
        let plain = |v| (v, self.dialogs.reports.as_ref().and_then(|r| r.plain(v)).filter(|l| l.is_shown()).map(|l| l.rows().len()));
        vec![
            (ListsView::Devices, devices),
            (ListsView::TerminalBlocks, t.map(|c| c[0])),
            plain(ListsView::TerminalList),
            (ListsView::Plc, t.map(|c| c[1])),
            plain(ListsView::IoList),
            (ListsView::Wires, t.map(|c| c[2])),
            (ListsView::Cables, t.map(|c| c[3])),
            plain(ListsView::Connectors),
            (ListsView::Power, self.dialogs.reports.as_ref().filter(|r| r.power_shown).map(|r| r.power.current.lines.len())),
            (ListsView::Reports, None),
            (ListsView::PurchaseList, None),
        ]
    }

    /// The Project workspace in `main`.
    pub(crate) fn project_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        // PLC is three panels of its own (node, slots, channels), each a card with its grip: no card
        // round them and no head row; its actions are in the ribbon.
        if self.shell.lists == ListsView::Cables {
            return self.cables_view(ui, main);
        }
        if self.shell.lists == ListsView::Plc {
            return self.plc_view(ui, main);
        }
        let s = ecad_widgets::SHELL;
        // The table is a card: its ground, its edge and a grip at the head's left that drags it to the
        // other side of Properties.
        let corner = ecad_widgets::style::corner(radius::TILE);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(main, corner));
        ui.painter().rect(
            main,
            corner,
            ecad_widgets::color(s.panel),
            Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
            StrokeKind::Inside,
        );
        let main = main.shrink(line::HAIRLINE_PX);
        // The lists of parts have nothing for a head: their first line, Group, stands beside the grip.
        let headless = self.shell.lists.lists_parts();
        let grip = Rect::from_min_size(main.min, vec2(TABLE_GRIP_W, if headless { crate::reports::list::FIRST_LINE } else { HEAD }));
        self.table_grip(ui, grip, main);
        let (head, body, _) = layout(main.with_min_x(grip.right() - space::L), self.shell.head_rows);
        let (head, body) = if headless { (head.with_max_y(head.top()), body.with_min_y(main.top())) } else { (head, body) };
        let body = body.with_min_x(main.left());
        if !headless {
            ui.painter().hline(main.x_range(), head.bottom() - 0.5, Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        }
        if let Some(to) = self.shell.state.table_export.take() {
            self.head_action(ui.ctx(), HeadAction::Export(to));
        }
        let open = self.project_open();
        if open {
            // The views below read Reports' kept models.
            self.open_reports();
        }
        let tab = self.shell.lists;
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.io_shown = tab == ListsView::Plc;
            r.wires_shown = tab == ListsView::Wires;
            r.cables_shown = tab == ListsView::Cables;
            r.power_shown = tab == ListsView::Power;
            r.strips_shown = tab == ListsView::TerminalBlocks;
            r.show_plain(tab);
            if tab.lists_parts() {
                r.list.parts.show_list(tab == ListsView::PurchaseList);
            }
            if r.power_shown {
                // A go-to that asked for Current or Heat shows that tab; then the tab chooses.
                if let Some(m) = r.power.go_mode.take() {
                    self.shell.state.set_tab(if m == 1 { crate::shell::Tab::Heat } else { crate::shell::Tab::Power });
                }
                r.power.set_mode(usize::from(self.shell.state.tab() == crate::shell::Tab::Heat));
            }
        }
        let counts = self.project_counts();
        // The tabs (and Power's Current | Heat switch after them) at the left; the actions at the
        // right in what is left of the row, or in a row of their own under the tabs when they do not
        // fit beside them. Nothing is drawn over the tabs or the switch, at any label length.
        // The tabs at the left, Power's Current | Heat switch after them, the actions at the right.
        // A part that does not fit beside the one before it goes to the next row (planned from each
        // part's natural width last frame), so nothing is drawn over another part or past the head,
        // at any label length or main-area width.
        let rows = self.shell.head_rows;
        let inner = head.shrink2(vec2(space::L, 0.0));
        let row_h = HEAD.min(inner.height());
        let row_at = |n: f32| Rect::from_min_size(pos2(inner.left(), inner.top() + n * row_h), vec2(inner.width(), row_h));
        let _ = &counts;
        // The filter and its chips at the left (the ribbon's tab names the table).
        let (tabs_w, tabs_end) = in_rect(ui, row_at(0.0), "ecad.project.head", |ui| {
            ui.horizontal_centered(|ui| {
                let start = ui.cursor().left();
                self.head_filters(ui, tab);
                (ui.min_rect().right() - start, ui.min_rect().right())
            })
            .inner
        });
        let power = false;
        let switch_row = match rows {
            HeadRows::One | HeadRows::ActionsBelow => row_at(0.0).with_min_x((tabs_end + space::L).min(inner.right())),
            HeadRows::SwitchBelow | HeadRows::Three => row_at(1.0),
        };
        // Calculations has no switch any more: the ribbon's Power and Heat tabs choose.
        let (switch_w, switch_end) = (0.0, switch_row.left() - space::L);
        let acts_rect = match rows {
            HeadRows::One => row_at(0.0).with_min_x((if power { switch_end } else { tabs_end } + space::L).min(inner.right())),
            HeadRows::ActionsBelow => row_at(1.0),
            HeadRows::SwitchBelow => row_at(1.0).with_min_x((if power { switch_end + space::L } else { inner.left() }).min(inner.right())),
            HeadRows::Three => row_at(2.0),
        };
        let (head_acts, acts_w) = in_rect(ui, acts_rect, "ecad.project.head.actions", |ui| {
            let r = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_height(acts_rect.height());
                self.head_actions(ui, tab)
            });
            (r.inner, r.response.rect.width())
        });
        self.shell.head_rows = HeadRows::plan(inner.width(), tabs_w, switch_w, acts_w);
        for a in head_acts {
            self.head_action(ui.ctx(), a);
        }
        if !open {
            return;
        }
        self.follow_marks();
        let writable = self.project_writable();
        let tab = self.shell.lists;
        let body_in = body.shrink2(vec2(space::XS, 0.0));
        match tab {
            ListsView::Devices => {
                let acts = in_rect(ui, body_in, "ecad.project.devices", |ui| self.panel.devices.show_table(ui, writable, false));
                for a in acts {
                    self.panel_action(a);
                }
            }
            ListsView::Checks => {
                self.panel.checks.table.export_buttons = false;
                let acts = in_rect(ui, body_in, "ecad.project.checks", |ui| self.panel.checks.show(ui, writable));
                for a in acts {
                    self.panel_action(a);
                }
            }
            ListsView::TerminalBlocks => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                r.connection_points.table.toolbar = false;
                r.strip_list.table.toolbar = false;
                // The strips at the top; the selected strip's terminals under them. The split is
                // remembered per person.
                let acts = in_rect(ui, body_in, "ecad.project.terminal_blocks", |ui| {
                    let full = ui.available_rect_before_wrap();
                    let split_id = egui::Id::unique("ecad.project.terminals.split");
                    let frac: f32 = ui.data_mut(|d| d.get_persisted(split_id)).unwrap_or(0.3_f32).clamp(0.15, 0.8);
                    let top_h = (full.height() * frac).max(3.0 * ecad_widgets::tokens::size::ROW_TABLE);
                    let (picked, of_strips) = ui
                        .allocate_ui(vec2(full.width(), top_h), |ui| {
                            ui.set_min_height(top_h);
                            r.strip_list.show(ui, writable)
                        })
                        .inner;
                    let resp = ecad_widgets::splitter::horizontal(ui, tr!("workspace.frame.strips_and_terminals"));
                    if resp.dragged() {
                        let f = ((top_h + resp.drag_delta().y) / full.height().max(1.0)).clamp(0.15, 0.8);
                        ui.data_mut(|d| d.insert_persisted(split_id, f));
                    }
                    // What a strip's menu does, it does to the strips, whichever list was clicked before.
                    if picked || of_strips.iter().any(|a| matches!(a, crate::workspace::ListAction::Terminals(..))) {
                        r.strips_focus = true;
                    }
                    let strip = r.strip_list.selected();
                    if r.strip != strip {
                        r.strip = strip;
                    }
                    let mut acts = r.connection_points.show(ui, writable);
                    acts.extend(of_strips);
                    // A terminal picked in the plan moves Properties to it.
                    let now = r.connection_points.table.selection.cursor();
                    if r.connection_points.clicked {
                        r.strips_focus = false;
                    }
                    if now != r.plan_selected {
                        if now.is_some() {
                            r.strips_focus = false;
                        }
                        r.plan_selected = now;
                    }
                    acts
                });
                self.list_actions(acts);
                // The strip Properties names is the device its fields edit, picked or shown for want of a terminal.
                if let Some(crate::workspace::detail::Selected::Strip(c)) = crate::workspace::detail::selected_key(self) {
                    self.panel.devices.selected = Some(c);
                }
            }
            ListsView::Plc => {}
            v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => {
                let names = self.plc_link.listed.clone().filter(|_| writable && v == ListsView::IoList);
                let under_head = body_in.with_min_y(body_in.top() + space::XS);
                let under = if v == ListsView::IoList { self.plc_lines_over_lists(ui, under_head) } else { under_head };
                let body_in = if under == under_head { body_in } else { under };
                let Some(l) = self.dialogs.reports.as_mut().and_then(|r| r.plain_mut(v)) else { return };
                l.follow_plc(names.as_ref());
                let go = in_rect(ui, body_in, "ecad.project.plain", |ui| l.show(ui));
                if let Some(named) = l.take_named() {
                    self.name_in_list(v, named);
                }
                if let Some((pg, at)) = go {
                    self.goto_place(pg, at);
                }
                // The connector, strip or slot of the row picked is edited in Properties as the device it is.
                if let Some(crate::workspace::detail::Selected::Device(c)) = crate::workspace::detail::selected_key(self) {
                    self.panel.devices.selected = Some(c);
                }
            }
            ListsView::Wires => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                let did = in_rect(ui, body_in, "ecad.project.wires", |ui| r.wires.show(ui));
                if let Some(set) = did.typed {
                    let (row, col) = (set.row, set.col);
                    if let (Some(e), Some(r)) = (self.set_wires(set), self.dialogs.reports.as_mut()) {
                        r.wires.table.refuse(row, col, e);
                    }
                }
                if let Some((pg, at)) = did.go {
                    self.goto_place(pg, at);
                }
                if let Some(cable) = did.cable {
                    self.show_cores(cable);
                }
            }
            // Cables is its own three panels ([`App::cables_view`]).
            ListsView::Cables => {}
            ListsView::Power => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                in_rect(ui, body_in, "ecad.project.power", |ui| r.power.show(ui));
            }
            ListsView::Reports | ListsView::PurchaseList => {
                in_rect(ui, body_in, "ecad.project.reports", |ui| crate::reports::list::show(self, ui));
            }
        }
        // Selecting a row opens the right panel on it.
        if self.project_selection_changed() {
            self.open_device_for_pick();
        }
    }

    /// Cables in `main`: its three panels (the cable, the cable drawn, its cores), straight on the backdrop.
    fn cables_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.open_reports();
        if let Some(to) = self.shell.state.table_export.take() {
            self.head_action(ui.ctx(), HeadAction::Export(to));
        }
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.io_shown = false;
            r.wires_shown = false;
            r.cables_shown = true;
            r.power_shown = false;
            r.strips_shown = false;
            r.show_plain(ListsView::Cables);
        }
        // The panels' order and folds are the window's own, kept between runs.
        let (order, folded) = self.shell.state.cable_panels;
        if !std::mem::replace(&mut self.shell.cables_arranged, true)
            && let Some(r) = self.dialogs.reports.as_mut()
        {
            r.cables.stack.arrange(&order, &folded);
        }
        self.follow_marks();
        let go = in_rect(ui, main, "ecad.project.cables", |ui| crate::cables::list::show_panels(self, ui));
        if let Some(r) = self.dialogs.reports.as_ref() {
            let stack = &r.cables.stack;
            if let (Ok(order), Ok(folded)) = (<[usize; 3]>::try_from(stack.order.as_slice()), <[bool; 3]>::try_from(stack.folded.as_slice())) {
                self.shell.state.cable_panels = (order, folded);
            }
        }
        if let Some((pg, at)) = go {
            self.goto_place(pg, at);
        }
        if self.project_selection_changed() {
            self.open_device_for_pick();
        }
    }

    /// PLC in `main`: its three panels, straight on the backdrop.
    fn plc_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.open_reports();
        if let Some(to) = self.shell.state.table_export.take() {
            self.head_action(ui.ctx(), HeadAction::Export(to));
        }
        self.follow_marks();
        let network = self.shell.state.tab() == crate::shell::Tab::Network;
        let main = if network { main } else { self.plc_lines_over_lists(ui, main) };
        let Some(r) = self.dialogs.reports.as_mut() else { return };
        r.io.follow_plc(self.plc_link.listed.as_ref());
        r.io.arrange(self.shell.state.plc_panels);
        r.io_shown = true;
        r.wires_shown = false;
        r.cables_shown = false;
        r.power_shown = false;
        r.strips_shown = false;
        r.show_plain(ListsView::Plc);
        r.io.table.toolbar = false;
        let acts = in_rect(ui, main, "ecad.project.plc", |ui| {
            let asks = if network { r.io.show_network(ui) } else { r.io.show(ui) };
            asks.into_iter().filter_map(|a| r.io.handle(a)).collect::<Vec<_>>()
        });
        self.shell.state.plc_panels = r.io.panels();
        self.list_actions(acts);
        // A picked node, or its head device in slot 0, is edited in Properties as the device it is.
        if let Some(crate::workspace::detail::Selected::Node(c) | crate::workspace::detail::Selected::Device(c)) =
            crate::workspace::detail::selected_key(self)
        {
            self.panel.devices.selected = Some(c);
        }
    }

    /// The table's grip: drag it across Properties to put the table on the other side; a double-click
    /// puts it back at the left; Esc cancels.
    fn table_grip(&mut self, ui: &mut egui::Ui, grip: Rect, card: Rect) {
        let s = ecad_widgets::SHELL;
        let r = ui.interact(grip, egui::Id::unique("ecad.project.grip"), Sense::click_and_drag());
        let label = tr!("workspace.frame.move_table");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let r = r.on_hover_text(tr!("workspace.frame.move_table_how"));
        let held = r.hovered() || r.dragged();
        let c = grip.center();
        for (dx, dy) in [(-1.75, -3.5), (-1.75, 0.0), (-1.75, 3.5), (1.75, -3.5), (1.75, 0.0), (1.75, 3.5)] {
            ui.painter().circle_filled(pos2(c.x + dx, c.y + dy), 0.8, ecad_widgets::color(if held { s.text } else { s.line_strong }));
        }
        if held {
            ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        let state = &mut self.shell.state;
        if r.double_clicked() {
            state.table_drag = None;
            state.table_swapped = false;
            return;
        }
        let pointer = r.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos());
        if (r.drag_started() || r.dragged())
            && let Some(p) = pointer
        {
            state.table_drag = Some(p.x);
            ui.ctx().request_repaint();
        }
        if state.table_drag.is_some() && crate::shell::keys::escape_pressed(ui.ctx()) {
            state.table_drag = None;
        }
        // Past the window's middle the table lands on the other side: its place is outlined.
        let window = ui.ctx().content_rect();
        let flips = |x: f32, swapped: bool| if swapped { x < window.center().x } else { x > window.center().x };
        if let Some(x) = state.table_drag
            && flips(x, state.table_swapped)
        {
            let to = if state.table_swapped {
                Rect::from_min_max(pos2(window.left() + space::M, card.top()), pos2(window.left() + space::M + card.width(), card.bottom()))
            } else {
                Rect::from_min_max(pos2(window.right() - space::M - card.width(), card.top()), pos2(window.right() - space::M, card.bottom()))
            };
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("ecad.project.grip.to")));
            painter.rect(
                to,
                ecad_widgets::style::corner(radius::TILE),
                ecad_widgets::color(s.accent).gamma_multiply(ecad_widgets::tokens::fade::TINT),
                Stroke::new(line::EMPHASIS_PX, ecad_widgets::color(s.accent)),
                StrokeKind::Inside,
            );
        }
        if r.drag_stopped()
            && let Some(x) = state.table_drag.take()
            && flips(x, state.table_swapped)
        {
            state.table_swapped = !state.table_swapped;
        }
    }

    /// Open the shown table's column chooser (Terminals: the terminal plan's).
    pub(crate) fn open_columns(&mut self) {
        if self.wire_types_shown() {
            self.settings.wire_types.size_table.columns_open = true;
            return;
        }
        match self.shell.lists {
            ListsView::Devices => self.panel.devices.table.columns_open = true,
            v => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    match v {
                        ListsView::TerminalBlocks => r.connection_points.table.columns_open = true,
                        ListsView::Plc if self.shell.state.tab() == crate::shell::Tab::Network => r.io.net_table.columns_open = true,
                        ListsView::Plc => r.io.table.columns_open = true,
                        ListsView::Wires => r.wires.table.columns_open = true,
                        ListsView::Cables => r.cables.table.columns_open = true,
                        ListsView::Power => r.power.table.columns_open = true,
                        v => {
                            if let Some(l) = r.plain_mut(v) {
                                l.table_mut().columns_open = true;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Whether the selected row changed since the last frame (the right panel then opens on it).
    fn project_selection_changed(&mut self) -> bool {
        let now = crate::workspace::detail::selected_key(self);
        let changed = now.is_some() && now != self.shell.project_selected;
        self.shell.project_selected = now;
        changed
    }

    /// The head's actions at the right (laid out right to left).
    fn head_actions(&mut self, ui: &mut egui::Ui, tab: ListsView) -> Vec<HeadAction> {
        let mut out = Vec::new();
        if tab.lists_parts() {
            return out;
        }
        if tab == ListsView::Cables && button(ui, crate::text::label(DETAILS)) {
            out.push(HeadAction::Details);
        }
        // The table's counts at the far right, a warning in its tone.
        let (_, _, counts) = self.project_foot(tab);
        counts_at_right(ui, &counts);
        ui.add_space(space::L);
        // Open beside the page, Export, Add to project and Import are in the ribbon; this tab's own
        // actions stay here.
        match tab {
            // Renumber is in the ribbon.
            ListsView::Devices | ListsView::Wires | ListsView::Connectors | ListsView::TerminalList | ListsView::IoList => {
                let whose = crate::reports::to_page::Whose::of(tab);
                if let Some(click) = whose.and_then(|w| self.page_head(w)).and_then(|h| h.show(ui)) {
                    self.page_head_clicked(click);
                }
            }
            _ => {}
        }
        out
    }

    /// The head's left: the search bound to the tab's table, and its chips.
    fn head_filters(&mut self, ui: &mut egui::Ui, tab: ListsView) {
        let out: Vec<HeadAction> = Vec::new();
        let mut wants_words = false;
        // The search, bound to the tab's table.
        let w = if matches!(tab, ListsView::TerminalBlocks | ListsView::Cables) { 220.0 } else { 200.0 };
        match tab {
            ListsView::Devices => {
                let d = &mut self.panel.devices;
                prim::Field::new(&mut d.filter, prim::FieldKind::Search, crate::text::label(crate::devices::panel::SEARCH))
                    .placeholder(tr!("settings.later.search"))
                    .width(w)
                    .show(ui);
                // The chips, then the grouping.
                ui.add_space(space::S);
                d.table.chip_row(ui, &d.source);
                d.table.group_menu(ui, &d.source);
            }
            ListsView::Checks => {}
            _ => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    match tab {
                        ListsView::TerminalBlocks => {
                            r.connection_points.table.search_field(ui, w);
                            ui.add_space(space::S);
                            let mut on = !r.hide_accessories;
                            let tick = prim::Checkbox::new(&mut on, tr!("reports.panel.accessories")).show(ui);
                            prim::author_id(&tick, ACCESSORIES);
                            r.hide_accessories = !on;
                        }
                        ListsView::Wires => {
                            r.wires.table.search_field(ui, w);
                            ui.add_space(space::S);
                            r.wires.table.chip_row(ui, &r.wires.source);
                            let mut g = r.wires.group;
                            prim::segmented(ui, &mut g, &crate::wires::list::GROUPS.map(crate::text::label));
                            if g != r.wires.group {
                                r.wires.set_group(g);
                            }
                            wants_words = r.wires.wants_words();
                        }
                        ListsView::Power => {
                            let p = &mut r.power;
                            if p.mode == 0 {
                                p.table.search_field(ui, w);
                            } else {
                                p.heat_table.search_field(ui, w);
                            }
                        }
                        ListsView::Cables => {
                            r.cables.table.search_field(ui, w);
                            // Add cable and the rest are on the ribbon ([`App::cables_view`] draws the panels).
                        }
                        v => {
                            if let Some(l) = r.plain_mut(v) {
                                l.table_mut().search_field(ui, w);
                                ui.add_space(space::S);
                                l.group_menu(ui);
                            }
                        }
                    }
                }
            }
        }
        // A search that was typed now reads the wires' words before the list is drawn.
        if wants_words
            && let Some(p) = self.project.clone()
            && let Some(r) = self.dialogs.reports.as_mut()
        {
            let _ = p.read(&mut self.cad.session, |p, _| p.last_reports().map(|o| r.wires.search(p.ledger.document(), &o.rows)));
        }
        for a in out {
            self.head_action(ui.ctx(), a);
        }
    }

    fn head_action(&mut self, ctx: &egui::Context, a: HeadAction) {
        match a {
            HeadAction::Details => {
                if let Some(r) = &mut self.dialogs.reports {
                    r.cables.details = !r.cables.details;
                }
            }
            HeadAction::Export(TableExport::Excel) => {
                if let Some(grid) = self.project_grid() {
                    crate::lists::excel_dialog::ask(ctx, grid);
                }
            }
            HeadAction::Export(TableExport::Copy) => {
                if let Some((csv, n)) = self.project_csv() {
                    crate::workspace::copy_csv(ctx, csv, n);
                }
            }
        }
    }

    /// The shown tab's rows as CSV, and how many.
    fn project_csv(&self) -> Option<(String, usize)> {
        let r = self.dialogs.reports.as_ref();
        let n = |s: &str| s.lines().count().saturating_sub(1);
        let csv = match self.shell.lists {
            ListsView::Devices => {
                let d = &self.panel.devices;
                d.table.csv(&d.source)
            }
            ListsView::Checks => self.panel.checks.table.csv(&self.panel.checks.source),
            ListsView::TerminalBlocks => r.map(|r| r.connection_points.table.csv(&r.connection_points.source))?,
            ListsView::Plc if self.shell.state.tab() == crate::shell::Tab::Network => r.map(|r| r.io.net_table.csv(&r.io.net))?,
            ListsView::Plc => r.map(|r| r.io.table.csv(&r.io.source))?,
            v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => r?.plain(v)?.csv(),
            ListsView::Wires => r.map(|r| r.wires.table.csv(&r.wires.source))?,
            ListsView::Cables => r.map(|r| r.cables.csv())?,
            ListsView::Power => r.map(|r| r.power.csv())?,
            ListsView::Reports | ListsView::PurchaseList => r.map(|r| r.list.parts.csv())?,
        };
        let k = n(&csv);
        Some((csv, k))
    }

    /// The shown tab's rows for a workbook.
    fn project_grid(&self) -> Option<ecad_widgets::table::export::Grid> {
        let r = self.dialogs.reports.as_ref();
        match self.shell.lists {
            ListsView::Devices => Some(self.panel.devices.table.grid(&self.panel.devices.source)),
            ListsView::Checks => Some(self.panel.checks.table.grid(&self.panel.checks.source)),
            ListsView::TerminalBlocks => r.map(|r| r.connection_points.table.grid(&r.connection_points.source)),
            ListsView::Plc if self.shell.state.tab() == crate::shell::Tab::Network => r.map(|r| r.io.net_table.grid(&r.io.net)),
            ListsView::Plc => r.map(|r| r.io.table.grid(&r.io.source)),
            v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => r?.plain(v).map(|l| l.grid()),
            ListsView::Wires => r.map(|r| r.wires.table.grid(&r.wires.source)),
            ListsView::Cables => r.map(|r| r.cables.grid()),
            ListsView::Power => r.map(|r| r.power.grid()),
            ListsView::Reports | ListsView::PurchaseList => r.map(|r| r.list.parts.grid()),
        }
    }

    /// What a list view asks for (Terminals and PLC).
    pub(crate) fn list_actions(&mut self, acts: Vec<crate::workspace::ListAction>) {
        for a in acts {
            match a {
                crate::workspace::ListAction::Panel(a) => self.panel_action(a),
                crate::workspace::ListAction::Run(line) => {
                    let refusal = self.run_line(&line);
                    if let Some(r) = self.dialogs.reports.as_mut() {
                        r.ran(refusal);
                    }
                }
                crate::workspace::ListAction::GoTo(page, at) => self.goto_place(page, at),
                crate::workspace::ListAction::JoinEnd(open) => self.join_open_end(open),
                crate::workspace::ListAction::Copied(cells) => self.terminals_copied(cells),
                crate::workspace::ListAction::Terminals(run, at) => self.terminals_menu_run(run, at),
                other => self.plc_action(other),
            }
        }
    }

    /// A PLC ribbon button: the view answers what it can (the path row); the rest runs here.
    pub(crate) fn plc_ribbon(&mut self, a: crate::workspace::ListAction) {
        let rest = self.dialogs.reports.as_mut().and_then(|r| r.io.handle(a));
        self.list_actions(rest.into_iter().collect());
    }

    /// What Project ▸ PLC asks the app for.
    pub fn plc_action(&mut self, a: crate::workspace::ListAction) {
        use crate::workspace::ListAction;
        match a {
            ListAction::Say(t) => self.cad.session.echo(t),
            ListAction::GoToSlot(page, slot) => {
                // The slot's first drawing on that page, else the page.
                let at = match (self.project.clone(), slot) {
                    (Some(p), Some(c)) => {
                        p.read(&mut self.cad.session, |p, _| ecad_electrical::plc::overview::at_on(p.ledger.document(), c, page)).ok().flatten()
                    }
                    _ => None,
                };
                match at {
                    Some(at) => self.goto_place(page, at),
                    None => {
                        let _ = self.show_page(page);
                    }
                }
            }
            ListAction::ChecksOf(c) => {
                // The slot's checks: the Checks screen, on it alone.
                let tag = self
                    .project
                    .clone()
                    .and_then(|p| p.read(&mut self.cad.session, |p, _| ecad_electrical::devices::tags::tag_words(p.ledger.document(), c)).ok());
                self.show_checks_of(vec![ecad_electrical::checks::About::Device(c).into()], tag.unwrap_or_default());
            }
            _ => {}
        }
    }

    /// The foot of `tab`: whether the input legend shows, what grey text means, and the counts.
    fn project_foot(&self, tab: ListsView) -> (bool, &'static str, Vec<(String, prim::Tone)>) {
        use prim::Tone;
        let r = self.dialogs.reports.as_ref();
        match tab {
            ListsView::Devices => {
                let d = &self.panel.devices;
                let n = d.list.entries.len();
                // How many have no part is the No part chip's count: not said twice. While a filter is on,
                // how many of them it shows.
                let all = tr!("workspace.frame.n_device", n = n as u64);
                let view = &d.table.view;
                let filtered = !view.query().trim().is_empty() || view.any_chip();
                let words = if filtered && view.row_count() == n && view.item_count() < n {
                    tr!("workspace.frame.shown_of_all", shown = view.item_count().to_string(), all = all)
                } else {
                    all
                };
                let v = vec![(words, Tone::Neutral)];
                (true, tr!("workspace.frame.comes_from_the_part_set_the"), v)
            }
            ListsView::TerminalBlocks => {
                let n = r.map_or(0, |r| r.tab_counts[0]);
                let strips = r.map_or(0, |r| r.strips.len());
                (
                    true,
                    crate::text::label(LEGEND_READ),
                    vec![(
                        tr!(
                            "workspace.frame.blocks_on_strips",
                            blocks = tr!("workspace.frame.n_terminal", n = n as u64),
                            strips = tr!("workspace.frame.n_strip", n = strips as u64)
                        ),
                        Tone::Neutral,
                    )],
                )
            }
            ListsView::Plc => {
                let words = r.map(|r| r.io.totals.clone()).unwrap_or_default();
                (true, tr!("devices.detail.read_from_the_drawing"), vec![(words, Tone::Neutral)])
            }
            v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => {
                let words = r.and_then(|r| r.plain(v)).map(|l| {
                    let (n, shown) = (l.rows().len(), l.table().view.item_count());
                    let all = (l.words().count)(n as u64);
                    if shown < n { tr!("workspace.frame.shown_of_all", shown = shown.to_string(), all = all) } else { all }
                });
                (false, crate::text::label(LEGEND_READ), words.map(|w| (w, Tone::Neutral)).into_iter().collect())
            }
            ListsView::Wires => {
                let (n, prov) = r.map_or((0, 0), |r| r.wires.counts());
                let all = tr!("shell.wheel.n_wire", n = n as u64);
                // While a search is on, how many of them it shows.
                let words = match r.map(|r| &r.wires.table.view) {
                    Some(view) if !view.query().is_empty() && view.row_count() == n && view.item_count() < n => {
                        tr!("workspace.frame.shown_of_all", shown = view.item_count().to_string(), all = all)
                    }
                    _ => all,
                };
                let mut v = vec![(words, Tone::Neutral)];
                if prov > 0 {
                    v.push((tr!("workspace.frame.n_provisional_number", n = prov as u64), Tone::Provisional));
                }
                v.extend(r.and_then(|r| crate::checks::column::Checked::checks(&r.wires.source).count_words()));
                v.extend(r.into_iter().flat_map(|r| r.wires.said_of_picked()).map(|w| (w, Tone::Neutral)));
                (false, crate::text::label(LEGEND_READ), v)
            }
            ListsView::Cables => {
                let (n, no_length) = r.map_or((0, 0), |r| r.cables.counts());
                let mut v = vec![(tr!("workspace.frame.n_cable", n = n as u64), Tone::Neutral)];
                // `4 cables · 1 not drawn`.
                let undrawn = r.map_or(0, |r| r.cables.undrawn.len());
                if undrawn > 0 {
                    v.push((tr!("workspace.frame.undrawn_not_drawn", undrawn = undrawn.to_string()), Tone::Neutral));
                }
                v.extend(r.and_then(|r| crate::checks::column::Checked::checks(&r.cables.source).count_words()));
                if no_length > 0 {
                    v.push((tr!("workspace.frame.no_length_without_a_length", no_length = no_length.to_string()), Tone::Warning));
                }
                (false, crate::text::label(LEGEND_READ), v)
            }
            ListsView::Power => (false, tr!("workspace.frame.worked_out_from_the_drawing_and"), r.map(|r| r.power.counts()).unwrap_or_default()),
            ListsView::Reports | ListsView::PurchaseList | ListsView::Checks => (false, tr!("devices.detail.read_from_the_drawing"), Vec::new()),
        }
    }
}

/// The tick over a strip's terminals that shows what stands between them (its author id).
pub const ACCESSORIES: &str = "ecad.terminals.accessories";

/// What the head asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeadAction {
    Export(TableExport),
    /// Open or close the selected cable's details.
    Details,
}

/// The tabs' labels, for tests.
pub fn tab_labels() -> Vec<&'static str> {
    TABS.iter().map(|v| v.label()).collect()
}
