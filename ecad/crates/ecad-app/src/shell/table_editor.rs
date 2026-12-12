//! One reusable table editor popup: a title, rows of text, and Save
//! and Cancel. What a caller may do with the rows is set by [`Caps`]: add, remove and edit them
//! (the cover's notes), hide, reorder and relabel generated rows (the wire colours and the symbol
//! legend), or only read them with a link to where they are edited (the revisions).
//!
//! The editor writes nothing itself: [`TableEditor::show`] returns [`Outcome::Save`] and the caller
//! turns the rows into one command (one transaction, one `u`). Esc and Cancel write nothing.

use crate::AppError;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Key};

use crate::shell::bar;

/// The box with a row's number.
const NUMBER_BOX: f32 = 22.0;

/// Stable ids (author ids).
pub const EDITOR: &str = "ecad.table.editor";
pub const SAVE: &str = "ecad.table.save";
pub const CANCEL: &str = "ecad.table.cancel";
pub const ADD: &str = "ecad.table.add";
pub const LINK: &str = "ecad.table.link";

/// What the person may do with the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caps {
    /// Add and remove rows (a typed list).
    pub add_remove: bool,
    /// Edit a row's text.
    pub edit: bool,
    /// Move rows up and down.
    pub reorder: bool,
    /// Hide and show a row (a generated list).
    pub hide: bool,
}

impl Caps {
    /// A typed list: add, remove, reorder and edit.
    pub const TYPED: Caps = Caps { add_remove: true, edit: true, reorder: true, hide: false };
    /// A generated list: hide, reorder and relabel; nothing added or removed.
    pub const GENERATED: Caps = Caps { add_remove: false, edit: true, reorder: true, hide: true };
    /// Read only.
    pub const READ: Caps = Caps { add_remove: false, edit: false, reorder: false, hide: false };
}

/// One row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The caller's key (a generated row's), kept with the row through moves.
    pub key: String,
    /// The text shown and edited.
    pub text: String,
    /// The generated words, shown grey when the text differs (empty for a typed row).
    pub generated: String,
    pub shown: bool,
}

/// What the popup asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    None,
    Save,
    Cancel,
    /// The read-only link (`Edit in Revisions…`).
    Link,
}

/// The editor while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct TableEditor {
    /// What it edits, for the caller (`notes`, `wire_colours`…).
    pub what: &'static str,
    pub title: String,
    pub rows: Vec<Row>,
    pub caps: Caps,
    /// Most rows (add stops there).
    pub max_rows: usize,
    /// The read-only link's words, if any.
    pub link: Option<&'static str>,
    /// Why Save is refused (the caller's check, or the command's words).
    pub error: Option<String>,
    /// Save enabled (writes allowed).
    pub writable: bool,
}

impl TableEditor {
    /// An editor over `rows`.
    pub fn new(what: &'static str, title: impl Into<String>, rows: Vec<Row>, caps: Caps, writable: bool) -> TableEditor {
        TableEditor { what, title: title.into(), rows, caps, max_rows: 64, link: None, error: None, writable }
    }

