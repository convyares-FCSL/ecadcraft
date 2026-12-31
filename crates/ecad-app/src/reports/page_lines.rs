//! The lines of the report page shown: the one pointed at is lit, a click picks it, and **Row of this line** (the ribbon, the
//! wheel, a double-click) opens the list the page is made from at that very row.
//!
//! A line that several rows were joined into opens the first of them, and says how many they are when it is pointed at.
//!
//! A line knows its row from what the page was made of ([`LineOf`]), never from what it says. A heading, a total and a page that
//! is made from no list (a cover) have no lines here.
//!
//! **Update map.** The lines are read again when another page or sheet is shown, the project changed or the reports were worked
//! out again; what is picked is then forgotten. A frame with none of these reads only which it is.

use std::sync::Arc;

use ecad_canvas::view::canvas::Xf;
use ecad_electrical::pages::generated::{self, LineOf};
use ecad_electrical::reports::kept::{Listed, RowsOf};
use ecad_engine::pages::generated::Line;
use ecad_model::objects::report::PartColumn;
use ecad_model::{GenKind, PageId, Pt};
use ecad_text_macros::tr;
use ecad_widgets::tokens::line;
use eframe::egui::{self, Rect, Stroke, StrokeKind};

use crate::shell::app::App;
use crate::shell::{LeftTab, ListsView, Tab};
use crate::terminal_strips::plan::PlanAt;

/// The id of what the line pointed at says of the rows joined into it.
const STANDS_FOR: &str = "ecad.page.line.stands_for";

/// How much of the selection colour lies over the line pointed at, and over the one picked.
const OVER_SHARE: f32 = 0.12;
const PICKED_SHARE: f32 = 0.22;

/// What the lines were read for: the project, its change count, the page, its sheet and the build of the reports.
type Key = (u64, u64, PageId, usize, Option<u64>);

/// The lines of the report page shown, the one pointed at and the one picked.
#[derive(Debug, Default)]
pub struct PageLines {
    key: Option<Key>,
    lines: Vec<Line>,
    /// The report the page shows, while its alike rows are joined.
    joined: Option<Arc<Listed>>,
    over: Option<usize>,
    picked: Option<usize>,
}

impl PageLines {
    /// The lines that have a row.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The line picked.
    pub fn picked(&self) -> Option<&Line> {
        self.lines.get(self.picked?)
    }

    /// The line pointed at.
    pub fn over(&self) -> Option<&Line> {
        self.lines.get(self.over?)
    }

    /// How many rows were joined into the line pointed at; `None` for a row on its own.
    pub fn stands_for(&self) -> Option<usize> {
        let LineOf::Row(line) = self.over()?.of else { return None };
        Some(self.joined.as_ref()?.rows_of(line).len()).filter(|n| *n > 1)
    }

    fn at(&self, at: Pt) -> Option<usize> {
        self.lines.iter().position(|l| l.holds(at))
    }

    /// Light the line pointed at and the one picked.
    pub(crate) fn paint(&self, p: &egui::Painter, xf: &Xf, sheet: &ecad_model::palette::Sheet) {
        let ink = ecad_widgets::color(sheet.selection);
        let on = |l: &Line| {
            let at = |p: Pt| xf.to_screen(ecad_canvas::geom::Vec2::new(p.x, p.y));
            Rect::from_two_pos(at(l.lo), at(l.hi))
        };
        if let Some(l) = self.over().filter(|_| self.over != self.picked) {
            p.rect_filled(on(l), 0.0, ink.gamma_multiply(OVER_SHARE));
        }
        if let Some(l) = self.picked() {
            p.rect_filled(on(l), 0.0, ink.gamma_multiply(PICKED_SHARE));
            p.rect_stroke(on(l), 0.0, Stroke::new(line::SCREEN_FLOOR_PX, ink), StrokeKind::Inside);
        }
    }
}

impl App {
    /// Bring the lines up to date with the page shown.
    fn sync_page_lines(&mut self) {
        let (serial, count) = (self.seen.project_serial, self.change_count());
        let have = self.page_lines.key;
        let read = self.panel.active.zip(self.project.clone()).and_then(|(page, p)| {
            let read = p.read(&mut self.cad.session, |p, _| {
                generated::kind_of(p.ledger.document(), page)?;
                let key: Key = (serial, count, page, p.shown_sheet(page).0, p.pages_drawn_from());
                Some((key, (have != Some(key)).then(|| (p.page_lines(page), p.page_report(page).filter(|l| l.joined.is_some())))))
            });
            read.ok().flatten()
        });
        match read {
            None if have.is_some() => self.page_lines = PageLines::default(),
            Some((key, Some((lines, joined)))) => self.page_lines = PageLines { key: Some(key), lines, joined, ..PageLines::default() },
            _ => {}
        }
    }

    /// The line at screen point `at` of the page shown.
    fn line_at(&self, at: egui::Pos2) -> Option<usize> {
        let world = self.cad.canvas.xf?.to_world(at);
        self.page_lines.at(Pt::new(world.x, world.y))
    }

