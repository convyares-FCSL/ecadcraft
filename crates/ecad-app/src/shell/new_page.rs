//! The + Page picker: every + that adds a page asks for a page type
//! (and, for Front sheet and Report, the generated kind; for Panel layout, the location), then runs one
//! `newpage {type, generated?, after | folder}` (`newpage {location}` for a panel layout page: a location
//! that has its page opens it, one without gets its enclosure and page in one transaction). Panel layout's
//! last row, **New location…**, opens Settings ▸ Project info with a new location row ready to type in; with no
//! locations yet it is the only row, and says so. The page goes right after the open page (the page well's + and
//! the Book header's +) or last in a group (a group row's +); the type never moves it.
//!
//! Keys: ↑ ↓ move, → opens a kind list, ← closes it, Enter adds, Esc closes and writes nothing.
//! Clicking outside closes it.
//!
//! # Update map
//! None while open: it reads the types, the book and the next number once, on opening.

use ecad_electrical::styles::page::{self as ptype};
use ecad_model::GenKind;
use ecad_model::document::book::Book;
use ecad_model::objects::styles::page::Holds;
use ecad_model::{FolderId, PageId, ReportId, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Key, Modifiers, Pos2, Rect, Sense, pos2, vec2};
use serde_json::json;

use crate::shell::app::App;
use crate::shell::bar;

/// A page type's thumbnail.
const THUMB: egui::Vec2 = egui::vec2(24.0, 16.0);

/// The picker's stable id (its author id); its accessible name is "New page".
pub const PICKER: &str = "ecad.newpage.picker";
/// The list's width and row height.
pub(crate) const WIDTH: f32 = 220.0;
pub const ROW_H: f32 = 28.0;

/// What a second-list row adds.
#[derive(Debug, Clone, PartialEq)]
pub enum KindOf {
    /// A generated kind (Front sheet, Report): the `generated` value.
    Generated(GenKind),
    /// A page of this report.
    Report(ReportId),
    /// A location's panel layout page, by its tag (`+CP1`).
    Location(String),
    /// Panel layout's **New location…**: Settings ▸ Project info, its location row open.
    NewLocation,
}

/// One row of a type's second list: a generated kind under Front sheet or Report, a location under Panel
/// layout.
#[derive(Debug, Clone, PartialEq)]
pub struct KindRow {
    pub label: String,
    pub kind: KindOf,
    /// The terminal plan's style for Terminal strips.
    pub style: Option<&'static str>,
    /// The numbers of the pages of this kind (this location's panel layout page) already in the book.
    pub in_book: Vec<String>,
}

impl KindRow {
    /// Its stable id (its author id; its accessible name is its label): `ecad.newpage.kind.cover`, `ecad.newpage.kind.terminal_blocks-graphic`,
    /// `ecad.newpage.location.+CP1`, `ecad.newpage.location.new`.
    pub fn name(&self) -> String {
        match (&self.kind, self.style) {
            (KindOf::Generated(k), Some(s)) => format!("ecad.newpage.kind.{}-{s}", ecad_model::Word::word(*k)),
            (KindOf::Generated(k), None) => format!("ecad.newpage.kind.{}", ecad_model::Word::word(*k)),
            (KindOf::Report(id), _) => format!("ecad.newpage.report.{}", id.hex()),
            (KindOf::Location(tag), _) => format!("ecad.newpage.location.{tag}"),
            (KindOf::NewLocation, _) => "ecad.newpage.location.new".to_string(),
        }
    }
}

/// Panel layout's second list: each location by its full designation and description (`+CP1 · Control panel`), with the
/// number of its page when it has one, then **New location…**.
fn location_rows(doc: &ecad_model::Document, book: &Book) -> Vec<KindRow> {
    use ecad_electrical::locations::designations::{Aspect, entries};
    let mut out: Vec<KindRow> = entries(doc, Aspect::Location)
        .into_iter()
        .map(|l| {
            let tag = l.designation;
            let label = l.description.map_or_else(|| tag.clone(), |d| format!("{tag} \u{b7} {d}"));
            let id = ecad_model::hex_id(&l.key).map(ecad_model::LocationId);
            let page = id.and_then(|id| ecad_electrical::panel::enclosure_at(doc, id)).and_then(|e| ecad_electrical::panel::page_of(doc, e));
            KindRow { label, kind: KindOf::Location(tag), style: None, in_book: page.map(|p| book.number(doc, p)).into_iter().collect() }
        })
        .collect();
    // With no locations, the one row says why the list is empty.
    let label = if out.is_empty() { tr!("shell.new_page.no_locations_yet_add_one") } else { tr!("shell.new_page.new_location") };
    out.push(KindRow { label: label.to_string(), kind: KindOf::NewLocation, style: None, in_book: Vec::new() });
    out
}

