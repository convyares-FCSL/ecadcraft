//! Panels ▸ Manage: every location with what its enclosure holds, as three panels on the backdrop like the
//! other data workspaces. **Enclosures** is one row a location (its size, what is placed and still to place,
//! how full its rails and trunking are, its heat loss against its capacity, whether it has a drawing from 3D); **Detail** draws the
//! picked enclosure's plate and door, and each other side with something on it, as they are laid out; **Contents** lists its rails, trunking, cut-outs
//! and devices, with a filter. The ribbon has a group for each of the three, and a row its menu ([`manage`]); Properties shows the
//! picked enclosure.
//!
//! **Update map:** none. The copy is read from the document again when the project's change count moves or
//! another enclosure is picked.

pub mod busbar;
pub mod delete_enclosure;
pub mod labels;
pub mod manage;
pub mod questions_from_3d;
pub mod three_d;
pub(crate) mod update_from_3d;
pub mod views;

use std::collections::BTreeMap;

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_electrical::locations::designations;
use ecad_electrical::panel;
use ecad_model::objects::panel::{CutOutShape, Face, PanelItemKind};
use ecad_model::{DeviceId, EnclosureId, PageId, PanelItemId};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::commands::ribbon::{DetailPart, Run};
use crate::reports::report::{DASH, Names, user_columns, user_field};
use crate::shell::app::App;
use crate::workspace::panels::Stack;
use manage::ManageList;
use views::face_word;

const PANEL_ENCLOSURES: usize = 0;
const PANEL_DETAIL: usize = 1;
const PANEL_CONTENTS: usize = 2;
/// The Detail picture's height, and the least it takes in a low window.
const PICTURE_H: f32 = 250.0;
const PICTURE_LEAST: f32 = 90.0;
/// The most rows the enclosures take; the rest are scrolled to.
const ENCLOSURE_ROWS: usize = 5;
/// The least rows Contents has room for, under its search and its heading.
const CONTENTS_ROWS: usize = 4;

/// The height a list that scrolls needs for `rows` rows: its head, the rows, and the bar it scrolls sideways by.
fn rows_height(rows: usize) -> f32 {
    (rows + 1) as f32 * size::ROW_TABLE + space::L
}

/// Draw a list that scrolls in its card whatever the setting for long lists says: a page bar takes the room of a row, and in a card
/// this low most rows would be on other pages.
fn scrolling<R>(ui: &mut egui::Ui, list: impl FnOnce(&mut egui::Ui) -> R) -> R {
    use ecad_widgets::paging::LongLists;
    let ctx = ui.ctx().clone();
    let kept = LongLists::shown(&ctx);
    LongLists::Scroll.install(&ctx);
    let drawn = list(ui);
    kept.install(&ctx);
    drawn
}

const LOCATION: ColumnId = ColumnId(0);
const NAME: ColumnId = ColumnId(1);
const SIZE: ColumnId = ColumnId(2);
const PLACED: ColumnId = ColumnId(3);
const TO_PLACE: ColumnId = ColumnId(4);
const RAILS: ColumnId = ColumnId(5);
const RAIL_USE: ColumnId = ColumnId(6);
const TRUNKING: ColumnId = ColumnId(7);
const IP_RATING: ColumnId = ColumnId(8);
const HEAT: ColumnId = ColumnId(9);
const PAGE: ColumnId = ColumnId(10);
const FUNCTION: ColumnId = ColumnId(11);

const KIND: ColumnId = ColumnId(0);
const ITEM: ColumnId = ColumnId(1);
const WHAT: ColumnId = ColumnId(2);
const FACE: ColumnId = ColumnId(3);
const LENGTH: ColumnId = ColumnId(4);
const FILL: ColumnId = ColumnId(5);
const HOLDS: ColumnId = ColumnId(6);
const STATE: ColumnId = ColumnId(7);
const DESCRIPTION: ColumnId = ColumnId(8);
const MOUNTED_ON: ColumnId = ColumnId(9);

/// One location, and its enclosure when it has one.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) code: String,
    pub(crate) name: String,
    /// The function of its layout page.
    pub(crate) function: String,
    pub(crate) enclosure: Option<EnclosureId>,
    pub(crate) size: String,
    /// Its IP rating; empty while none is typed.
    pub(crate) ip_rating: String,
    pub(crate) placed: usize,
    pub(crate) to_place: usize,
    pub(crate) rails: usize,
    /// The fullest rail, 1 is full.
    pub(crate) rail_use: Option<f64>,
    pub(crate) trunking: usize,
    /// Its heat loss over its capacity, 1 is all of it, and whether it is at least that: a load's current is not known.
    pub(crate) heat: Option<(f64, bool)>,
    pub(crate) page: Option<(PageId, String)>,
    user: ecad_model::UserValues,
}

#[derive(Debug, Default)]
pub(crate) struct Enclosures {
    cols: Vec<Column>,
    pub(crate) rows: Vec<Row>,
    keys: Vec<usize>,
    checks: crate::checks::column::RowChecks,
    /// Whether the project can be edited: what a row's menu goes by.
    writable: bool,
}

impl crate::checks::column::Checked for Enclosures {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.rows.get(key).and_then(|r| r.enclosure).map(About::Enclosure).into_iter().collect()
    }
}

/// The columns of the enclosures, with the user fields that have a name.
fn columns(names: &Names) -> Vec<Column> {
    let read = |id: ColumnId, title: &'static str, w: f32| Column::read(id.0, title, Width::Initial(w));
    let mut cols = vec![
        read(LOCATION, ecad_text_macros::en!("cables.editor.location"), 110.0).holds(Holds::Item),
        read(NAME, ecad_text_macros::en!("cables.editor.description"), 200.0).holds(Holds::Description),
        read(FUNCTION, ecad_text_macros::en!("cables.editor.function"), 110.0).holds(Holds::Function),
        read(SIZE, ecad_text_macros::en!("inspector.panel_page.enclosure"), 170.0),
        read(IP_RATING, ecad_text_macros::en!("inspector.rating.ip_rating"), 90.0),
        read(PLACED, ecad_text_macros::en!("power.list.placed"), 80.0),
        read(TO_PLACE, ecad_text_macros::en!("devices.list.to_place"), 90.0),
        read(RAILS, ecad_text_macros::en!("panels.rails"), 70.0),
        read(RAIL_USE, ecad_text_macros::en!("panels.fullest_rail"), 150.0),
        read(TRUNKING, ecad_text_macros::en!("commands.actions.trunking"), 90.0),
        read(HEAT, ecad_text_macros::en!("panels.heat_load_percent"), 150.0),
        crate::checks::column::column(),
        Column::read(PAGE.0, ecad_text_macros::en!("devices.structure.layout_page"), Width::Remainder).holds(Holds::Page),
    ];
    cols.extend(user_columns(ecad_model::objects::fields::Object::PanelPart, names, false));
    cols
}

fn dash() -> Cell {
    Cell::Read { text: DASH.into(), go: false }
}

