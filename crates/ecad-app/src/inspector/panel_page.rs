//! The right panel on a panel layout page with a rail, a trunking run, a cut-out, a fitted plate or a dimension
//! selected: that item's section. (With nothing selected the enclosure is Properties' standard form, `panels::enclosure_detail`,
//! whichever card is open; export for 3D is Panels ▸ 3D's.) A rail's
//! profile, length, start, axis, what it holds and its part; a run's size, type, cut length and
//! its part; a cut-out's size, centre and note; a fitted plate's use, size, centre, note, drilling drawing and part; what a rail, a run and a cut-out
//! stand on ([`on_row`], shown where the side has a fitted plate); a run's and a cut-out's fill on the page and what lies on top
//! ([`crate::inspector::shapes::rows`]), also for several of them picked at once ([`SEVERAL`]); a dimension's ends, direction, offset and text ([`dimension`]).
//!
//! Each committed edit is one command, one transaction: `rail {item, …}`, `trunking {item, …}`, `cutout {item, …}` or `fittedplate {item, …}`. A refusal shows under the section in the
//! command's words.
//!
//! # Update map
//! The tab's copy ([`PanelView`]) is read again only when the project's change count moves, another page is
//! shown or the selection changes; the values being typed are dropped then.
//!
//! Excluded: footprints and laid busbars (each shows its device).

pub mod dimension;

use ecad_model::objects::parts::OnBom;
use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::doc::Handle;
use ecad_model::Word;
use ecad_model::objects::panel::{Axis, CutOutShape, Enclosure, Face, PanelItem, PanelItemKind, PlateUse, RailProfile, Scale, TrunkingType};
use ecad_model::objects::parts::PartLine;
use ecad_model::{PageId, PanelItemId};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::space;
use eframe::egui;
use serde_json::{Value, json};

use crate::inspector::widgets as w;
use crate::panels::views::PlateDrawing;
use crate::shell::app::App;

/// The sections' ids (their headers' stable ids are [`crate::inspector::widgets::section_name`] of them).
pub const RAIL: &str = "panel.rail";
pub const TRUNKING: &str = "panel.trunking";
pub const CUTOUT: &str = "panel.cutout";
pub const FITTED_PLATE: &str = "panel.fittedplate";
/// The section of several trunking runs and cut-outs: their fill.
pub const SEVERAL: &str = "panel.several";
/// The stable id of the choice of what a thing on a panel stands on.
pub const ON: &str = "ecad.panel.on";
/// The stable id of the refusal under a section.
pub const ERROR: &str = "ecad.panel.error";

/// The selected item and what the page reads of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    pub id: PanelItemId,
    pub item: PanelItem,
    /// Its name on the page (`Rail 1`, `Trunking 2`).
    pub name: String,
    /// A rail: `412 of 500 mm · 9 devices`.
    pub used: Option<String>,
    /// The fitted plates it can stand on, each with its name; none for what stands on none.
    pub plates: Vec<(PanelItemId, String)>,
    /// The standard's trunking sizes, width x depth in mm (a trunking run's Size choices).
    pub sizes: Vec<(f64, f64)>,
    /// A dimension: what its ends can hold on to and what it measures.
    pub dimension: Option<dimension::DimensionView>,
    /// A fitted plate: its drilling drawing.
    pub drilling: Option<PlateDrawing>,
    /// A trunking run or a cut-out: its fill on the page.
    pub fill: Option<crate::inspector::shapes::Picked>,
}

/// What the tab shows, and what it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelView {
    pub page: PageId,
    at: u64,
    selection: Vec<Handle>,
    /// The enclosure.
    pub id: ecad_model::EnclosureId,
    /// The enclosure's location tag (`+CP1`).
    pub code: String,
    pub enclosure: Enclosure,
    /// What its location is described as.
    pub described: crate::panels::LocationWords,
    pub scale: Scale,
    /// Whether its devices are drawn with their lines; `None` while none has a picture from 3D or a shape.
    pub device_detail: Option<ecad_model::objects::panel::DeviceDetail>,
    /// The views it can show; `None` for a page of a part of one face.
    pub views: Option<crate::panels::views::Views>,
    /// The rail, trunking run or cut-out selected; `None` with nothing selected.
    pub item: Option<ItemView>,
    /// Several trunking runs and cut-outs selected.
    pub several: Option<crate::inspector::shapes::Picked>,
    /// The fields the project renamed (Settings ▸ Checks).
    pub names: crate::reports::report::Names,
}

