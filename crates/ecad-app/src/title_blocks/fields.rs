//! The fields under the block, in a strip of chips: each is dragged onto the block, or put at the next free place by a
//! double click. What each drops is [`PALETTE`].

use ecad_model::objects::title_block::{Align, Binding, BlockItem, IfEmpty, Ink, Newest, Rect as BRect, RevRows, TextDraw};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{line, radius, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, vec2};

use crate::shell::bar;
use crate::title_blocks::{Act, Editor};

/// A chip's height, and the height of the row that asks for a project field's key.
const CHIP_H: f32 = 24.0;
const KEY_H: f32 = 32.0;
/// What the chips' ids are made from.
const ROW: &str = "library.tb.palette";
/// Default sizes of dropped items (mm).
pub(crate) const FIELD_SIZE: (f64, f64) = (40.0, 8.0);
pub(crate) const NOTICE_SIZE: (f64, f64) = (80.0, 7.5);
pub(crate) const TABLE_SIZE: (f64, f64) = (120.0, 25.0);

/// What a palette row drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drops {
    /// Fields side by side: what fills each, and what it is called. Each prints the caption of its own.
    Fields(&'static [(&'static str, &'static str)]),
    Table,
    /// A text that says the same on every page, to be typed over.
    Notice,
    /// Asks for a key.
    ProjectField,
    /// Starts the Logo tool.
    Logo,
}

/// One palette row.
#[derive(Debug, Clone, Copy)]
pub struct PaletteRow {
    pub label: &'static str,
    pub drops: Drops,
    pub chip: &'static str,
}

/// The palette.
pub const PALETTE: [PaletteRow; 20] = [
    PaletteRow { label: "Project title", drops: Drops::Fields(&[("project:title", "Project title")]), chip: "project" },
    PaletteRow { label: "Drawing number", drops: Drops::Fields(&[("project:drawing_number", "Drawing no.")]), chip: "project" },
    PaletteRow { label: "Project number", drops: Drops::Fields(&[("project:project_number", "Project number")]), chip: "project" },
    PaletteRow { label: "Customer", drops: Drops::Fields(&[("project:customer", "Customer")]), chip: "project" },
    PaletteRow { label: "Site", drops: Drops::Fields(&[("project:site", "Site")]), chip: "project" },
    PaletteRow { label: "Company", drops: Drops::Fields(&[("project:company", "Company")]), chip: "project" },
    PaletteRow { label: "Status", drops: Drops::Fields(&[("project:status", "Status")]), chip: "project" },
    PaletteRow { label: "Page description", drops: Drops::Fields(&[("page:title", "Page title")]), chip: "page" },
    PaletteRow { label: "Page number, of total", drops: Drops::Fields(&[("page:number", "Page"), ("page:total", "of")]), chip: "page" },
    PaletteRow { label: "Next page", drops: Drops::Fields(&[("page:next", "Next")]), chip: "page" },
    PaletteRow { label: "Function, location", drops: Drops::Fields(&[("page:function", "Function"), ("page:location", "Location")]), chip: "page" },
    PaletteRow { label: "Revision and date", drops: Drops::Fields(&[("revision:rev", "Revision"), ("revision:date", "Date")]), chip: "revision" },
    PaletteRow { label: "ECR", drops: Drops::Fields(&[("revision:ecr", "ECR")]), chip: "revision" },
    PaletteRow {
        label: "Drawn, checked, approved",
        drops: Drops::Fields(&[("revision:drawn", "Drawn"), ("revision:checked", "Checked"), ("revision:approved", "Approved")]),
        chip: "people",
    },
    PaletteRow {
        label: "Drawn, checked, approved dates",
        drops: Drops::Fields(&[
            ("revision:drawn_date", "Drawn date"),
            ("revision:checked_date", "Checked date"),
            ("revision:approved_date", "Approved date"),
        ]),
        chip: "people",
    },
    PaletteRow { label: "Revision table, 4 rows", drops: Drops::Table, chip: "revision" },
    PaletteRow { label: "Sheet size", drops: Drops::Fields(&[("print:sheet", "Size")]), chip: "print" },
    PaletteRow { label: "Project field…", drops: Drops::ProjectField, chip: "project" },
    PaletteRow { label: "Notice", drops: Drops::Notice, chip: "text" },
    PaletteRow { label: "Logo", drops: Drops::Logo, chip: "image" },
];