    /// Read the pointer over the page shown, before the page takes a click: the line under it is lit, a click picks it or, off
    /// every line, leaves none picked, and so does Esc. Whether it was double-clicked.
    pub(crate) fn lines_pointed_at(&mut self, ctx: &egui::Context) -> bool {
        if self.shell.page_rect.is_none() {
            self.page_lines.over = None;
            return false;
        }
        self.sync_page_lines();
        if self.page_lines.lines.is_empty() {
            return false;
        }
        let (at, clicked, twice) = ctx.input(|i| {
            let p = &i.pointer;
            (p.interact_pos(), p.primary_clicked(), p.button_double_clicked(egui::PointerButton::Primary))
        });
        let at = at.filter(|at| self.cad.session.running.is_none() && self.over_shown_page(ctx, *at));
        self.page_lines.over = at.and_then(|at| self.line_at(at));
        if let Some(n) = self.page_lines.stands_for() {
            let id = egui::Id::unique(STANDS_FOR);
            egui::Tooltip::always_open(ctx.clone(), egui::LayerId::background(), id, egui::PopupAnchor::Pointer)
                .show(|ui| ui.label(tr!("reports.page_lines.stands_for", n = n)));
        }
        if clicked && at.is_some() {
            self.page_lines.picked = self.page_lines.over;
        } else if crate::shell::keys::escape_pressed(ctx) {
            self.page_lines.picked = None;
        }
        twice && at.is_some() && self.page_lines.picked.is_some()
    }

    /// Pick the line at screen point `at`, if there is one there.
    pub(crate) fn pick_line(&mut self, at: egui::Pos2) {
        self.page_lines.picked = self.line_at(at);
    }

    /// Open the list the report page shown is made from at the row of the line picked.
    pub(crate) fn show_picked_row(&mut self) {
        let Some(of) = self.page_lines.picked().map(|l| l.of) else { return };
        match of {
            LineOf::Row(i) => self.show_report_row(i),
            LineOf::Terminal { strip, row } => self.show_plan_row(strip, PlanAt::Terminal(row)),
            LineOf::Accessory { strip, nth } => self.show_plan_row(strip, PlanAt::Accessory(nth)),
            LineOf::Channel { slot, index } => {
                self.open_reports();
                self.show_list(ListsView::Plc);
                if let Some(r) = &mut self.dialogs.reports {
                    r.io.show_channel(slot, index);
                }
            }
            LineOf::Slot(slot) => {
                self.open_reports();
                self.show_list(ListsView::Plc);
                if let Some(r) = &mut self.dialogs.reports {
                    r.io.show_slot_of_any(slot);
                }
            }
            LineOf::OnNetwork(device) => {
                self.open_reports();
                self.show_list(ListsView::Plc);
                self.shell.state.set_tab(Tab::Network);
                if let Some(r) = &mut self.dialogs.reports {
                    r.io.show_on_network(device);
                }
            }
            LineOf::Page(page) => {
                self.set_left_tab(LeftTab::Pages);
                self.panel.pick(page);
            }
            LineOf::Revision(n) => {
                self.show_list_of(GenKind::Revisions, None);
                self.show_issued(n);
            }
        }
    }

    /// Terminals \u{25b8} Strips with row `at` of `strip` picked.
    fn show_plan_row(&mut self, strip: ecad_model::DeviceId, at: PlanAt) {
        self.show_plan(Some(strip));
        if let Some(r) = &mut self.dialogs.reports {
            r.hide_accessories &= matches!(at, PlanAt::Terminal(_));
            r.connection_points.wanted = Some((strip, at));
        }
    }

    /// Open the list of the report the page shown has at line `i` of its table: the first row it stands for. A row that counts several things (a cable type,
    /// a wire type) picks each of them.
    fn show_report_row(&mut self, i: usize) {
        let (Some(page), Some(p)) = (self.panel.active, self.project.clone()) else { return };
        let listed = p.read(&mut self.cad.session, |p, _| p.page_report(page));
        let Some(listed) = listed.ok().flatten() else { return };
        let i = listed.rows_of(i).start;
        match &listed.of {
            RowsOf::Wires(_, wires) => self.show_wire_rows(wires.get(i).copied().into_iter().collect()),
            RowsOf::WireTypes(_, wires) => self.show_wire_rows(wires.get(i).cloned().unwrap_or_default()),
            RowsOf::Cables(_, cables) => self.show_cable_rows(cables.get(i).copied().into_iter().collect()),
            RowsOf::CableTypes(cables) => self.show_cable_rows(cables.get(i).cloned().unwrap_or_default()),
            RowsOf::Fuses(devices) => self.show_devices_row(devices.get(i).copied()),
            RowsOf::Devices(_, rows) => self.show_devices_row(rows.get(i).map(|r| r.device())),
            RowsOf::Parts(columns, rows) => {
                // A page whose list names devices is the parts list's, as on the list's own head.
                let purchase = !columns.iter().any(|c| matches!(c, PartColumn::Tags | PartColumn::TagRuns));
                if let Some(p) = self.show_parts(purchase) {
                    p.wanted_row = rows.get(i).cloned();
                }
            }
            of @ (RowsOf::ConnectorPins(..) | RowsOf::Terminals(..) | RowsOf::PlcChannels(..)) => {
                let list = match of {
                    RowsOf::ConnectorPins(..) => ListsView::Connectors,
                    RowsOf::Terminals(..) => ListsView::TerminalList,
                    _ => ListsView::IoList,
                };
                self.open_reports();
                self.show_list(list);
                if let Some(l) = self.dialogs.reports.as_mut().and_then(|r| r.plain_mut(list)) {
                    l.want(of, i);
                }
            }
        }
    }

    /// Devices with `device`'s row picked.
    fn show_devices_row(&mut self, device: Option<ecad_model::DeviceId>) {
        let Some(device) = device else { return };
        self.show_device_row(device);
        // The table reads the new rows before one can be picked.
        let (serial, list) = (self.seen.project_serial, &mut self.panel.devices);
        if let Some(p) = &self.project {
            let _ = p.read(&mut self.cad.session, |p, _| list.sync(serial, p));
        }
        list.go_to(device);
    }
}
