//! Library ▸ Parts: the parts this project uses, read from its devices and enclosures, as one table. There is
//! no part catalogue yet, so nothing is made or changed here: a part is typed on its device (Properties ▸
//! Parts (BOM)) and shows here once it has a part number. A banner says so.
//!
//! **Update map:** none. The copy is read again when the project's change count moves.

use ecad_model::objects::fields::FieldId;
use std::collections::BTreeMap;

use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};

use crate::reports::report::{DASH, Names, field_name, named_columns};
use crate::shell::app::App;
use crate::workspace::panels::Stack;

const MANUFACTURER: ColumnId = ColumnId(0);
const NUMBER: ColumnId = ColumnId(1);
const DESCRIPTION: ColumnId = ColumnId(2);
const QTY: ColumnId = ColumnId(3);
const USED_BY: ColumnId = ColumnId(4);
const SIZE: ColumnId = ColumnId(5);

/// One part, and what uses it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Part {
    pub(crate) manufacturer: String,
    pub(crate) number: String,
    pub(crate) description: String,
    pub(crate) qty: usize,
    /// The tags (and enclosures' locations) that use it, in natural order.
    pub(crate) used_by: Vec<String>,
    pub(crate) size: String,
}

#[derive(Debug, Default)]
pub(crate) struct Parts {
    cols: Vec<Column>,
    pub(crate) rows: Vec<Part>,
    /// The fields the project shows by another name (Settings ▸ Checks).
    names: Names,
    keys: Vec<usize>,
}

impl TableSource for Parts {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        let text = |t: &str| Cell::Read { text: if t.is_empty() { DASH.to_string() } else { t.to_string() }, go: false };
        match col {
            MANUFACTURER => text(&r.manufacturer),
            NUMBER => Cell::Text(r.number.clone()),
            DESCRIPTION => text(&r.description),
            QTY => Cell::Number(r.qty as f64, ""),
            USED_BY => text(&r.used_by.join(", ")),
            SIZE => text(&r.size),
            _ => Cell::Empty,
        }
    }
}

/// Library ▸ Parts' state.
#[derive(Debug)]
pub struct PartsView {
    pub(crate) source: Parts,
    pub(crate) table: Table<usize>,
    stack: Stack,
    seen: Option<u64>,
    /// Devices with no part number, which cannot be listed.
    without: usize,
}

/// The columns, each part field headed by the name the project shows it by.
fn columns(names: &Names) -> Vec<Column> {
    let read = |id: ColumnId, title: &'static str, w: Width| Column::read(id.0, title, w);
    let cols = vec![
        read(MANUFACTURER, FieldId::PartMaker.label(), Width::Initial(180.0)),
        read(NUMBER, FieldId::ManufacturerPartNo.label(), Width::Initial(200.0)),
        read(DESCRIPTION, ecad_text_macros::en!("cables.editor.description"), Width::Initial(320.0)),
        read(QTY, ecad_text_macros::en!("reports.headers.used"), Width::Initial(70.0)),
        read(SIZE, ecad_text_macros::en!("library.parts.device_size"), Width::Initial(130.0)),
        read(USED_BY, ecad_text_macros::en!("settings.style_catalogues.used_by"), Width::Remainder),
    ];
    named_columns(cols, &[(MANUFACTURER, FieldId::PartMaker), (NUMBER, FieldId::ManufacturerPartNo), (DESCRIPTION, FieldId::PartDescription)], names)
}

impl Default for PartsView {
    fn default() -> Self {
        let mut table = Table::new("ecad.library.parts", "parts");
        table.toolbar = false;
        table.empty = ecad_text_macros::tr!("library.parts.no_device_of_this_project_has");
        Self { source: Parts { cols: columns(&Names::new()), ..Parts::default() }, table, stack: Stack::new(1), seen: None, without: 0 }
    }
}

impl PartsView {
    pub(crate) fn picked(&self) -> Option<&Part> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.source.rows.get(k)
    }

    fn read(&mut self, doc: &ecad_model::Document) {
        use ecad_electrical::reports::bom;
        let mut parts: BTreeMap<(String, String), Part> = BTreeMap::new();
        let mut add = |manufacturer: Option<String>, number: Option<String>, description: Option<String>, who: &str, size: String| {
            let Some(number) = number.filter(|n| !n.trim().is_empty()) else { return false };
            let manufacturer = manufacturer.unwrap_or_default();
            let p = parts.entry((manufacturer.clone(), number.clone())).or_insert_with(|| Part { manufacturer, number, ..Part::default() });
            p.qty += 1;
            if p.description.is_empty() {
                p.description = description.unwrap_or_default();
            }
            if p.size.is_empty() {
                p.size = size;
            }
            if !who.is_empty() && !p.used_by.iter().any(|w| w == who) {
                p.used_by.push(who.to_string());
            }
            true
        };
        let mut without = 0;
        for (id, d) in doc.devices() {
            let tag = ecad_electrical::devices::tags::tag_of(doc, *id).unwrap_or_default().to_string();
            let size = d.datasheet.size.map(|s| s.words()).unwrap_or_default();
            let description = d.description.as_ref().map(ToString::to_string);
            if !add(d.manufacturer().map(str::to_string), d.manufacturer_part_no().map(str::to_string), description, &tag, size) {
                without += 1;
            }
            // Its further part lines (accessories, a kit's pieces).
            for l in bom::lines(&ecad_electrical::reports::accessories::as_keys(&d.accessories)).0 {
                add(l.manufacturer, l.manufacturer_part_no, l.description, &tag, String::new());
            }
        }
        for enc in doc.enclosures().values() {
            let code = ecad_electrical::panel::checks::code(doc, enc);
            add(
                enc.part.manufacturer().map(ToString::to_string),
                enc.part.manufacturer_part_no().map(ToString::to_string),
                Some(crate::text::said(&ecad_electrical::panel::enclosure_description(enc))),
                &code,
                String::new(),
            );
        }
        let mut rows: Vec<Part> = parts.into_values().collect();
        for r in &mut rows {
            r.used_by.sort_by(|a, b| ecad_widgets::table::natural_cmp(a, b));
        }
        self.source.keys = (0..rows.len()).collect();
        self.source.rows = rows;
        self.source.names = ecad_electrical::required_fields::renamed(doc);
        self.source.cols = columns(&self.source.names);
        self.without = without;
    }
}