/// The tab's state.
#[derive(Debug, Default)]
pub struct PanelTab {
    pub view: Option<PanelView>,
    /// The values being typed, by accessible name.
    edits: BTreeMap<String, String>,
    pub error: Option<String>,
}

/// The tab's copy for the open page, when it is a panel layout page with nothing selected or one rail, trunking
/// run or cut-out selected. Anything else selected (a footprint) is the device inspector's.
pub fn current(t: &mut App) -> Option<PanelView> {
    let page = t.panel.active?;
    let p = t.project.clone()?;
    let selection = t.cad.session.selection();
    let at = p.read(&mut t.cad.session, |p, _| p.change_count()).ok()?;
    let tab = &mut t.settings.panel_tab;
    let fresh = tab.view.as_ref().is_some_and(|v| v.page == page && v.at == at && v.selection == selection);
    if !fresh {
        let view = p.read(&mut t.cad.session, |p, _| read(p, page, at, &selection)).ok().flatten();
        let tab = &mut t.settings.panel_tab;
        tab.edits.clear();
        if tab.view.as_ref().map(|v| (v.page, v.item.as_ref().map(|i| i.id))) != view.as_ref().map(|v| (v.page, v.item.as_ref().map(|i| i.id))) {
            tab.error = None;
        }
        tab.view = view;
    }
    t.settings.panel_tab.view.clone()
}

fn read(p: &ecad_engine::Project, page: PageId, at: u64, selection: &[Handle]) -> Option<PanelView> {
    use ecad_electrical::panel;
    use ecad_engine::panel::draw::PanelObject;
    use ecad_engine::project::Mapped;
    use ecad_model::objects::panel_labels::{LabelKey, Labelled};
    let doc = p.ledger.document();
    let ecad_model::PageKind::PanelLayout { enclosure: eid, scale, view } = doc.pages().get(&page)?.kind else { return None };
    let enclosure = doc.enclosures().get(&eid)?.clone();
    let mut items = BTreeSet::new();
    if !selection.is_empty() {
        let map = &p.pages.get(&page)?.map;
        for h in selection.iter().take(256) {
            match map.get(*h) {
                Some(Mapped::Panel(PanelObject::Item(i) | PanelObject::Label(LabelKey { of: Labelled::Item(i), .. }))) => {
                    items.insert(i);
                }
                _ => return None,
            }
        }
    }
    let item = match items.len() {
        0 => None,
        1 => {
            let fill = crate::inspector::shapes::Picked::on_panel(doc, page, &items);
            let id = *items.first()?;
            let it = doc.panel_items().get(&id).filter(|it| it.busbar().is_none())?.clone();
            let names: Vec<(PanelItemId, String)> =
                panel::checks::run_names(doc, eid).into_iter().map(|(i, n)| (i, crate::text::said(&n.sentence()))).collect();
            let name = names.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone());
            let name = name.unwrap_or_else(|| match it.kind {
                PanelItemKind::Dimension { .. } => tr!("inspector.dimension.title").to_string(),
                _ => tr!("commands.actions.cut_out").to_string(),
            });
            let used = panel::rail_use(doc, id).map(|u| {
                tr!(
                    "inspector.panel_page.used_of_length_mm_n_devices",
                    used = millimetres(u.used),
                    length = millimetres(u.length),
                    n = u.devices.to_string()
                )
            });
            let sizes = if matches!(it.kind, PanelItemKind::Trunking { .. }) { ecad_electrical::defaults::panel::sizes(doc) } else { Vec::new() };
            let dimension = matches!(it.kind, PanelItemKind::Dimension { .. }).then(|| dimension::DimensionView::of(doc, eid, &it, &names));
            let plates = if it.stands_on_plates() { plates_on(doc, eid, it.face) } else { Vec::new() };
            let drilling = it.is_fitted_plate().then(|| PlateDrawing::of(doc, &panel::checks::code(doc, &enclosure), id));
            Some(ItemView { id, item: it, name, used, plates, sizes, dimension, drilling, fill })
        }
        _ => None,
    };
    let several = if items.len() > 1 { Some(crate::inspector::shapes::Picked::on_panel(doc, page, &items)?) } else { None };
    let views = if items.is_empty() { crate::panels::views::Views::of(doc, page, eid, &enclosure, &view) } else { None };
    let shaped = || {
        let has = |f: &panel::Footprint| doc.devices().get(&f.device).is_some_and(|d| d.datasheet.size.is_some() && d.datasheet.shape.is_some());
        panel::footprints(doc, eid).iter().any(has)
    };
    Some(PanelView {
        page,
        views,
        at,
        selection: selection.to_vec(),
        id: eid,
        device_detail: (enclosure.in_3d.is_some() || shaped()).then_some(view.device_detail),
        code: panel::checks::code(doc, &enclosure),
        described: crate::panels::LocationWords::of(doc, eid, &enclosure),
        enclosure,
        scale,
        item,
        several,
        names: ecad_electrical::required_fields::renamed(doc),
    })
}

