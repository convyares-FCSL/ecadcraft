//! The right panel's parts for a drawing from 3D: on a panel layout page with nothing selected, the **3D layout**
//! section (export the enclosure for 3D, place the drawing that comes back); on a page with a drawing from 3D
//! and nothing selected, its **Drawing from 3D** section (status, files, scale, crop, what it skipped).
//!
//! Each action is one command: `panelexport {location, path}` (records nothing), `underlay {location, path}`,
//! `reloadunderlay {page}` and `modifyunderlay {page, …}` (one transaction each). A refusal shows under the
//! section in the command's words; a done action's message shows under the section of the page it belongs to
//! (an export's on the panel layout page, a placing's on the drawing's new page, a reload's on its page),
//! wrapped so it reads whole. The status is a status pill: ok when current, neutral when changed or lines only,
//! a warning otherwise.
//!
//! # Update map
//! The section's copy ([`UnderlayView`]) is read again when the project's change count moves or another page is
//! shown; its status reads the files on disk then. **Reload** reads them again on request.
//!
//! Excluded: picking devices on the drawing (the wheel's), the commands' rules (`ecad_engine::underlay`).

use std::collections::{BTreeMap, BTreeSet};

use cadcraft_ui_egui::i18n;
use ecad_electrical::panel::underlay::{SCALES, Status, drawing_scale, scale_words};
use ecad_model::{PageId, Underlay};
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::tokens::space;
use eframe::egui;
use serde_json::{Value, json};

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// The sections' ids.
pub const EXPORT: &str = "panel.export3d";
pub const UNDERLAY: &str = "underlay";
/// Accessible names of the rows.
pub const EXPORT_PATH: &str = "ecad.panel.export3d.path";
pub const EXPORT_GO: &str = "ecad.panel.export3d.go";
pub const EXPORT_RESULT: &str = "ecad.panel.export3d.result";
pub const RESULT: &str = "ecad.underlay.result";
pub const PLACE_PATH: &str = "ecad.underlay.path";
pub const PLACE: &str = "ecad.underlay.place";
pub const STATUS: &str = "ecad.underlay.status";
pub const RELOAD: &str = "ecad.underlay.reload";
pub const SOURCE: &str = "ecad.underlay.source";
pub const MAP: &str = "ecad.underlay.map";
pub const BUILT_FROM: &str = "ecad.underlay.built_from";
pub const DEVICES: &str = "ecad.underlay.devices";
pub const SCALE: &str = "ecad.underlay.scale";
pub const DRAWING_SCALE: &str = "ecad.underlay.drawing_scale";
pub const CROP: &str = "ecad.underlay.crop";
pub const SKIPPED: &str = "ecad.underlay.skipped";
pub const CHANGES: &str = "ecad.underlay.changes";
pub const ERROR: &str = "ecad.underlay.error";

/// A drawing from 3D as its section shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct UnderlayView {
    pub page: PageId,
    at: u64,
    pub underlay: Underlay,
    pub status: Status,
    /// The status as the page shows it; empty when current.
    pub words: String,
    /// How many devices its map shows.
    pub devices: usize,
    /// What its DXF holds that is not drawn, in words.
    pub skipped: String,
    /// What changed since the map was built, by tag.
    pub changes: Vec<String>,
}

/// The sections' state.
#[derive(Debug, Default)]
pub struct UnderlayTab {
    pub view: Option<UnderlayView>,
    /// The values being typed, by accessible name.
    edits: BTreeMap<String, String>,
    pub error: Option<String>,
    /// The last action's message, and the page it shows on.
    pub result: Option<(PageId, String)>,
    pub folded: BTreeSet<String>,
}

/// The section's copy for the open page, when it has a drawing from 3D and nothing is selected.
pub fn current(t: &mut App) -> Option<UnderlayView> {
    let page = t.panel.active?;
    if !t.cad.session.selection().is_empty() {
        return None;
    }
    let p = t.project.clone()?;
    let at = p.read(&mut t.cad.session, |p, _| p.change_count()).ok()?;
    let tab = &mut t.settings.underlay_tab;
    if !tab.view.as_ref().is_some_and(|v| v.page == page && v.at == at) {
        let view = p.read(&mut t.cad.session, |p, _| read(p, page, at)).ok().flatten();
        let tab = &mut t.settings.underlay_tab;
        tab.edits.clear();
        if tab.view.as_ref().map(|v| v.page) != view.as_ref().map(|v| v.page) {
            tab.error = None;
        }
        tab.view = view;
    }
    t.settings.underlay_tab.view.clone()
}

