//! The Page tab on a generated page (the right panel): on the
//! cover, a row per block with its summary, **Edit…** (the shared table editor,
//! [`crate::shell::table_editor`]) and its toggle; on a cover, revision history or contents page,
//! the generated pages with their toggles; on a report page, the choices of its report
//! ([`crate::reports::report_choices`]); on any generated page, the sheet read from its type.
//!
//! Each toggle is one `setdefault {key, level: "project", value}`; the editor's Save is one
//! `projectprops {props: {…}}` (the notes, or the wire colours' or legend's rows); a generated
//! page's toggle adds it (`newpage {type: "front", generated, after}`) or removes every page of
//! that kind (`deletepage {pages}`), one transaction each.
//!
//! # Update map
//! The tab's copy ([`PageView`]) is read again only when the project's change count moves or
//! another page is shown.

use crate::AppError;
use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::pages::front::Block;
use ecad_electrical::reports::commands::report::{ReportCmd as Report, ReportParams};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_engine::pages::commands::page_types::{Deletepage, DeletepageParams};
use ecad_engine::pages::commands::pages::{Newpage, NewpageParams, Openpage, OpenpageParams};
use ecad_model::GenKind;
use ecad_model::PageId;
use ecad_model::registry::Level;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::inspector::widgets;
use crate::reports::report_choices::{self, ReportView};
use crate::shell::app::App;

/// Stable ids (author ids).
pub const NOTES: &str = "ecad.page.notes";
/// A block's Edit… button's stable id: `ecad.page.edit.<block>`.
pub(crate) fn edit_name(b: Block) -> String {
    format!("ecad.page.edit.{}", b.entry().key.trim_start_matches("front.cover."))
}
pub(crate) const GOTO_TYPE: &str = "ecad.page.sheet.goto";

/// One front kind's row.
#[derive(Debug, Clone, PartialEq)]
pub struct FrontRow {
    pub kind: GenKind,
    pub pages: Vec<(PageId, String)>,
}

/// What the tab shows of the page on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct PageView {
    pub page: PageId,
    pub at: u64,
    pub kind: GenKind,
    pub title: String,
    pub number: String,
    pub type_id: ecad_model::StyleRef,
    pub type_name: String,
    pub title_block: String,
    pub blocks: Vec<(Block, bool)>,
    pub notes: String,
    /// The wire colours' and the legend's rows with the person's overrides.
    pub wire_rows: Vec<ecad_electrical::pages::front::EditedRow>,
    pub legend_rows: Vec<ecad_electrical::pages::front::EditedRow>,
    /// The issued revisions, oldest first: `A · First issue · CvA · 2026-11-14`.
    pub revisions: Vec<String>,
    pub front: Vec<FrontRow>,
    /// What a report page shows; `None` on another page, and where the report is gone.
    pub report: Option<ReportView>,
    /// The last front page in book order (a front page turned on goes after it).
    pub last_front: Option<PageId>,
}

/// The tab's state, kept while another page is shown.
#[derive(Debug, Default)]
pub struct PageTab {
    pub view: Option<PageView>,
    /// The notes being typed (`None`: showing the stored ones).
    pub notes_edit: Option<String>,
    pub error: Option<String>,
    /// The line of a report page's filter being typed.
    pub filter_line: crate::reports::report_choices::Typed,
    /// The line of "What it shows" to bring into view, asked for on the ribbon.
    pub go_to: Option<crate::reports::to_page::Aspect>,
    /// The table editor while it is open.
    pub editor: Option<crate::shell::table_editor::TableEditor>,
}