impl App {
    /// Library ▸ Parts: the table, as one panel on the backdrop.
    pub(crate) fn library_parts_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        if let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session))
            && let Ok(at) = p.read(&mut self.cad.session, |p, _| p.change_count())
            && self.shell.lib_parts.seen != Some(at)
        {
            let mut view = std::mem::take(&mut self.shell.lib_parts);
            let _ = p.read(&mut self.cad.session, |p, _| view.read(p.ledger.document()));
            view.table.update(&view.source, Changed::All);
            view.seen = Some(at);
            self.shell.lib_parts = view;
        }
        crate::shell::in_rect(ui, main, "ecad.library.parts.view", |ui| {
            let v = &mut self.shell.lib_parts;
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let n = v.source.rows.len();
                let summary = if v.without > 0 {
                    format!(
                        "{n} {} \u{b7} {} {}",
                        ecad_text_macros::tr!("library.parts.parts"),
                        v.without,
                        ecad_text_macros::tr!("library.parts.devices_with_no_part_number")
                    )
                } else {
                    format!("{n} {}", ecad_text_macros::tr!("library.parts.parts"))
                };
                if !v.stack.head(ui, 0, ecad_text_macros::tr!("library.parts.parts_used_in_this_project"), "", &summary) {
                    return;
                }
                // Not a catalogue yet: say so where it cannot be missed.
                egui::Frame::new().fill(ecad_widgets::color(s.raised)).inner_margin(space::M).corner_radius(ecad_widgets::tokens::radius::CARD).show(
                    ui,
                    |ui| {
                        ui.set_width(inside - 2.0 * space::M);
                        ui.label(
                            egui::RichText::new(ecad_text_macros::tr!("library.parts.work_in_progress_the_part_catalogue"))
                                .font(crate::shell::bar::font(ui, ui_type::BODY_EMPHASIS))
                                .color(ecad_widgets::color(s.warning)),
                        );
                        ui.label(
                            egui::RichText::new(ecad_text_macros::tr!("library.parts.until_then_this_lists_the_parts"))
                                .font(crate::shell::bar::font(ui, ui_type::SMALL))
                                .color(ecad_widgets::color(s.text_2)),
                        );
                    },
                );
                ui.add_space(space::M);
                let h = ui.available_height().max(4.0 * ecad_widgets::tokens::size::ROW_TABLE);
                ui.allocate_ui(egui::vec2(inside, h), |ui| {
                    ui.set_min_height(h);
                    for e in v.table.show(ui, &v.source) {
                        if let TableEvent::Export(csv) = e {
                            crate::workspace::copy_csv(ui, csv);
                        }
                    }
                });
            });
        });
    }

    /// Library ▸ Parts' Properties: the picked part and what uses it.
    pub(crate) fn library_parts_right(&mut self, ui: &mut egui::Ui) {
        use crate::workspace::detail::{kind_line, prop_row, read, section_head};
        let s = ecad_widgets::SHELL;
        let Some(p) = self.shell.lib_parts.picked().cloned() else {
            ui.add_space(space::L);
            ui.label(egui::RichText::new(crate::text::label(crate::workspace::detail::NOTHING)).small().color(ecad_widgets::color(s.text_3)));
            return;
        };
        ui.label(egui::RichText::new(&p.number).font(crate::shell::bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(s.text)));
        ui.label(
            egui::RichText::new(kind_line(ecad_text_macros::tr!("cables.editor.part"), &[&p.manufacturer, &p.description]))
                .font(crate::shell::bar::font(ui, ui_type::SMALL))
                .color(ecad_widgets::color(s.text_2)),
        );
        ui.add_space(space::M);
        if section_head(ui, egui::Id::unique("library.parts.identity"), ecad_text_macros::tr!("cables.editor.identity"), "") {
            let names = &self.shell.lib_parts.source.names;
            let dash = |t: &str| if t.is_empty() { DASH.to_string() } else { t.to_string() };
            prop_row(ui, &read(field_name(names, FieldId::PartMaker), dash(&p.manufacturer)));
            prop_row(ui, &read(field_name(names, FieldId::ManufacturerPartNo), p.number.clone()));
            prop_row(ui, &read(ecad_text_macros::tr!("cables.editor.description"), dash(&p.description)));
            prop_row(ui, &read(ecad_text_macros::tr!("library.parts.device_size"), dash(&p.size)));
        }
        ui.add_space(space::S);
        if section_head(ui, egui::Id::unique("library.parts.used"), ecad_text_macros::tr!("library.browser.used_in_this_project"), &p.qty.to_string())
        {
            for who in &p.used_by {
                ui.label(egui::RichText::new(who).color(ecad_widgets::color(s.text)));
            }
        }
    }
}