impl TableSource for Enclosures {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        let none = r.enclosure.is_none();
        let meter = |v: Option<f64>| v.map_or_else(dash, |value| Cell::Meter { value, mark: 0.8 });
        match col {
            LOCATION => Cell::Text(r.code.clone()),
            NAME => Cell::Read { text: r.name.clone(), go: false },
            SIZE if none => Cell::Read { text: ecad_text_macros::tr!("panels.no_enclosure").into(), go: false },
            SIZE => Cell::Text(r.size.clone()),
            crate::checks::column::CHECKS => self.checks_cell(k),
            _ if none => dash(),
            FUNCTION => Cell::Read { text: r.function.clone(), go: false },
            IP_RATING if r.ip_rating.is_empty() => dash(),
            IP_RATING => Cell::Text(r.ip_rating.clone()),
            PLACED => Cell::Number(r.placed as f64, ""),
            TO_PLACE => Cell::Number(r.to_place as f64, ""),
            RAILS => Cell::Number(r.rails as f64, ""),
            RAIL_USE => meter(r.rail_use),
            TRUNKING => Cell::Number(r.trunking as f64, ""),
            // The words, as a bar cannot say that it is at least this.
            HEAT => match r.heat {
                Some((value, true)) => {
                    let text = ecad_text_macros::tr!("power.list.at_least", value = format!("{} %", (value * 100.0).round()));
                    Cell::Quantity { value, text }
                }
                heat => meter(heat.map(|(value, _)| value)),
            },
            PAGE => r.page.as_ref().map_or_else(dash, |(_, n)| Cell::Read { text: n.clone(), go: true }),
            _ if let Some(n) = user_field(col) => Cell::Text(ecad_electrical::user_fields::text(&r.user, n)),
            _ => Cell::Empty,
        }
    }
    fn tip(&self, k: usize, col: ColumnId) -> Option<String> {
        let typed = self.rows.get(k).is_some_and(|r| !r.function.is_empty());
        (col == FUNCTION && typed).then(|| ecad_text_macros::tr!("panels.manage.function_of_its_page").to_string())
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, k: usize) -> Vec<MenuItem> {
        self.rows.get(k).map(|r| manage::enclosure_menu(r, self.writable)).unwrap_or_default()
    }
}

/// What a row of Contents is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Thing {
    /// A rail, a trunking run, a fitted plate or a cut-out.
    Item(PanelItemId),
    Device(DeviceId),
}

/// The kinds of thing Contents lists, each with its filter chip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Device,
    Rail,
    Trunking,
    FittedPlate,
    CutOut,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Device => ecad_text_macros::tr!("commands.actions.device"),
            Kind::Rail => ecad_text_macros::tr!("commands.actions.rail"),
            Kind::Trunking => ecad_text_macros::tr!("commands.actions.trunking"),
            Kind::FittedPlate => ecad_text_macros::tr!("commands.actions.fitted_plate"),
            Kind::CutOut => ecad_text_macros::tr!("commands.actions.cut_out"),
        }
    }
}

/// One thing in the picked enclosure.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Item {
    pub(crate) thing: Option<Thing>,
    kind: Kind,
    name: String,
    /// A device's description, or an item's note.
    description: String,
    what: String,
    /// The face it is on, in words; empty for a device still to place.
    face: &'static str,
    /// The first layout page that shows its face.
    pub(crate) page: Option<PageId>,
    /// The rail or the fitted plate it is on.
    mounted: String,
    length: Option<f64>,
    fill: Option<f64>,
    holds: String,
    state: String,
    warn: bool,
}

impl Item {
    /// Whether it is on a face of the enclosure; a device that is not is still to place.
    pub(crate) fn on_face(&self) -> bool {
        !self.face.is_empty()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Contents {
    cols: Vec<Column>,
    pub(crate) rows: BTreeMap<Thing, Item>,
    keys: Vec<Thing>,
    /// Whether the project can be edited, and whether several rows are picked: what a row's menu goes by.
    writable: bool,
    several: bool,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for Contents {
    crate::checks::column::kept!();
    fn about(&self, key: Thing) -> Vec<About> {
        vec![match key {
            Thing::Item(i) => About::PanelItem(i),
            Thing::Device(d) => About::Device(d),
        }]
    }
}

impl TableSource for Contents {
    type Key = Thing;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[Thing] {
        &self.keys
    }
    fn cell(&self, k: Thing, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&k) else { return Cell::Empty };
        let text = |t: &str| if t.is_empty() { dash() } else { Cell::Read { text: t.to_string(), go: false } };
        match col {
            KIND => text(r.kind.word()),
            ITEM => Cell::Text(r.name.clone()),
            crate::checks::column::CHECKS => self.checks_cell(k),
            DESCRIPTION => Cell::Read { text: r.description.clone(), go: false },
            WHAT => text(&r.what),
            MOUNTED_ON => text(&r.mounted),
            FACE => text(r.face),
            LENGTH => r.length.map_or_else(dash, |l| Cell::Number(l, "mm")),
            FILL => r.fill.map_or_else(dash, |value| Cell::Meter { value, mark: 0.8 }),
            HOLDS => text(&r.holds),
            STATE => text(&r.state),
            _ => Cell::Empty,
        }
    }
    fn contains(&self, k: Thing) -> bool {
        self.rows.contains_key(&k)
    }
    fn chips(&self) -> &[&'static str] {
        // Names the table translates where it draws them.
        const CHIPS: &[&str] = &[
            ecad_text_macros::en!("devices.panel.devices"),
            ecad_text_macros::en!("panels.rails"),
            ecad_text_macros::en!("commands.actions.trunking"),
            ecad_text_macros::en!("panels.manage.fitted_plates"),
            ecad_text_macros::en!("panels.manage.cut_outs"),
            ecad_text_macros::en!("devices.list.to_place"),
        ];
        CHIPS
    }
    fn chip(&self, k: Thing, chip: usize) -> bool {
        const KINDS: [Kind; 5] = [Kind::Device, Kind::Rail, Kind::Trunking, Kind::FittedPlate, Kind::CutOut];
        self.rows.get(&k).is_some_and(|r| KINDS.get(chip).map_or(!r.on_face(), |kind| r.kind == *kind))
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, k: Thing) -> Vec<MenuItem> {
        self.rows.get(&k).map(|r| manage::contents_menu(r, self.several, self.writable)).unwrap_or_default()
    }
}

/// Which parts of the enclosure Detail draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shown {
    plate: bool,
    door: bool,
    sides: bool,
}

impl Shown {
    pub(crate) fn has(self, part: DetailPart) -> bool {
        match part {
            DetailPart::Plate => self.plate,
            DetailPart::Door => self.door,
            DetailPart::Sides => self.sides,
        }
    }

    fn flip(&mut self, part: DetailPart) {
        let on = match part {
            DetailPart::Plate => &mut self.plate,
            DetailPart::Door => &mut self.door,
            DetailPart::Sides => &mut self.sides,
        };
        *on = !*on;
    }