/// Read the tab's copy for `page`, when it is generated.
fn read(t: &mut App, page: PageId) -> Option<PageView> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let kind = ecad_electrical::pages::generated::kind_of(doc, page)?;
        let book = ecad_model::document::book::Book::of(doc);
        let ty = ecad_electrical::styles::page::type_of(doc, page);
        let sheet = ecad_model::document::sheet::sheet_of(doc, page);
        let front = [GenKind::Cover, GenKind::Revisions, GenKind::Contents]
            .into_iter()
            .map(|k| FrontRow {
                kind: k,
                pages: book
                    .order
                    .iter()
                    .filter(|x| ecad_electrical::pages::generated::kind_of(doc, **x) == Some(k))
                    .map(|x| (*x, book.number(doc, *x)))
                    .collect(),
            })
            .collect();
        let last_front = book
            .order
            .iter()
            .rev()
            .find(|x| {
                ecad_electrical::styles::page::draw_of(doc, &ecad_electrical::styles::page::type_of(doc, **x)).holds
                    == ecad_model::objects::styles::page::Holds::Front
            })
            .copied();
        Some(PageView {
            page,
            at: p.change_count(),
            kind,
            title: doc.pages().get(&page).map(|x| x.title.to_string()).unwrap_or_default(),
            number: book.number(doc, page),
            type_name: ecad_model::registry::styles::name(doc, &ecad_electrical::styles::page::CATALOGUE, &ty),
            type_id: ty.clone(),
            title_block: crate::settings::pages::title_block_words(&sheet),
            blocks: Block::ALL.iter().map(|b| (*b, b.on(doc))).collect(),
            notes: ecad_electrical::pages::frames::project_text(doc, ecad_electrical::pages::front::NOTES_KEY).unwrap_or_default(),
            wire_rows: if kind == GenKind::Cover {
                ecad_electrical::pages::front::wire_rows(doc).into_iter().map(|(_, r)| r).collect()
            } else {
                Vec::new()
            },
            legend_rows: if kind == GenKind::Cover {
                ecad_electrical::pages::front::legend_rows(doc).into_iter().map(|(_, r)| r).collect()
            } else {
                Vec::new()
            },
            revisions: ecad_electrical::releases::revisions::issued(doc)
                .iter()
                .rev()
                .map(|r| {
                    [r.rev(), r.get("description"), r.get("drawn"), r.get("date")]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
                .collect(),
            front,
            report: (kind == GenKind::Report)
                .then(|| {
                    let o = p.last_reports();
                    let between = o.is_some_and(|o| o.offered(doc).iter().any(|(id, _)| *id == ecad_model::objects::report::BETWEEN_CABINETS));
                    report_choices::read(doc, page, &o.map(|o| o.field_names().clone()).unwrap_or_default(), between)
                })
                .flatten(),
            last_front,
        })
    })
    .ok()
    .flatten()
}

/// The page's copy, read again when the project changed or another page is shown. `None` on a
/// drawn page.
pub fn current(t: &mut App) -> Option<PageView> {
    let page = t.panel.active?;
    let p = t.project.clone()?;
    let at = p.read(&mut t.cad.session, |p, _| p.change_count()).ok()?;
    let fresh = t.settings.page_tab.view.as_ref().is_some_and(|v| v.page == page && v.at == at);
    if !fresh {
        t.settings.page_tab.view = read(t, page);
        if t.settings.page_tab.view.as_ref().is_none_or(|v| v.page != page) {
            t.settings.page_tab.notes_edit = None;
        }
    }
    // A report of several sheets is numbered by the sheet shown: each sheet is a page of the Book.
    let mut v = t.settings.page_tab.view.clone()?;
    let sheets = t.panel.sheets();
    if sheets.page == Some(page)
        && let Some(n) = sheets.numbers.get(sheets.shown)
    {
        v.number.clone_from(n);
    }
    Some(v)
}