/// The fitted plates on `face` of enclosure `e`, each with its name in the language shown.
pub(crate) fn plates_on(doc: &ecad_model::Document, e: ecad_model::EnclosureId, face: Face) -> Vec<(PanelItemId, String)> {
    ecad_electrical::panel::commands::plates_on(doc, e, face).into_iter().map(|(id, n)| (id, crate::text::said(&n))).collect()
}

/// The **On** row: the side `face` itself or one of its fitted `plates`; the plate picked (`None` inside: the side itself).
/// There is no row on a side with no plate.
pub(crate) fn on_row(
    ui: &mut egui::Ui, face: Face, plates: &[(PanelItemId, String)], on: Option<PanelItemId>, writable: bool,
) -> Option<Option<PanelItemId>> {
    if plates.is_empty() {
        return None;
    }
    let words: Vec<&str> = std::iter::once(crate::panels::views::face_word(face)).chain(plates.iter().map(|p| p.1.as_str())).collect();
    let mut k = on.and_then(|on| plates.iter().position(|p| p.0 == on)).map_or(0, |i| i + 1);
    let label = tr!("inspector.panel_page.on");
    let picked = w::row(ui, label, |ui| Select::new(&mut k, &words, label).author_id(ON).read_only(!writable).show(ui).changed());
    picked.then(|| k.checked_sub(1).and_then(|i| plates.get(i)).map(|p| p.0))
}

/// Whether two sizes are the same to within a hundredth of a millimetre.
fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