/// One page type row.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRow {
    pub id: StyleRef,
    pub name: String,
    pub holds: Holds,
    pub enabled: bool,
    pub kinds: Vec<KindRow>,
}

/// The picker while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    /// `None`: at the pointer, when first drawn.
    pub anchor: Option<Pos2>,
    /// Opens above the anchor (the bottom bar), else below it (the Book).
    pub above: bool,
    pub after: Option<PageId>,
    pub folder: Option<FolderId>,
    pub rows: Vec<TypeRow>,
    /// The number the new page will get.
    pub number: String,
    pub hi: usize,
    /// The open kind list's highlighted row.
    pub sub: Option<usize>,
    /// Frames shown: a click outside on the frame it opened is the click that opened it.
    frames: u32,
}

/// The second list of a type that `holds` pages ECAD makes: each kind, and each of `reports` after the terminal strips.
fn kind_rows(holds: Holds, doc: &ecad_model::Document, book: &Book, reports: &[(ReportId, String)]) -> Vec<KindRow> {
    let mut out = Vec::new();
    for k in ptype::kinds(holds) {
        let in_book = |style: Option<&str>| -> Vec<String> {
            book.order
                .iter()
                .filter(|p| ecad_electrical::pages::generated::kind_of(doc, **p) == Some(*k))
                .filter(|p| {
                    *k != GenKind::TerminalBlocks
                        || (ecad_electrical::terminal_strips::pages::style_of(doc, **p) == ecad_electrical::terminal_strips::pages::Style::Graphic)
                            == style.is_some()
                })
                .map(|p| book.number(doc, *p))
                .collect()
        };
        out.push(KindRow { label: k.title().to_string(), kind: KindOf::Generated(*k), style: None, in_book: in_book(None) });
        if *k == GenKind::TerminalBlocks {
            let g = ecad_electrical::defaults::strip_pages::GRAPHIC;
            out.push(KindRow {
                label: ecad_electrical::terminal_strips::pages::TITLE.to_string(),
                kind: KindOf::Generated(*k),
                style: Some(g),
                in_book: in_book(Some(g)),
            });
            for (id, name) in reports {
                let shows = |p: &&PageId| doc.pages().get(p).and_then(|p| p.kind.report()) == Some(*id);
                let in_book = book.order.iter().filter(shows).map(|p| book.number(doc, *p)).collect();
                out.push(KindRow { label: name.clone(), kind: KindOf::Report(*id), style: None, in_book });
            }
        }
    }
    out
}

impl App {
    /// The page the page well's + adds after: the open page, or the page it added there last while that one waits in the other
    /// workspace, so pages added one after another stand in the order they were added.
    pub(crate) fn new_page_goes_after(&self) -> Option<PageId> {
        let open = self.panel.active?;
        let last = self.shell.waits_behind.filter(|(front, last)| *front == open && self.panel.rows().iter().any(|r| r.id == *last));
        Some(last.map_or(open, |(_, last)| last))
    }