    fn face(self, face: Face) -> bool {
        self.has(match face {
            Face::Plate => DetailPart::Plate,
            Face::DoorOutside => DetailPart::Door,
            _ => DetailPart::Sides,
        })
    }
}

/// A rectangle on a face, in face millimetres, and how it is drawn.
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    face: Face,
    rect: [f64; 4],
    kind: ShapeKind,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShapeKind {
    Rail,
    Trunking,
    Plate,
    CutOut,
    Round,
    Device,
}

/// The picked enclosure's faces and what is on them.
#[derive(Debug, Clone, Default, PartialEq)]
struct Picture {
    /// The plate, the door, then each other side with something on it, with their sizes.
    faces: Vec<(Face, (f64, f64))>,
    shapes: Vec<Shape>,
}

/// Panels ▸ Manage's state.
#[derive(Debug)]
pub struct PanelsView {
    pub(crate) enclosures: Enclosures,
    pub(crate) table: Table<usize>,
    pub(crate) contents: Contents,
    pub(crate) contents_table: Table<Thing>,
    picture: Picture,
    /// The parts of the enclosure Detail draws.
    pub(crate) shown: Shown,
    /// The list clicked last: Del and Ctrl+D are for it.
    pub(crate) focus: ManageList,
    pub(crate) stack: Stack,
    /// The project's change count, whether its loads were known, and the row picked, of the copy kept.
    seen: Option<((u64, bool), Option<usize>)>,
    /// The picked row's enclosure, as Properties shows it.
    pub(crate) picked_enclosure: Option<(ecad_model::Enclosure, LocationWords)>,
    /// The enclosure of the layout page shown, when Properties shows it (nothing selected on the page).
    pub(crate) on_page: Option<EnclosureId>,
    /// Its heat, as Properties shows it.
    pub(crate) heat: crate::power::heat_form::Kept,
    pub(crate) three_d: three_d::ThreeD,
    /// The ribbon's Views was clicked: the form of the page's enclosure opens on its list of views.
    pub(crate) open_views: bool,
    pub(crate) from_3d: update_from_3d::From3d,
    /// The question whether to delete an enclosure, while it is asked.
    pub(crate) delete: Option<delete_enclosure::Question>,
}

impl Default for PanelsView {
    fn default() -> Self {
        let mut table = Table::new("ecad.panels.enclosures", "enclosures");
        table.toolbar = false;
        table.empty = ecad_text_macros::tr!("panels.no_locations_give_a_device_a");
        let mut contents_table = Table::new("ecad.panels.contents", "contents");
        contents_table.export_buttons = false;
        contents_table.empty = ecad_text_macros::tr!("panels.nothing_in_this_enclosure_yet");
        let read = |id: ColumnId, title: &'static str, w: f32| Column::read(id.0, title, Width::Initial(w));
        Self {
            enclosures: Enclosures { cols: columns(&Names::new()), ..Enclosures::default() },
            table,
            contents: Contents {
                cols: vec![
                    read(ITEM, ecad_text_macros::en!("panels.item"), 130.0).holds(Holds::Item),
                    read(DESCRIPTION, ecad_text_macros::en!("cables.editor.description"), 200.0).holds(Holds::Description),
                    read(KIND, ecad_text_macros::en!("settings.text_styles.kind"), 100.0),
                    read(WHAT, ecad_text_macros::en!("panels.type_or_size"), 180.0),
                    read(FACE, ecad_text_macros::en!("panels.face"), 110.0),
                    read(MOUNTED_ON, ecad_text_macros::en!("panels.manage.mounted_on"), 120.0),
                    read(LENGTH, ecad_text_macros::en!("cables.editor.length"), 90.0),
                    read(FILL, ecad_text_macros::en!("inspector.panel_page.fill"), 150.0),
                    read(HOLDS, ecad_text_macros::en!("terminal_strips.strips.holds"), 100.0),
                    Column::read(STATE.0, ecad_text_macros::en!("plc.list.state"), Width::Remainder),
                    crate::checks::column::column(),
                ],
                ..Contents::default()
            },
            contents_table,
            picture: Picture::default(),
            shown: Shown { plate: true, door: true, sides: true },
            focus: ManageList::default(),
            from_3d: update_from_3d::From3d::default(),
            stack: Stack::new(3),
            seen: None,
            picked_enclosure: None,
            on_page: None,
            heat: Default::default(),
            three_d: three_d::ThreeD::default(),
            open_views: false,
            delete: None,
        }
    }
}

fn num(v: f64) -> String {
    ecad_model::geometry::units::number_text(v, "")
}

impl PanelsView {
    /// The picked row.
    /// The Layout page column of location `code`'s row: its layout page's number, when it has one.
    pub fn layout_page_of(&self, code: &str) -> Option<String> {
        self.enclosures.rows.iter().find(|r| r.code == code).and_then(|r| r.page.as_ref().map(|p| p.1.clone()))
    }

    pub(crate) fn picked(&self) -> Option<&Row> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.enclosures.rows.get(k)
    }