fn read(p: &ecad_engine::Project, page: PageId, at: u64) -> Option<UnderlayView> {
    let doc = p.ledger.document();
    let (_, u) = doc.underlay_on(page)?;
    // One export of the enclosure gives both; a file status comes first, so the changes are worked out on their own then.
    let (status, changes) = ecad_engine::underlay::commands::status_and_changes_of(p, u);
    let changes = if matches!(status, Status::Changed | Status::Missing | Status::MapMissing) {
        ecad_electrical::panel::underlay::changes(doc, u)
    } else {
        changes
    };
    let words = shown(&status, u.map.as_ref().and_then(|m| m.made_by.as_ref()).map(ToString::to_string));
    let devices = u.map.as_ref().map_or(0, |m| m.views.iter().flat_map(|v| v.devices.iter().map(|d| d.id)).collect::<BTreeSet<_>>().len());
    let skipped = match ecad_engine::underlay::cache::get(&u.dxf) {
        Some(Ok(r)) => r.skipped_words(),
        _ => String::new(),
    };
    Some(UnderlayView { page, at, underlay: u.clone(), status, words, devices, skipped, changes })
}

/// The status as the page shows it, in the person's language (the same words as [`Status::words`]); empty when
/// current.
fn shown(s: &Status, made_by: Option<String>) -> String {
    let n = |n: usize| [("n", n.to_string())];
    match s {
        Status::Current => String::new(),
        Status::Changed => match made_by {
            Some(m) => i18n::format("Changed in {program}", &[("program", m)]),
            None => i18n::t("Changed in the 3D program").to_string(),
        },
        Status::Missing => i18n::t("File missing; showing the kept copy").to_string(),
        Status::MapMissing => i18n::t("Map file missing; showing the kept map").to_string(),
        Status::EnclosureGone => i18n::t("Out of date: its enclosure is gone").to_string(),
        Status::Unchecked => i18n::t("Cannot be checked: the enclosure is too large to export").to_string(),
        Status::OutOfDate { devices: 0 } => i18n::t("Out of date: the panel changed").to_string(),
        Status::OutOfDate { devices: 1 } => i18n::t("Out of date: 1 device changed").to_string(),
        Status::OutOfDate { devices } => i18n::format("Out of date: {n} devices changed", &n(*devices)),
        Status::UnknownDevices(t) if t.len() == 1 => i18n::t("1 device not in the project").to_string(),
        Status::UnknownDevices(t) => i18n::format("{n} devices not in the project", &n(t.len())),
        Status::LinesOnly => i18n::t("Lines only").to_string(),
        Status::FromData => i18n::t("Placed from data").to_string(),
    }
}

/// The status pill's tone: ok when current, neutral when the files changed or it has no map, else a warning.
pub(crate) fn tone(s: &Status) -> ecad_widgets::prim::Tone {
    use ecad_widgets::prim::Tone;
    match s {
        Status::Current => Tone::Ok,
        Status::Changed | Status::LinesOnly | Status::FromData => Tone::Neutral,
        _ => Tone::Warning,
    }
}

/// The header's words: the page's drawing and its status.
pub(crate) fn head_words(v: &UnderlayView) -> (String, String) {
    (i18n::t("Drawing from 3D").to_string(), if v.words.is_empty() { i18n::t("Current").to_string() } else { v.words.clone() })
}

/// A text entry showing `current`; `Some(text)` when an edit was committed (focus left with the text changed).
fn entry(edits: &mut BTreeMap<String, String>, ui: &mut egui::Ui, name: &str, current: &str, hint: &str, writable: bool) -> Option<String> {
    let buf = edits.entry(name.to_string()).or_insert_with(|| current.to_string());
    let r = TextEntry::new(buf, name).hint(hint).width(ui.available_width()).read_only(!writable).show(ui);
    let done = r.lost_focus() && buf.trim() != current.trim();
    let typed = buf.trim().to_string();
    if r.lost_focus() && !done {
        edits.remove(name);
    }
    done.then_some(typed)
}