/// What the tab asked for.
enum Do {
    Block(Block, bool),
    Edit(Block),
    Notes(String),
    Rows(&'static str, String),
    Revisions,
    /// A change of what the report page shows.
    Report(Box<ReportParams>),
    ReportColumns,
    Front(GenKind, bool),
    Settings(ecad_model::StyleRef),
}

/// The tab's body.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &PageView, writable: bool, full: egui::Rangef) {
    let mut todo = Vec::new();
    let s = ecad_widgets::SHELL;
    let mut folded = std::mem::take(&mut t.settings.inspector.folded);
    if v.kind == GenKind::Cover {
        let on = v.blocks.iter().filter(|(_, o)| *o).count();
        let summary = tr!("inspector.page.on_of_count_blocks", on = on.to_string(), count = v.blocks.len().to_string());
        widgets::section(ui, &mut folded, full, "page.blocks", tr!("inspector.page.on_this_page"), &summary, false, |ui| {
            for (b, on) in &v.blocks {
                let label = b.entry().label;
                ui.horizontal(|ui| {
                    ui.set_min_height(32.0);
                    ui.label(widgets::rich(ui, label, ui_type::BODY, widgets::text()));
                    let summary = summary_of(v, *b);
                    if !summary.is_empty() {
                        ui.label(widgets::rich(ui, &summary, ui_type::SMALL, widgets::text_3()));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let id = format!("ecad.page.block.{}", b.entry().key.trim_start_matches("front.cover."));
                        let s = crate::settings::pages::switch(ui, *on, writable, crate::text::label(label));
                        ecad_widgets::prim::author_id(&s, &id);
                        if s.clicked() {
                            todo.push(Do::Block(*b, !*on));
                        }
                        if editable(*b) {
                            let e = ui.add(ecad_widgets::prim::Button::new(tr!("inspector.page.edit")).small());
                            ecad_widgets::prim::author_id(&e, &edit_name(*b));
                            if e.clicked() {
                                todo.push(Do::Edit(*b));
                            }
                        }
                    });
                });
            }
        });
    }
    if ecad_electrical::styles::page::holds_of_kind(v.kind) == ecad_model::objects::styles::page::Holds::Front {
        widgets::section(
            ui,
            &mut folded,
            full,
            "page.front",
            tr!("inspector.page.generated_pages"),
            tr!("inspector.page.in_the_book"),
            false,
            |ui| {
                for row in &v.front {
                    ui.horizontal(|ui| {
                        ui.set_min_height(32.0);
                        ui.label(widgets::rich(ui, row.kind.title(), ui_type::BODY, widgets::text()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let on = !row.pages.is_empty();
                            if row.kind != GenKind::Cover {
                                let s = crate::settings::pages::switch(ui, on, writable, crate::text::label(row.kind.title()));
                                ecad_widgets::prim::author_id(&s, &format!("ecad.page.front.{}", ecad_model::Word::word(row.kind)));
                                if s.clicked() {
                                    todo.push(Do::Front(row.kind, !on));
                                }
                                ui.add_space(space::S);
                            }
                            let numbers: Vec<&str> = row.pages.iter().map(|(_, n)| n.as_str()).collect();
                            ui.label(widgets::rich(ui, numbers.join(", "), ui_type::BODY, widgets::text_2()));
                        });
                    });
                }
            },
        );
    }
    if let Some(r) = &v.report {
        let tab = &mut t.settings.page_tab;
        let (typed, go_to) = (&mut tab.filter_line, tab.go_to.take());
        let (title, summary) = (tr!("reports.report_choices.section"), tr!("reports.report_choices.live"));
        widgets::section(ui, &mut folded, full, report_choices::SECTION, title, summary, false, |ui| {
            let (change, edit) = report_choices::show(ui, r, typed, go_to, writable);
            todo.extend(change.map(|p| Do::Report(Box::new(p))));
            todo.extend(edit.then_some(Do::ReportColumns));
        });
    }
    widgets::section(ui, &mut folded, full, "page.sheet", tr!("inspector.page.sheet"), tr!("inspector.page.from_page_type"), false, |ui| {
        widgets::read(ui, tr!("page_types.page_kind"), crate::text::label(v.kind.title()), "ecad.page.sheet.kind");
        // The type with a small Edit… like the block rows: Settings ▸ Page types at it.
        widgets::row(ui, tr!("page_types.page_type"), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = ui
                    .add(ecad_widgets::prim::Button::new(tr!("inspector.page.edit")).small())
                    .on_hover_text(tr!("commands.actions.settings_page_types"));
                ecad_widgets::prim::author_id(&b, GOTO_TYPE);
                if b.clicked() {
                    todo.push(Do::Settings(v.type_id.clone()));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let l = ui.add(egui::Label::new(widgets::rich(ui, &v.type_name, ui_type::BODY, widgets::text_2())).truncate());
                    ecad_widgets::prim::author_id(&l, "ecad.page.sheet.type");
                });
            });
        });
        widgets::read(ui, tr!("inspector.page.title_block"), &v.title_block, "ecad.page.sheet.titleblock");
    });
    t.settings.inspector.folded = folded;
    // The shared table editor.
    if let Some(mut ed) = t.settings.page_tab.editor.take() {
        let what = ed.what;
        let out = ed.show(ui.ctx(), |rows| check_rows(v, what, rows));
        match out {
            crate::shell::table_editor::Outcome::None => t.settings.page_tab.editor = Some(ed),
            crate::shell::table_editor::Outcome::Cancel => {}
            crate::shell::table_editor::Outcome::Link => todo.push(Do::Revisions),
            crate::shell::table_editor::Outcome::Save => {
                match what {
                    "notes" => todo.push(Do::Notes(notes_text(&ed.rows))),
                    report_choices::EDITS_COLUMNS => {
                        let columns = v.report.as_ref().and_then(|r| report_choices::columns(r, &ed.rows).ok());
                        todo.extend(columns.map(|c| Do::Report(Box::new(ReportParams { columns: Some(c), ..Default::default() }))));
                    }
                    "wire_colours" => todo.push(Do::Rows(ecad_electrical::pages::front::WIRE_ROWS_KEY, rows_text(&ed.rows))),
                    _ => todo.push(Do::Rows(ecad_electrical::pages::front::LEGEND_ROWS_KEY, rows_text(&ed.rows))),
                }
                // Kept open until the write is accepted (a refusal shows in it).
                t.settings.page_tab.editor = Some(ed);
            }
        }
    }
    if let Some(e) = &t.settings.page_tab.error {
        ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
    }
    for d in todo {
        act(t, v, d);
    }
}