/// A length as the panel shows it: `500`, `22.5`; never `-0`.
pub(crate) fn millimetres(v: f64) -> String {
    // Adding zero turns a negative zero (an empty sum, a rounded -0.04) into zero.
    let r = (v * 10.0).round() / 10.0 + 0.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// A cut-out's size as it is typed: a diameter, or width x height.
pub(crate) fn cut_out_size(shape: &CutOutShape) -> String {
    match shape {
        CutOutShape::Rect { width, height } => format!("{}x{}", millimetres(width.0), millimetres(height.0)),
        CutOutShape::Round { diameter } => millimetres(diameter.0),
    }
}

/// What the tab asked for: a command and its JSON form.
type Do = (&'static str, Value);

/// The rows' editing: the values being typed and the edits committed this frame.
struct Ed<'a> {
    edits: &'a mut BTreeMap<String, String>,
    /// The fields the project renamed (Settings ▸ Checks): the part rows are labelled by those names.
    names: &'a crate::reports::report::Names,
    writable: bool,
    /// A typed value that does not read, in words: shown, and nothing runs.
    bad: Option<String>,
    /// The entry to put the cursor in when it is drawn, by its stable id.
    focus: Option<String>,
}

impl Ed<'_> {
    /// A text entry showing `current`, `unit` after it when given, named `label` (its row's words) with the stable
    /// id `id`; `Some(text)` when an edit was committed (focus left with the text changed).
    fn entry(&mut self, ui: &mut egui::Ui, label: &str, id: &str, current: &str, unit: Option<&str>, width: f32) -> Option<String> {
        self.entry_or(ui, label, id, (current, ""), unit, width)
    }

    /// [`Ed::entry`], with the words shown in the field while it is empty.
    fn entry_or(
        &mut self, ui: &mut egui::Ui, label: &str, id: &str, (current, empty): (&str, &str), unit: Option<&str>, width: f32,
    ) -> Option<String> {
        let buf = self.edits.entry(id.to_string()).or_insert_with(|| current.to_string());
        let mut e = TextEntry::new(buf, label).author_id(id).width(width).placeholder(empty).read_only(!self.writable);
        if let Some(u) = unit {
            e = e.number(u);
        }
        let r = e.show(ui);
        if self.focus.take_if(|f| f == id).is_some() {
            r.request_focus();
        }
        let done = r.lost_focus() && buf.trim() != current.trim();
        let typed = buf.trim().to_string();
        if r.lost_focus() && !done {
            self.edits.remove(id);
        }
        done.then_some(typed)
    }

    /// Several entries in one row, committed together: `Some(texts)` when any of them was. An entry left as shown
    /// gives its exact value, not the rounded one it shows. Each is named `label`, with the stable id `<name>.<k>`.
    fn entries(&mut self, ui: &mut egui::Ui, label: &str, name: &str, current: &[f64], unit: &str) -> Option<Vec<String>> {
        let shown: Vec<String> = current.iter().map(|v| millimetres(*v)).collect();
        // The unit once, after the last box (`600  800  250 mm`), which is wider by it: in every box it would
        // leave too little room for the value.
        let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY);
        let unit_w = ui.painter().layout_no_wrap(unit.to_string(), font, egui::Color32::PLACEHOLDER).size().x + space::XS;
        let n = current.len() as f32;
        let width = ((ui.available_width() - space::S * (n - 1.0) - unit_w) / n).max(40.0);
        let mut any = false;
        for (k, c) in shown.iter().enumerate() {
            let last = k + 1 == shown.len();
            let (u, w) = if last { (unit, width + unit_w) } else { ("", width) };
            any |= self.entry(ui, label, &format!("{name}.{k}"), c, Some(u), w).is_some();
        }
        any.then(|| {
            (0..current.len())
                .map(|k| match self.edits.get(&format!("{name}.{k}")) {
                    Some(t) if t.trim() != shown[k] => t.trim().to_string(),
                    _ => current[k].to_string(),
                })
                .collect()
        })
    }

    /// `text` read as a number in mm for the row `what`; a refusal in words when it does not read.
    fn mm(&mut self, what: &str, text: &str) -> Option<f64> {
        self.number(what, tr!("inspector.panel_page.mm"), text)
    }

    /// `text` read as a number in `unit` for the row `what`; a refusal in words when it does not read.
    fn number(&mut self, what: &str, unit: &str, text: &str) -> Option<f64> {
        let v = text.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        if v.is_none() {
            self.bad = Some(tr!("inspector.panel_page.what_is_a_number_in_unit", what = what.to_string(), unit = unit.to_string()));
        }
        v
    }

    /// Each of `texts` read by [`Ed::mm`]; `None` when any does not read.
    fn mms(&mut self, what: &str, texts: &[String]) -> Option<Vec<f64>> {
        texts.iter().map(|t| self.mm(what, t)).collect()
    }

    /// The rows of a run's part, in the order every part's fields have; `Some((field, value))` for the one changed. One bought
    /// `whole` (a fitted plate) has no stock length, and is no consumable until it is ticked. The BOM counts a run in metres, or
    /// in pieces of its stock length, so it has no quantity or pack here. `described` is what the BOM calls it with no
    /// description of its own.
    fn part(&mut self, ui: &mut egui::Ui, name: &str, part: &PartLine, described: &str, whole: bool) -> Option<(&'static str, Value)> {
        let mut out = None;
        use ecad_model::objects::fields::FieldId as F;
        let names = self.names;
        let named = |f: F| crate::reports::report::field_name(names, f);
        for (label, field, value) in [
            (named(F::PanelMaker), "manufacturer", part.manufacturer()),
            (named(F::PanelNumber), "manufacturer_part_no", part.manufacturer_part_no()),
            (named(F::PanelDescription), "description", part.description.as_ref().map(|d| d.as_str())),
            (named(F::PanelSupplier), "supplier", part.supplier()),
            (named(F::PanelOrderCode), "supplier_part_no", part.supplier_part_no()),
            (crate::text::label(ecad_model::objects::parts::DATASHEET).to_string(), "datasheet", part.datasheet()),
            (crate::text::label(ecad_model::objects::parts::LINK).to_string(), "link", part.link()),
        ] {
            let label = label.as_str();
            let current = value.unwrap_or_default().to_string();
            let empty = if field == "description" { described } else { "" };
            let id = format!("{name}.{field}");
            if let Some(t) = w::row(ui, label, |ui| {
                crate::shell::web::beside(ui, &id, field, &current, |ui, width| self.entry_or(ui, label, &id, (&current, empty), None, width))
            }) {
                out = Some((field, json!(t)));
            }
        }
        if !whole {
            let label = tr!("workspace.detail.stock_length");
            let stock = part.stock_length.map(|l| l.to_string()).unwrap_or_default();
            let typed = w::row(ui, label, |ui| self.entry(ui, label, &format!("{name}.stock_length"), &stock, Some("m"), ui.available_width()));
            if let Some(t) = typed {
                out = Some(("stock_length", Value::String(t)));
            }
        }
        // A run is a consumable until it is ticked otherwise.
        let ticks = crate::workspace::detail::Ticks::of(part.on_bom, if whole { OnBom::Listed } else { OnBom::Consumables });
        if let Some(to) = crate::workspace::detail::bom_row(ui, name, ticks, true, self.writable) {
            out = Some(("on_bom", to.map_or(Value::Null, |on| json!(ecad_model::Word::word(on)))));
        }
        out
    }
}