/// A text entry kept as typed (a path to act on with a button): its text now.
fn kept_entry(edits: &mut BTreeMap<String, String>, ui: &mut egui::Ui, name: &str, default: &str, writable: bool) -> String {
    let buf = edits.entry(name.to_string()).or_insert_with(|| default.to_string());
    TextEntry::new(buf, name).width(ui.available_width()).read_only(!writable).show(ui);
    buf.trim().to_string()
}

/// A done action's message, wrapped under the section so it reads whole.
fn result_line(ui: &mut egui::Ui, r: &str, name: &str) {
    ui.add_space(space::S);
    ui.add(egui::Label::new(w::rich(ui, r, ecad_widgets::tokens::ui_type::SMALL, w::text_2())).wrap())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
}

fn error_line(ui: &mut egui::Ui, e: &str) {
    ui.add_space(space::S);
    ui.add(egui::Label::new(w::rich(ui, e, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, ERROR));
}

/// Run the asked command; its message as the result (on the page its reply names, else the page shown), or its
/// refusal as the error.
fn run(t: &mut App, todo: Option<(&'static str, Value)>) {
    let Some((cmd, params)) = todo else { return };
    let r = t.run_value(cmd, params);
    let shown = t.panel.active;
    let tab = &mut t.settings.underlay_tab;
    match r {
        Ok(v) => {
            tab.error = None;
            let page = v.get("page").and_then(|p| serde_json::from_value::<PageId>(p.clone()).ok()).or(shown);
            // The engine's fixed words are shown in the person's language.
            let message = v.get("message").and_then(Value::as_str).map(|m| {
                if m == ecad_engine::underlay::commands::UNCHANGED {
                    i18n::t(ecad_engine::underlay::commands::UNCHANGED).to_string()
                } else {
                    m.to_string()
                }
            });
            tab.result = page.zip(message);
        }
        Err(e) => tab.error = Some(e.to_string()),
    }
    tab.view = None;
}

/// The **3D layout** section of enclosure `code` (`+CP1`) on a panel layout page: export it, place its drawing.
pub fn export_section(t: &mut App, ui: &mut egui::Ui, code: &str, writable: bool, full: egui::Rangef) {
    let folder = t
        .project
        .clone()
        .and_then(|p| p.read(&mut t.cad.session, |p, _| p.path.clone()).ok().flatten())
        .and_then(|path| std::path::Path::new(&path).parent().map(|f| f.display().to_string()))
        .unwrap_or_default();
    let join = |name: String| if folder.is_empty() { name } else { format!("{folder}/{name}") };
    let tab = &mut t.settings.underlay_tab;
    let mut folded = std::mem::take(&mut tab.folded);
    let mut todo = None;
    let error = tab.error.clone();
    let result = tab.result.clone().filter(|(p, _)| Some(*p) == t.panel.active).map(|(_, r)| r);
    w::section(ui, &mut folded, full, EXPORT, i18n::t("3D layout"), "", false, |ui| {
        let path = w::row(ui, i18n::t("File"), |ui| kept_entry(&mut tab.edits, ui, EXPORT_PATH, &join(format!("{code}.panel.json")), true));
        let go = w::row(ui, "", |ui| w::button(ui, i18n::t("Export for 3D"), false, None));
        go.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, EXPORT_GO));
        if go.clicked() {
            todo = Some(("panelexport", json!({"location": code, "path": path})));
        }
        let dxf = w::row(ui, i18n::t("Drawing"), |ui| kept_entry(&mut tab.edits, ui, PLACE_PATH, &join(format!("{code}.dxf")), writable));
        let why = (!writable).then_some(i18n::t("The project is read-only."));
        let place = w::row(ui, "", |ui| w::button(ui, i18n::t("Place drawing from 3D"), false, why));
        place.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, PLACE));
        if place.clicked() && writable {
            todo = Some(("underlay", json!({"location": code, "path": dxf})));
        }
    });
    if let Some(r) = &result {
        result_line(ui, r, EXPORT_RESULT);
    }
    if let Some(e) = &error {
        error_line(ui, e);
    }
    t.settings.underlay_tab.folded = folded;
    run(t, todo);
}

