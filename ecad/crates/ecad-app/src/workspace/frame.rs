//! The Project workspace (was Lists): the tabs in the tool strip's order (Devices,
//! Terminals, PLC | Wires, Cables, Power | Reports), each a full-width table under one head (the tabs
//! with their counts at the left; filter, Import, Export and "Open beside the page" at the right)
//! and over one foot (what the colours mean, and the tab's counts). The right panel shows only the
//! selected item ([`crate::workspace::detail`]).
//!
//! UI only: every view is an existing one (the tables, the PLC list, the reports). What is not built yet is a
//! placeholder that says so: Import (no importer), the cable
//! drawing, ferrules, lengths and glands (the cable manager), and the report generator's settings.
//!
//! **Update map.** Each tab's view keeps its own (named in its module); the head's counts are
//! taken with Reports' tab counts, only when the report models' revision changed. The workspace
//! itself reads nothing from the project.

use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{line, radius, space, ui_type};
use eframe::egui::{self, Rect, Role, Sense, Stroke, StrokeKind, WidgetInfo, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{ListsView, in_rect};

/// The tag with a zone's name.
const ZONE_TAG: egui::Vec2 = egui::vec2(44.0, 20.0);

/// The head's height (the tab strip and the actions), px.
pub const HEAD: f32 = 48.0;
/// The foot's height, px.
pub(crate) const FOOT: f32 = 32.0;
/// A tab's height in the strip, px.
pub(crate) const TAB_H: f32 = 30.0;

/// The tabs, in the tool strip's order; a divider after PLC and after Power.
pub const TABS: [ListsView; 7] =
    [ListsView::Devices, ListsView::TerminalBlocks, ListsView::Plc, ListsView::Wires, ListsView::Cables, ListsView::Power, ListsView::Reports];

/// The head's buttons.
pub const IMPORT: &str = "Import";
pub(crate) const IMPORT_LIST: &str = "Import a list";
pub(crate) const IMPORT_IO: &str = "Import an I/O list";
pub const EXPORT: &str = "Export";
/// Add to project: a generated page of the open area's kind (never added by itself).
pub const ADD_TO_PROJECT: &str = "Add to project";
pub const OPEN_BESIDE: &str = "Open beside the page";
/// Project ▸ Cables opens as a list; Details opens the selected cable below it.
pub const DETAILS: &str = "Details";
pub const CLOSE_BESIDE: &str = "Close the page beside";
pub(crate) const RENUMBER: &str = "Renumber\u{2026}";
pub(crate) const REGENERATE: &str = "Regenerate all";
pub(crate) const NEW_REPORT: &str = "+ New report";
/// Why Import is greyed (no importer is built yet).
pub(crate) const IMPORT_COMES: &str = "Importing a list comes later.";
/// The footer's sentence.
pub(crate) fn overview_words(page: &str) -> String {
    tr!("workspace.frame.this_overview_is_also_page_page", page = page.to_string())
}
/// Why the report generator's buttons are greyed (it is not built yet).
pub(crate) const REPORTS_COME: &str = "The report generator comes later.";

/// The foot's legend words.
pub(crate) const LEGEND_INPUT: &str = "you set it here";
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

/// Where the Reports tab hosts today's Reports window: its preview, under the list of reports.
pub(crate) fn reports_preview(main: Rect, rows: HeadRows) -> Rect {
    let (_, body, _) = layout(main, rows);
    let top = (body.top() + crate::reports::list::LIST_H).min(body.bottom());
    Rect::from_min_max(pos2(body.left(), top), body.max)
}

/// The tab strip: each tab's name and count, the selected one raised; returns the tab clicked and
/// the strip's natural width (at its full padding). In less room than that, each tab's padding
/// shrinks, down to [`space::XS`], so the tabs stay inside the head.
fn tab_strip(ui: &mut egui::Ui, shown: ListsView, counts: &[(ListsView, Option<usize>)]) -> (Option<ListsView>, f32) {
    let s = ecad_widgets::SHELL;
    let mut clicked = None;
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
    // Lay the tabs out first, to draw the frame round them.
    let mut items = Vec::new();
    for v in TABS {
        let n = counts.iter().find(|(x, _)| *x == v).and_then(|(_, n)| *n);
        let text = match n {
            Some(n) => format!("{} {n}", v.label()),
            None => v.label().to_string(),
        };
        let g = ui.painter().layout_no_wrap(text, font.clone(), ecad_widgets::color(s.text));
        items.push((v, g));
    }
    let gap = space::XS;
    let dividers = 2.0 * (space::M + line::HAIRLINE_PX);
    let text: f32 = items.iter().map(|(_, g)| g.size().x).sum();
    let fixed = text + gap * (TABS.len() as f32 - 1.0) + dividers + 2.0 * space::XS;
    let tabs = TABS.len() as f32;
    let natural = fixed + 2.0 * space::L * tabs;
    let pad = ((ui.available_width() - fixed) / (2.0 * tabs)).clamp(space::XS, space::L);
    let w = fixed + 2.0 * pad * tabs;
    let (frame, _) = ui.allocate_exact_size(vec2(w, TAB_H + 2.0 * space::XS), Sense::hover());
    let p = ui.painter().clone();
    p.rect_stroke(
        frame,
        ecad_widgets::style::corner(radius::BUTTON),
        Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        StrokeKind::Inside,
    );
    let mut x = frame.left() + space::XS;
    for (v, g) in items {
        let r = Rect::from_min_size(pos2(x, frame.top() + space::XS), vec2(g.size().x + 2.0 * pad, TAB_H));
        let resp = ui.interact(r, egui::Id::unique(("ecad.project.tab", v.label())), Sense::click());
        let on = v == shown;
        resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, v.label()));
        let ground = if on {
            Some(s.raised)
        } else if resp.hovered() {
            Some(s.hover)
        } else {
            None
        };
        if let Some(c) = ground {
            p.rect_filled(r, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(c));
        }
        let ink = if on { s.text } else { s.text_2 };
        p.galley(pos2(r.left() + pad, r.center().y - g.size().y / 2.0), g, ecad_widgets::color(ink));
        if resp.clicked() {
            clicked = Some(v);
        }
        x = r.right() + gap;
        if matches!(v, ListsView::Plc | ListsView::Power) {
            let dx = x + space::M / 2.0 - gap / 2.0;
            p.vline(dx, frame.y_range().shrink(space::M), Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)));
            x += space::M + line::HAIRLINE_PX;
        }
    }
    (clicked, natural)
}