impl PaletteRow {
    /// Its stable id (its author id): `library.tb.palette.project_drawing_number`.
    pub fn name(&self) -> String {
        let key = match self.drops {
            Drops::Fields(f) => f.first().map_or("", |x| x.0).replace(':', "_"),
            Drops::Table => "revision_table".into(),
            Drops::Notice => "notice".into(),
            Drops::ProjectField => "project_field".into(),
            Drops::Logo => "logo".into(),
        };
        format!("library.tb.palette.{key}")
    }

    /// The items this row drops with their top-left corner at `at` (block mm).
    pub fn items(&self, at: (f64, f64)) -> Vec<BlockItem> {
        match self.drops {
            Drops::Fields(f) => f
                .iter()
                .enumerate()
                .filter_map(|(i, (b, _))| {
                    let x = at.0 + (FIELD_SIZE.0 + 2.0) * i as f64;
                    let bind = Binding::parse(b).ok()?;
                    let red = matches!(&bind, Binding::Project(k) if k.as_str() == "status");
                    let draw =
                        TextDraw { size: 2.5, bold: red, align: Align::Left, colour: if red { Ink::Red } else { Ink::Ink }, ..TextDraw::default() };
                    Some(BlockItem::Field {
                        at: BRect::new(x, at.1 - FIELD_SIZE.1, FIELD_SIZE.0, FIELD_SIZE.1),
                        bind,
                        label: None,
                        own_caption: true,
                        draw,
                        if_empty: IfEmpty::Blank,
                    })
                })
                .collect(),
            Drops::Table => vec![BlockItem::RevTable {
                at: BRect::new(at.0, at.1 - TABLE_SIZE.1, TABLE_SIZE.0, TABLE_SIZE.1),
                rows: RevRows::Count(4),
                header: true,
                newest: Newest::Top,
            }],
            Drops::Notice => vec![BlockItem::Text {
                at: BRect::new(at.0, at.1 - NOTICE_SIZE.1, NOTICE_SIZE.0, NOTICE_SIZE.1),
                text: tr!("title_blocks.list.do_not_scale").into(),
                draw: TextDraw::default(),
            }],
            Drops::ProjectField | Drops::Logo => Vec::new(),
        }
    }

    /// Its size when dropped (mm).
    pub fn size(&self) -> (f64, f64) {
        match self.drops {
            Drops::Fields(f) => ((FIELD_SIZE.0 + 2.0) * f.len() as f64 - 2.0, FIELD_SIZE.1),
            Drops::Table => TABLE_SIZE,
            Drops::Notice => NOTICE_SIZE,
            _ => FIELD_SIZE,
        }
    }
}

/// The width of each chip in a strip `room` wide, and where it stands from the strip's top left.
fn places(ui: &egui::Ui, room: f32) -> Vec<Rect> {
    let mut at = egui::Vec2::ZERO;
    let place = |row: &PaletteRow| {
        let w = bar::text_width(ui, crate::text::label(row.label), ui_type::SMALL) + 2.0 * space::M;
        if at.x > 0.0 && at.x + w > room {
            at = vec2(0.0, at.y + CHIP_H + space::XS);
        }
        let r = Rect::from_min_size(at.to_pos2(), vec2(w, CHIP_H));
        at.x += w + space::XS;
        r
    };
    PALETTE.iter().map(place).collect()
}