    fn picked_key(&self) -> Option<usize> {
        self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())
    }

    /// Read every location again.
    fn read_rows(&mut self, doc: &ecad_model::Document, heat: &dyn Fn(EnclosureId) -> Option<(f64, bool)>, number: &dyn Fn(PageId) -> String) {
        let mut rows: Vec<Row> = designations::entries(doc, designations::Aspect::Location)
            .into_iter()
            .map(|l| {
                let mut row = Row { code: l.designation, name: l.description.unwrap_or_default(), ..Row::default() };
                let id = ecad_model::hex_id(&l.key).map(ecad_model::LocationId);
                let Some(e) = id.and_then(|id| panel::enclosure_at(doc, id)) else { return row };
                let Some(enc) = doc.enclosures().get(&e) else { return row };
                row.enclosure = Some(e);
                row.user = enc.user.clone();
                row.size = format!("{} \u{d7} {} \u{d7} {}", num(enc.size.width.0), num(enc.size.height.0), num(enc.size.depth.0));
                row.ip_rating = enc.ip_rating.map(|ip| ip.to_string()).unwrap_or_default();
                row.placed = panel::placed(doc, e).len();
                row.to_place = panel::to_place(doc, e).len();
                for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e) {
                    match it.kind {
                        PanelItemKind::Rail { .. } => {
                            row.rails += 1;
                            if let Some(u) = panel::rail_use(doc, *id).filter(|u| u.length > 0.0) {
                                row.rail_use = Some(row.rail_use.unwrap_or(0.0).max(u.used / u.length));
                            }
                        }
                        PanelItemKind::Trunking { .. } => row.trunking += 1,
                        _ => {}
                    }
                }
                row.heat = heat(e);
                row.page = panel::page_of(doc, e).map(|p| (p, number(p)));
                row.function = function_of(doc, e);
                row
            })
            .collect();
        rows.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.code, &b.code));
        self.enclosures.cols = columns(&ecad_electrical::required_fields::renamed(doc));
        self.enclosures.keys = (0..rows.len()).collect();
        self.enclosures.rows = rows;
        self.enclosures.checks.copied();
    }

    /// Read the picked enclosure's contents and picture.
    fn read_contents(&mut self, doc: &ecad_model::Document) {
        let mut items = Vec::new();
        let mut picture = Picture::default();
        self.picked_enclosure = self
            .picked()
            .and_then(|r| r.enclosure)
            .and_then(|id| Some((id, doc.enclosures().get(&id)?)))
            .map(|(id, e)| (e.clone(), LocationWords::of(doc, id, e)));
        if let Some(e) = self.picked().and_then(|r| r.enclosure)
            && let Some(enc) = doc.enclosures().get(&e)
        {
            let on = panel::checks::on_faces(doc, e);
            let used = ecad_model::objects::panel::View::ALL.into_iter().filter_map(ecad_model::objects::panel::View::face);
            let used = used.filter(|f| !matches!(f, Face::Plate | Face::DoorOutside) && on.contains_key(f));
            let faces = [Face::Plate, Face::DoorOutside].into_iter().chain(used);
            picture.faces = faces.filter_map(|f| Some((f, enc.face(f).map(|s| (s.width.0, s.height.0))?))).collect();
            let names: Vec<(_, String)> =
                panel::checks::run_names(doc, e).into_iter().map(|(id, n)| (id, crate::text::said(&n.sentence()))).collect();
            let pages: Vec<(PageId, ecad_model::objects::panel::PanelView)> = panel::pages_of(doc, e)
                .filter_map(|p| match doc.pages().get(&p)?.kind {
                    ecad_model::PageKind::PanelLayout { view, .. } => Some((p, view)),
                    _ => None,
                })
                .collect();
            let shown_on = |face: Face| pages.iter().find(|(_, view)| view.shows_face(face)).map(|(p, _)| *p);
            let run_name =
                |id: Option<PanelItemId>| id.and_then(|id| names.iter().find(|(i, _)| *i == id)).map(|(_, n)| n.clone()).unwrap_or_default();
            let note = |it: &ecad_model::PanelItem| it.note.as_ref().map(ToString::to_string).unwrap_or_default();
            let on_it = || ecad_text_macros::tr!("power.list.placed").to_string();
            let mut cut_outs = 0;
            for (id, name) in &names {
                let Some(it) = doc.panel_items().get(id) else { continue };
                let rect = panel::geometry::item_rect(&it.kind).map(|r| [r.x0, r.y0, r.x1, r.y1]);
                match &it.kind {
                    PanelItemKind::Rail { length, profile, .. } => {
                        let u = panel::rail_use(doc, *id);
                        items.push(Item {
                            thing: Some(Thing::Item(*id)),
                            kind: Kind::Rail,
                            name: name.clone(),
                            description: note(it),
                            page: shown_on(it.face),
                            mounted: run_name(it.plate),
                            what: panel::profile_text(*profile).into(),
                            face: face_word(it.face),
                            length: Some(length.0),
                            fill: u.as_ref().filter(|u| u.length > 0.0).map(|u| u.used / u.length),
                            holds: u
                                .as_ref()
                                .map(|u| format!("{} {}", u.devices, ecad_text_macros::tr!("devices.structure.devices")))
                                .unwrap_or_default(),
                            state: u
                                .as_ref()
                                .filter(|u| u.past_end > 0.0)
                                .map(|u| format!("{} mm {}", num(u.past_end), ecad_text_macros::tr!("panels.past_its_end")))
                                .unwrap_or_else(on_it),
                            warn: u.as_ref().is_some_and(|u| u.past_end > 0.0),
                        });
                        if let Some(rect) = rect {
                            picture.shapes.push(Shape { face: it.face, rect, kind: ShapeKind::Rail, text: String::new() });
                        }
                    }
                    PanelItemKind::Trunking { length, width, depth, trunking_type, .. } => {
                        let of_type = trunking_type.word().map_or_else(|| trunking_type.name().to_string(), |w| crate::text::label(w).to_string());
                        items.push(Item {
                            thing: Some(Thing::Item(*id)),
                            kind: Kind::Trunking,
                            name: name.clone(),
                            description: note(it),
                            page: shown_on(it.face),
                            mounted: run_name(it.plate),
                            what: format!("{} \u{d7} {} {}", num(width.0), num(depth.0), of_type),
                            face: face_word(it.face),
                            length: Some(length.0),
                            state: on_it(),
                            ..Item::default()
                        });
                        if let Some(rect) = rect {
                            picture.shapes.push(Shape { face: it.face, rect, kind: ShapeKind::Trunking, text: String::new() });
                        }
                    }
                    PanelItemKind::FittedPlate { size, .. } => {
                        items.push(Item {
                            thing: Some(Thing::Item(*id)),
                            kind: Kind::FittedPlate,
                            name: name.clone(),
                            description: note(it),
                            page: shown_on(it.face),
                            mounted: run_name(it.plate),
                            what: format!("{} \u{d7} {}", num(size.width.0), num(size.height.0)),
                            face: face_word(it.face),
                            state: on_it(),
                            ..Item::default()
                        });
                        if let Some(rect) = rect {
                            // Behind what stands on it.
                            picture.shapes.insert(0, Shape { face: it.face, rect, kind: ShapeKind::Plate, text: String::new() });
                        }
                    }
                    _ => {}
                }
            }
            for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e) {
                if let PanelItemKind::CutOut { shape, .. } = &it.kind {
                    cut_outs += 1;
                    items.push(Item {
                        thing: Some(Thing::Item(*id)),
                        kind: Kind::CutOut,
                        description: note(it),
                        page: shown_on(it.face),
                        mounted: run_name(it.plate),
                        state: on_it(),
                        name: format!("{} {cut_outs}", ecad_text_macros::tr!("commands.actions.cut_out")),
                        what: panel::cut_out_text(shape),
                        face: face_word(it.face),
                        ..Item::default()
                    });
                    if let Some(r) = panel::geometry::item_rect(&it.kind) {
                        let kind = if matches!(shape, CutOutShape::Round { .. }) { ShapeKind::Round } else { ShapeKind::CutOut };
                        picture.shapes.push(Shape { face: it.face, rect: [r.x0, r.y0, r.x1, r.y1], kind, text: String::new() });
                    }
                }
            }
            let tag = |d| ecad_electrical::devices::tags::tag_of(doc, d).map_or_else(|| DASH.to_string(), ToString::to_string);
            let described = |d| doc.devices().get(&d).and_then(|x| x.description.as_ref()).map(ToString::to_string).unwrap_or_default();
            let size_words = |d| {
                let s = panel::footprint_size(doc, d);
                if s.placeholder {
                    ecad_text_macros::tr!("panels.no_size").to_string()
                } else {
                    format!("{} \u{d7} {}", num(s.size.width.0), num(s.size.height.0))
                }
            };
            let mut devices: Vec<Item> = Vec::new();
            for f in panel::footprints(doc, e) {
                let no_size = panel::footprint_size(doc, f.device).placeholder;
                devices.push(Item {
                    thing: Some(Thing::Device(f.device)),
                    name: tag(f.device),
                    description: described(f.device),
                    page: shown_on(f.place.face),
                    mounted: run_name(f.place.rail.or(f.place.plate)),
                    what: size_words(f.device),
                    face: face_word(f.place.face),
                    state: if no_size {
                        ecad_text_macros::tr!("panels.placed_no_size").to_string()
                    } else {
                        ecad_text_macros::tr!("power.list.placed").to_string()
                    },
                    warn: no_size,
                    ..Item::default()
                });
                let r = panel::footprint_area(doc, &f);
                picture.shapes.push(Shape { face: f.place.face, rect: [r.x0, r.y0, r.x1, r.y1], kind: ShapeKind::Device, text: tag(f.device) });
            }
            for d in panel::to_place(doc, e) {
                devices.push(Item {
                    thing: Some(Thing::Device(d)),
                    name: tag(d),
                    description: described(d),
                    what: size_words(d),
                    state: ecad_text_macros::tr!("devices.list.to_place").to_string(),
                    warn: true,
                    ..Item::default()
                });
            }
            devices.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.name, &b.name));
            items.extend(devices);
        }
        let items: Vec<(Thing, Item)> = items.into_iter().filter_map(|i| Some((i.thing?, i))).collect();
        self.contents.keys = items.iter().map(|(k, _)| *k).collect();
        self.contents.rows = items.into_iter().collect();
        self.contents.checks.copied();
        self.picture = picture;
    }

    /// Draw the picked enclosure's plate and door, and each other side that has something on it.
    fn draw_picture(&self, ui: &mut egui::Ui, width: f32, height: f32) {
        let s = ecad_widgets::SHELL;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong));
        let faces: Vec<(Face, (f64, f64))> = self.picture.faces.iter().copied().filter(|(f, _)| self.shown.face(*f)).collect();
        // The faces stand side by side at the left, at one scale; what is still to place is listed beside them.
        let title_h = space::XL;
        let tall = faces.iter().map(|(_, (_, h))| *h).fold(1.0, f64::max);
        let wide: f64 = faces.iter().map(|(_, (w, _))| *w).sum();
        let room_w = (rect.width() * 0.6 - space::XL * faces.len() as f32).max(1.0);
        let k = ((rect.height() - title_h) / tall as f32).min(room_w / wide.max(1.0) as f32);
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let mut x = rect.left();
        let small = ecad_widgets::tokens::ui_type::SMALL;
        let grey = ecad_widgets::color(s.text_2);
        // A title wider than its face pushes the next one along, up to its share of the width.
        let most_title = (rect.width() * 0.75 / faces.len().max(1) as f32 - space::XL).max(1.0);
        for (face, (w, h)) in faces.iter().copied() {
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            let words = format!("{} \u{b7} {} \u{d7} {} mm", face_word(face), num(w), num(h));
            let title = ecad_widgets::table::cells::fitted(ui, &words, small, grey, most_title.max(w as f32 * k));
            let drawn = Rect::from_min_size(pos2(x, rect.top() + title_h), vec2(w as f32 * k, h as f32 * k));
            x += drawn.width().max(title.size().x) + space::XL;
            let p = ui.painter();
            p.galley(pos2(drawn.left(), rect.top()), title, grey);
            p.rect(drawn, 0.0, ecad_widgets::color(s.bg), line, egui::StrokeKind::Inside);
            // Face millimetres grow upwards from the bottom-left corner.
            let at = |x: f64, y: f64| pos2(drawn.left() + x as f32 * k, drawn.bottom() - y as f32 * k);
            for sh in self.picture.shapes.iter().filter(|sh| sh.face == face) {
                let r = Rect::from_two_pos(at(sh.rect[0], sh.rect[1]), at(sh.rect[2], sh.rect[3])).intersect(drawn);
                match sh.kind {
                    ShapeKind::Trunking => {
                        p.rect(
                            r,
                            0.0,
                            ecad_widgets::color(s.hover),
                            egui::Stroke::new(line.width, ecad_widgets::color(s.line)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ShapeKind::Rail | ShapeKind::Plate => {
                        p.rect(r, 0.0, ecad_widgets::color(s.raised), line, egui::StrokeKind::Inside);
                    }
                    ShapeKind::CutOut => {
                        p.rect(
                            r,
                            0.0,
                            ecad_widgets::color(s.panel),
                            egui::Stroke::new(line.width, ecad_widgets::color(s.text_3)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ShapeKind::Round => {
                        p.circle(
                            r.center(),
                            r.width().min(r.height()) / 2.0,
                            ecad_widgets::color(s.panel),
                            egui::Stroke::new(line.width, ecad_widgets::color(s.text_3)),
                        );
                    }
                    ShapeKind::Device => {
                        p.rect(
                            r,
                            0.0,
                            ecad_widgets::color(s.accent_soft),
                            egui::Stroke::new(line.width, ecad_widgets::color(s.accent)),
                            egui::StrokeKind::Inside,
                        );
                        let g = p.layout_no_wrap(sh.text.clone(), font.clone(), ecad_widgets::color(s.text));
                        if g.size().x <= r.width() && g.size().y <= r.height() {
                            p.galley(r.center() - g.size() / 2.0, g, ecad_widgets::color(s.text));
                        }
                    }
                }
            }
        }
        // Beside the faces: the devices of this location that have no place on them yet.
        let waiting: Vec<&Item> = self.contents.keys.iter().filter_map(|k| self.contents.rows.get(k)).filter(|i| !i.on_face()).collect();
        let p = ui.painter();
        let line_h = ecad_widgets::tokens::ui_type::SMALL.line + space::XS;
        let mut y = rect.top();
        let head = if waiting.is_empty() {
            ecad_text_macros::tr!("panels.every_device_of_this_location_is").to_string()
        } else {
            format!("{} \u{b7} {}", ecad_text_macros::tr!("devices.list.to_place"), waiting.len())
        };
        let beside = x + space::XL;
        let line = |y: f32, words: &str, ink| {
            let ink = ecad_widgets::color(ink);
            p.galley(pos2(beside, y), ecad_widgets::table::cells::fitted(ui, words, small, ink, rect.right() - beside), ink);
        };
        line(y, &head, s.text_2);
        y += title_h;
        let fits = (((rect.bottom() - y) / line_h).floor() as usize).max(1);
        for (n, i) in waiting.iter().enumerate().take(fits) {
            let words = if n + 1 == fits && waiting.len() > fits {
                ecad_text_macros::tr!("panels.n_more_in_contents", n = (waiting.len() - n).to_string()).to_string()
            } else {
                format!("{}   {}", i.name, i.what)
            };
            line(y, &words, s.text);
            y += line_h;
        }
        let words = format!(
            "{}: {}",
            ecad_text_macros::tr!("cables.list.detail"),
            ecad_text_macros::tr!("panels.n_item_drawn", n = self.picture.shapes.iter().filter(|sh| self.shown.face(sh.face)).count() as u64)
        );
        ui.interact(rect, egui::Id::unique("ecad.panels.detail.picture"), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &words));
    }
}

impl App {
    /// Whether Panels ▸ Manage is shown.
    pub fn panels_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Panels
            && self.shell.state.tab() == crate::shell::Tab::PanelsManager
    }

    /// Bring Panels ▸ Manage's copy up to date.
    fn panels_sync(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        // The loads are worked out with the first Checks list: until then no heat is said.
        let at = (count, !self.panel.checks.building);
        let picked = self.shell.panels.picked_key();
        if self.shell.panels.seen == Some((at, picked)) {
            return;
        }
        let rows_changed = self.shell.panels.seen.map(|(a, _)| a) != Some(at);
        let heat: std::collections::BTreeMap<EnclosureId, (f64, bool)> = if rows_changed && at.1 {
            let budgets = p.configure(&mut self.cad.session, |p| p.power(|doc, view| ecad_electrical::panel::heat_facts::all(doc, view.tree())));
            budgets.unwrap_or_default().iter().filter_map(|b| Some((b.enclosure, (b.load()?, b.at_least())))).collect()
        } else {
            Default::default()
        };
        let mut view = std::mem::take(&mut self.shell.panels);
        let _ = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            if rows_changed {
                // Page numbers from the document itself: a page made by this change is numbered at once.
                let book = ecad_model::document::book::Book::of(doc);
                view.read_rows(doc, &|e| heat.get(&e).copied(), &|pg| book.number(doc, pg));
                view.table.update(&view.enclosures, Changed::All);
                // The first enclosure is picked when nothing is.
                if view.picked().is_none()
                    && let Some(k) = view.enclosures.rows.iter().position(|r| r.enclosure.is_some()).or(if view.enclosures.rows.is_empty() {
                        None
                    } else {
                        Some(0)
                    })
                {
                    view.table.selection.set([k]);
                }
            }
            view.read_contents(doc);
            view.contents_table.update(&view.contents, Changed::All);
        });
        view.seen = Some((at, view.picked_key()));
        self.shell.panels = view;
    }

    /// Panels ▸ Manage: the three panels on the backdrop.
    pub(crate) fn panels_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.panels_sync();
        self.follow_marks();
        let mut open_page = None;
        let mut asked = None;
        let writable = self.writable();
        let v = &mut self.shell.panels;
        // In a window too low for the three of them the panels scroll as one page.
        let show = |ui: &mut egui::Ui| {
            let top = ui.cursor().top();
            let room = main.height();
            // Down to the foot of the panel being drawn, inside its edge.
            let foot = Stack::frame().total_margin().bottom;
            let left = |ui: &egui::Ui| room - (ui.cursor().top() - top) - foot;
            let inside = Stack::inside(ui);
            let s = ecad_widgets::SHELL;
            let picked = v.picked().cloned();
            v.enclosures.writable = writable;
            v.contents.writable = writable;
            v.contents.several = v.contents_table.selection.keys().len() > 1;
            // Enclosures is as tall as its rows need, and in a low window the picture gives way to the least rows of Contents.
            let enclosures_h = rows_height(v.enclosures.rows.len().clamp(1, ENCLOSURE_ROWS));
            let contents_least = rows_height(CONTENTS_ROWS) + size::SEARCH_FIELD + space::XS;
            let lists = enclosures_h + contents_least;
            // Each panel's head and edge, and the gaps between the three.
            let gap = ui.spacing().item_spacing.y;
            let heads = 3.0 * (size::CONTROL + Stack::frame().total_margin().sum().y + gap) + 2.0 * (space::M + gap);
            let picture = (room - lists - heads).clamp(PICTURE_LEAST, PICTURE_H);
            for (at, panel) in v.stack.order.clone().into_iter().enumerate() {
                let below = v.stack.below(panel);
                let shown = Stack::frame().show(ui, |ui| {
                    ui.set_width(inside);
                    match panel {
                        PANEL_ENCLOSURES => {
                            let with = v.enclosures.rows.iter().filter(|r| r.enclosure.is_some()).count();
                            let summary = format!(
                                "{} \u{b7} {}",
                                ecad_text_macros::tr!("devices.structure.n_location", n = v.enclosures.rows.len() as u64),
                                ecad_text_macros::tr!("panels.n_with_an_enclosure", n = with.to_string())
                            );
                            if !v.stack.head(ui, PANEL_ENCLOSURES, ecad_text_macros::tr!("panels.enclosures"), "", &summary) {
                                return;
                            }
                            ui.allocate_ui(vec2(inside, enclosures_h), |ui| {
                                ui.set_min_height(enclosures_h);
                                for e in scrolling(ui, |ui| v.table.show(ui, &v.enclosures)) {
                                    if v.enclosures.asks_checks(&e) {
                                        continue;
                                    }
                                    match e {
                                        TableEvent::Selected(_) => v.focus = ManageList::Enclosures,
                                        TableEvent::GoTo { key, .. } => {
                                            open_page = v.enclosures.rows.get(key).and_then(|r| r.page.as_ref().map(|p| p.0));
                                        }
                                        TableEvent::Export(what) => crate::workspace::export(ui, what),
                                        _ => {}
                                    }
                                }
                            });
                            if let Some((k, item)) = v.table.take_menu() {
                                v.table.selection.click(k);
                                v.focus = ManageList::Enclosures;
                                asked = manage::ENCLOSURE_MENU.get(item).copied();
                            }
                        }
                        PANEL_DETAIL => {
                            let centre = picked
                                .as_ref()
                                .map(|r| if r.enclosure.is_some() { format!("{} \u{b7} {} mm", r.code, r.size) } else { r.code.clone() })
                                .unwrap_or_default();
                            if !v.stack.head(ui, PANEL_DETAIL, ecad_text_macros::tr!("cables.list.detail"), &centre, "") {
                                return;
                            }
                            match picked.as_ref() {
                                None => {
                                    ui.label(
                                        egui::RichText::new(ecad_text_macros::tr!("panels.pick_a_location_to_see_its"))
                                            .color(ecad_widgets::color(s.text_3)),
                                    );
                                }
                                Some(r) if r.enclosure.is_none() => {
                                    ui.label(
                                        egui::RichText::new(ecad_text_macros::tr!("panels.this_location_has_no_enclosure_enclosure"))
                                            .color(ecad_widgets::color(s.text_3)),
                                    );
                                }
                                Some(_) => v.draw_picture(ui, inside, picture),
                            }
                        }
                        _ => {
                            let n = v.contents.rows.len();
                            let to_place = v.contents.rows.values().filter(|i| !i.on_face()).count();
                            let words = if picked.as_ref().is_none_or(|r| r.enclosure.is_none()) {
                                String::new()
                            } else if to_place > 0 {
                                format!(
                                    "{} \u{b7} {}",
                                    ecad_text_macros::tr!("panels.n_item", n = n as u64),
                                    ecad_text_macros::tr!("panels.n_to_place", n = to_place.to_string())
                                )
                            } else {
                                ecad_text_macros::tr!("panels.n_item", n = n as u64).to_string()
                            };
                            let name = picked.as_ref().map(|r| r.code.clone()).unwrap_or_default();
                            if !v.stack.head(ui, PANEL_CONTENTS, ecad_text_macros::tr!("reports.detail.contents"), &name, &words) {
                                return;
                            }
                            let h = (left(ui) - below).max(contents_least);
                            ui.allocate_ui(vec2(inside, h), |ui| {
                                ui.set_min_height(h);
                                for e in scrolling(ui, |ui| v.contents_table.show(ui, &v.contents)) {
                                    if v.contents.asks_checks(&e) {
                                        continue;
                                    }
                                    match e {
                                        TableEvent::Selected(_) => v.focus = ManageList::Contents,
                                        TableEvent::Export(what) => crate::workspace::export(ui, what),
                                        _ => {}
                                    }
                                }
                            });
                            if let Some((k, item)) = v.contents_table.take_menu() {
                                if !v.contents_table.selection.contains(k) {
                                    v.contents_table.selection.click(k);
                                }
                                v.focus = ManageList::Contents;
                                asked = manage::CONTENTS_MENU.get(item).copied();
                            }
                        }
                    }
                });
                v.stack.drawn(panel, shown.response.rect);
                if at + 1 < v.stack.order.len() {
                    ui.add_space(space::M);
                }
            }
            v.stack.drag_line(ui);
        };
        crate::shell::in_rect(ui, main, "ecad.panels.manager", |ui| {
            egui::ScrollArea::vertical().id_salt("ecad.panels.manager.scroll").auto_shrink([false, false]).show(ui, show);
        });
        if open_page.is_some() {
            let _ = self.show_in_layout(open_page);
        }
        if let Some(run) = asked {
            // An item is greyed as it was drawn; a change since then refuses it here.
            self.ribbon_run(Run::Shell(run));
        }
    }

    /// Whether Properties shows the enclosure of the layout page shown, in Draw, or in Panels ▸ 2D Layout or 3D, with nothing
    /// selected on the page. Reads the page's copy.
    pub(crate) fn sync_panel_page_enclosure(&mut self) -> bool {
        let here = (self.shell.state.workspace, self.shell.state.tab());
        let on = matches!(
            here,
            (crate::shell::Workspace::Draw, _) | (crate::shell::Workspace::Panels, crate::shell::Tab::Layout | crate::shell::Tab::ThreeD)
        ) && self.project_open()
            && self.settings.inspector.device.is_none()
            && crate::inspector::placing_view::of(self).is_none();
        let view = if on { crate::inspector::panel_page::current(self).filter(|v| v.item.is_none() && v.several.is_none()) } else { None };
        self.shell.panels.on_page = view.map(|v| v.id);
        self.shell.panels.on_page.is_some()
    }

    /// Whether the page shown has views to choose, and why not.
    pub(crate) fn can_choose_views(&mut self) -> Result<(), crate::shell::ribbon::Greyed> {
        use crate::shell::ribbon::Greyed;
        let active = self.panel.active;
        let view = active.and_then(|page| {
            self.read_doc(|doc| match doc.pages().get(&page)?.kind {
                ecad_model::PageKind::PanelLayout { view, .. } => Some(view.views().is_some() || view.plate().is_some()),
                _ => None,
            })
        });
        match view.flatten() {
            Some(true) => Ok(()),
            Some(false) => Err(Greyed::from(ecad_text_macros::tr!("panels.views.part_of_a_face"))),
            None => Err(Greyed::from(ecad_text_macros::tr!("panels.views.open_a_layout_page"))),
        }
    }

    /// Open the page's Properties on its list of views: with nothing selected, as that is when they show the page.
    pub(crate) fn show_views(&mut self) {
        self.cad.session.set_selection(Vec::new());
        self.shell.panels.open_views = true;
        self.open_card(crate::shell::cards::Card::Page);
    }

    /// The layout page's enclosure, when Properties shows it.
    pub(crate) fn panel_page_enclosure(&self) -> Option<(EnclosureId, &crate::inspector::panel_page::PanelView)> {
        let id = self.shell.panels.on_page?;
        self.settings.panel_tab.view.as_ref().filter(|v| v.id == id && v.item.is_none()).map(|v| (id, v))
    }

    /// The enclosure Properties shows: Panels ▸ Manage's picked row.
    pub(crate) fn panels_picked(&self) -> Option<(EnclosureId, String)> {
        let r = self.shell.panels.picked()?;
        r.enclosure.map(|e| (e, r.code.clone()))
    }
}