/// A block's grey summary on its row: `4 lines`, `6 rows`, `3 issued`.
fn summary_of(v: &PageView, b: Block) -> String {
    let n = |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
    match b {
        Block::Notes => n(v.notes.lines().filter(|l| !l.trim().is_empty()).count(), "line", "lines"),
        Block::WireColours => n(v.wire_rows.iter().filter(|r| r.shown).count(), "row", "rows"),
        Block::SymbolLegend => n(v.legend_rows.iter().filter(|r| r.shown).count(), "row", "rows"),
        Block::Revisions => n(v.revisions.len(), "issued", "issued"),
        Block::StructureCodes | Block::CustomerSite => String::new(),
    }
}

/// Whether a block has a table to edit.
fn editable(b: Block) -> bool {
    matches!(b, Block::Notes | Block::WireColours | Block::SymbolLegend | Block::Revisions)
}

/// The editor of block `b`, filled from the page's copy.
fn editor_of(v: &PageView, b: Block, writable: bool) -> Option<crate::shell::table_editor::TableEditor> {
    use crate::shell::table_editor::{Caps, Row, TableEditor};
    let generated = |rows: &[ecad_electrical::pages::front::EditedRow]| -> Vec<Row> {
        rows.iter().map(|r| Row { key: r.key.clone(), text: r.label.clone(), generated: r.generated.clone(), shown: r.shown }).collect()
    };
    Some(match b {
        Block::Notes => {
            let rows = v
                .notes
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| Row { text: l.to_string(), shown: true, ..Row::default() })
                .collect();
            let mut e = TableEditor::new("notes", tr!("inspector.page.notes"), rows, Caps::TYPED, writable);
            e.max_rows = ecad_electrical::pages::front::MAX_NOTES;
            e
        }
        Block::WireColours => {
            TableEditor::new("wire_colours", tr!("inspector.page.wire_colours"), generated(&v.wire_rows), Caps::GENERATED, writable)
        }
        Block::SymbolLegend => {
            TableEditor::new("symbol_legend", tr!("inspector.page.symbol_legend"), generated(&v.legend_rows), Caps::GENERATED, writable)
        }
        Block::Revisions => {
            let rows = v.revisions.iter().map(|t| Row { text: t.clone(), shown: true, ..Row::default() }).collect();
            let mut e = TableEditor::new("revisions", tr!("inspector.page.revisions"), rows, Caps::READ, writable);
            e.link = Some(tr!("inspector.page.edit_in_revisions"));
            e
        }
        Block::StructureCodes | Block::CustomerSite => return None,
    })
}

/// Whether the editor's rows may be saved.
fn check_rows(v: &PageView, what: &str, rows: &[crate::shell::table_editor::Row]) -> Result<(), AppError> {
    match what {
        "notes" => ecad_electrical::pages::front::check_notes(&notes_text(rows)).map_err(AppError::from),
        "revisions" => Ok(()),
        report_choices::EDITS_COLUMNS => v.report.as_ref().map_or(Ok(()), |r| report_choices::columns(r, rows).map(|_| ())),
        _ => ecad_electrical::pages::front::check_overrides(&rows_text(rows)).map_err(AppError::from),
    }
}

