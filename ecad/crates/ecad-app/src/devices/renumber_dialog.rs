//! The Renumber dialog, also Finalise numbering: what to number
//! (devices, cables, wires, all), which (all, the selection, a prefix or potential, a folder, the
//! provisional items), start and digits, and the preview of every row, old → new, before
//! anything is written. Apply runs `renumber` (or `finalise`) with the preview's change count:
//! one transaction; a stale preview is refused by the command and computed again here.
//!
//! Update map: the preview is computed when the dialog opens and when an option changes, never on
//! commits; a refused Apply asks for it again. Words are short: `Dev`,
//! `Cbl`, `Wire`, `Sel`, `Prov`, `At`, row marks `→ F = –`.

use crate::AppError;
use ecad_electrical::commands::input::Said;
use ecad_electrical::numbering::commands::{FinaliseParams, Preview, RenumberKind, RenumberParams, RowChange, ScopeParam, ScopePick};
use ecad_model::naming::numbering::Kind as RowKind;
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Decor, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Checkbox, Kind, Radio, Segmented, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, RichText};

/// The dialog's window id.
pub(crate) const DIALOG_ID: &str = "ecad.renumber.dialog";
/// Row height of the preview list.
const ROW_H: f32 = 16.0;

/// What to number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Devices,
    Cables,
    Wires,
    /// Terminal labels per strip.
    TerminalBlocks,
    All,
}

impl What {
    fn kind(self) -> RenumberKind {
        match self {
            What::Devices => RenumberKind::Devices,
            What::Cables => RenumberKind::Cables,
            What::Wires => RenumberKind::Wires,
            What::TerminalBlocks => RenumberKind::TerminalBlocks,
            What::All => RenumberKind::All,
        }
    }
}

/// Which items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    All,
    Selection,
    Prefix,
    Folder,
    Provisional,
}

/// The command a preview or an Apply runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// `renumber`.
    Renumber(RenumberParams),
    /// `finalise`.
    Finalise(FinaliseParams),
}

/// What the dialog asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Ask for the preview (`renumber` or `finalise` with `preview`).
    Preview(Ask),
    /// Apply.
    Apply(Ask),
    /// Show this row's anchor (page, point); the dialog stays open.
    Goto(ecad_model::PageId, [f64; 2]),
    /// Close without writing.
    Cancel,
}

/// The dialog's state.
#[derive(Debug, Clone, PartialEq)]
pub struct RenumberDialog {
    pub what: What,
    pub which: Which,
    /// Finalise numbering: all kinds, provisional, start `next` (read-only).
    pub finalise: bool,
    pub prefixes: Vec<String>,
    pub potentials: Vec<String>,
    pub prefix: String,
    /// `(folder hex, path)`.
    pub folders: Vec<(ecad_model::FolderId, String)>,
    pub folder: usize,
    /// The selection's devices, cables and wires (hex IDs), when opened.
    pub selection: Vec<String>,
    pub provisional: usize,
    /// The nets with no number (Which: Unnumbered, for wires).
    pub unnumbered: usize,
    /// Wires: take every number off first, fixed ones too (Which: All only).
    pub clear_fixed: bool,
    /// Where a wire run goes on a page after the potential and the page (the project's `wiring.number_order`).
    pub wire_order: ecad_model::connectivity::wiring::NumberOrder,
    pub start: String,
    pub digits: String,
    pub new_tags: bool,
    pub read_only: bool,
    /// The latest preview.
    pub preview: Preview,
    pub error: Option<String>,
}

impl RenumberDialog {
    /// The order a run takes, as the Order row shows it.
    pub fn order_words(&self) -> String {
        use ecad_model::connectivity::wiring::NumberOrder;
        match (self.what, self.wire_order) {
            (What::Wires, NumberOrder::Columns) => tr!("devices.renumber_dialog.potential_page_columns").to_string(),
            (What::Wires, NumberOrder::Rows) => tr!("devices.renumber_dialog.potential_page_rows").to_string(),
            _ => tr!("devices.renumber_dialog.page_column_row").to_string(),
        }
    }