    /// Open the picker at `anchor`: after `after` (the open page) or last in `folder`.
    pub fn open_new_page_picker(&mut self, anchor: Option<Pos2>, above: bool, after: Option<PageId>, folder: Option<FolderId>) {
        let Some(p) = self.project.clone() else { return };
        let built = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let book = Book::of(doc);
            let after = after.filter(|a| doc.pages().contains_key(a));
            let folder = folder.filter(|f| doc.folders().contains_key(f));
            let (f, _, place) = ecad_electrical::pages::commands::sheets::new_page_at(doc, &book, folder, after).ok()?;
            let number = ecad_electrical::pages::commands::sheets::next_number(doc, &book, f, place, p.derived().page_reports(doc));
            let reports = p.derived().reports(doc).offered(doc);
            let rows: Vec<TypeRow> = ptype::ordered(doc)
                .into_iter()
                .map(|r| {
                    let holds = ptype::draw_of(doc, &r.id).holds;
                    let panel = r.id == StyleRef::Builtin(ptype::PANEL.into());
                    let kinds = if panel { location_rows(doc, &book) } else { kind_rows(holds, doc, &book, &reports) };
                    TypeRow { kinds, enabled: true, name: r.name, holds, id: r.id }
                })
                .collect();
            // The open page's type from the page well, the group's from a group row (its last
            // page's), Schematic otherwise.
            let like = after.or_else(|| {
                folder.and_then(|f| book.order.iter().rev().find(|p| ecad_model::document::book::folder_of(doc, **p) == Some(f)).copied())
            });
            let want = like.map_or(StyleRef::Builtin(ptype::SCHEMATIC.into()), |pg| ptype::type_of(doc, pg));
            let hi = rows
                .iter()
                .position(|r| r.id == want && r.enabled)
                .or_else(|| rows.iter().position(|r| r.id.text() == ptype::SCHEMATIC))
                .unwrap_or(0);
            Some(Picker { anchor, above, after, folder, rows, number, hi, sub: None, frames: 0 })
        });
        if let Ok(Some(picker)) = built {
            self.shell.new_page = Some(picker);
        }
    }

    /// Open the picker on Panel layout's list of locations, for a page last in the Book's target folder (the Book's
    /// ▾ menu): a panel layout page is made for a location.
    pub fn open_panel_layout_picker(&mut self) {
        self.open_new_page_picker(None, false, None, self.panel.target_folder());
        if let Some(pk) = self.shell.new_page.as_mut()
            && let Some(i) = pk.rows.iter().position(|r| r.id == StyleRef::Builtin(ptype::PANEL.into()))
        {
            pk.hi = i;
            pk.sub = Some(0);
        }
    }

    /// Run the row (and kind) chosen: one `newpage`, then show the page and put the Book's
    /// rename field on its title.
    fn add_from_picker(&mut self, row: usize, kind: Option<usize>) {
        let Some(pk) = self.shell.new_page.take() else { return };
        let Some(r) = pk.rows.get(row) else { return };
        let mut v = json!({"type": r.id.text()});
        let mut location = false;
        match kind.and_then(|k| r.kinds.get(k)).map(|k| (&k.kind, k.style)) {
            Some((KindOf::Generated(g), style)) => {
                v["generated"] = json!(ecad_model::Word::word(*g));
                if let Some(s) = style {
                    v["style"] = json!(s);
                }
            }
            Some((KindOf::Report(id), _)) => v["report"] = json!(id.hex()),
            Some((KindOf::Location(tag), _)) => {
                v["location"] = json!(tag);
                location = true;
            }
            Some((KindOf::NewLocation, _)) => {
                self.open_settings(crate::settings::Section::Project);
                self.settings.adding = Some(ecad_electrical::locations::designations::Aspect::Location);
                return;
            }
            None => {}
        }
        match (pk.after, pk.folder) {
            (Some(a), _) => v["after"] = json!(a.hex()),
            (None, Some(f)) => v["folder"] = json!(f.hex()),
            _ => {}
        }
        let after_number = pk.after.and_then(|a| self.panel.rows().iter().find(|x| x.id == a).map(|x| x.number.clone()));
        // Forgotten by the page well once another page is in front, as `page` itself is when its workspace is the one shown.
        let open = self.panel.active.filter(|_| pk.after.is_some());
        if location {
            let had: Vec<PageId> = self.panel.rows().iter().map(|x| x.id).collect();
            // The command echoes what it added; a location that has its page opens it.
            match self.run_value("newpage", v) {
                Ok(res) => {
                    self.refresh_panel();
                    let made = ecad_engine::commands::reply::new_page(&res).map(|r| r.page).filter(|p| !had.contains(p));
                    self.shell.waits_behind = open.zip(made);
                }
                Err(e) => self.cad.session.echo(e.to_string()),
            }
            return;
        }
        match self.run_value("newpage", v) {
            Ok(res) => {
                let reply = ecad_engine::commands::reply::new_page(&res);
                let number = reply.as_ref().map(|r| r.number.clone()).unwrap_or_default();
                let line = match after_number {
                    Some(n) => tr!(
                        "shell.new_page.added_page_number_name_after_n",
                        number = number.to_string(),
                        name = r.name.to_string(),
                        n = n.to_string()
                    ),
                    None => tr!("shell.new_page.added_page_number_name", number = number.to_string(), name = r.name.to_string()),
                };
                self.cad.session.echo(line);
                let page = reply.map(|r| r.page);
                if let Some(page) = page {
                    self.refresh_panel();
                    self.shell.waits_behind = open.map(|open| (open, page));
                    self.panel.start_rename(page);
                }
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
    }

    /// Draw the picker when it is open, and take its keys. Called before the shell's keys.
    pub(crate) fn new_page_frame(&mut self, ctx: &egui::Context) {
        let Some(pk) = self.shell.new_page.clone() else { return };
        let n = pk.rows.len();
        // Keys first, so the shell's arrows and Enter never reach the page under it.
        let (up, down, right, left, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        let esc = crate::shell::keys::take_escape(ctx);
        if esc {
            self.shell.new_page = None;
            return;
        }
        let mut pk = pk;
        pk.frames += 1;
        if pk.anchor.is_none() {
            let at = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_else(|| ctx.content_rect().center());
            pk.above = at.y > ctx.content_rect().center().y;
            pk.anchor = Some(at);
        }
        let anchor = pk.anchor.unwrap_or_default();
        let kinds = |pk: &Picker| pk.rows.get(pk.hi).map_or(0, |r| r.kinds.len());
        match pk.sub {
            Some(s) => {
                let k = kinds(&pk);
                if up && s > 0 {
                    pk.sub = Some(s - 1);
                }
                if down && s + 1 < k {
                    pk.sub = Some(s + 1);
                }
                if left {
                    pk.sub = None;
                }
            }
            None => {
                let step = |from: usize, d: isize| -> usize {
                    let mut i = from as isize;
                    for _ in 0..n {
                        i = (i + d).rem_euclid(n.max(1) as isize);
                        if pk.rows.get(i as usize).is_some_and(|r| r.enabled) {
                            break;
                        }
                    }
                    i as usize
                };
                if up {
                    pk.hi = step(pk.hi, -1);
                }
                if down {
                    pk.hi = step(pk.hi, 1);
                }
                if right && kinds(&pk) > 0 {
                    pk.sub = Some(0);
                }
            }
        }
        if enter {
            let (row, sub, has) = (pk.hi, pk.sub, kinds(&pk) > 0);
            self.shell.new_page = Some(pk);
            match (sub, has) {
                (Some(k), _) => self.add_from_picker(row, Some(k)),
                (None, true) => {
                    if let Some(p) = &mut self.shell.new_page {
                        p.sub = Some(0);
                    }
                }
                (None, false) => self.add_from_picker(row, None),
            }
            return;
        }
        let s = ecad_widgets::SHELL;
        let h = ROW_H * n as f32 + 2.0 * space::XS;
        let top = if pk.above { anchor.y - h - space::S } else { anchor.y + space::S };
        let screen = ctx.content_rect();
        let x = (anchor.x - WIDTH / 2.0).clamp(screen.left() + space::S, (screen.right() - 2.0 * WIDTH - space::S).max(screen.left()));
        let list = Rect::from_min_size(pos2(x, top.max(screen.top())), vec2(WIDTH, h));
        let mut chosen: Option<(usize, Option<usize>)> = None;
        let mut open_sub: Option<(usize, Option<usize>)> = None;
        let area = egui::Area::new(egui::Id::unique(PICKER)).order(egui::Order::Foreground).fixed_pos(list.min).show(ctx, |ui| {
            ui.set_min_size(list.size());
            let p = ui.painter().clone();
            p.rect_filled(list, 6.0, ecad_widgets::color(s.raised));
            p.rect_stroke(
                list,
                6.0,
                egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
                egui::StrokeKind::Inside,
            );
            let ground = ui.interact(list, egui::Id::unique((PICKER, "ground")), Sense::hover());
            ground.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Menu, true, tr!("commands.actions.new_page")));
            ecad_widgets::prim::author_id(&ground, PICKER);
            for (i, row) in pk.rows.iter().enumerate() {
                let r = Rect::from_min_size(
                    pos2(list.left() + space::XS, list.top() + space::XS + ROW_H * i as f32),
                    vec2(WIDTH - 2.0 * space::XS, ROW_H),
                );
                let resp =
                    ui.interact(r, egui::Id::unique(("ecad.newpage.type", row.id.text())), if row.enabled { Sense::click() } else { Sense::hover() });
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, row.enabled, i == pk.hi, crate::text::label(&row.name)));
                ecad_widgets::prim::author_id(&resp, &format!("ecad.newpage.type.{}", row.id.text()));
                if (i == pk.hi || resp.hovered()) && row.enabled {
                    p.rect_filled(r, 4.0, ecad_widgets::color(if i == pk.hi { s.accent_soft } else { s.hover }));
                }
                if resp.hovered() && row.enabled && !row.kinds.is_empty() {
                    open_sub = Some((i, pk.sub.filter(|_| pk.hi == i)));
                }
                if resp.clicked() {
                    if row.kinds.is_empty() {
                        chosen = Some((i, None));
                    } else {
                        open_sub = Some((i, Some(0)));
                    }
                }
                let th = Rect::from_min_size(pos2(r.left() + space::S, r.center().y - THUMB.y / 2.0), THUMB);
                crate::settings::pages::thumbnail(&p, th, &row.id, row.holds);
                let ink = if row.enabled { s.text } else { s.text_3 };
                p.text(
                    pos2(th.right() + space::M, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    crate::text::label(&row.name),
                    bar::font(ui, ui_type::BODY),
                    ecad_widgets::color(ink),
                );
                let right = if row.kinds.is_empty() { pk.number.clone() } else { "\u{203a}".to_string() };
                p.text(
                    pos2(r.right() - space::S, r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    right,
                    bar::font(ui, ui_type::SMALL),
                    ecad_widgets::color(s.text_3),
                );
            }
        });
        // The kind list beside the highlighted row.
        let mut sub_rect = None;
        if let (Some(si), Some(row)) = (pk.sub, pk.rows.get(pk.hi)) {
            let k = row.kinds.len();
            let sh = ROW_H * k as f32 + 2.0 * space::XS;
            let y0 = (list.top() + space::XS + ROW_H * pk.hi as f32 - space::XS).min(screen.bottom() - sh).max(screen.top());
            let sl = Rect::from_min_size(pos2(list.right() + space::XXS, y0), vec2(WIDTH, sh));
            sub_rect = Some(sl);
            egui::Area::new(egui::Id::unique((PICKER, "kinds"))).order(egui::Order::Foreground).fixed_pos(sl.min).show(ctx, |ui| {
                ui.set_min_size(sl.size());
                let p = ui.painter().clone();
                p.rect_filled(sl, 6.0, ecad_widgets::color(s.raised));
                p.rect_stroke(
                    sl,
                    6.0,
                    egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
                    egui::StrokeKind::Inside,
                );
                for (j, kr) in row.kinds.iter().enumerate() {
                    let r = Rect::from_min_size(
                        pos2(sl.left() + space::XS, sl.top() + space::XS + ROW_H * j as f32),
                        vec2(WIDTH - 2.0 * space::XS, ROW_H),
                    );
                    let resp = ui.interact(r, egui::Id::unique(("ecad.newpage.kind", kr.name())), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, j == si, &kr.label));
                    ecad_widgets::prim::author_id(&resp, &kr.name());
                    if j == si || resp.hovered() {
                        p.rect_filled(r, 4.0, ecad_widgets::color(if j == si { s.accent_soft } else { s.hover }));
                    }
                    if resp.clicked() {
                        chosen = Some((pk.hi, Some(j)));
                    }
                    p.text(
                        pos2(r.left() + space::M, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        &kr.label,
                        bar::font(ui, ui_type::BODY),
                        ecad_widgets::color(s.text),
                    );
                    let right = match (&kr.kind, kr.in_book.is_empty()) {
                        (KindOf::NewLocation, _) => String::new(),
                        (_, true) => pk.number.clone(),
                        (KindOf::Location(_), false) => tr!("shell.new_page.on_page", page = kr.in_book.join(", ").to_string()),
                        (KindOf::Generated(_) | KindOf::Report(_), false) => {
                            tr!("shell.new_page.in_the_book_in_book", in_book = kr.in_book.join(", ").to_string())
                        }
                    };
                    p.text(
                        pos2(r.right() - space::S, r.center().y),
                        egui::Align2::RIGHT_CENTER,
                        right,
                        bar::font(ui, ui_type::SMALL),
                        ecad_widgets::color(s.text_3),
                    );
                }
            });
        }
        if let Some((i, sub)) = open_sub {
            pk.hi = i;
            pk.sub = sub.or(pk.sub.filter(|_| pk.hi == i)).or(Some(0));
        }
        // A click outside both lists closes the picker (not on the frame it opened).
        let outside = ctx.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| !list.contains(at) && sub_rect.is_none_or(|r| !r.contains(at)))
        });
        let _ = area;
        if let Some((row, kind)) = chosen {
            self.shell.new_page = Some(pk);
            self.add_from_picker(row, kind);
            return;
        }
        if outside && pk.frames > 1 {
            self.shell.new_page = None;
            return;
        }
        self.shell.new_page = Some(pk);
    }
}

/// Where the picker opens for a + at `rect`: centred on it, above it when it is in the lower half
/// of the window.
pub(crate) fn anchor_of(ctx: &egui::Context, rect: Rect) -> (Pos2, bool) {
    let above = rect.center().y > ctx.content_rect().center().y;
    (if above { rect.center_top() } else { rect.center_bottom() }, above)
}
