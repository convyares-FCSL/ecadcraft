//! Compare revisions: the changes between two issued revisions, or between one and the drawing as it stands, as a list
//! under the canvas and marked on the pages. A header over the canvas picks the two, draws clouds round what changed, and closes it.
//!
//! # Semantics
//! - The changes are `comparerevisions`' ([`ecad_engine::history::compare`]). Against the drawing as it stands they are read
//!   again when the project changes; between two revisions they never do.
//! - **Marks**, painted over the page and never drawn in it: added is a solid outline, removed a dashed one with a cross,
//!   moved or changed a dash-dot one, each in its own colour too, so they are told apart without colour.
//! - A row goes to its place. On the drawing as it stands that is the page itself; a page of an issued revision, or one that
//!   is gone, opens in the preview, marked the same way.
//!
//! It opens from Release ▸ Revisions and from History ([`App::open_compare`]) and shows in Draw only.

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_electrical::releases::compare::{Kind, Outline, Row};
use ecad_engine::history::clouds::{Cloudchanges, CloudchangesParams};
use ecad_engine::history::compare::{Closecompare, ClosecompareParams, Comparerevisions, ComparerevisionsParams};
use ecad_model::{Document, PageId, Pt};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::Select;
use ecad_widgets::prim::{Button, Tone};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{line, space, ui_type};
use eframe::egui::{self, Pos2, Rect, Shape, Stroke, vec2};

use crate::shell::app::App;
use crate::shell::{Slots, bar};

/// The header's Close compare button.
pub const CLOSE: &str = "Close compare";
/// Its button that draws clouds round what is listed.
pub const CLOUD: &str = "Cloud what changed";
/// The author ids of the header's two choices.
pub const FROM: &str = "ecad.compare.from";
pub const TO: &str = "ecad.compare.to";

const PAGE: ColumnId = ColumnId(0);
const THING: ColumnId = ColumnId(1);
const CHANGE: ColumnId = ColumnId(2);
const FIELD: ColumnId = ColumnId(3);
const WAS: ColumnId = ColumnId(4);
const NOW: ColumnId = ColumnId(5);

/// The marks' line, its dash and gap, and the dot of a dash-dot line, px.
const MARK_PX: f32 = 2.0;
const DASH_PX: f32 = 9.0;
const GAP_PX: f32 = 5.0;
const DOT_PX: f32 = 2.0;
/// Room between a thing and the outline round it, px.
const PAD_PX: f32 = 4.0;
/// Seconds without an edit before the changes are read again.
const SETTLE_S: f64 = 0.4;

/// A mark on a page: what happened, and where.
pub type Marks = Vec<(Kind, Outline)>;

#[derive(Debug, Default)]
pub(crate) struct Rows {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
}

impl TableSource for Rows {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn contains(&self, key: usize) -> bool {
        key < self.rows.len()
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(key) else { return Cell::Empty };
        match col {
            PAGE => Cell::Read { text: r.page_shown.clone(), go: r.page.is_some() },
            THING => Cell::Text(crate::text::said(&r.thing)),
            CHANGE => Cell::Badge(crate::text::label(r.kind.words()).to_string(), tone(r.kind)),
            FIELD => Cell::Text(crate::text::label(&r.field).to_string()),
            WAS => Cell::read(r.was.clone()),
            NOW => Cell::Text(r.now.clone()),
            _ => Cell::Empty,
        }
    }
}

fn tone(k: Kind) -> Tone {
    match k {
        Kind::Added => Tone::Ok,
        Kind::Removed => Tone::Error,
        Kind::Moved | Kind::Changed => Tone::Warning,
    }
}

/// The colour a mark of this kind has on `sheet`.
fn ink(k: Kind, sheet: &ecad_model::palette::Sheet) -> egui::Color32 {
    ecad_widgets::color(match k {
        Kind::Added => sheet.wire_end_attached,
        Kind::Removed => sheet.error,
        Kind::Moved | Kind::Changed => sheet.warning,
    })
}

/// A line in the form its kind has.
fn stroke(path: &[Pos2], k: Kind, colour: egui::Color32) -> Vec<Shape> {
    let s = Stroke::new(MARK_PX, colour);
    match k {
        Kind::Added => vec![Shape::line(path.to_vec(), s)],
        Kind::Removed => Shape::dashed_line(path, s, DASH_PX, GAP_PX),
        Kind::Moved | Kind::Changed => Shape::dashed_line_with_offset(path, s, &[DASH_PX, DOT_PX], &[GAP_PX, GAP_PX], 0.0),
    }
}