/// A panel layout page's scales, as `pageprops` takes them.
const SCALES: &[(&str, &str)] =
    &[("1:1", "1:1"), ("1:2", "1:2"), ("1:2.5", "1:2.5"), ("1:4", "1:4"), ("1:5", "1:5"), ("1:10", "1:10"), ("1:20", "1:20")];

/// How a panel layout page draws the devices that have a picture from 3D, as `pageprops` takes it.
const DEVICE_DETAILS: &[(&str, &str)] = &[("automatic", "Automatic"), ("on", "On"), ("off", "Off")];

/// Whether an enclosure has a door, as a selector's choices.
const DOORS: &[(&str, &str)] = &[("door", "Has a door"), ("none", "No door")];

/// An enclosure's door in Identity: whether it has one, then its size when it does. `typed` is the outer
/// size as the `enclosure` command takes it (`600x800x250`) and `door` the door's (`none` without one).
pub(crate) fn door_fields(id: EnclosureId, code: &str, typed: &str, door: &str) -> Vec<crate::workspace::detail::FieldEdit> {
    use crate::workspace::detail::{FieldEdit, FieldOn};
    let front = typed.split('x').take(2).collect::<Vec<_>>().join("x");
    let has = door != "none";
    let mut out = vec![FieldEdit {
        label: ecad_text_macros::tr!("inspector.panel_page.door").into(),
        on: FieldOn::Door(id, code.to_string(), front),
        key: "door",
        value: if has { "door" } else { "none" }.into(),
        choices: DOORS,
        placeholder: String::new(),
    }];
    if has {
        out.push(FieldEdit {
            label: ecad_text_macros::tr!("power.detail.door_w_h_mm").into(),
            on: FieldOn::Enclosure(id, code.to_string()),
            key: "door",
            value: door.to_string(),
            choices: &[],
            placeholder: String::new(),
        });
    }
    out
}

