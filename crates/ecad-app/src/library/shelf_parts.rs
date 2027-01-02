//! Library ▸ Parts, its first panel: the parts of the libraries that are on, found by text, kind and manufacturer, or by what the device that
//! was picked last can have. One is placed on a page as a new device, or taken for that device; a type of cable is taken for the cable picked last.
//!
//! **Update map:** none. The list is asked of the shelf again when what it is asked for, or a library, changes.

use std::sync::Arc;

use ecad_engine::libraries::Shelf;
use ecad_engine::libraries::parts::{Conductor, FoundParts, PartKind, PartQuery, PartRow};
use ecad_model::{CableId, DeviceId, DeviceType};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{Select, switch_row};
use ecad_widgets::prim::{self, SearchField};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui;

use crate::inspector::part_pick::{self, Brings, Owner};
use crate::reports::report::DASH;
use crate::shell::app::App;

const NUMBER: ColumnId = ColumnId(0);
const MANUFACTURER: ColumnId = ColumnId(1);
const DESCRIPTION: ColumnId = ColumnId(2);
const KIND: ColumnId = ColumnId(3);
const LIBRARY: ColumnId = ColumnId(4);

/// Stable ids of what is over the list.
pub const SEARCH: &str = "ecad.library.parts.search";
pub const KINDS: &str = "ecad.library.parts.kinds";
pub const MAKERS: &str = "ecad.library.parts.makers";
pub const PLACE: &str = "ecad.library.parts.place";
pub const TAKE: &str = "ecad.library.parts.take";

const SEARCH_W: f32 = 240.0;
const CHOICE_W: f32 = 180.0;

/// The parts found.
#[derive(Debug, Default)]
struct Found {
    cols: Vec<Column>,
    rows: FoundParts,
    keys: Vec<usize>,
}

impl TableSource for Found {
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
            NUMBER => Cell::Text(r.number.to_string()),
            MANUFACTURER => text(&r.manufacturer),
            DESCRIPTION => text(&r.description),
            KIND => text(r.kind().map(|k| crate::text::label(k.label())).unwrap_or_default()),
            LIBRARY => text(&r.from),
            _ => Cell::Empty,
        }
    }
}

/// What is asked of the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ask {
    /// A new device of this part, on a page.
    Place(Arc<PartRow>),
    /// This part for this device or cable.
    Take(Owner, Arc<PartRow>),
}

/// The panel's state.
#[derive(Debug)]
pub(crate) struct ShelfParts {
    found: Found,
    table: Table<usize>,
    text: String,
    /// The place of the kind and of the manufacturer chosen, in `groups` and `makers`; 0 is all.
    kind: usize,
    maker: usize,
    /// Only what the device that was picked last can have.
    fits: bool,
    /// Every kind and every manufacturer of the libraries, and the shelf they were read from.
    groups: Vec<PartKind>,
    makers: Vec<String>,
    all: Option<u64>,
    /// How many parts there are.
    count: usize,
    /// What `found` answers, and the shelf that was asked.
    asked: Option<(PartQuery, u64)>,
    /// What the picked part brings.
    brings: Option<(Arc<PartRow>, Option<Brings>)>,
    /// Why what was asked last could not be done.
    pub(crate) refused: Option<String>,
}

impl Default for ShelfParts {
    fn default() -> Self {
        let read = |id: ColumnId, title: &'static str, w: Width| Column::read(id.0, title, w);
        let cols = vec![
            read(NUMBER, ecad_model::objects::fields::FieldId::ManufacturerPartNo.label(), Width::Initial(200.0)).stays().holds(Holds::Item),
            read(DESCRIPTION, en!("cables.editor.description"), Width::Remainder).holds(Holds::Description),
            read(KIND, en!("settings.text_styles.kind"), Width::Initial(150.0)),
            read(MANUFACTURER, ecad_model::objects::fields::FieldId::PartMaker.label(), Width::Initial(180.0)).holds(Holds::Manufacturer),
            read(LIBRARY, en!("shell.state.library"), Width::Initial(160.0)),
        ];
        let mut table = Table::new("ecad.library.parts.shelf", tr!("library.parts.parts_of_the_libraries"));
        table.toolbar = false;
        table.empty = tr!("library.parts.no_part_found");
        Self {
            found: Found { cols, ..Found::default() },
            table,
            text: String::new(),
            kind: 0,
            maker: 0,
            fits: false,
            groups: Vec::new(),
            makers: Vec::new(),
            all: None,
            count: 0,
            asked: None,
            brings: None,
            refused: None,
        }
    }
}