/// The notes as stored: one line per row, empty rows left out.
fn notes_text(rows: &[crate::shell::table_editor::Row]) -> String {
    rows.iter().map(|r| r.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

/// A generated block's rows as stored: an empty label is the generated one.
fn rows_text(rows: &[crate::shell::table_editor::Row]) -> String {
    let edited: Vec<ecad_electrical::pages::front::EditedRow> = rows
        .iter()
        .map(|r| {
            let label = if r.text.trim().is_empty() { r.generated.clone() } else { r.text.trim().to_string() };
            ecad_electrical::pages::front::EditedRow { key: r.key.clone(), generated: r.generated.clone(), label, shown: r.shown }
        })
        .collect();
    ecad_electrical::pages::front::overrides_text(&edited)
}

fn act(t: &mut App, v: &PageView, d: Do) {
    let writable = t.writable();
    let r = match d {
        Do::Edit(b) => {
            t.settings.page_tab.editor = editor_of(v, b, writable);
            Ok(())
        }
        Do::Revisions => {
            t.settings.page_tab.editor = None;
            t.open_revisions();
            Ok(())
        }
        Do::Report(p) => {
            let r = t.call::<Report>(ReportParams { page: Some(v.page), ..*p }).map(|_| ()).map_err(|e| e.to_string());
            if r.is_ok() {
                t.settings.page_tab.editor = None;
            }
            r
        }
        Do::ReportColumns => {
            t.settings.page_tab.editor = v.report.as_ref().map(|r| report_choices::editor(r, writable));
            Ok(())
        }
        Do::Rows(key, text) => {
            let value = (!text.trim().is_empty()).then_some(text);
            let p = ProjectpropsParams { props: Some(BTreeMap::from([(key.to_string(), value)])), ..Default::default() };
            let r = t.call::<Projectprops>(p).map(|_| ()).map_err(|e| e.to_string());
            if r.is_ok() {
                t.settings.page_tab.editor = None;
            }
            r
        }
        Do::Block(b, on) => {
            let p = default_cmds::call(b.entry().key, Level::Project, Target::Project, Some(ecad_model::naming::words::flag_word(on)));
            t.call::<default_cmds::Setdefault>(p).map(|_| ()).map_err(|e| e.to_string())
        }
        Do::Notes(text) => {
            let value = (!text.trim().is_empty()).then_some(text);
            let p = ProjectpropsParams {
                props: Some(BTreeMap::from([(ecad_electrical::pages::front::NOTES_KEY.to_string(), value)])),
                ..Default::default()
            };
            let r = t.call::<Projectprops>(p).map(|_| ()).map_err(|e| e.to_string());
            if r.is_ok() {
                t.settings.page_tab.editor = None;
            }
            r
        }
        Do::Front(kind, true) => {
            let p = NewpageParams { ty: Some("front".into()), generated: Some(kind), after: v.last_front, ..Default::default() };
            let back = v.page;
            let r = t.call::<Newpage>(p).map(|_| ()).map_err(|e| e.to_string());
            // Stay on the page holding the toggles.
            let _ = t.call::<Openpage>(OpenpageParams { page: back, sheet: None });
            r
        }
        Do::Front(kind, false) => {
            let pages: Vec<PageId> = v.front.iter().filter(|f| f.kind == kind).flat_map(|f| f.pages.iter().map(|(p, _)| *p)).collect();
            t.call::<Deletepage>(DeletepageParams { page: None, pages: Some(ecad_electrical::commands::input::Bounded(pages)) })
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        Do::Settings(id) => {
            t.open_settings(crate::settings::Section::PageTypes);
            t.settings.pages.selected = Some(id);
            Ok(())
        }
    };
    match r {
        Ok(()) => t.settings.page_tab.error = None,
        Err(e) => {
            t.cad.session.echo(e.clone());
            if let Some(ed) = &mut t.settings.page_tab.editor {
                ed.error = Some(e.clone());
            }
            t.settings.page_tab.error = Some(e);
        }
    }
}