/// The plate to the shut door of an enclosure that has one, typed from its datasheet.
fn room_field(id: EnclosureId, code: &str, enc: &ecad_model::Enclosure) -> Option<crate::workspace::detail::FieldEdit> {
    (enc.door.is_some() || enc.room.is_some()).then(|| crate::workspace::detail::FieldEdit {
        label: ecad_text_macros::tr!("panels.enclosure.plate_to_door").into(),
        on: crate::workspace::detail::FieldOn::Enclosure(id, code.to_string()),
        key: "room",
        value: enc.room.map(|r| ecad_model::geometry::units::number_text(r.0, "")).unwrap_or_default(),
        choices: &[],
        placeholder: String::new(),
    })
}

/// The description of an enclosure's location, as its form shows and changes it: the location's own, in the language the project
/// prints in.
#[derive(Debug, Clone, PartialEq)]
pub struct LocationWords {
    location: u128,
    language: ecad_electrical::language::Language,
    /// As typed in that language; empty while there is none.
    typed: String,
    /// What is printed instead then: the description in another language.
    printed: String,
    /// The function of the enclosure's layout page.
    function: String,
}

/// The function of enclosure `e`'s layout page, as its designation; empty for a page without one of its own.
fn function_of(doc: &ecad_model::Document, e: EnclosureId) -> String {
    let page = panel::page_of(doc, e).and_then(|p| doc.pages().get(&p));
    page.and_then(|p| p.function).and_then(|f| doc.project().function_designation(f)).unwrap_or_default()
}