impl ShelfParts {
    /// How many parts the libraries have.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// The picked part.
    pub(crate) fn picked(&self) -> Option<&Arc<PartRow>> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.found.rows.get(k)
    }

    /// Nothing picked.
    pub(crate) fn clear(&mut self) {
        self.table.selection.clear();
    }

    /// What the picked part brings.
    pub(crate) fn brings(&mut self, shelf: &Shelf) -> Option<&Brings> {
        let p = self.picked()?.clone();
        if self.brings.as_ref().is_none_or(|(of, _)| !Arc::ptr_eq(of, &p)) {
            let (maker, library) = (Some(&*p.manufacturer), p.library.hex());
            let brings = match p.conductor {
                Some(is) => shelf.conductor(is, &p.number, maker, Some(&library)).ok().flatten().map(|t| part_pick::brings_of_type(&t)),
                None => shelf.part(&p.number, maker, Some(&library)).ok().flatten().map(|w| part_pick::brings_of(shelf, &w)),
            };
            self.brings = Some((p, brings));
        }
        self.brings.as_ref().and_then(|(_, b)| b.as_ref())
    }

    /// Ask the shelf again when something has changed.
    fn ask(&mut self, shelf: &Shelf, device: Option<&DeviceType>) {
        let serial = shelf.serial();
        if self.all != Some(serial) {
            let (group, maker) = (self.groups.get(self.kind.wrapping_sub(1)).copied(), self.makers.get(self.maker.wrapping_sub(1)).cloned());
            let all = shelf.find_parts(&PartQuery::default());
            self.count = all.len();
            self.groups = all.iter().filter_map(|p| p.kind()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            self.makers = all
                .iter()
                .map(|p| &*p.manufacturer)
                .filter(|m| !m.is_empty())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .map(str::to_string)
                .collect();
            // What was chosen stays chosen while a library has it.
            self.kind = group.and_then(|g| self.groups.iter().position(|x| *x == g)).map_or(0, |n| n + 1);
            self.maker = maker.and_then(|m| self.makers.iter().position(|x| *x == m)).map_or(0, |n| n + 1);
            self.all = Some(serial);
        }
        let query = PartQuery {
            text: self.text.trim().into(),
            kind: self.groups.get(self.kind.wrapping_sub(1)).copied(),
            manufacturer: self.makers.get(self.maker.wrapping_sub(1)).cloned(),
            fits: device.filter(|_| self.fits).cloned().map(Box::new),
            ..PartQuery::default()
        };
        if self.asked.as_ref().is_some_and(|(q, at)| *q == query && *at == serial) {
            return;
        }
        self.found.rows = shelf.find_parts(&query);
        self.found.keys = (0..self.found.rows.len()).collect();
        self.table.selection.clear();
        self.table.update(&self.found, Changed::All);
        (self.asked, self.brings, self.refused) = (Some((query, serial)), None, None);
    }

    /// The filters and the list, in what is left of `ui` up to `high`. `device` and `cable` are those picked last, by their tags.
    pub(crate) fn show(
        &mut self, ui: &mut egui::Ui, high: f32, shelf: &Shelf, device: Option<(DeviceId, &DeviceType, &str)>, cable: Option<(CableId, &str)>,
        writable: bool,
    ) -> Option<Ask> {
        let mut ask = None;
        let top = ui.cursor().top();
        let s = ecad_widgets::SHELL;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(space::S, space::XS);
            let r = SearchField::new(&mut self.text, tr!("library.parts.search"))
                .id(egui::Id::unique(SEARCH))
                .placeholder(tr!("library.parts.search"))
                .width(SEARCH_W)
                .show(ui);
            prim::author_id(&r, SEARCH);
            let kinds: Vec<&str> =
                [tr!("checks.panel.all_kinds")].into_iter().chain(self.groups.iter().map(|g| crate::text::label(g.label()))).collect();
            Select::new(&mut self.kind, &kinds, tr!("settings.text_styles.kind")).author_id(KINDS).width(CHOICE_W).show(ui);
            let makers: Vec<&str> = [tr!("library.parts.all_manufacturers")].into_iter().chain(self.makers.iter().map(String::as_str)).collect();
            Select::new(&mut self.maker, &makers, tr!("checks.which.field_manufacturer")).author_id(MAKERS).width(CHOICE_W).show(ui);
            if let Some((_, _, tag)) = device {
                switch_row(ui, &mut self.fits, &tr!("library.parts.fits_device", tag = tag.to_string()), true);
            }
            let picked = self.picked().cloned();
            let drawn = picked.clone().filter(|p| p.drawn);
            let r = ui.add_enabled(writable && drawn.is_some(), prim::Button::new(tr!("library.browser.place")));
            prim::author_id(&r, PLACE);
            let r = if picked.as_ref().is_some_and(|p| p.conductor.is_none()) && drawn.is_none() {
                r.on_disabled_hover_text(tr!("library.parts.names_no_symbol"))
            } else {
                r
            };
            if let Some(p) = drawn.filter(|_| r.clicked()) {
                ask = Some(Ask::Place(p));
            }
            let is_cable = picked.as_ref().is_some_and(|p| p.conductor == Some(Conductor::Cable));
            // What the picked row is for: a type of cable for a cable, a part for a device.
            let to = if is_cable { cable.map(|(k, tag)| (Owner::Cable(k), tag)) } else { device.map(|(c, _, tag)| (Owner::Device(c), tag)) };
            if let Some((to, tag)) = to {
                let of_a_kind = picked.filter(|p| is_cable || p.device_type.is_some());
                let r = ui.add_enabled(writable && of_a_kind.is_some(), prim::Button::new(&tr!("library.parts.take_for", tag = tag.to_string())));
                prim::author_id(&r, TAKE);
                if let Some(p) = of_a_kind.filter(|_| r.clicked()) {
                    ask = Some(Ask::Take(to, p));
                }
            }
        });
        if let Some(why) = &self.refused {
            ui.label(egui::RichText::new(why).font(crate::shell::bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(s.error)));
        }
        self.ask(shelf, device.map(|d| d.1));
        ui.add_space(space::S);
        let (w, h) = (ui.available_width(), (high - (ui.cursor().top() - top)).max(4.0 * size::ROW_TABLE));
        ui.allocate_ui(egui::vec2(w, h), |ui| {
            ui.set_min_height(h);
            for e in self.table.show(ui, &self.found) {
                match e {
                    TableEvent::Export(what) => crate::workspace::export(ui, what),
                    TableEvent::Open(k) if writable => ask = self.found.rows.get(k).filter(|p| p.drawn).cloned().map(Ask::Place).or(ask.take()),
                    _ => {}
                }
            }
        });
        ask
    }
}