    /// Draw it and answer the person's clicks and keys.
    pub fn show(&mut self, ctx: &egui::Context, check: impl Fn(&[Row]) -> Result<(), AppError>) -> Outcome {
        let s = ecad_widgets::SHELL;
        let checked = check(&self.rows);
        let edit = self.caps.edit && self.writable;
        let (caps, writable) = (self.caps, self.writable);
        let why = checked.as_ref().err().map(ToString::to_string).or_else(|| self.error.clone());
        let title = self.title.clone();
        let shown = ecad_widgets::dialog::Dialog::new(egui::Id::unique(EDITOR), &title, EDITOR).width(560.0).show(
            ctx,
            |ui| {
                let mut out = None;
                let mut remove = None;
                let mut swap = None;
                egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
                    let n = self.rows.len();
                    for (i, r) in self.rows.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.set_min_height(28.0);
                            let (num, _) = ui.allocate_exact_size(egui::Vec2::splat(NUMBER_BOX), egui::Sense::hover());
                            ui.painter().text(
                                num.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", i + 1),
                                bar::font(ui, ui_type::SMALL),
                                ecad_widgets::color(s.text_3),
                            );
                            if self.caps.hide {
                                let id = format!("ecad.table.shown.{i}");
                                let words = tr!("shell.table_editor.row_n_shown", n = (i + 1).to_string());
                                ecad_widgets::control::Toggle::new(&mut r.shown, &words).author_id(&id).read_only(!self.writable).show(ui);
                            }
                            // Right to left: the buttons at the end, then the entry takes the rest,
                            // so the rows never widen the window.
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let quiet = |t| ecad_widgets::prim::Button::new(t).kind(ecad_widgets::prim::Kind::Quiet).small();
                                if self.caps.add_remove
                                    && self.writable
                                    && ui.add(quiet("\u{d7}")).on_hover_text(tr!("cables.editor.remove")).clicked()
                                {
                                    remove = Some(i);
                                }
                                if self.caps.reorder && self.writable {
                                    if ui.add_enabled(i + 1 < n, quiet("\u{2193}")).on_hover_text(tr!("shell.table_editor.down")).clicked() {
                                        swap = Some((i, i + 1));
                                    }
                                    if ui.add_enabled(i > 0, quiet("\u{2191}")).on_hover_text(tr!("shell.table_editor.up")).clicked() {
                                        swap = Some((i, i - 1));
                                    }
                                }
                                let id = format!("ecad.table.row.{i}");
                                let words = tr!("shell.table_editor.row_n", n = (i + 1).to_string());
                                if edit {
                                    ecad_widgets::control::TextEntry::new(&mut r.text, &words).author_id(&id).show(ui);
                                } else {
                                    let v = ecad_widgets::control::read_text(ui, &r.text, ecad_widgets::control::Decor::default(), &words);
                                    ecad_widgets::prim::author_id(&v, &id);
                                }
                            });
                        });
                        if !r.generated.is_empty() && r.text != r.generated {
                            ui.label(egui::RichText::new(format!("generated: {}", r.generated)).small().color(ecad_widgets::color(s.text_3)));
                        }
                    }
                    if self.rows.is_empty() {
                        ui.label(egui::RichText::new(tr!("shell.table_editor.nothing_yet")).color(ecad_widgets::color(s.text_3)));
                    }
                });
                if let Some((a, b)) = swap {
                    self.rows.swap(a, b);
                }
                if let Some(i) = remove
                    && i < self.rows.len()
                {
                    self.rows.remove(i);
                }
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    if self.caps.add_remove && self.writable {
                        let b =
                            ui.add_enabled(self.rows.len() < self.max_rows, ecad_widgets::prim::Button::new(tr!("shell.table_editor.row")).small());
                        ecad_widgets::prim::author_id(&b, ADD);
                        if b.clicked() {
                            self.rows.push(Row { shown: true, ..Row::default() });
                        }
                    }
                    if let Some(words) = self.link {
                        let b = ecad_widgets::control::link(ui, words);
                        ecad_widgets::prim::author_id(&b, LINK);
                        if b.clicked() {
                            out = Some(Outcome::Link);
                        }
                    }
                });
                if let Some(e) = &why {
                    ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
                }
                out
            },
            |ui| {
                let mut out = None;
                let read_only = caps == Caps::READ;
                if !read_only {
                    let can = writable && checked.is_ok();
                    let b = ui
                        .add_enabled(can, ecad_widgets::prim::Button::new(tr!("reports.panel.save")).kind(ecad_widgets::prim::Kind::Primary).small());
                    ecad_widgets::prim::author_id(&b, SAVE);
                    if b.clicked() || (can && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter))) {
                        out = Some(Outcome::Save);
                    }
                }
                let c = ui.add(
                    ecad_widgets::prim::Button::new(if read_only { tr!("developer.debugger.close") } else { tr!("agent.undo_session.cancel") })
                        .small(),
                );
                ecad_widgets::prim::author_id(&c, CANCEL);
                if c.clicked() {
                    out = Some(Outcome::Cancel);
                }
                out
            },
        );
        if shown.closed {
            return Outcome::Cancel;
        }
        shown.footer.or(shown.body).unwrap_or(Outcome::None)
    }
}