/// Draw the tab.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &PanelView, writable: bool, full: egui::Rangef) {
    let mut todo: Vec<Do> = Vec::new();
    let mut folded = std::mem::take(&mut t.settings.inspector.folded);
    let tab = &mut t.settings.panel_tab;
    let error = tab.error.clone();
    let mut ed = Ed { edits: &mut tab.edits, names: &v.names, writable, bad: None, focus: None };
    // With nothing selected the enclosure is Properties' standard form (`panels::enclosure_detail`).
    if let Some(i) = &v.item {
        item(ui, &mut ed, &mut t.settings.shape_tab, &mut folded, full, i, &mut todo);
    }
    if let Some(v) = &v.several {
        let count = v.items.len().to_string();
        w::section(ui, &mut folded, full, SEVERAL, tr!("inspector.panel_page.fill"), &count, false, |ui| {
            fill_rows(ui, &mut t.settings.shape_tab, v, writable, &mut todo);
        });
    }
    if let Some(bad) = ed.bad.take() {
        let tab = &mut t.settings.panel_tab;
        tab.error = Some(bad);
        tab.edits.clear();
        todo.clear();
    }
    if let Some(e) = &error {
        ui.add_space(space::S);
        let r = ui.add(egui::Label::new(w::rich(ui, e, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
        ecad_widgets::prim::author_id(&r, ERROR);
    }
    t.settings.inspector.folded = folded;
    for (cmd, params) in todo {
        let r = t.run_value(cmd, params);
        let tab = &mut t.settings.panel_tab;
        tab.error = r.err().map(|e| e.to_string());
        tab.edits.clear();
    }
}

fn item(
    ui: &mut egui::Ui, ed: &mut Ed<'_>, shape_tab: &mut crate::inspector::shapes::ShapeTab, folded: &mut w::Folds, full: egui::Rangef, i: &ItemView,
    todo: &mut Vec<Do>,
) {
    let id = i.id.hex();
    let with = |key: &str, value: Value| {
        let mut j = json!({"item": id});
        j[key] = value;
        j
    };
    let axis_words = [tr!("commands.actions.horizontal"), tr!("commands.actions.vertical")];
    let axis_index = |a: Axis| usize::from(a == Axis::Vertical);
    let axis_of = |k: usize| if k == 1 { "vertical" } else { "horizontal" };
    let on = |ui: &mut egui::Ui, ed: &Ed<'_>, cmd: &'static str, todo: &mut Vec<Do>| {
        if let Some(plate) = on_row(ui, i.item.face, &i.plates, i.item.plate, ed.writable) {
            todo.push((cmd, with("plate", plate.map_or(Value::Null, |p| json!(p.hex())))));
        }
    };
    let mut fill = |ui: &mut egui::Ui, ed: &Ed<'_>, todo: &mut Vec<Do>| {
        if let Some(v) = &i.fill {
            fill_rows(ui, shape_tab, v, ed.writable, todo);
        }
    };
    let described = ecad_electrical::panel::bom_description(&i.item.kind).map(|d| crate::text::said(&d)).unwrap_or_default();
    match &i.item.kind {
        PanelItemKind::Rail { from, length, axis, profile, part } => {
            w::section(ui, folded, full, RAIL, &i.name, i.used.as_deref().unwrap_or_default(), false, |ui| {
                let mut k = RailProfile::ALL.iter().position(|p| p == profile).unwrap_or(0);
                let shown: Vec<&str> = RailProfile::ALL.iter().map(|p| ecad_electrical::panel::profile_text(*p)).collect();
                let label = tr!("inspector.panel_page.profile");
                if w::row(ui, label, |ui| {
                    Select::new(&mut k, &shown, label).author_id(&format!("ecad.{RAIL}.profile")).read_only(!ed.writable).show(ui).changed()
                }) && let Some(p) = RailProfile::WORDS.get(k)
                {
                    todo.push(("rail", with("profile", json!(p))));
                }
                run_rows(ui, ed, &format!("ecad.{RAIL}"), "rail", from, *length, *axis, &axis_words, axis_index, axis_of, &with, todo);
                on(ui, ed, "rail", todo);
                if let Some(u) = &i.used {
                    w::read(ui, tr!("reports.headers.used"), u, &format!("ecad.{RAIL}.used"));
                }
                if let Some((field, t)) = ed.part(ui, &format!("ecad.{RAIL}.part"), part, &described, false) {
                    todo.push(("rail", with(field, t)));
                }
            });
        }
        PanelItemKind::Trunking { from, length, axis, width, depth, trunking_type, part } => {
            w::section(ui, folded, full, TRUNKING, &i.name, "", false, |ui| {
                // The standard's sizes; a size of the run's own that is not among them comes first.
                let mut sizes = i.sizes.clone();
                let own = (width.0, depth.0);
                if !sizes.iter().any(|s| close(*s, own)) {
                    sizes.insert(0, own);
                }
                let words: Vec<String> = sizes.iter().map(|(w, d)| format!("{} \u{d7} {}", millimetres(*w), millimetres(*d))).collect();
                let opts: Vec<&str> = words.iter().map(String::as_str).collect();
                let mut k = sizes.iter().position(|s| close(*s, own)).unwrap_or(0);
                let before = k;
                let label = tr!("inspector.panel_page.size_w_d");
                let size_id = format!("ecad.{TRUNKING}.size");
                w::row(ui, label, |ui| Select::new(&mut k, &opts, label).author_id(&size_id).read_only(!ed.writable).show(ui));
                if k != before
                    && let Some((sw, sd)) = sizes.get(k)
                {
                    todo.push(("trunking", with("size", json!(format!("{sw}x{sd}")))));
                }
                if let Some(t) = type_rows(ui, ed, trunking_type) {
                    todo.push(("trunking", with("type", json!(t))));
                }
                fill(ui, ed, todo);
                run_rows(ui, ed, &format!("ecad.{TRUNKING}"), "trunking", from, *length, *axis, &axis_words, axis_index, axis_of, &with, todo);
                on(ui, ed, "trunking", todo);
                w::read(ui, tr!("inspector.panel_page.cut_length"), &format!("{} mm", millimetres(length.0)), &format!("ecad.{TRUNKING}.cut"));
                if let Some((field, t)) = ed.part(ui, &format!("ecad.{TRUNKING}.part"), part, &described, false) {
                    todo.push(("trunking", with(field, t)));
                }
            });
        }
        PanelItemKind::CutOut { at, shape } => {
            let size = cut_out_size(shape);
            w::section(ui, folded, full, CUTOUT, &i.name, &size, false, |ui| {
                let label = tr!("cables.list.size");
                if let Some(t) = w::row(ui, label, |ui| ed.entry(ui, label, &format!("ecad.{CUTOUT}.size"), &size, None, ui.available_width())) {
                    todo.push(("cutout", with("size", json!(t))));
                }
                let centre = [at.x.0, at.y.0];
                let label = tr!("inspector.panel_page.centre_x_y");
                if let Some(t) = w::row(ui, label, |ui| ed.entries(ui, label, &format!("ecad.{CUTOUT}.at"), &centre, "mm"))
                    && let Some(xy) = ed.mms(label, &t)
                {
                    todo.push(("cutout", with("at", json!(xy))));
                }
                fill(ui, ed, todo);
                on(ui, ed, "cutout", todo);
                let n = i.item.note.as_ref().map(|x| x.as_str().to_string()).unwrap_or_default();
                let label = tr!("commands.actions.note");
                if let Some(t) = w::row(ui, label, |ui| ed.entry(ui, label, &format!("ecad.{CUTOUT}.note"), &n, None, ui.available_width())) {
                    todo.push(("cutout", with("note", json!(t))));
                }
            });
        }
        PanelItemKind::FittedPlate { usage, at, size, part } => {
            let shown = format!("{} \u{d7} {}", millimetres(size.width.0), millimetres(size.height.0));
            w::section(ui, folded, full, FITTED_PLATE, &i.name, &shown, false, |ui| {
                let mut k = PlateUse::ALL.iter().position(|u| u == usage).unwrap_or(0);
                let words = PlateUse::ALL.iter().map(|u| use_word(*u)).collect::<Vec<_>>();
                let label = tr!("inspector.panel_page.use");
                let id = format!("ecad.{FITTED_PLATE}.use");
                if w::row(ui, label, |ui| Select::new(&mut k, &words, label).author_id(&id).read_only(!ed.writable).show(ui).changed())
                    && let Some(u) = PlateUse::WORDS.get(k)
                {
                    todo.push(("fittedplate", with("use", json!(u))));
                }
                let label = tr!("cables.list.size");
                let text = format!("{}x{}", millimetres(size.width.0), millimetres(size.height.0));
                if let Some(t) = w::row(ui, label, |ui| ed.entry(ui, label, &format!("ecad.{FITTED_PLATE}.size"), &text, None, ui.available_width()))
                {
                    todo.push(("fittedplate", with("size", json!(t))));
                }
                let centre = [at.x.0, at.y.0];
                let label = tr!("inspector.panel_page.centre_x_y");
                if let Some(t) = w::row(ui, label, |ui| ed.entries(ui, label, &format!("ecad.{FITTED_PLATE}.at"), &centre, "mm"))
                    && let Some(xy) = ed.mms(label, &t)
                {
                    todo.push(("fittedplate", with("at", json!(xy))));
                }
                let n = i.item.note.as_ref().map(|x| x.as_str().to_string()).unwrap_or_default();
                let label = tr!("commands.actions.note");
                if let Some(t) = w::row(ui, label, |ui| ed.entry(ui, label, &format!("ecad.{FITTED_PLATE}.note"), &n, None, ui.available_width())) {
                    todo.push(("fittedplate", with("note", json!(t))));
                }
                if let Some(d) = &i.drilling {
                    let id = format!("ecad.{FITTED_PLATE}.drilling");
                    if w::row(ui, tr!("commands.actions.drilling_drawing"), |ui| d.button(ui, &id, ed.writable)) {
                        todo.push(d.ask());
                    }
                }
                if let Some((field, t)) = ed.part(ui, &format!("ecad.{FITTED_PLATE}.part"), part, &described, true) {
                    todo.push(("fittedplate", with(field, t)));
                }
            });
        }
        // It is a device, and the Device card shows it ([`crate::panels::busbar`]).
        PanelItemKind::Busbar { .. } => {}
        PanelItemKind::Dimension { .. } => {
            let Some(v) = &i.dimension else { return };
            let summary = v.length.map(|l| format!("{} mm", ecad_electrical::panel::dimension_text(l))).unwrap_or_default();
            w::section(ui, folded, full, dimension::DIMENSION, &i.name, &summary, false, |ui| dimension::rows(ui, ed, &i.item, v, &with, todo));
        }
    }
}

/// The **Type** of a trunking run: a built-in one, or **Custom** and its name, typed below. The type as `trunking` takes it, once
/// one is picked or a name typed.
fn type_rows(ui: &mut egui::Ui, ed: &mut Ed<'_>, now: &TrunkingType) -> Option<String> {
    let name_id = format!("ecad.{TRUNKING}.type.name");
    let own = match now {
        TrunkingType::Custom(name) => name.as_str(),
        _ => "",
    };
    let custom = TrunkingType::BUILT_IN.len();
    let words = [
        tr!("commands.actions.slotted"),
        tr!("commands.actions.closed"),
        tr!("commands.actions.tray"),
        crate::text::label(ecad_model::registry::styles::CUSTOM),
    ];
    // Custom was picked and its name is not typed yet: the type is still the one it had.
    let naming = ed.edits.contains_key(&name_id);
    let before = TrunkingType::BUILT_IN.iter().position(|t| t == now && !naming).unwrap_or(custom);
    let mut k = before;
    let label = tr!("cables.editor.type");
    w::row(ui, label, |ui| Select::new(&mut k, &words, label).author_id(&format!("ecad.{TRUNKING}.type")).read_only(!ed.writable).show(ui));
    if k != before {
        ed.edits.remove(&name_id);
        if let Some(t) = TrunkingType::BUILT_IN.get(k) {
            return (t != now).then(|| t.to_string());
        }
        ed.focus = Some(name_id.clone());
    }
    if k != custom {
        return None;
    }
    let label = tr!("settings.custom_type.type_name");
    let typed = w::row(ui, label, |ui| ed.entry(ui, label, &name_id, own, None, ui.available_width()));
    typed.map(|name| format!("{}{name}", TrunkingType::CUSTOM))
}

/// The fill of trunking runs and cut-outs, and what lies on top.
fn fill_rows(
    ui: &mut egui::Ui, tab: &mut crate::inspector::shapes::ShapeTab, v: &crate::inspector::shapes::Picked, writable: bool, todo: &mut Vec<Do>,
) {
    if let Some(p) = crate::inspector::shapes::rows(tab, ui, v, writable).and_then(|p| serde_json::to_value(p).ok()) {
        todo.push(("modifyshapes", p));
    }
}

/// What a fitted plate is for, in the language shown.
fn use_word(u: PlateUse) -> &'static str {
    match u {
        PlateUse::Gland => tr!("inspector.panel_page.gland_plate"),
        PlateUse::Connector => tr!("inspector.panel_page.connector_plate"),
        PlateUse::Mounting => tr!("inspector.panel_page.side_mounting_plate"),
    }
}