    /// A dialog with `choices` (from `ecad_electrical::numbering::commands::choices`), the selection's objects and the
    /// project's digits.
    pub fn new(choices: &ecad_electrical::numbering::commands::Choices, selection: Vec<String>, digits: u8, read_only: bool, finalise: bool) -> Self {
        let mut d = RenumberDialog {
            what: if finalise { What::All } else { What::Devices },
            which: if finalise { Which::Provisional } else { Which::All },
            finalise,
            prefixes: choices.prefixes.clone(),
            potentials: choices.potentials.clone(),
            prefix: choices.prefixes.first().cloned().unwrap_or_else(|| "-K".into()),
            folders: choices.folders.clone(),
            folder: 0,
            selection,
            provisional: choices.provisional,
            unnumbered: choices.unnumbered,
            wire_order: choices.wire_order,
            clear_fixed: false,
            start: if finalise { "next".into() } else { "1".into() },
            digits: digits.to_string(),
            new_tags: false,
            read_only,
            preview: Preview::default(),
            error: None,
        };
        if finalise {
            d.start = "next".into();
        }
        d
    }

    /// This dialog on the terminals of strip `strip`.
    #[must_use]
    pub(crate) fn for_strip(mut self, strip: ecad_model::DeviceId) -> Self {
        self.what = What::TerminalBlocks;
        self.which = Which::Selection;
        self.selection = vec![strip.hex()];
        self
    }

    /// Opened from Renumber Wires: Wires chosen.
    pub fn for_wires(mut self, digits: u8) -> Self {
        self.what = What::Wires;
        self.digits = digits.to_string();
        self
    }

    /// Opened from a table: its picked rows chosen, or all with none picked.
    pub fn for_selection(mut self) -> Self {
        if !self.selection.is_empty() {
            self.which = Which::Selection;
        }
        self
    }

    /// Opened from a folder row: Folder chosen.
    pub fn for_folder(mut self, folder: ecad_model::FolderId) -> Self {
        if let Some(i) = self.folders.iter().position(|(f, _)| *f == folder) {
            self.which = Which::Folder;
            self.folder = i;
        }
        self
    }

    /// The command and its parameters for a preview (`preview`) or an Apply.
    ///
    /// # Errors
    /// Start or digits are not whole numbers in range.
    pub fn params(&self, preview: bool) -> Result<Ask, AppError> {
        let based_on = (!preview && self.preview != Preview::default()).then_some(self.preview.change_count);
        let preview = preview.then_some(true);
        if self.finalise {
            return Ok(Ask::Finalise(FinaliseParams { preview, based_on }));
        }
        let word = |w: &str| Some(ScopeParam::Word(w.into()));
        let pick = |p: ScopePick| Some(ScopeParam::Pick(p));
        let mut objects = None;
        let scope = match self.which {
            Which::All => word("all"),
            Which::Provisional => word("provisional"),
            Which::Selection => {
                objects = Some(Some(self.selection.clone()));
                word("selection")
            }
            Which::Prefix => pick(ScopePick { prefix: Some(Some(self.prefix.clone())), ..ScopePick::default() }),
            Which::Folder => pick(ScopePick { folder: Some(self.folders.get(self.folder).map(|f| f.0)), ..ScopePick::default() }),
        };
        let start = if self.which != Which::Provisional || self.start.trim() != "next" {
            Some(
                ecad_electrical::fields::renumber_start(&self.start)
                    .map_err(|e: ecad_electrical::fields::InputError| e.to_string())
                    .map_err(AppError::refused)?,
            )
        } else {
            None
        };
        let digits = ecad_electrical::fields::renumber_digits(&self.digits).map_err(AppError::from)?;
        Ok(Ask::Renumber(RenumberParams {
            kind: Some(Said(self.what.kind())),
            scope,
            objects,
            start,
            digits: Some(u64::from(digits)),
            clear_fixed: self.clears().then_some(true),
            digits_for_new: self.new_tags.then_some(true),
            preview,
            based_on,
            ..RenumberParams::default()
        }))
    }