/// A greyed placeholder button: what it will do, and why it does nothing yet.
fn placeholder(ui: &mut egui::Ui, label: &str, why: &str) {
    ui.add(prim::Button::new(label).small().disabled(why));
}

/// A quiet button.
fn button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(prim::Button::new(label).small()).clicked()
}

/// The foot: the legend at the left (an input box is set here; grey text is read), the tab's
/// counts at the right, a warning in its tone.
fn foot(ui: &mut egui::Ui, legend: bool, read: &str, counts: &[(String, prim::Tone)]) {
    let s = ecad_widgets::SHELL;
    ui.horizontal_centered(|ui| {
        ui.add_space(space::L);
        if legend {
            let (r, _) = ui.allocate_exact_size(ZONE_TAG, Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(s.raised));
            p.rect_stroke(
                r,
                ecad_widgets::style::corner(radius::CHIP),
                Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
                StrokeKind::Inside,
            );
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                tr!("workspace.frame.input_badge"),
                ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL),
                ecad_widgets::color(s.text),
            );
            ui.label(egui::RichText::new(crate::text::label(LEGEND_INPUT)).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2)));
            ui.add_space(space::L);
        }
        ui.label(egui::RichText::new(tr!("workspace.frame.grey_text")).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_3)));
        ui.label(egui::RichText::new(read).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(space::L);
            for (i, (text, tone)) in counts.iter().enumerate().rev() {
                let ink = if *tone == prim::Tone::Neutral { s.text_2 } else { tone.text() };
                let sep = if i == 0 { "" } else { " \u{b7} " };
                ui.label(egui::RichText::new(format!("{sep}{text}")).size(ui_type::SMALL.size).color(ecad_widgets::color(ink)));
            }
        });
    });
}