impl LocationWords {
    pub(crate) fn of(doc: &ecad_model::Document, id: EnclosureId, enc: &ecad_model::Enclosure) -> LocationWords {
        use ecad_electrical::language::Prints;
        let language = ecad_electrical::language::Language::of(doc);
        let typed = doc.project().location(enc.location).and_then(|l| l.description(language)).map(ToString::to_string).unwrap_or_default();
        let printed = ecad_electrical::language::description(doc, designations::Aspect::Location, &enc.location.hex()).unwrap_or_default();
        LocationWords { location: enc.location.0, language, typed, printed, function: function_of(doc, id) }
    }

    fn field(&self, id: EnclosureId) -> crate::workspace::detail::FieldEdit {
        crate::workspace::detail::FieldEdit {
            label: ecad_text_macros::tr!("cables.editor.description").into(),
            on: crate::workspace::detail::FieldOn::LocationOf(id, self.location),
            key: ecad_model::Word::word(self.language),
            value: self.typed.clone(),
            choices: &[],
            placeholder: self.printed.clone(),
        }
    }
}

/// The layout page an enclosure's form is shown on.
pub(crate) struct OnPage<'a> {
    pub(crate) page: PageId,
    pub(crate) scale: ecad_model::objects::panel::Scale,
    /// `None` while no device has lines to draw or leave out.
    pub(crate) device_detail: Option<ecad_model::objects::panel::DeviceDetail>,
    /// The views it can show; `None` for a page of a part of one face.
    pub(crate) views: Option<views::Views>,
    /// Views was just asked for: its section opens.
    pub(crate) open_views: bool,
    /// Its link to 3D, when it has one or a drawing waits.
    pub(crate) in_3d: Option<&'a three_d::OnForm>,
}