/// Paint `marks` over a page, `at` its points on screen.
pub(crate) fn paint(p: &egui::Painter, at: impl Fn(Pt) -> Pos2, sheet: &ecad_model::palette::Sheet, marks: &Marks) {
    for (k, outline) in marks {
        let colour = ink(*k, sheet);
        match outline {
            Outline::Line(points) => {
                p.extend(stroke(&points.iter().map(|x| at(*x)).collect::<Vec<_>>(), *k, colour));
            }
            Outline::Box(lo, hi) => {
                let r = Rect::from_two_pos(at(*lo), at(*hi)).expand(PAD_PX);
                p.extend(stroke(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], *k, colour));
                if *k == Kind::Removed {
                    p.extend(stroke(&[r.left_top(), r.right_bottom()], *k, colour));
                    p.extend(stroke(&[r.right_top(), r.left_bottom()], *k, colour));
                }
            }
        }
    }
}

/// Compare's state while it is open.
#[derive(Debug)]
pub struct CompareView {
    /// The issued revisions, newest first.
    revs: Vec<String>,
    from: Option<String>,
    /// `None`: the drawing as it stands.
    to: Option<String>,
    rows: Rows,
    table: Table<usize>,
    /// The marks of each page: of the later state's pages, and of the earlier one's that are gone.
    marks: BTreeMap<PageId, Marks>,
    /// The two states, for the pages the canvas does not show.
    docs: Option<(Arc<Document>, Option<Arc<Document>>)>,
    error: Option<String>,
    /// The project, its change count and the comparison last read.
    seen: Option<(u64, u64, u64)>,
    /// When the project last changed, by egui's time: the changes are read again once it has settled.
    changed_at: Option<(u64, f64)>,
    /// Times the changes were read (tests).
    pub reads: u64,
}

impl Default for CompareView {
    fn default() -> Self {
        let mut table = Table::new("ecad.compare", en!("shell.compare.changes"));
        table.empty = crate::text::label(en!("shell.compare.nothing_changed"));
        Self {
            revs: Vec::new(),
            from: None,
            to: None,
            rows: Rows {
                cols: vec![
                    Column::read(PAGE.0, en!("cables.detail.page"), Width::Initial(70.0)).groupable(),
                    Column::read(THING.0, en!("shell.compare.what"), Width::Initial(210.0)),
                    Column::read(CHANGE.0, en!("shell.compare.change"), Width::Initial(100.0)).groupable(),
                    Column::read(FIELD.0, en!("shell.compare.field"), Width::Initial(140.0)),
                    Column::read(WAS.0, en!("shell.compare.was"), Width::Initial(180.0)),
                    Column::read(NOW.0, en!("shell.compare.now"), Width::Remainder),
                ],
                ..Rows::default()
            },
            table,
            marks: BTreeMap::new(),
            docs: None,
            error: None,
            seen: None,
            changed_at: None,
            reads: 0,
        }
    }
}

impl CompareView {
    /// The changes listed.
    pub fn rows(&self) -> &[Row] {
        &self.rows.rows
    }

    /// The marks on `page` of the drawing as it stands; none while two issued revisions are compared.
    pub fn marks_on(&self, page: PageId) -> Option<&Marks> {
        self.marks.get(&page).filter(|_| self.to.is_none())
    }

    fn take(&mut self, rows: Vec<Row>) {
        self.marks.clear();
        for r in &rows {
            for m in &r.marks {
                let on = self.marks.entry(m.page).or_default();
                let mark = (r.kind, m.outline.clone());
                // A thing with several changed fields is marked once.
                if on.last() != Some(&mark) {
                    on.push(mark);
                }
            }
        }
        self.rows.keys = (0..rows.len()).collect();
        self.rows.rows = rows;
        self.table.update(&self.rows, Changed::All);
        self.reads += 1;
    }
}

impl App {
    /// Open Compare over the canvas (Draw): the last issued revision against the drawing as it stands.
    pub fn open_compare(&mut self) {
        let last = self.issued_revisions().into_iter().next();
        self.compare(last, None);
    }

