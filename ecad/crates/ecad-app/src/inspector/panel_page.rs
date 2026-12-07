//! The right panel on a panel layout page. With nothing selected it shows the **Enclosure** section: the
//! location, the enclosure's outer size, its plate, its door (on or off, and its size), the page's scale and the
//! enclosure's part, then the **3D layout** section (`underlay_page`). With a rail, a trunking run or a cut-out selected it shows that item's section: a rail's
//! profile, length, start, axis, what it holds and its part; a run's size, type, cut length, fill against its
//! limit, the wires counted, the suggested size when it is over and its part; a cut-out's size, centre and note.
//!
//! Each committed edit is one command, one transaction: `enclosure {location, …}`, `pageprops {page, scale}`,
//! `rail {item, …}`, `trunking {item, …}` or `cutout {item, …}`. A refusal shows under the section in the
//! command's words.
//!
//! # Update map
//! The tab's copy ([`PanelView`]) is read again only when the project's change count moves, another page is
//! shown or the selection changes; the values being typed are dropped then.
//!
//! Excluded: dimensions and footprints (a footprint shows its device, a dimension has no section).

use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::panel::fill::Fill;
use ecad_engine::cad::Handle;
use ecad_model::Word;
use ecad_model::objects::panel::{Axis, CutOutShape, Enclosure, PanelItem, PanelItemKind, PartFields, RailProfile, Scale, TrunkingStyle};
use ecad_model::{PageId, PanelItemId};
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::tokens::space;
use eframe::egui;
use serde_json::{Value, json};

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// The sections' ids (their headers are named [`crate::inspector::widgets::section_name`] of them).
pub const ENCLOSURE: &str = "panel.enclosure";
pub const RAIL: &str = "panel.rail";
pub const TRUNKING: &str = "panel.trunking";
pub const CUTOUT: &str = "panel.cutout";
/// Accessible names of the rows; a row of several entries names each `<name>.0`, `<name>.1`….
pub const LOCATION: &str = "ecad.panel.enclosure.location";
pub const SIZE: &str = "ecad.panel.enclosure.size";
pub const PLATE: &str = "ecad.panel.plate.size";
pub const DOOR: &str = "ecad.panel.door";
pub const SCALE: &str = "ecad.panel.scale";
pub const PART: &str = "ecad.panel.enclosure.part";
/// A trunking run's fill pill, and its **Use …** button.
pub const FILL: &str = "ecad.panel.trunking.fill";
pub const USE_SUGGESTED: &str = "ecad.panel.trunking.suggested";
/// The refusal under a section.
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
    /// A trunking run's fill.
    pub fill: Option<Fill>,
    /// The standard's trunking sizes, width x depth in mm (a trunking run's Size choices).
    pub sizes: Vec<(f64, f64)>,
}

/// What the tab shows, and what it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelView {
    pub page: PageId,
    at: u64,
    selection: Vec<Handle>,
    /// The enclosure.
    pub id: ecad_model::EnclosureId,
    /// The enclosure's location code (`+CP1`).
    pub code: String,
    pub enclosure: Enclosure,
    pub scale: Scale,
    /// The rail, trunking run or cut-out selected; `None` with nothing selected.
    pub item: Option<ItemView>,
}

/// The tab's state.
#[derive(Debug, Default)]
pub struct PanelTab {
    pub view: Option<PanelView>,
    /// The values being typed, by accessible name.
    edits: BTreeMap<String, String>,
    pub error: Option<String>,
    pub folded: BTreeSet<String>,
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
    let doc = p.ledger.document();
    let ecad_model::PageKind::PanelLayout { enclosure: eid, scale } = doc.pages().get(&page)?.kind else { return None };
    let enclosure = doc.enclosures().get(&eid)?.clone();
    let mut items = BTreeSet::new();
    if !selection.is_empty() {
        let map = &p.pages.get(&page)?.map;
        for h in selection.iter().take(256) {
            match map.get(*h) {
                Some(Mapped::Panel(PanelObject::Item(i))) => {
                    items.insert(i);
                }
                _ => return None,
            }
        }
    }
    let item = match items.len() {
        0 => None,
        1 => {
            let id = items.into_iter().next()?;
            let it = doc.panel_items().get(&id)?.clone();
            if matches!(it.kind, PanelItemKind::Dimension { .. }) {
                return None;
            }
            let name = panel::checks::run_numbers(doc, eid)
                .into_iter()
                .find(|(i, _)| *i == id)
                .map_or_else(|| tr!("commands.actions.cut_out").to_string(), |(_, n)| n);
            let used = panel::rail_use(doc, id).map(|u| {
                tr!("inspector.panel_page.used_of_length_mm_n_devices", used = num(u.used), length = num(u.length), n = u.devices.to_string())
            });
            let fill = panel::fill::fills(doc, eid).into_iter().find(|f| f.run == id);
            let sizes = if matches!(it.kind, PanelItemKind::Trunking { .. }) { ecad_electrical::defaults::panel::sizes(doc) } else { Vec::new() };
            Some(ItemView { id, item: it, name, used, fill, sizes })
        }
        _ => return None,
    };
    Some(PanelView { page, at, selection: selection.to_vec(), id: eid, code: panel::checks::code(doc, &enclosure), enclosure, scale, item })
}

