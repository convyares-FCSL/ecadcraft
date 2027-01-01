//! The Page card's **Background** section, on any page with a background drawing: the file it came from, its scale, what of
//! it is not drawn, and Delete. Choosing the file is Image's neighbour in the Draw tools ([`App::choose_background`]).
//!
//! Each action is one command (`underlay {path}`, `modifyunderlay {page, scale}`, `deleteunderlay {page}`), and one
//! transaction. A refusal shows under the section, or beside the ribbon when it was asked there.
//!
//! # Update map
//! The section's copy ([`BackgroundView`]) is read again when the project's change count moves or another page is shown.
//!
//! Excluded: the commands' rules (`ecad_engine::underlay`).

use ecad_text_macros::tr;

use ecad_electrical::panel::underlay::{check_page, scale_words, scales};
use ecad_model::{PageId, Underlay};
use ecad_widgets::control::Select;
use ecad_widgets::tokens::space;
use eframe::egui;
use serde_json::{Value, json};

use crate::error::AppError;
use crate::inspector::widgets as w;
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// The section's id.
pub const BACKGROUND: &str = "background";
/// Stable ids (author ids) of the rows.
pub const SOURCE: &str = "ecad.background.source";
pub const SCALE: &str = "ecad.background.scale";
pub const SKIPPED: &str = "ecad.background.skipped";
pub const DELETE: &str = "ecad.background.delete";
pub const ERROR: &str = "ecad.background.error";

/// A background drawing as its section shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundView {
    page: PageId,
    at: u64,
    underlay: Underlay,
    /// What its DXF holds that is not drawn, in words.
    skipped: String,
    /// The scales the project's libraries offer.
    scales: Vec<f64>,
}

/// The section's state.
#[derive(Debug, Default)]
pub struct BackgroundTab {
    view: Option<BackgroundView>,
    /// How high the section was when it was last drawn at a card's foot.
    foot: f32,
    pub error: Option<String>,
}

/// The section's copy for the open page, when it has a background drawing.
pub(crate) fn current(t: &mut App) -> Option<BackgroundView> {
    let page = t.panel.active?;
    let p = t.project.clone()?;
    let kept = t.settings.background.view.clone();
    let view = p
        .read(&mut t.cad.session, |p, _| {
            let at = p.change_count();
            if kept.as_ref().is_some_and(|v| v.page == page && v.at == at) {
                return kept;
            }
            let (_, u) = p.ledger.document().underlay_on(page)?;
            let skipped = ecad_engine::underlay::commands::skipped_words(p, page, &u.dxf);
            Some(BackgroundView { page, at, underlay: u.clone(), skipped, scales: scales(p.ledger.document()) })
        })
        .ok()
        .flatten();
    let tab = &mut t.settings.background;
    if tab.view != view {
        tab.error = None;
        tab.view.clone_from(&view);
    }
    view
}

/// The section at the foot of `rect`, for a card whose own content scrolls by itself; the room left above it.
pub(crate) fn foot(t: &mut App, ui: &mut egui::Ui, rect: egui::Rect) -> egui::Rect {
    let Some(v) = current(t) else { return rect };
    let writable = t.project_open() && t.writable();
    let top = rect.bottom() - t.settings.background.foot.min(rect.height() / 2.0);
    let room = egui::Rect::from_min_max(egui::pos2(rect.left() + space::L, top), egui::pos2(rect.right() - space::L, rect.bottom()));
    let mut high = 0.0;
    super::in_scroll(ui, room, "ecad.background.foot", |ui| {
        show(t, ui, &v, writable, rect.x_range());
        high = ui.min_rect().height();
    });
    // Drawn at its last height: when that was another, once more.
    if (t.settings.background.foot - high).abs() > 0.5 {
        t.settings.background.foot = high;
        ui.ctx().request_repaint();
    }
    rect.with_max_y(top)
}

/// The section, under the page's own.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, v: &BackgroundView, writable: bool, full: egui::Rangef) {
    let mut folded = std::mem::take(&mut t.settings.inspector.folded);
    let mut todo: Option<(&'static str, Value)> = None;
    let page = v.page.hex();
    let u = &v.underlay;
    w::section(ui, &mut folded, full, BACKGROUND, tr!("inspector.background.title"), &scale_words(u.scale), false, |ui| {
        let source = u.source.as_ref().map_or_else(|| tr!("inspector.background.placed_from_data").to_string(), ToString::to_string);
        w::read(ui, tr!("developer.debugger.file"), &source, SOURCE);
        let mut words: Vec<String> = v.scales.iter().map(|s| scale_words(*s)).collect();
        let mut k = v.scales.iter().position(|s| (s - u.scale).abs() < 1e-9).unwrap_or_else(|| {
            words.insert(0, scale_words(u.scale));
            0
        });
        let shift = words.len() - v.scales.len();
        let opts: Vec<&str> = words.iter().map(String::as_str).collect();
        let label = tr!("publish.scale");
        if w::row(ui, label, |ui| Select::new(&mut k, &opts, label).author_id(SCALE).read_only(!writable).show(ui).changed())
            && let Some(s) = k.checked_sub(shift).and_then(|i| v.scales.get(i)).copied()
        {
            todo = Some(("modifyunderlay", json!({"page": page, "scale": s})));
        }
        if !v.skipped.is_empty() {
            w::read(ui, tr!("inspector.background.skipped"), &v.skipped, SKIPPED);
        }
        let button = ecad_widgets::prim::Button::new(tr!("commands.actions.delete")).small();
        let button = if writable { button } else { button.disabled(crate::text::label(crate::commands::actions::READ_ONLY)) };
        let r = ui.add(button);
        ecad_widgets::prim::author_id(&r, DELETE);
        if r.clicked() {
            todo = Some(("deleteunderlay", json!({"page": page})));
        }
    });
    if let Some(e) = &t.settings.background.error {
        ui.add_space(space::S);
        let words = w::rich(ui, e, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error));
        let l = ui.add(egui::Label::new(words).wrap());
        ecad_widgets::prim::author_id(&l, ERROR);
    }
    t.settings.inspector.folded = folded;
    if let Some((command, params)) = todo {
        t.settings.background.error = t.run_value(command, params).err().map(|e| e.to_string());
    }
}

impl App {
    /// The Draw tools' Background: ask for the DXF to put on the page shown. Where paths are typed, false: nothing was asked.
    ///
    /// # Errors
    /// The page has a background drawing already.
    pub(crate) fn choose_background(&mut self) -> Result<bool, AppError> {
        if let Some(page) = self.panel.active {
            self.read_doc(|d| check_page(d, page)).unwrap_or(Ok(())).map_err(AppError::from)?;
        }
        if self.typed_paths() {
            return Ok(false);
        }
        self.choose_file(PickFor::Background);
        Ok(true)
    }

    /// The DXF a person chose, on the page shown; what was done, or why not, is said at the top of the page.
    pub(crate) fn background_file(&mut self, path: &str) {
        match self.run_value("underlay", json!({"path": path})) {
            Ok(v) => self.shell.tools.intent.note = v.get("message").and_then(Value::as_str).map(str::to_string),
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }
}