    /// Open Compare on revision `from`, against `to` (`None`: the drawing as it stands).
    pub fn compare(&mut self, from: Option<String>, to: Option<String>) {
        self.shell.state.set_workspace(crate::shell::Workspace::Draw);
        self.shell.state.compare = true;
        let revs = self.issued_revisions();
        self.shell.compare = CompareView { revs, from, to, reads: self.shell.compare.reads, ..CompareView::default() };
        let v = &self.shell.compare;
        let Some(from) = v.from.clone() else {
            self.shell.compare.table.empty = crate::text::label(en!("shell.compare.nothing_issued"));
            return;
        };
        let params = ComparerevisionsParams { from, to: v.to.clone(), limit: Some(0) };
        self.shell.compare.error = self.call::<Comparerevisions>(params).err().map(|e| e.to_string());
        self.compare_read();
    }

    /// Draw clouds round what changed since revision `from`, or since the newest issued; why not, when it is refused.
    pub(crate) fn cloud_changes(&mut self, from: Option<String>) -> Option<String> {
        self.call::<Cloudchanges>(CloudchangesParams { from }).err().map(|e| e.to_string())
    }

    /// Close Compare, dropping what it holds.
    pub fn close_compare(&mut self) {
        self.shell.state.compare = false;
        self.shell.compare = CompareView::default();
        if self.dialogs.preview.as_ref().is_some_and(|p| !p.marks.is_empty()) {
            self.dialogs.preview = None;
        }
        if self.project_open() {
            let _ = self.call::<Closecompare>(ClosecompareParams::default());
        }
    }

    /// The issued revisions, newest first.
    pub(crate) fn issued_revisions(&mut self) -> Vec<String> {
        let Some(p) = self.project.clone() else { return Vec::new() };
        let read = p.read(&mut self.cad.session, |p, _| {
            ecad_electrical::releases::revisions::issued(p.ledger.document()).iter().rev().map(|r| r.rev().to_string()).collect()
        });
        read.unwrap_or_default()
    }

    /// Read the changes of the comparison the project holds.
    fn compare_read(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let serial = self.seen.project_serial;
        let read = p.read(&mut self.cad.session, |p, _| {
            let c = p.display.comparison.as_ref()?;
            let docs = (c.from.doc.clone(), c.to.as_ref().map(|t| t.doc.clone()));
            Some((c.id, p.change_count(), docs, p.compared_rows()?))
        });
        let v = &mut self.shell.compare;
        match read.ok().flatten() {
            Some((id, count, docs, rows)) => {
                v.seen = Some((serial, count, id));
                v.docs = Some(docs);
                v.take(rows);
            }
            None => {
                v.docs = None;
                v.take(Vec::new());
            }
        }
    }