/// The strip's height when it is `width` wide.
pub(crate) fn height(ui: &egui::Ui, ed: &Editor, width: f32) -> f32 {
    let chips = places(ui, width - 2.0 * space::M).last().map_or(0.0, |r| r.bottom());
    chips + 2.0 * space::S + if ed.project_key.is_some() { KEY_H } else { 0.0 }
}

/// Draw the strip in `rect`.
pub(crate) fn show(ui: &mut egui::Ui, rect: Rect, ed: &mut Editor, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    let hair = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.panel));
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, hair);
    let mut top = rect.min + vec2(space::M, space::S);
    if ed.project_key.is_some() {
        let row = Rect::from_min_size(top, vec2(rect.width() - 2.0 * space::M, KEY_H - space::XS));
        ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| key_row(ui, ed, acts));
        top.y += KEY_H;
    }
    for (i, (row, at)) in PALETTE.iter().zip(places(ui, rect.width() - 2.0 * space::M)).enumerate() {
        let chip = at.translate(top.to_vec2());
        let resp = ui.interact(chip, egui::Id::unique((ROW, i)), Sense::click_and_drag());
        let name = crate::text::label(row.label);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        ecad_widgets::prim::author_id(&resp, &row.name());
        let ground = if resp.hovered() || resp.dragged() { s.hover } else { s.raised };
        ui.painter().rect(chip, radius::ROW, ecad_widgets::color(ground), hair, egui::StrokeKind::Inside);
        bar::text_at(ui, chip.left() + space::M, chip.center().y, name, ui_type::SMALL, ecad_widgets::color(s.text));
        let resp = resp.on_hover_text(tr!("title_blocks.fields.how", source = crate::text::label(row.chip).to_string()));
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ed.canvas.palette = Some(i);
        }
        if resp.double_clicked() || (resp.clicked() && matches!(row.drops, Drops::ProjectField | Drops::Logo)) {
            ed.canvas.drop_free = Some(i);
        }
    }
}

/// The key of a field of the project's own.
fn key_row(ui: &mut egui::Ui, ed: &mut Editor, acts: &mut Vec<Act>) {
    let Some(key) = ed.project_key.as_mut() else { return };
    let mut ok = false;
    let mut cancel = false;
    let valid = ecad_electrical::title_blocks::bind::is_project_key(key.trim());
    ui.horizontal(|ui| {
        let f = ecad_widgets::control::TextEntry::new(key, tr!("title_blocks.inspector.project_field"))
            .author_id("library.tb.palette.project_field.key")
            .placeholder("job_no")
            .width(140.0)
            .show(ui);
        ok = ui.small_button(tr!("plc.slot_editor.add")).clicked() || (f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        cancel = ui.small_button(tr!("agent.undo_session.cancel")).clicked();
        if !valid && !key.is_empty() {
            let warning = ecad_widgets::color(ecad_widgets::SHELL.warning);
            ui.label(egui::RichText::new(tr!("title_blocks.list.a_z_0_9_and_1")).small().color(warning));
        }
    });
    if ok && valid {
        let k = key.trim().to_string();
        if let (Some(d), Some(pk)) = (ed.draft.as_mut(), ecad_model::objects::title_block::ProjectKey::new(&k)) {
            let at = crate::title_blocks::canvas::free_place(&ed.lay.fitted(&d.now.layout).layout, FIELD_SIZE);
            crate::title_blocks::on_sheet::OnSheet::new(d, &ed.lay).add(BlockItem::Field {
                at: BRect::new(at.0, at.1 - FIELD_SIZE.1, FIELD_SIZE.0, FIELD_SIZE.1),
                bind: Binding::Project(pk),
                label: Some(k.replace('_', " ")),
                own_caption: false,
                draw: TextDraw::default(),
                if_empty: IfEmpty::Blank,
            });
            acts.push(Act::Resample);
        }
        ed.project_key = None;
    } else if cancel {
        ed.project_key = None;
    }
}