/// The **Drawing from 3D** section of the page's underlay.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &UnderlayView, writable: bool, full: egui::Rangef) {
    let tab = &mut t.settings.underlay_tab;
    let mut folded = std::mem::take(&mut tab.folded);
    let error = tab.error.clone();
    let result = tab.result.clone().filter(|(p, _)| *p == v.page).map(|(_, r)| r);
    let mut todo: Option<(&'static str, Value)> = None;
    let page = v.page.hex();
    let u = &v.underlay;
    let shown_scale = drawing_scale(u).map(scale_words);
    let summary = shown_scale.clone().unwrap_or_else(|| scale_words(u.scale));
    w::section(ui, &mut folded, full, UNDERLAY, i18n::t("Drawing from 3D"), &summary, false, |ui| {
        let (_, words) = head_words(v);
        w::row(ui, i18n::t("Status"), |ui| ecad_widgets::panel::status_pill(ui, tone(&v.status), &words, STATUS));
        if u.source.is_some() {
            let why = (!writable).then_some(i18n::t("The project is read-only."));
            let r = w::row(ui, "", |ui| w::button(ui, i18n::t("Reload"), matches!(v.status, Status::Changed), why));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, RELOAD));
            if r.clicked() && writable {
                todo = Some(("reloadunderlay", json!({"page": page})));
            }
        }
        let source = u.source.as_ref().map(ToString::to_string).unwrap_or_default();
        if let Some(t) = w::row(ui, i18n::t("DXF"), |ui| entry(&mut tab.edits, ui, SOURCE, &source, "", writable)) {
            todo = Some(("modifyunderlay", json!({"page": page, "dxf_path": t})));
        }
        let map = u.map_source.as_ref().map(ToString::to_string).unwrap_or_default();
        if let Some(t) = w::row(ui, i18n::t("Map"), |ui| entry(&mut tab.edits, ui, MAP, &map, i18n::t("next to the DXF"), writable)) {
            todo = Some(("modifyunderlay", json!({"page": page, "map_path": t})));
        }
        if let Some(m) = &u.map {
            let hex = m.built_from.hex();
            w::read(ui, i18n::t("Built from"), &i18n::format("export {fingerprint}", &[("fingerprint", hex.chars().take(8).collect())]), BUILT_FROM);
            w::read(ui, i18n::t("Devices"), &v.devices.to_string(), DEVICES);
        }
        if let Some(s) = &shown_scale {
            w::read(ui, i18n::t("Drawing scale"), s, DRAWING_SCALE);
        }
        let mut words: Vec<String> = SCALES.iter().map(|s| scale_words(*s)).collect();
        let mut k = SCALES.iter().position(|s| (s - u.scale).abs() < 1e-9).unwrap_or_else(|| {
            words.insert(0, scale_words(u.scale));
            0
        });
        let shift = words.len() - SCALES.len();
        let opts: Vec<&str> = words.iter().map(String::as_str).collect();
        if w::row(ui, i18n::t("Scale"), |ui| Select::new(&mut k, &opts, SCALE).read_only(!writable).show(ui).changed())
            && let Some(s) = k.checked_sub(shift).and_then(|i| SCALES.get(i))
        {
            todo = Some(("modifyunderlay", json!({"page": page, "scale": s})));
        }
        let mut crop = u.crop;
        if w::row(ui, i18n::t("Crop"), |ui| Toggle::new(&mut crop, CROP).read_only(!writable).show(ui).changed()) {
            todo = Some(("modifyunderlay", json!({"page": page, "crop": crop})));
        }
        if !v.skipped.is_empty() {
            w::read(ui, i18n::t("Skipped"), &v.skipped, SKIPPED);
        }
        if !v.changes.is_empty() {
            w::read(ui, i18n::t("Changes"), &v.changes.join("; "), CHANGES);
        }
    });
    if let Some(r) = &result {
        result_line(ui, r, RESULT);
    }
    if let Some(e) = &error {
        error_line(ui, e);
    }
    t.settings.underlay_tab.folded = folded;
    run(t, todo);
}