impl App {
    /// Whether the project can be written now (fixes and edits are offered).
    pub(crate) fn project_writable(&mut self) -> bool {
        let h = self.header();
        h.name.is_some() && !h.read_only && self.panel.revision.is_none()
    }

    /// Show `v` in the Project workspace, keeping the view it reads in step.
    pub fn show_project_tab(&mut self, v: ListsView) {
        self.shell.lists = v;
    }

    /// The tabs' counts for the strip (`None`: not known yet).
    fn project_counts(&self) -> Vec<(ListsView, Option<usize>)> {
        let devices = Some(self.panel.devices.list.entries.len());
        let t = self.dialogs.reports.as_ref().map(|r| r.tab_counts);
        vec![
            (ListsView::Devices, devices),
            (ListsView::TerminalBlocks, t.map(|c| c[0])),
            (ListsView::Plc, t.map(|c| c[1])),
            (ListsView::Wires, t.map(|c| c[2])),
            (ListsView::Cables, t.map(|c| c[3])),
            (ListsView::Power, self.dialogs.reports.as_ref().filter(|r| r.power_shown).map(|r| r.power.current.lines.len())),
            (ListsView::Reports, Some(crate::reports::list::REPORTS.len())),
        ]
    }

    /// The Project workspace in `main`.
    pub(crate) fn project_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        let (head, body, foot_r) = layout(main, self.shell.head_rows);
        ui.painter().rect_filled(main, 0.0, ecad_widgets::color(s.bg));
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        ui.painter().hline(foot_r.x_range(), foot_r.top() + 0.5, Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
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
            if tab == ListsView::TerminalBlocks && (r.tab != crate::reports::panel::Tab::TerminalBlocks || r.strip.is_some()) {
                r.tab = crate::reports::panel::Tab::TerminalBlocks;
                r.strip = None;
                r.invalidate();
            }
        }
        let counts = self.project_counts();
        let companion = self.shell.state.companion.is_some();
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
        let (picked, tabs_w, tabs_end) = in_rect(ui, row_at(0.0), "ecad.project.head", |ui| {
            ui.horizontal_centered(|ui| {
                let (clicked, natural) = tab_strip(ui, tab, &counts);
                (clicked, natural, ui.min_rect().right())
            })
            .inner
        });
        let power = tab == ListsView::Power && self.dialogs.reports.is_some();
        let switch_row = match rows {
            HeadRows::One | HeadRows::ActionsBelow => row_at(0.0).with_min_x((tabs_end + space::L).min(inner.right())),
            HeadRows::SwitchBelow | HeadRows::Three => row_at(1.0),
        };
        let (switch_w, switch_end) = if power {
            in_rect(ui, switch_row, "ecad.project.head.switch", |ui| {
                ui.horizontal_centered(|ui| {
                    let start = ui.cursor().left();
                    if let Some(r) = self.dialogs.reports.as_mut() {
                        r.power.switch(ui);
                    }
                    (ui.min_rect().right() - start, ui.min_rect().right())
                })
                .inner
            })
        } else {
            (0.0, switch_row.left() - space::L)
        };
        let acts_rect = match rows {
            HeadRows::One => row_at(0.0).with_min_x((if power { switch_end } else { tabs_end } + space::L).min(inner.right())),
            HeadRows::ActionsBelow => row_at(1.0),
            HeadRows::SwitchBelow => row_at(1.0).with_min_x((if power { switch_end + space::L } else { inner.left() }).min(inner.right())),
            HeadRows::Three => row_at(2.0),
        };
        let (head_acts, acts_w) = in_rect(ui, acts_rect, "ecad.project.head.actions", |ui| {
            let r = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_height(acts_rect.height());
                self.head_actions(ui, tab, companion)
            });
            (r.inner, r.response.rect.width())
        });
        self.shell.head_rows = HeadRows::plan(inner.width(), tabs_w, switch_w, acts_w);
        if let Some(v) = picked {
            self.show_project_tab(v);
        }
        for a in head_acts {
            self.head_action(ui.ctx(), a);
        }
        if !open {
            return;
        }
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
                let acts = in_rect(ui, body_in, "ecad.project.checks", |ui| self.panel.checks.show(ui, writable));
                for a in acts {
                    self.panel_action(a);
                }
            }
            ListsView::TerminalBlocks => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                r.connection_points.table.toolbar = false;
                let acts = in_rect(ui, body_in, "ecad.project.terminal_blocks", |ui| r.connection_points.show(ui, writable));
                self.list_actions(acts);
            }
            ListsView::Plc => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                r.io.table.toolbar = false;
                let acts =
                    in_rect(ui, body_in, "ecad.project.plc", |ui| r.io.show(ui).into_iter().filter_map(|a| r.io.handle(a)).collect::<Vec<_>>());
                self.list_actions(acts);
            }
            ListsView::Wires => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                let go = in_rect(ui, body_in, "ecad.project.wires", |ui| r.wires.show(ui));
                if let Some((pg, at)) = go {
                    self.goto_place(pg, at);
                }
            }
            ListsView::Cables => {
                let go = in_rect(ui, body_in, "ecad.project.cables", |ui| crate::cables::list::show_tab(self, ui));
                if let Some((pg, at)) = go {
                    self.goto_place(pg, at);
                }
            }
            ListsView::Power => {
                let Some(r) = self.dialogs.reports.as_mut() else { return };
                in_rect(ui, body_in, "ecad.project.power", |ui| r.power.show(ui));
            }
            ListsView::Reports => {
                in_rect(ui, body_in, "ecad.project.reports", |ui| crate::reports::list::show(self, ui));
            }
        }
        // Selecting a row opens the right panel on it.
        if self.project_selection_changed() {
            self.shell.state.right_collapsed = false;
            if self.shell.state.right_tab == crate::shell::RightTab::Layout {
                self.shell.state.right_tab = crate::shell::RightTab::Device;
            }
        }
        let (legend, read, counts) = self.project_foot(tab);
        in_rect(ui, foot_r, "ecad.project.foot", |ui| foot(ui, legend, read, &counts));
    }

    /// Whether the selected row changed since the last frame (the right panel then opens on it).
    fn project_selection_changed(&mut self) -> bool {
        let now = crate::workspace::detail::selected_key(self);
        let changed = now.is_some() && now != self.shell.project_selected;
        self.shell.project_selected = now;
        changed
    }

    /// The head's actions at the right (laid out right to left).
    fn head_actions(&mut self, ui: &mut egui::Ui, tab: ListsView, companion: bool) -> Vec<HeadAction> {
        let mut out = Vec::new();
        if tab == ListsView::Reports {
            placeholder(ui, crate::text::label(NEW_REPORT), crate::text::label(REPORTS_COME));
            placeholder(ui, crate::text::label(REGENERATE), crate::text::label(REPORTS_COME));
            return out;
        }
        if tab == ListsView::Cables && button(ui, crate::text::label(DETAILS)) {
            out.push(HeadAction::Details);
        }
        if tab != ListsView::Wires {
            let beside = if companion { crate::text::label(CLOSE_BESIDE) } else { crate::text::label(OPEN_BESIDE) };
            if button(ui, beside) {
                out.push(HeadAction::Beside);
            }
        }
        if button(ui, crate::text::label(EXPORT)) {
            out.push(HeadAction::Export);
        }
        if tab != ListsView::Checks && button(ui, crate::text::label(ADD_TO_PROJECT)) {
            out.push(HeadAction::AddPage);
        }
        match tab {
            ListsView::Wires => placeholder(ui, crate::text::label(RENUMBER), tr!("workspace.frame.renumbering_wires_comes_later_renumber_on")),
            ListsView::Devices => placeholder(ui, crate::text::label(IMPORT_LIST), crate::text::label(IMPORT_COMES)),
            ListsView::Plc => {
                let writable = self.project_writable();
                let b = ui
                    .add_enabled_ui(writable, |ui| ecad_widgets::prim::button(ui, crate::text::label(IMPORT_IO), ecad_widgets::prim::Kind::Secondary))
                    .inner;
                if b.on_disabled_hover_text(crate::text::label(crate::plc::list::WRITES_OFF)).clicked() {
                    out.push(HeadAction::ImportTags);
                }
            }
            _ => placeholder(ui, crate::text::label(IMPORT), crate::text::label(IMPORT_COMES)),
        }
        ui.add_space(space::S);
        // The filter, bound to the tab's table.
        let (placeholder_text, w) = match tab {
            ListsView::Devices => (tr!("workspace.frame.filter_devices"), 200.0),
            ListsView::TerminalBlocks => (tr!("workspace.frame.filter_terminals"), 220.0),
            ListsView::Plc => (tr!("workspace.frame.filter_channels"), 200.0),
            ListsView::Wires => (tr!("workspace.frame.filter_wires"), 200.0),
            ListsView::Cables => (tr!("workspace.frame.filter_cables"), 220.0),
            ListsView::Power => (tr!("workspace.frame.filter_sources"), 200.0),
            _ => (tr!("workspace.frame.filter"), 200.0),
        };
        match tab {
            ListsView::Devices => {
                let d = &mut self.panel.devices;
                prim::Field::new(&mut d.filter, prim::FieldKind::Search, crate::text::label(crate::devices::panel::FILTER))
                    .placeholder(placeholder_text)
                    .width(w)
                    .show(ui);
                // The chips and the grouping (the table has no room for them, so
                // they sit beside the filter).
                d.table.group_menu(ui, &d.source);
                d.table.chip_row(ui, &d.source);
            }
            ListsView::Checks => {}
            _ => {
                let writable = self.project_writable();
                if let Some(r) = self.dialogs.reports.as_mut() {
                    match tab {
                        ListsView::TerminalBlocks => {
                            r.connection_points.table.filter_field(ui, placeholder_text, w);
                        }
                        ListsView::Plc => {
                            r.io.table.filter_field(ui, placeholder_text, w);
                        }
                        ListsView::Wires => {
                            r.wires.table.filter_field(ui, placeholder_text, w);
                            ui.add_space(space::S);
                            let mut g = r.wires.group;
                            prim::segmented(ui, &mut g, &crate::wires::list::GROUPS);
                            if g != r.wires.group {
                                r.wires.set_group(g);
                            }
                        }
                        ListsView::Power => {
                            let p = &mut r.power;
                            if p.mode == 0 {
                                p.table.filter_field(ui, placeholder_text, w);
                            } else {
                                p.heat_table.filter_field(ui, tr!("workspace.frame.filter_devices"), w);
                            }
                            ui.add_space(space::M);
                            p.head(ui);
                        }
                        ListsView::Cables => {
                            r.cables.table.filter_field(ui, placeholder_text, w);
                            // + Cable, left of the filter, with its menu.
                            ui.add_space(space::S);
                            out.extend(add_cable(ui, &r.cables.undrawn, writable));
                        }
                        _ => {}
                    }
                }
            }
        }
        out
    }

    fn head_action(&mut self, ctx: &egui::Context, a: HeadAction) {
        match a {
            HeadAction::AddPage => self.open_add_page(self.shell.lists),
            HeadAction::Details => {
                if let Some(r) = &mut self.dialogs.reports {
                    r.cables.details = !r.cables.details;
                }
            }
            HeadAction::NewCable => self.new_cable(),
            HeadAction::Assign(k) => self.assign_in_drawing(k),
            HeadAction::Beside => {
                self.shell.state.companion = match self.shell.state.companion {
                    Some(_) => None,
                    None => Some(crate::shell::state::Companion::default()),
                };
            }
            HeadAction::ImportTags => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    let _ = r.io.handle(crate::workspace::ListAction::ImportTags);
                }
            }
            HeadAction::Export => {
                if let Some((csv, n)) = self.project_csv() {
                    ctx.copy_text(csv);
                    self.cad.session.echo(tr!("workspace.frame.copied_n_row_as_csv", n = n as u64));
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
            ListsView::Checks => return None,
            ListsView::TerminalBlocks => r.map(|r| r.connection_points.table.csv(&r.connection_points.source))?,
            ListsView::Plc => r.map(|r| r.io.table.csv(&r.io.source))?,
            ListsView::Wires => r.map(|r| r.wires.table.csv(&r.wires.source))?,
            ListsView::Cables => r.map(|r| r.cables.table.csv(&r.cables.source))?,
            ListsView::Power => r.map(|r| r.power.csv())?,
            ListsView::Reports => return None,
        };
        let k = n(&csv);
        Some((csv, k))
    }

    /// What a list view asks for (Terminals and PLC).
    fn list_actions(&mut self, acts: Vec<crate::workspace::ListAction>) {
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
                other => self.plc_action(other),
            }
        }
    }

    /// What Project ▸ PLC asks the app for.
    pub fn plc_action(&mut self, a: crate::workspace::ListAction) {
        use crate::workspace::ListAction;
        match a {
            ListAction::Say(t) => self.cad.session.echo(t),
            ListAction::GoToCard(page, card) => {
                // The card's first drawing on that page, else the page.
                let at = match (self.project.clone(), card) {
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
                // The Check list has no Project tab; the card's checks show in the right
                // panel's Checks, filtered to it.
                let tag = self
                    .project
                    .clone()
                    .and_then(|p| p.read(&mut self.cad.session, |p, _| ecad_electrical::devices::tags::tag_words(p.ledger.document(), c)).ok());
                if let Some(t) = tag {
                    self.panel.checks.table.query = t;
                }
                self.open_inspector(crate::shell::RightTab::Checks);
            }
            ListAction::AddRack => {
                if self.cad.session.running.is_some() {
                    self.cad.session.cancel();
                }
                match self.cad.session.start("place") {
                    Ok(()) => self.cad.session.echo(tr!("workspace.frame.search_rack_and_pick_a_cpu").to_string()),
                    Err(e) => self.cad.session.echo(e.to_string()),
                }
                self.command.focus_drawing = true;
                self.after_logic();
            }
            ListAction::PlaceCard(slot) => {
                if self.cad.session.running.is_some() {
                    self.cad.session.cancel();
                }
                match self.cad.session.start("place") {
                    Ok(()) => self.cad.session.echo(tr!("workspace.frame.search_card_and_pick_a_card", slot = slot.to_string())),
                    Err(e) => self.cad.session.echo(e.to_string()),
                }
                self.command.focus_drawing = true;
                self.after_logic();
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
                let no_part = d.list.entries.iter().filter(|e| e.properties.get(3).is_none_or(|p| p.as_deref().is_none_or(str::is_empty))).count();
                let mut v = vec![(tr!("workspace.frame.n_device", n = n as u64), Tone::Neutral)];
                if no_part > 0 {
                    v.push((tr!("workspace.frame.no_part_without_a_part", no_part = no_part.to_string()), Tone::Warning));
                }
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
                // The overview page's sentence, when the book has it.
                let words = r.and_then(|r| r.io.book_page.as_ref()).map(|(_, n)| overview_words(n));
                let words = words.unwrap_or_else(|| r.map(|r| r.io.totals.clone()).unwrap_or_default());
                (true, tr!("devices.detail.read_from_the_drawing"), vec![(words, Tone::Neutral)])
            }
            ListsView::Wires => {
                let (n, prov, flagged) = r.map_or((0, 0, 0), |r| r.wires.counts());
                let mut v = vec![(tr!("shell.wheel.n_wire", n = n as u64), Tone::Neutral)];
                if prov > 0 {
                    v.push((tr!("workspace.frame.n_provisional_number", n = prov as u64), Tone::Provisional));
                }
                if flagged > 0 {
                    v.push((tr!("workspace.frame.flagged_with_a_check", flagged = flagged.to_string()), Tone::Warning));
                }
                (false, crate::text::label(LEGEND_READ), v)
            }
            ListsView::Cables => {
                let (n, flagged, no_length) = r.map_or((0, 0, 0), |r| r.cables.counts());
                let mut v = vec![(tr!("workspace.frame.n_cable", n = n as u64), Tone::Neutral)];
                // `4 cables · 1 not drawn`.
                let undrawn = r.map_or(0, |r| r.cables.undrawn.len());
                if undrawn > 0 {
                    v.push((tr!("workspace.frame.undrawn_not_drawn", undrawn = undrawn.to_string()), Tone::Neutral));
                }
                if flagged > 0 {
                    v.push((tr!("workspace.frame.flagged_with_a_check", flagged = flagged.to_string()), Tone::Error));
                }
                if no_length > 0 {
                    v.push((tr!("workspace.frame.no_length_without_a_length", no_length = no_length.to_string()), Tone::Warning));
                }
                (false, crate::text::label(LEGEND_READ), v)
            }
            ListsView::Power => (false, tr!("workspace.frame.worked_out_from_the_drawing_and"), r.map(|r| r.power.counts()).unwrap_or_default()),
            ListsView::Reports | ListsView::Checks => (false, tr!("devices.detail.read_from_the_drawing"), Vec::new()),
        }
    }
}