/// The header's words: `+CP1` and `Enclosure 600 × 800 × 250 mm`, or the item's name and what it is.
pub(crate) fn head_words(v: &PanelView) -> (String, String) {
    match &v.item {
        Some(i) => (i.name.clone(), ecad_electrical::panel::bom_description(&i.item.kind).unwrap_or_default()),
        None => (v.code.clone(), ecad_electrical::panel::enclosure_description(&v.enclosure)),
    }
}

/// Whether two sizes are the same to within a hundredth of a millimetre.
fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

/// A length as the panel shows it: `500`, `22.5`; never `-0`.
fn num(v: f64) -> String {
    // Adding zero turns a negative zero (an empty sum, a rounded -0.04) into zero.
    let r = (v * 10.0).round() / 10.0 + 0.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

fn part_text(t: &Option<ecad_model::objects::devices::PartText>) -> String {
    t.as_ref().map(|x| x.as_str().to_string()).unwrap_or_default()
}

/// What the tab asked for: a command and its JSON form.
type Do = (&'static str, Value);

/// The rows' editing: the values being typed and the edits committed this frame.
struct Ed<'a> {
    edits: &'a mut BTreeMap<String, String>,
    writable: bool,
    /// A typed value that does not read, in words: shown, and nothing runs.
    bad: Option<String>,
}

impl Ed<'_> {
    /// A text entry showing `current`, `unit` after it when given; `Some(text)` when an edit was committed (focus
    /// left with the text changed).
    fn entry(&mut self, ui: &mut egui::Ui, name: &str, current: &str, unit: Option<&str>, width: f32) -> Option<String> {
        let buf = self.edits.entry(name.to_string()).or_insert_with(|| current.to_string());
        let mut e = TextEntry::new(buf, name).width(width).read_only(!self.writable);
        if let Some(u) = unit {
            e = e.number(u);
        }
        let r = e.show(ui);
        let done = r.lost_focus() && buf.trim() != current.trim();
        let typed = buf.trim().to_string();
        if r.lost_focus() && !done {
            self.edits.remove(name);
        }
        done.then_some(typed)
    }

    /// Several entries in one row, committed together: `Some(texts)` when any of them was. An entry left as shown
    /// gives its exact value, not the rounded one it shows.
    fn entries(&mut self, ui: &mut egui::Ui, name: &str, current: &[f64], unit: &str) -> Option<Vec<String>> {
        let shown: Vec<String> = current.iter().map(|v| num(*v)).collect();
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
            any |= self.entry(ui, &format!("{name}.{k}"), c, Some(u), w).is_some();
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

    /// The three part rows (part number, maker, article number); `Some((field, text))` for the one changed.
    fn part(&mut self, ui: &mut egui::Ui, name: &str, part: &PartFields) -> Option<(&'static str, String)> {
        let mut out = None;
        for (label, field, value) in [
            (tr!("cables.editor.part_number"), "part_number", &part.part_number),
            (tr!("cables.editor.maker"), "maker", &part.manufacturer),
            (tr!("library.draft.article_number"), "article_number", &part.article_number),
        ] {
            let current = part_text(value);
            if let Some(t) = w::row(ui, label, |ui| self.entry(ui, &format!("{name}.{field}"), &current, None, ui.available_width())) {
                out = Some((field, t));
            }
        }
        out
    }
}

/// Draw the tab.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &PanelView, writable: bool, full: egui::Rangef) {
    let mut todo: Vec<Do> = Vec::new();
    let tab = &mut t.settings.panel_tab;
    let mut folded = std::mem::take(&mut tab.folded);
    let error = tab.error.clone();
    let mut ed = Ed { edits: &mut tab.edits, writable, bad: None };
    match &v.item {
        None => enclosure(ui, &mut ed, &mut folded, full, v, &mut todo),
        Some(i) => item(ui, &mut ed, &mut folded, full, i, &mut todo),
    }
    if let Some(bad) = ed.bad.take() {
        let tab = &mut t.settings.panel_tab;
        tab.error = Some(bad);
        tab.edits.clear();
        todo.clear();
    }
    if let Some(e) = &error {
        ui.add_space(space::S);
        ui.add(egui::Label::new(w::rich(ui, e, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, ERROR));
    }
    t.settings.panel_tab.folded = folded;
    for (cmd, params) in todo {
        let r = t.run_value(cmd, params);
        let tab = &mut t.settings.panel_tab;
        tab.error = r.err().map(|e| e.to_string());
        tab.edits.clear();
    }
    if v.item.is_none() {
        crate::inspector::underlay_page::export_section(t, ui, &v.code, writable, full);
    }
}

fn enclosure(ui: &mut egui::Ui, ed: &mut Ed<'_>, folded: &mut BTreeSet<String>, full: egui::Rangef, v: &PanelView, todo: &mut Vec<Do>) {
    let e = &v.enclosure;
    let summary = format!("{} \u{d7} {} \u{d7} {}", num(e.size.width.0), num(e.size.height.0), num(e.size.depth.0));
    let code = v.code.clone();
    let with = |key: &str, value: Value| {
        let mut j = json!({"location": code});
        j[key] = value;
        j
    };
    w::section(ui, folded, full, ENCLOSURE, tr!("inspector.panel_page.enclosure"), &summary, false, |ui| {
        w::read(ui, tr!("cables.editor.location"), &v.code, LOCATION);
        let size = [e.size.width.0, e.size.height.0, e.size.depth.0];
        if let Some(t) = w::row(ui, tr!("inspector.panel_page.w_h_d"), |ui| ed.entries(ui, SIZE, &size, "mm")) {
            todo.push(("enclosure", with("size", json!(t.join("x")))));
        }
        let plate = [e.plate.width.0, e.plate.height.0];
        if let Some(t) = w::row(ui, tr!("inspector.panel_page.plate_w_h"), |ui| ed.entries(ui, PLATE, &plate, "mm")) {
            todo.push(("enclosure", with("plate", json!(t.join("x")))));
        }
        let mut on = e.door.is_some();
        let toggled = w::row(ui, tr!("inspector.panel_page.door"), |ui| Toggle::new(&mut on, DOOR).read_only(!ed.writable).show(ui).changed());
        if toggled {
            let door = if on { format!("{}x{}", num(e.size.width.0), num(e.size.height.0)) } else { "none".to_string() };
            todo.push(("enclosure", with("door", json!(door))));
        }
        if let Some(d) = e.door {
            let door = [d.width.0, d.height.0];
            if let Some(t) = w::row(ui, tr!("inspector.panel_page.door_w_h"), |ui| ed.entries(ui, &format!("{DOOR}.size"), &door, "mm")) {
                todo.push(("enclosure", with("door", json!(t.join("x")))));
            }
        }
        let mut k = Scale::ALL.iter().position(|s| *s == v.scale).unwrap_or(0);
        let picked = w::row(ui, tr!("publish.scale"), |ui| Select::new(&mut k, Scale::WORDS, SCALE).read_only(!ed.writable).show(ui).changed());
        if picked && let Some(s) = Scale::WORDS.get(k) {
            todo.push(("pageprops", json!({"page": v.page.hex(), "scale": s})));
        }
        if let Some((field, t)) = ed.part(ui, PART, &e.part) {
            todo.push(("enclosure", with(field, json!(t))));
        }
    });
}

fn item(ui: &mut egui::Ui, ed: &mut Ed<'_>, folded: &mut BTreeSet<String>, full: egui::Rangef, i: &ItemView, todo: &mut Vec<Do>) {
    let id = i.id.hex();
    let with = |key: &str, value: Value| {
        let mut j = json!({"item": id});
        j[key] = value;
        j
    };
    let axis_words = [tr!("commands.actions.horizontal"), tr!("commands.actions.vertical")];
    let axis_index = |a: Axis| usize::from(a == Axis::Vertical);
    let axis_of = |k: usize| if k == 1 { "vertical" } else { "horizontal" };
    match &i.item.kind {
        PanelItemKind::Rail { from, length, axis, profile, part } => {
            w::section(ui, folded, full, RAIL, &i.name, i.used.as_deref().unwrap_or_default(), false, |ui| {
                let mut k = RailProfile::ALL.iter().position(|p| p == profile).unwrap_or(0);
                let shown: Vec<&str> = RailProfile::ALL.iter().map(|p| ecad_electrical::panel::profile_text(*p)).collect();
                if w::row(ui, tr!("inspector.panel_page.profile"), |ui| {
                    Select::new(&mut k, &shown, &format!("ecad.{RAIL}.profile")).read_only(!ed.writable).show(ui).changed()
                }) && let Some(p) = RailProfile::WORDS.get(k)
                {
                    todo.push(("rail", with("profile", json!(p))));
                }
                run_rows(ui, ed, &format!("ecad.{RAIL}"), "rail", from, *length, *axis, &axis_words, axis_index, axis_of, &with, todo);
                if let Some(u) = &i.used {
                    w::read(ui, tr!("reports.headers.used"), u, &format!("ecad.{RAIL}.used"));
                }
                if let Some((field, t)) = ed.part(ui, &format!("ecad.{RAIL}.part"), part) {
                    todo.push(("rail", with(field, json!(t))));
                }
            });
        }
        PanelItemKind::Trunking { from, length, axis, width, depth, style, fill_limit, part } => {
            let summary = i.fill.as_ref().and_then(|f| f.percent).map(|p| format!("{p} %")).unwrap_or_default();
            w::section(ui, folded, full, TRUNKING, &i.name, &summary, false, |ui| {
                // The standard's sizes; a size of the run's own that is not among them comes first.
                let mut sizes = i.sizes.clone();
                let own = (width.0, depth.0);
                if !sizes.iter().any(|s| close(*s, own)) {
                    sizes.insert(0, own);
                }
                let words: Vec<String> = sizes.iter().map(|(w, d)| format!("{} \u{d7} {}", num(*w), num(*d))).collect();
                let opts: Vec<&str> = words.iter().map(String::as_str).collect();
                let mut k = sizes.iter().position(|s| close(*s, own)).unwrap_or(0);
                let before = k;
                w::row(ui, tr!("inspector.panel_page.size_w_d"), |ui| {
                    Select::new(&mut k, &opts, &format!("ecad.{TRUNKING}.size")).read_only(!ed.writable).show(ui)
                });
                if k != before
                    && let Some((sw, sd)) = sizes.get(k)
                {
                    todo.push(("trunking", with("size", json!(format!("{sw}x{sd}")))));
                }
                let styles = [tr!("commands.actions.slotted"), tr!("commands.actions.closed"), tr!("commands.actions.tray")];
                let at = TrunkingStyle::ALL.iter().position(|s| s == style);
                if let Some(k) =
                    w::row(ui, tr!("cables.editor.type"), |ui| w::segmented(ui, &styles, at, ed.writable, &format!("ecad.{TRUNKING}.type"), ""))
                    && Some(k) != at
                    && let Some(s) = TrunkingStyle::WORDS.get(k)
                {
                    todo.push(("trunking", with("style", json!(s))));
                }
                run_rows(ui, ed, &format!("ecad.{TRUNKING}"), "trunking", from, *length, *axis, &axis_words, axis_index, axis_of, &with, todo);
                w::read(ui, tr!("inspector.panel_page.cut_length"), &format!("{} mm", num(length.0)), &format!("ecad.{TRUNKING}.cut"));
                if let Some(f) = &i.fill {
                    let words = match f.percent {
                        Some(p) => tr!("inspector.panel_page.p_of_limit", p = p.to_string(), limit = num(f.limit)),
                        None => tr!("inspector.panel_page.no_data").to_string(),
                    };
                    w::row(ui, tr!("inspector.panel_page.fill"), |ui| {
                        let r = w::status_pill(ui, !f.is_over(), &words, "", FILL);
                        if f.percent.is_none() {
                            r.on_hover_text(tr!("inspector.panel_page.type_outer_diameters_in_standards_panel"));
                        }
                    });
                    let wires = tr!("inspector.panel_page.n_wires", n = f.wires.len().to_string());
                    w::read(ui, tr!("devices.renumber_dialog.wires"), &wires, &format!("ecad.{TRUNKING}.wires"));
                    if let Some((sw, sd)) = f.suggested {
                        let label = tr!("inspector.panel_page.use_w_d", w = num(sw), d = num(sd));
                        let r = w::row(ui, "", |ui| w::button(ui, &label, true, (!ed.writable).then_some("")));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ed.writable, USE_SUGGESTED));
                        if r.clicked() && ed.writable {
                            todo.push(("trunking", with("size", json!(format!("{}x{}", num(sw), num(sd))))));
                        }
                    }
                }
                let limit = fill_limit.map(|p| num(p.0)).unwrap_or_default();
                if let Some(t) = w::row(ui, tr!("inspector.panel_page.fill_limit"), |ui| {
                    ed.entry(ui, &format!("ecad.{TRUNKING}.limit"), &limit, Some("%"), ui.available_width())
                }) {
                    // Empty takes the standard's (0).
                    let v = if t.is_empty() {
                        Some(0.0)
                    } else {
                        ed.number(tr!("inspector.panel_page.fill_limit"), tr!("inspector.panel_page.per_cent"), &t)
                    };
                    if let Some(v) = v {
                        todo.push(("trunking", with("fill_limit", json!(v))));
                    }
                }
                if let Some((field, t)) = ed.part(ui, &format!("ecad.{TRUNKING}.part"), part) {
                    todo.push(("trunking", with(field, json!(t))));
                }
            });
        }
        PanelItemKind::CutOut { at, shape, note } => {
            let size = match shape {
                CutOutShape::Rect { width, height } => format!("{}x{}", num(width.0), num(height.0)),
                CutOutShape::Round { diameter } => num(diameter.0),
            };
            w::section(ui, folded, full, CUTOUT, &i.name, &size, false, |ui| {
                if let Some(t) =
                    w::row(ui, tr!("cables.list.size"), |ui| ed.entry(ui, &format!("ecad.{CUTOUT}.size"), &size, None, ui.available_width()))
                {
                    todo.push(("cutout", with("size", json!(t))));
                }
                let centre = [at.x.0, at.y.0];
                if let Some(t) = w::row(ui, tr!("inspector.panel_page.centre_x_y"), |ui| ed.entries(ui, &format!("ecad.{CUTOUT}.at"), &centre, "mm"))
                    && let Some(xy) = ed.mms(tr!("inspector.panel_page.centre_x_y"), &t)
                {
                    todo.push(("cutout", with("at", json!(xy))));
                }
                let n = note.as_ref().map(|x| x.as_str().to_string()).unwrap_or_default();
                if let Some(t) =
                    w::row(ui, tr!("commands.actions.note"), |ui| ed.entry(ui, &format!("ecad.{CUTOUT}.note"), &n, None, ui.available_width()))
                {
                    todo.push(("cutout", with("note", json!(t))));
                }
            });
        }
        PanelItemKind::Dimension { .. } => {}
    }
}

/// A run's Length, Start X, Y and Axis rows.
#[allow(clippy::too_many_arguments)]
fn run_rows(
    ui: &mut egui::Ui, ed: &mut Ed<'_>, name: &str, cmd: &'static str, from: &ecad_model::objects::panel::FacePt,
    length: ecad_model::geometry::units::Mm, axis: Axis, axis_words: &[&str], axis_index: impl Fn(Axis) -> usize,
    axis_of: impl Fn(usize) -> &'static str, with: &dyn Fn(&str, Value) -> Value, todo: &mut Vec<Do>,
) {
    if let Some(t) =
        w::row(ui, tr!("cables.editor.length"), |ui| ed.entry(ui, &format!("{name}.length"), &num(length.0), Some("mm"), ui.available_width()))
        && let Some(v) = ed.mm(tr!("cables.editor.length"), &t)
    {
        todo.push((cmd, with("length", json!(v))));
    }
    let start = [from.x.0, from.y.0];
    if let Some(t) = w::row(ui, tr!("inspector.panel_page.start_x_y"), |ui| ed.entries(ui, &format!("{name}.from"), &start, "mm"))
        && let Some(xy) = ed.mms(tr!("inspector.panel_page.start_x_y"), &t)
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