/// An enclosure as Properties shows it wherever Panels shows one: a bought part, so its Identity (its location's
/// description, its location and function, then its sizes, typed here and written with `enclosure`), its Heat and its Parts (BOM) line; on its layout page, the page's scale.
pub(crate) fn enclosure_detail(
    id: EnclosureId, code: &str, (enc, described): (&ecad_model::Enclosure, &LocationWords), heat: Option<crate::workspace::detail::Section>,
    page: Option<OnPage<'_>>, go: Option<PageId>,
) -> crate::workspace::detail::Detail {
    use crate::workspace::detail::{Detail, FieldEdit, FieldOn, Go, Parts, PartsOwner, Section, kind_line, parts_section, read};
    use ecad_model::Word;
    let card = crate::power::list::CardSize::of(enc);
    let on = FieldOn::Enclosure(id, code.to_string());
    let typed = |label: &'static str, key: &'static str, value: String| FieldEdit {
        label: label.into(),
        on: on.clone(),
        key,
        value,
        choices: &[],
        placeholder: String::new(),
    };
    let mut sections = vec![Section {
        title: ecad_text_macros::tr!("cables.editor.identity"),
        hint: card.dims.clone(),
        first: vec![described.field(id)],
        props: std::iter::once(read(ecad_text_macros::tr!("cables.editor.location"), code))
            .chain((!described.function.is_empty()).then(|| read(ecad_text_macros::tr!("cables.editor.function"), described.function.clone())))
            .collect(),
        fields: [
            typed(ecad_text_macros::tr!("power.detail.w_h_d_mm"), "size", card.typed.clone()),
            typed(ecad_text_macros::tr!("power.detail.plate_w_h_mm"), "plate", card.plate.clone()),
        ]
        .into_iter()
        .chain(door_fields(id, code, &card.typed, &card.door))
        .chain(room_field(id, code, enc))
        .chain([typed(ecad_text_macros::tr!("inspector.rating.ip_rating"), "ip_rating", enc.ip_rating.map(|ip| ip.to_string()).unwrap_or_default())])
        .collect(),
        asks: vec![(ecad_text_macros::tr!("commands.ribbon.delete_enclosure"), crate::pages::project_panel::Action::AskDeleteEnclosure(id))],
        ..Section::default()
    }];
    let page = page.map(|mut on| {
        if let Some(v) = on.views.take() {
            let (hint, open_now) = (v.summary(), on.open_views);
            sections.push(Section { title: ecad_text_macros::tr!("panels.views.title"), hint, views: Some(v), open_now, ..Section::default() });
        }
        on
    });
    sections.extend(heat);
    sections.push(parts_section(Parts { owner: PartsOwner::Enclosure(id, code.to_string()), lines: vec![card.part.clone()] }));
    if let Some(on) = page {
        sections.extend(on.in_3d.map(|s| s.section(id)));
        let field = |label: &'static str, key: &'static str, value: String, choices| FieldEdit {
            label: label.into(),
            on: FieldOn::PanelPage(id, on.page),
            key,
            value,
            choices,
            placeholder: String::new(),
        };
        let mut fields = vec![field(ecad_text_macros::tr!("publish.scale"), "scale", on.scale.word().to_string(), SCALES)];
        if let Some(now) = on.device_detail {
            let detail = ecad_text_macros::tr!("panels.update_3d.device_detail");
            fields.push(field(detail, "device_detail", now.word().to_string(), DEVICE_DETAILS));
        }
        sections.push(Section { title: ecad_text_macros::tr!("cables.detail.page"), fields, ..Section::default() });
    }
    Detail {
        title: code.to_string(),
        subtitle: kind_line(ecad_text_macros::tr!("inspector.panel_page.enclosure"), &[&card.words()]),
        go: go.map(|pg| (ecad_text_macros::tr!("cables.detail.page").to_string(), Go::Place(pg, ecad_model::Pt::default()))),
        sections,
        ..Detail::default()
    }
}