/// What the head asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeadAction {
    /// Add to project: a generated page of this area's kind.
    AddPage,
    Beside,
    Export,
    ImportTags,
    /// Open or close the selected cable's details.
    Details,
    /// + Cable (New cable), or Assign in the drawing for a cable not drawn.
    NewCable,
    Assign(ecad_model::CableId),
}

/// The accessible names of + Cable's chevron and menu.
pub const ADD_NAME: &str = "ecad.lists.cables.add";
pub const ADD_MENU: &str = "ecad.lists.cables.add.menu";

/// **+ Cable** (primary, small) and its chevron, whose menu has
/// **New cable**, then `Assign in the drawing` and the cables not drawn. Laid out right to left,
/// so the chevron comes first.
fn add_cable(ui: &mut egui::Ui, undrawn: &[(ecad_model::CableId, String)], writable: bool) -> Vec<HeadAction> {
    use crate::cables::list::{ADD, ASSIGN_HEADER, NEW_CABLE};
    let mut out = Vec::new();
    let why = tr!("cables.editor.this_project_cannot_be_changed_here");
    let b =
        |label| if writable { prim::Button::new(label).small().kind(prim::Kind::Primary) } else { prim::Button::new(label).small().disabled(why) };
    let chevron = ui.add(b("\u{25be}"));
    chevron.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable, ADD_MENU));
    egui::Popup::menu(&chevron).show(|ui| {
        if ui.selectable_label(false, crate::text::label(NEW_CABLE)).clicked() {
            out.push(HeadAction::NewCable);
        }
        if !undrawn.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(crate::text::label(ASSIGN_HEADER)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
            for (k, line) in undrawn {
                if ui.selectable_label(false, line).clicked() {
                    out.push(HeadAction::Assign(*k));
                }
            }
        }
    });
    let add = ui.add(b(crate::text::label(ADD)));
    add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable, ADD_NAME));
    if add.clicked() {
        out.push(HeadAction::NewCable);
    }
    out
}

/// The tabs' labels, for tests.
pub fn tab_labels() -> Vec<&'static str> {
    TABS.iter().map(|v| v.label()).collect()
}