    /// Follow the project: read the changes again once an edit has settled; start over on another project.
    fn compare_follow(&mut self, ctx: &egui::Context) {
        let Some((serial, count, _)) = self.shell.compare.seen else { return };
        if self.project.is_none() || self.seen.project_serial != serial {
            self.close_compare();
            return;
        }
        let at = self.change_count();
        let v = &mut self.shell.compare;
        if v.to.is_some() || at == count {
            return;
        }
        let now = ctx.input(|i| i.time);
        match v.changed_at {
            Some((c, since)) if c == at && now - since >= SETTLE_S => {
                v.changed_at = None;
                self.compare_read();
            }
            Some((c, _)) if c == at => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            _ => {
                v.changed_at = Some((at, now));
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    /// Go to where row `key` is.
    pub fn compare_goto(&mut self, key: usize) {
        let v = &self.shell.compare;
        let Some(r) = v.rows.rows.get(key) else { return };
        let Some(page) = r.page else { return };
        let at =
            r.marks.iter().find(|m| m.page == page).map(|m| m.outline.bounds()).map(|(lo, hi)| Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0));
        let Some((from, to)) = v.docs.clone() else { return };
        let past = match to {
            Some(to) if to.pages().contains_key(&page) => Some((to, v.to.clone().unwrap_or_default())),
            None if self.page_exists(page) => None,
            _ => Some((from, self.shell.compare.from.clone().unwrap_or_default())),
        };
        match past {
            None => match at {
                Some(at) => self.goto_place(page, at),
                None => {
                    let _ = self.show_page(page);
                }
            },
            Some((doc, rev)) => {
                let marks = self.shell.compare.marks.get(&page).cloned().unwrap_or_default();
                let mut p = crate::pages::preview::Preview::new(page, None, None);
                p.revision = Some((doc, tr!("pages.page_preview.rev_rev", rev = rev)));
                p.marks = marks;
                if let Some(r) = self.cad.canvas.rect {
                    p.place(r);
                }
                self.dialogs.preview = Some(p);
            }
        }
    }

    fn page_exists(&mut self, page: PageId) -> bool {
        let Some(p) = self.project.clone() else { return false };
        p.read(&mut self.cad.session, |p, _| p.ledger.document().pages().contains_key(&page)).unwrap_or(false)
    }
}

/// The header's width under which its key gives the counts alone.
const KEY_WORDS_W: f32 = 980.0;

/// How many of each kind there are, each after a piece of its line: the marks' key.
fn key(ui: &mut egui::Ui, rows: &[Row]) {
    let short = ui.max_rect().width() < KEY_WORDS_W;
    let sheet = &ecad_model::palette::sheet::PAPER;
    let dark = ecad_widgets::theme() == ecad_widgets::Theme::Dark;
    let sheet = if dark { &ecad_model::palette::sheet::DARK } else { sheet };
    for (k, words) in
        [(Kind::Added, tr!("shell.compare.added")), (Kind::Removed, tr!("shell.compare.removed")), (Kind::Changed, tr!("shell.compare.changed"))]
    {
        let n = rows.iter().filter(|r| tone(r.kind) == tone(k)).count();
        let (r, _) = ui.allocate_exact_size(vec2(3.0 * DASH_PX + 3.0 * GAP_PX, ecad_widgets::tokens::size::CONTROL), egui::Sense::hover());
        ui.painter().extend(stroke(&[r.left_center(), r.right_center()], k, ink(k, sheet)));
        let said = if short { n.to_string() } else { format!("{words} {n}") };
        let text = egui::RichText::new(said).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
        ui.label(text).on_hover_text(words);
        ui.add_space(space::S);
    }
}

/// Draw the header and the list, while Compare is open.
pub fn show(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let Some((head, list)) = slots.compare else { return };
    t.compare_follow(ui.ctx());
    let s = ecad_widgets::SHELL;
    let hair = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
    crate::shell::fill(ui, head, s.panel);
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, hair);
    let (mut close, mut cloud) = (false, false);
    let mut choice: Option<(Option<String>, Option<String>)> = None;
    crate::shell::in_rect(ui, head, "ecad.compare.head", |ui| {
        ui.allocate_ui_with_layout(head.size(), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_space(space::M);
            let v = &t.shell.compare;
            let named: Vec<String> = v.revs.iter().map(|r| tr!("shell.compare.rev_last", last = r.clone())).collect();
            let names: Vec<&str> = named.iter().map(String::as_str).collect();
            let mut from = v.from.as_ref().and_then(|f| v.revs.iter().position(|r| r == f)).unwrap_or(usize::MAX);
            let width = 110.0;
            if Select::new(&mut from, &names, tr!("shell.compare.from")).author_id(FROM).width(width).show(ui).changed() {
                choice = Some((v.revs.get(from).cloned(), v.to.clone()));
            }
            ui.label("\u{2192}");
            // The drawing as it stands, then the revisions.
            let mut to_names = vec![tr!("shell.compare.now")];
            to_names.extend(names.iter().copied());
            let mut to = v.to.as_ref().and_then(|f| v.revs.iter().position(|r| r == f)).map_or(0, |i| i + 1);
            if Select::new(&mut to, &to_names, tr!("shell.compare.to")).author_id(TO).width(width).show(ui).changed() {
                choice = Some((v.from.clone(), to.checked_sub(1).and_then(|i| v.revs.get(i).cloned())));
            }
            ui.add_space(space::M);
            match &v.error {
                Some(e) => {
                    ui.label(egui::RichText::new(e).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(s.error)));
                }
                None => key(ui, v.rows()),
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(space::M);
                close = ui.add(Button::new(crate::text::label(CLOSE))).clicked();
                // Clouds are drawn on the drawing as it stands.
                if t.shell.compare.to.is_none() {
                    cloud = ui.add(Button::new(crate::text::label(CLOUD))).clicked();
                }
            });
        });
    });

    crate::shell::fill(ui, list, s.panel);
    ui.painter().hline(list.x_range(), list.top() + 0.5, hair);
    let mut goto = None;
    crate::shell::in_rect(ui, list.shrink2(vec2(space::M, space::XS)), "ecad.compare.list", |ui| {
        let v = &mut t.shell.compare;
        for e in v.table.show(ui, &v.rows) {
            match e {
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => goto = Some(key),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                _ => {}
            }
        }
    });

    if let Some(k) = goto {
        t.compare_goto(k);
    }
    if let Some((from, to)) = choice {
        t.compare(from, to);
    }
    if cloud {
        let from = t.shell.compare.from.clone();
        t.shell.compare.error = t.cloud_changes(from);
    }
    if close {
        t.close_compare();
    }
}