/// A run's Length, Start X, Y and Axis rows.
#[allow(clippy::too_many_arguments)]
fn run_rows(
    ui: &mut egui::Ui, ed: &mut Ed<'_>, name: &str, cmd: &'static str, from: &ecad_model::objects::panel::FacePt,
    length: ecad_model::geometry::units::Mm, axis: Axis, axis_words: &[&str], axis_index: impl Fn(Axis) -> usize,
    axis_of: impl Fn(usize) -> &'static str, with: &dyn Fn(&str, Value) -> Value, todo: &mut Vec<Do>,
) {
    let label = tr!("cables.editor.length");
    if let Some(t) = w::row(ui, label, |ui| ed.entry(ui, label, &format!("{name}.length"), &millimetres(length.0), Some("mm"), ui.available_width()))
        && let Some(v) = ed.mm(label, &t)
    {
        todo.push((cmd, with("length", json!(v))));
    }
    let start = [from.x.0, from.y.0];
    let label = tr!("inspector.panel_page.start_x_y");
    if let Some(t) = w::row(ui, label, |ui| ed.entries(ui, label, &format!("{name}.from"), &start, "mm"))
        && let Some(xy) = ed.mms(label, &t)
    {
        todo.push((cmd, with("from", json!(xy))));
    }
    let at = axis_index(axis);
    if let Some(k) =
        w::row(ui, tr!("inspector.panel_page.axis"), |ui| w::segmented(ui, axis_words, Some(at), ed.writable, &format!("{name}.axis"), ""))
        && k != at
    {
        todo.push((cmd, with("axis", json!(axis_of(k)))));
    }
}