    /// Whether the run takes every wire number off first: wires, all, Clear ticked.
    fn clears(&self) -> bool {
        self.clear_fixed && self.what == What::Wires && self.which == Which::All && !self.finalise
    }

    fn ask(&self) -> Option<Out> {
        self.params(true).ok().map(Out::Preview)
    }

    /// The dialog.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let title = if self.finalise { tr!("commands.actions.finalise_numbering") } else { tr!("agent.busy.renumber") };
        let n = self.preview.changes;
        let blocked = if n == 0 {
            Some(tr!("devices.renumber_dialog.nothing_to_change"))
        } else {
            self.params(false).is_err().then_some(tr!("devices.renumber_dialog.fix_start_and_digits_first"))
        };
        let read_only = self.read_only;
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), title, DIALOG_ID).medium().show(
            ctx,
            |ui| self.body(ui),
            |ui| {
                // Laid right to left: the primary first.
                let apply = !read_only
                    && action(ui, &tr!("devices.renumber_dialog.apply_n", n = n.to_string()), Kind::Primary, "ecad.renumber.apply", blocked)
                        .clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.renumber.cancel", None).clicked();
                (apply, cancel)
            },
        );
        let (apply, cancel) = shown.footer;
        if apply && let Ok(a) = self.params(false) {
            return Some(Out::Apply(a));
        }
        if cancel || shown.closed {
            return Some(Out::Cancel);
        }
        match shown.body {
            (Some(o), _) => Some(o),
            (None, true) => self.ask(),
            (None, false) => None,
        }
    }

    /// The options and the preview. Returns a go-to, and whether an option changed.
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Out>, bool) {
        let mut out = None;
        let mut changed = false;
        ui.spacing_mut().item_spacing.y = space::XS;
        let fixed = self.finalise;
        ui.add_enabled_ui(!fixed, |ui| {
            prim::property_row(ui, tr!("devices.renumber_dialog.what"), |ui| {
                const WHAT: [What; 5] = [What::Devices, What::Cables, What::Wires, What::TerminalBlocks, What::All];
                let mut k = WHAT.iter().position(|w| *w == self.what).unwrap_or(0);
                if Segmented::new(
                    &mut k,
                    &[
                        tr!("devices.panel.devices"),
                        tr!("devices.renumber_dialog.cables"),
                        tr!("devices.renumber_dialog.wires"),
                        tr!("devices.renumber_dialog.terminal_blocks"),
                        tr!("devices.renumber_dialog.all"),
                    ],
                )
                .name("ecad.renumber.kind")
                .show(ui)
                .clicked
                .is_some()
                {
                    let w = WHAT.get(k).copied().unwrap_or(What::Devices);
                    self.what = w;
                    if w == What::Wires && self.which == Which::Prefix {
                        self.prefix = self.potentials.first().cloned().unwrap_or_default();
                    }
                    changed = true;
                }
            });
            prim::property_row(ui, tr!("devices.renumber_dialog.which"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let all = Radio::new(self.which == Which::All, tr!("devices.renumber_dialog.all")).show(ui);
                    prim::author_id(&all, "ecad.renumber.scope.all");
                    if all.clicked() {
                        self.which = Which::All;
                        changed = true;
                    }
                    let n = self.selection.len();
                    let label = tr!("devices.renumber_dialog.selection_n", n = n.to_string());
                    let sel = ui.add_enabled_ui(n > 0, |ui| Radio::new(self.which == Which::Selection, &label).show(ui)).inner;
                    prim::author_id(&sel, "ecad.renumber.scope.selection");
                    if sel.clicked() {
                        self.which = Which::Selection;
                        changed = true;
                    }
                    // For wires the provisional ones are the nets with no number yet.
                    let prov = if self.what == What::Wires {
                        tr!("devices.renumber_dialog.unnumbered_n", n = self.unnumbered.to_string())
                    } else {
                        tr!("devices.renumber_dialog.provisional_provisional", provisional = self.provisional.to_string())
                    };
                    let provisional = Radio::new(self.which == Which::Provisional, &prov).show(ui);
                    prim::author_id(&provisional, "ecad.renumber.scope.provisional");
                    if provisional.clicked() {
                        self.which = Which::Provisional;
                        changed = true;
                    }
                });
            });
            prim::property_row(ui, "", |ui| {
                let prefix = Radio::new(self.which == Which::Prefix, tr!("devices.renumber_dialog.prefix")).show(ui);
                prim::author_id(&prefix, "ecad.renumber.scope.prefix");
                if prefix.clicked() {
                    self.which = Which::Prefix;
                    changed = true;
                }
                let list = if self.what == What::Wires { self.potentials.clone() } else { self.prefixes.clone() };
                let names: Vec<&str> = list.iter().map(String::as_str).collect();
                let mut k = list.iter().position(|p| *p == self.prefix).unwrap_or(usize::MAX);
                if Select::new(&mut k, &names, tr!("devices.renumber_dialog.prefix"))
                    .author_id("ecad.renumber.prefix")
                    .width(PICK_WIDTH)
                    .show(ui)
                    .changed()
                    && let Some(p) = list.get(k)
                {
                    self.prefix = p.clone();
                    self.which = Which::Prefix;
                    changed = true;
                }
                ui.add_space(space::L);
                let has_folders = !self.folders.is_empty();
                let folder = ui
                    .add_enabled_ui(has_folders, |ui| Radio::new(self.which == Which::Folder, tr!("devices.renumber_dialog.folder")).show(ui))
                    .inner;
                prim::author_id(&folder, "ecad.renumber.scope.folder");
                if folder.clicked() {
                    self.which = Which::Folder;
                    changed = true;
                }
                let paths: Vec<&str> = self.folders.iter().map(|(_, p)| p.as_str()).collect();
                let mut k = self.folder;
                let r = ui
                    .add_enabled_ui(has_folders, |ui| {
                        Select::new(&mut k, &paths, tr!("devices.renumber_dialog.folder"))
                            .author_id("ecad.renumber.folder")
                            .width(PICK_WIDTH)
                            .show(ui)
                    })
                    .inner;
                if r.changed() && k < self.folders.len() {
                    self.folder = k;
                    self.which = Which::Folder;
                    changed = true;
                }
            });
        });
        prim::property_row(ui, tr!("devices.renumber_dialog.order"), |ui| {
            control::read_text(ui, &self.order_words(), Decor::default(), tr!("devices.renumber_dialog.order"))
        });
        prim::property_row(ui, tr!("devices.renumber_dialog.start"), |ui| {
            let next = self.finalise || (self.which == Which::Provisional && self.start.trim() == "next");
            let r = ui
                .add_enabled_ui(!next, |ui| {
                    TextEntry::new(&mut self.start, tr!("devices.renumber_dialog.start"))
                        .author_id("ecad.renumber.start")
                        .width(NUMBER_WIDTH)
                        .show(ui)
                })
                .inner;
            if r.on_disabled_hover_text(tr!("devices.renumber_dialog.each_prefix_continues_after_its_highest")).changed() {
                changed = true;
            }
            ui.add_space(space::L);
            prim::caption(ui, tr!("devices.renumber_dialog.digits_caption"));
            let r = ui
                .add_enabled_ui(!self.finalise, |ui| {
                    TextEntry::new(&mut self.digits, tr!("settings.sheets.digits")).author_id("ecad.renumber.digits").width(NUMBER_WIDTH).show(ui)
                })
                .inner;
            if r.changed() {
                changed = true;
            }
            if !self.finalise {
                ui.add_space(space::L);
                let new_tags = Checkbox::new(&mut self.new_tags, tr!("devices.renumber_dialog.also_for_new_tags")).show(ui);
                prim::author_id(&new_tags, "ecad.renumber.newtags");
            }
        });
        if self.what == What::Wires && !self.finalise {
            prim::property_row(ui, "", |ui| {
                let all = self.which == Which::All;
                let r = ui.add_enabled_ui(all, |ui| Checkbox::new(&mut self.clear_fixed, tr!("devices.renumber_dialog.clear_fixed")).show(ui)).inner;
                prim::author_id(&r, "ecad.renumber.clearfixed");
                if r.on_disabled_hover_text(tr!("devices.renumber_dialog.clear_fixed_needs_all")).changed() {
                    changed = true;
                }
            });
        }
        if let Err(e) = self.params(true) {
            prim::note(ui, &e.to_string(), Tone::Error);
        }
        ui.separator();
        let p = self.preview.clone();
        prim::body(ui, &p.summary, false);
        let all = self.what == What::All || self.finalise;
        let s = ecad_widgets::SHELL;
        let mono = |text: String, ink| RichText::new(text).monospace().color(ecad_widgets::color(ink));
        ui.label(mono(
            tr!(
                "devices.renumber_dialog.all_old_gap_new_at_desc",
                all = (if all { "     " } else { "" }).to_string(),
                old = format!("{:<8}", tr!("devices.renumber_dialog.old")),
                gap = format!("{:<3}", ""),
                new = format!("{:<8}", tr!("devices.renumber_dialog.new")),
                at = format!("{:<10}", tr!("devices.renumber_dialog.at"))
            ),
            s.text_3,
        ));
        let total = p.rows.len() + p.skipped.len();
        ui.allocate_ui(egui::vec2(ui.available_width(), ROWS_HEIGHT), |ui| {
            ecad_widgets::paging::rows(ui, egui::Id::unique("ecad.renumber.rows"), total, ROW_H, None, |ui, range| {
                for i in range {
                    // The numbered rows, then the ones left alone.
                    let (kind, old, new, mark, at, why, skipped, goto) = match p.rows.get(i) {
                        Some(r) => {
                            let new = if r.change == RowChange::Skipped { String::new() } else { r.new.clone() };
                            let goto = r.page.zip(r.point).map(|(page, pt)| Out::Goto(page, pt));
                            (r.kind, r.old.as_str(), new, r.change.glyph(), r.at.as_str(), r.desc.as_str(), false, goto)
                        }
                        None => match p.skipped.get(i - p.rows.len()) {
                            Some(r) => (r.kind, r.tag.as_str(), String::new(), RowChange::Skipped.glyph(), "", r.why.as_str(), true, None),
                            None => continue,
                        },
                    };
                    let kind = match kind {
                        RowKind::Devices => tr!("devices.renumber_dialog.dev"),
                        RowKind::Cables => tr!("devices.renumber_dialog.cbl"),
                        RowKind::TerminalBlocks => tr!("devices.renumber_dialog.trm"),
                        RowKind::Wires => tr!("devices.renumber_dialog.wire"),
                    };
                    let text = tr!(
                        "devices.renumber_dialog.kind_old_mark_new_at_why",
                        kind = (if all { kind } else { "" }).to_string(),
                        old = format!("{:<8}", old),
                        mark = format!("{:<3}", mark),
                        new = format!("{:<8}", new),
                        at = format!("{:<10}", at),
                        why = why.to_string()
                    );
                    // A provisional tag in the provisional colour, as everywhere.
                    let ink = if old.contains('?') && !skipped { s.provisional } else { s.text };
                    let resp = ui.add(egui::Label::new(mono(text.clone(), ink)).sense(egui::Sense::click()));
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text.trim()));
                    prim::author_id(&resp, &format!("ecad.renumber.row.{i}"));
                    if resp.clicked()
                        && let Some(g) = goto
                    {
                        out = Some(g);
                    }
                }
            });
        });
        if p.more > 0 {
            prim::body(ui, &tr!("devices.renumber_dialog.more_more", more = p.more.to_string()), true);
        }
        if self.read_only {
            prim::note(ui, tr!("devices.renumber_dialog.read_only_preview_only"), Tone::Neutral);
        }
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        (out, changed)
    }
}

/// The height of the preview's rows.
const ROWS_HEIGHT: f32 = size::DIALOG_S - size::ROW_GROUP * 2.0;
/// The width of the prefix and folder pickers.
const PICK_WIDTH: f32 = size::LABEL_COLUMN + size::CONTROL;
/// The width of Start and Digits.
const NUMBER_WIDTH: f32 = size::LABEL_COLUMN * 0.75;