impl App {
    /// Do what was asked of the parts of the libraries.
    pub(crate) fn shelf_part_asked(&mut self, ask: &Ask) {
        let refused = match ask {
            Ask::Place(p) => self.place_part(p),
            Ask::Take(c, p) => match part_pick::line(*c, &p.number, &p.manufacturer, Vec::new()) {
                Ok(line) => self.run_line(&line),
                Err(e) => Some(e.to_string()),
            },
        };
        self.shell.lib_parts.shelf.refused = refused;
    }

    /// Start Place Symbol with the symbol of `p`: each click makes a device that has the part. Why not, when it can't.
    fn place_part(&mut self, p: &PartRow) -> Option<String> {
        use ecad_canvas::Input;
        let shelf = self.library.libraries.shelf.clone();
        let whole = match shelf.part(&p.number, Some(&p.manufacturer), Some(&p.library.hex())) {
            Ok(whole) => whole,
            Err(e) => return Some(e.to_string()),
        };
        let Some(symbol) = whole.and_then(|w| w.symbol) else { return Some(tr!("library.parts.names_no_symbol").to_string()) };
        self.go_to_a_drawing_page();
        let pick = crate::library::search::Pick::Project(symbol.key);
        let started = self.start_pick(pick).map_err(|e| e.to_string());
        let part = started.and_then(|()| {
            let mut put = |i| self.cad.session.input(i).map_err(|e| e.to_string());
            put(Input::Keyword(ecad_engine::devices::PART.into()))?;
            put(Input::Text(p.place_key()))
        });
        self.after_logic();
        part.err()
    }
}
