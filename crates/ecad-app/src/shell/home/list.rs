//! Home's Recent view: the projects worked on here, those with a star first, and the picked one beside them with its
//! picture and what can be done with it.
//!
//! # Semantics
//! - A click picks a row, a double click opens it. Nothing picked is the open project, else the one worked on last.
//! - Only the rows on screen have their picture read and their file looked at ([`crate::shell::recents`]).
//! - Work that did not get into its file is said in a strip over the list, with the way to open it.
//! - A row has its project number, its customer and its latest revision as they were when the project was last open here; a
//!   right-click on it has what the card has.
//! - A file that is not there stays on the list: **Find the file**, a daily copy, or off the list.

use ecad_engine::recents::looks::{Found, Work};
use ecad_engine::recents::{When, when};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::style::NO_TINT;
use ecad_widgets::table::cells::fitted;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type, ui_type::TypeStyle};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use super::{
    AT_CHECKS, DAILY_COPY, Do, FIND_FILE, MENU, OPEN_PROJECT, PROPERTIES, PUT_BACK, PUT_BACK_OPEN, RENAME, ROW, SHOW_FOLDER, STAR, STEP_H, Step,
    TAKE_OFF, TEMPLATE, TIDY, UNFILED, UNFILED_CLOSE, UNFILED_LET_GO, UNFILED_OPEN, checks_words, folder_of, next_step, updated_banner, words,
};
use crate::pages::preview::Preview;
use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::recents::{OpensAt, SMALL_W};
use crate::shell::state::Recent;
use crate::shell::title_bar;

/// A group's heading: its words and the line under them.
const HEAD_H: f32 = ui_type::CAPTION.line + space::S;
/// A row, its picture and the room its star has at the right.
const ROW_H: f32 = 60.0;
const SMALL: egui::Vec2 = vec2(SMALL_W, 48.0);
const STAR_W: f32 = 44.0;
/// The room of a row's columns: its project number and customer, its revision, and when it was worked on; and the least its name
/// keeps beside them.
const NUMBER_W: f32 = 170.0;
const REVISION_W: f32 = 90.0;
const WHEN_W: f32 = 135.0;
const LEAST_NAME: f32 = 170.0;
/// The picked project's card: its part of the width and the least and most of it, and its largest height.
const CARD_PART: f32 = 0.371;
const CARD_W: [f32; 2] = [340.0, 520.0];
const CARD_H: f32 = 640.0;
/// An A sheet lying down, wide against high.
const SHEET: f32 = std::f32::consts::SQRT_2;
/// A picture smaller than this is left out.
const LEAST_PICTURE: f32 = 64.0;
/// The first start's block.
const FIRST: egui::Vec2 = vec2(520.0, 230.0);
/// How strongly the picture of a file that is not there shows.
const DIM: f32 = 0.43;

/// The project the card shows.
struct Picked {
    entry: Recent,
    /// It is the open one.
    open: bool,
    /// It is a sample, open to look at.
    sample: bool,
    found: Found,
}

fn hair(c: ecad_model::palette::Color) -> Stroke {
    Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(c))
}

/// `text` on one line with its middle at `y`, cut to `room`; its width.
fn line_at(ui: &egui::Ui, x: f32, y: f32, text: &str, style: TypeStyle, ink: ecad_model::palette::Color, room: f32) -> f32 {
    let ink = ecad_widgets::color(ink);
    let g = fitted(ui, text, style, ink, room);
    let w = g.size().x;
    ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, ink);
    w
}

/// `text` ending at `x`.
fn line_to(ui: &egui::Ui, x: f32, y: f32, text: &str, style: TypeStyle, ink: ecad_model::palette::Color) {
    let w = bar::text_width(ui, text, style);
    line_at(ui, x - w, y, text, style, ink, w + 1.0);
}

/// `path` with folders left out at its start until it fits: its end is what tells two projects apart.
fn end_of(ui: &egui::Ui, path: &str, style: TypeStyle, room: f32) -> String {
    let (mut shown, mut rest) = (path.to_string(), path);
    while bar::text_width(ui, &shown, style) > room {
        let Some((i, _)) = rest.char_indices().skip(1).find(|(_, c)| matches!(c, '/' | '\\')) else { break };
        rest = &rest[i..];
        shown = format!("\u{2026}{rest}");
    }
    shown
}

/// When it was last worked on; nothing when that is not known.
pub(crate) fn when_words(ms: u64) -> String {
    match when(ms, (crate::shell::host::host().now_ms)()) {
        Some(When::Today(time)) => tr!("shell.home.today", time = time),
        Some(When::Yesterday(time)) => tr!("shell.home.yesterday", time = time),
        Some(When::On(day)) => day,
        None => String::new(),
    }
}

/// `Rev 2`, or that none was issued; nothing when that is not known.
fn revision_words(r: &Recent) -> String {
    match r.revision.as_deref() {
        None => String::new(),
        Some("") => tr!("shell.home.no_revision").to_string(),
        Some(rev) => tr!("pages.page_preview.rev_rev", rev = rev.to_string()),
    }
}

/// The words that are there, with a dot between them.
fn dotted(words: &[&str]) -> String {
    words.iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ")
}

/// The right-click menu of the project `r`, open or `gone`.
fn menu(ui: &mut egui::Ui, r: &Recent, is_open: bool, gone: bool, todo: &mut Vec<Do>) {
    let mut item = |ui: &mut egui::Ui, id: &str, label: &str, off: Option<&str>, act: &dyn Fn(String) -> Do| {
        let mut b = ui.add_enabled(off.is_none(), egui::Button::new(label));
        prim::author_id(&b, &format!("{MENU}{id}"));
        if let Some(why) = off {
            b = b.on_disabled_hover_text(why);
        }
        if b.clicked() {
            todo.push(act(r.path.clone()));
            ui.close();
        }
    };
    if gone {
        item(ui, FIND_FILE, tr!("shell.home.find_file"), None, &Do::FindFile);
    } else {
        item(ui, OPEN_PROJECT, tr!("shell.home.carry_on"), None, &|p| if is_open { Do::CarryOn } else { Do::OpenFile(p) });
        ui.separator();
        item(ui, RENAME, tr!("devices.panel.rename"), None, &Do::AskRename);
        item(ui, PROPERTIES, tr!("shell.home.properties"), None, &|p| properties(is_open, p));
        item(ui, TEMPLATE, tr!("shell.home.use_as_template"), None, &Do::UseAsTemplate);
        item(ui, SHOW_FOLDER, tr!("shell.home.show_in_folder"), None, &Do::ShowFolder);
    }
    ui.separator();
    item(ui, TAKE_OFF, tr!("shell.home.take_off"), is_open.then_some(tr!("shell.home.open_one_stays")), &Do::TakeOff);
}

/// Go to the properties of the project at `path`.
fn properties(is_open: bool, path: String) -> Do {
    if is_open { Do::OwnProperties } else { Do::OpenAt(path, OpensAt::Properties) }
}

/// What a row says of its file.
fn state_words(found: &Found) -> Option<(&'static str, Tone)> {
    match (found.gone, found.work) {
        (true, _) => Some((tr!("shell.home.file_not_found"), Tone::Error)),
        (_, Some(Work::Kept)) => Some((tr!("shell.home.work_to_put_back"), Tone::Warning)),
        (_, Some(Work::Unsure)) => Some((tr!("shell.home.work_may_be_missing"), Tone::Warning)),
        _ => None,
    }
}

/// The Recent view.
pub(super) fn view(t: &mut App, ui: &mut egui::Ui, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = space::XS;
    ui.add_space(space::XL);
    if t.shell.home.updated {
        updated_banner(ui, w, todo);
    }
    // A project being read on the background pool, or compared with one on the list: its name, until that is done.
    let opening = t.files.opening.clone().map(|p| (p, true)).or_else(|| t.comparing().map(|p| (p.to_string(), false)));
    if let Some((path, opening)) = opening {
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = if opening { tr!("shell.home.opening_name", name = name) } else { tr!("shell.home.looking_in", name = name) };
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(ui_type::BODY.line));
            words(ui, &text, ui_type::BODY_EMPHASIS, s.text);
        })
        .response
        .on_hover_text(&path)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, &text));
        ecad_widgets::live::announce_new(ui.ctx(), "ecad.home.opening", &text);
        ui.add_space(space::L);
    }
    let ctx = ui.ctx().clone();
    t.look_for_unfiled(&ctx);
    if let Some(newest) = t.shell.views.recent.first().map(|r| r.path.clone()) {
        t.look_at(&ctx, &newest);
    }
    let open = t.status().map(|st| (st.file.path.clone().filter(|_| !st.sample), st));
    let open_path = open.as_ref().and_then(|(p, _)| p.clone());
    put_back(t, ui, w, open_path.as_deref(), todo);
    unfiled(t, ui, w, todo);

    let picked = picked(t, open);
    let body = ui.available_rect_before_wrap();
    let body = Rect::from_min_max(body.min, pos2(body.left() + w, body.bottom() - space::XL));
    let Some(picked) = picked else {
        first(ui, body, todo);
        return;
    };
    let card = (w * CARD_PART).clamp(CARD_W[0], CARD_W[1]);
    let list = Rect::from_min_max(body.min, pos2((body.right() - card - space::XXL).max(body.left()), body.bottom()));
    let foot = Rect::from_min_max(pos2(list.left(), (list.bottom() - size::CONTROL).max(list.top())), list.max);
    let list = Rect::from_min_max(list.min, pos2(list.right(), foot.top() - space::M));
    crate::shell::in_rect(ui, list, "ecad.home.list", |ui| rows(t, ui, &picked, open_path.as_deref(), todo));
    if !t.shell.views.recent.is_empty() {
        crate::shell::in_rect(ui, foot, "ecad.home.foot", |ui| {
            let tidy = ui.add(prim::Button::new(tr!("shell.home.tidy"))).on_hover_text(tr!("shell.home.tidy_how"));
            prim::author_id(&tidy, TIDY);
            if tidy.clicked() {
                todo.push(Do::Tidy(ui.ctx().clone()));
            }
        });
    }
    let card = Rect::from_min_max(pos2(body.right() - card, body.top()), pos2(body.right(), body.bottom().min(body.top() + CARD_H)));
    crate::shell::in_rect(ui, card, "ecad.home.card", |ui| card_of(t, ui, card, &picked, todo));
}

/// The project the card shows: the picked one, else the open one, else the one worked on last. `open`: the open project's
/// file on the list and what is known of it.
fn picked(t: &mut App, open: Option<(Option<String>, crate::shell::app::Status)>) -> Option<Picked> {
    let chosen = t.shell.home.selected.clone();
    if let Some((path, st)) = open
        && chosen.as_ref().is_none_or(|c| path.as_ref().is_some_and(|p| p.eq_ignore_ascii_case(c)))
    {
        let listed = path.as_ref().and_then(|p| t.shell.views.recent_at(p).cloned()).unwrap_or_default();
        let (all, errors) = t.checks_count();
        let page = t.panel.active.and_then(|a| t.panel.rows().iter().find(|r| r.id == a)).map(|r| format!("{} {}", r.number, r.title));
        let entry = Recent {
            name: st.name,
            path: path.unwrap_or_default(),
            pages: st.pages,
            checks: Some((errors, all.saturating_sub(errors))),
            page: page.unwrap_or_default(),
            ..listed
        };
        return Some(Picked { entry, open: true, sample: st.sample, found: Found::default() });
    }
    let recent = &t.shell.views.recent;
    let entry = chosen.and_then(|c| recent.iter().find(|r| r.is_at(&c))).or_else(|| recent.first())?.clone();
    let found = t.found_at(&entry.path, None);
    Some(Picked { entry, open: false, sample: false, found })
}

/// What a session that stopped left out of a file: said plainly, with the way to put it back.
fn put_back(t: &App, ui: &mut egui::Ui, w: f32, open: Option<&str>, todo: &mut Vec<Do>) {
    let (Some((r, work)), others) = t.work_kept(open) else { return };
    let rest = if work == Work::Kept { tr!("shell.home.put_back_when_opened") } else { tr!("shell.home.part_cannot_be_read") };
    let rest = if others == 0 { rest.to_string() } else { format!("{rest} {}", tr!("shell.home.and_n_more_projects", n = others as u64)) };
    let head = tr!("shell.home.stopped_before", name = r.name.clone());
    let s = ecad_widgets::SHELL;
    let (rect, strip) = ui.allocate_exact_size(vec2(w, size::CONTROL + 2.0 * space::M), Sense::hover());
    let (ground, edge) = (Tone::Warning.ground(), hair(s.warning));
    ui.painter().rect(rect, ecad_widgets::style::corner(radius::TILE), ecad_widgets::color(ground), edge, StrokeKind::Inside);
    let inner = rect.shrink2(vec2(space::L, 0.0));
    let mut row = ui.new_child(egui::UiBuilder::new().id_salt(PUT_BACK).max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let open = row.add(prim::Button::new(tr!("shell.home.open_it")).kind(Kind::Primary));
    prim::author_id(&open, PUT_BACK_OPEN);
    if open.clicked() {
        todo.push(Do::OpenFile(r.path.clone()));
    }
    let end = open.rect.left() - space::L;
    let x = inner.left() + line_at(ui, inner.left(), rect.center().y, &head, ui_type::BODY_EMPHASIS, s.text, end - inner.left()) + space::M;
    line_at(ui, x, rect.center().y, &rest, ui_type::BODY, s.text, (end - x).max(0.0));
    let all = format!("{head} {rest}");
    strip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &all));
    prim::author_id(&strip, PUT_BACK);
    strip.on_hover_text(&all);
    ecad_widgets::live::announce_new(ui.ctx(), PUT_BACK, &all);
    ui.add_space(space::XL - space::XS);
}

/// The projects ECAD keeps the work of that have no file yet, each named with when it was worked on: a click on the name
/// opens it, its cross lets go of it. The cross at the end closes the notice.
fn unfiled(t: &App, ui: &mut egui::Ui, w: f32, todo: &mut Vec<Do>) {
    let all = &t.recents.without_file;
    if all.is_empty() || t.recents.without_file_closed {
        return;
    }
    let s = ecad_widgets::SHELL;
    let head = tr!("shell.home.n_without_a_file", n = all.len() as u64);
    let pad = egui::Margin::symmetric(space::L as i8, space::S as i8);
    let frame = egui::Frame::new().fill(ecad_widgets::color(Tone::Warning.ground())).stroke(hair(s.warning)).inner_margin(pad);
    let shown = frame.corner_radius(ecad_widgets::style::corner(radius::TILE)).show(ui, |ui| {
        ui.set_width(w - 2.0 * (space::L + line::HAIRLINE_PX));
        ui.horizontal_top(|ui| {
            let names = vec2(ui.available_width() - size::ICON_BUTTON - space::M, 0.0);
            ui.allocate_ui_with_layout(names, egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                ui.set_width(names.x);
                ui.spacing_mut().item_spacing.x = space::XS;
                // As high as the crosses, so all the words stand on one line.
                let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
                let head_w = ui.painter().layout_no_wrap(head.clone(), font, Color32::PLACEHOLDER).size().x;
                let (at, _) = ui.allocate_exact_size(vec2(head_w, size::ICON_BUTTON), Sense::hover());
                line_at(ui, at.left(), at.center().y, &head, ui_type::BODY_EMPHASIS, s.text, head_w + space::XS);
                for (i, u) in all.iter().enumerate() {
                    let title = if u.title.is_empty() { crate::text::label(crate::shell::app::PROJECT_NAME) } else { u.title.as_str() };
                    let name = [title, &when_words(u.worked_ms)].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
                    ui.add_space(space::S);
                    let open = ecad_widgets::control::link(ui, &name).on_hover_text(tr!("shell.home.gets_a_file"));
                    prim::author_id(&open, &format!("{UNFILED_OPEN}{i}"));
                    if open.clicked() {
                        todo.push(Do::Unfiled(u.journal.clone()));
                    }
                    let let_go = ui.add(prim::IconButton::new(Icon::Close, &tr!("shell.home.let_go_of", name = name.clone())));
                    prim::author_id(&let_go, &format!("{UNFILED_LET_GO}{i}"));
                    if let_go.clicked() {
                        todo.push(Do::LetGo(u.journal.clone(), format!("{title} ({})", when_words(u.worked_ms))));
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let close = ui.add(prim::IconButton::new(Icon::Close, tr!("shell.home.close_notice")));
                prim::author_id(&close, UNFILED_CLOSE);
                if close.clicked() {
                    todo.push(Do::CloseUnfiled);
                }
            });
        });
    });
    shown.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &head));
    prim::author_id(&shown.response, UNFILED);
    ecad_widgets::live::announce_new(ui.ctx(), UNFILED, &head);
    ui.add_space(space::XL - space::XS);
}

/// The projects that match the search: those with a star, then the others, the newest first in both.
fn rows(t: &mut App, ui: &mut egui::Ui, picked: &Picked, open: Option<&str>, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let find = t.shell.home.search.trim().to_lowercase();
    let matches = |r: &&Recent| find.is_empty() || [&r.name, &r.path, &r.number, &r.customer].iter().any(|w| w.to_lowercase().contains(&find));
    let (kept, others): (Vec<Recent>, Vec<Recent>) = t.shell.views.recent.iter().filter(matches).cloned().partition(|r| r.star);
    if kept.is_empty() && others.is_empty() {
        words(ui, if find.is_empty() { tr!("shell.home.listed_here") } else { tr!("shell.home.no_match") }, ui_type::BODY, s.text_2);
        return;
    }
    // The first group's heading stands above the list; the second one's takes a row of it, as every row of a list has one height.
    let recent = tr!("shell.home.recent");
    heading(ui, if kept.is_empty() { recent } else { tr!("shell.home.kept_at_top") }, true);
    let second = !kept.is_empty() && !others.is_empty();
    let lines: Vec<Option<Recent>> = kept.into_iter().map(Some).chain(second.then_some(None)).chain(others.into_iter().map(Some)).collect();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ecad_widgets::paging::list(ui, egui::Id::unique("ecad.home.rows"), lines.len(), ROW_H, None, |ui, i| match &lines[i] {
            Some(r) => row(t, ui, r, picked.entry.is_at(&r.path), open, todo),
            None => {
                ui.add_space(ROW_H - HEAD_H);
                heading(ui, recent, false);
            }
        });
    });
}

/// A group's heading over its line; `columns` names the column of times too.
fn heading(ui: &mut egui::Ui, title: &str, columns: bool) {
    let s = ecad_widgets::SHELL;
    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_H), Sense::hover());
    let y = head.top() + ui_type::CAPTION.line / 2.0;
    line_at(ui, head.left(), y, title, ui_type::CAPTION, s.text_2, head.width() / 2.0);
    if columns {
        line_to(ui, head.right() - STAR_W, y, tr!("shell.home.last_worked_on"), ui_type::CAPTION, s.text_2);
    }
    ui.painter().hline(head.x_range(), head.bottom(), hair(s.line_strong));
}

fn row(t: &mut App, ui: &mut egui::Ui, r: &Recent, on: bool, open: Option<&str>, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let star = Rect::from_min_max(pos2(rect.right() - STAR_W, rect.top()), rect.max);
    let star_resp = ui.interact(star, resp.id.with("star"), Sense::click());
    let seen = ui.is_rect_visible(rect);
    let is_open = open.is_some_and(|o| r.is_at(o));
    if seen && !is_open {
        t.look_at(ui.ctx(), &r.path);
    }
    let found = t.found_at(&r.path, open);
    let (folder, when, state) = (folder_of(&r.path), when_words(r.worked_ms), state_words(&found));
    let revision = revision_words(r);
    let said: Vec<&str> = [r.name.as_str(), folder, &r.number, &r.customer, &revision, &when]
        .into_iter()
        .chain(state.map(|(w, _)| w))
        .filter(|w| !w.is_empty())
        .collect();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, said.join(", ")));
    prim::author_id(&resp, &format!("{ROW}{}", r.path));
    star_resp
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, r.star, format!("{}, {}", tr!("shell.home.keep_at_top"), r.name)));
    prim::author_id(&star_resp, &format!("{STAR}{}", r.path));
    if star_resp.clicked() {
        todo.push(Do::Star(r.path.clone(), !r.star));
    } else if resp.double_clicked() && !found.gone {
        todo.push(if is_open { Do::CarryOn } else { Do::OpenFile(r.path.clone()) });
    } else if resp.clicked() {
        todo.push(Do::Select(r.path.clone()));
    }
    crate::pages::project_panel::menu_of(&resp, |ui| menu(ui, r, is_open, found.gone, todo));
    if resp.secondary_clicked() {
        todo.push(Do::Select(r.path.clone()));
    }
    if !seen {
        return;
    }
    let hot = |r: &egui::Response| r.hovered() || r.has_focus();
    if on {
        prim::picked(ui.painter(), rect, 0.0);
    } else if hot(&resp) || hot(&star_resp) {
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.hover));
    }
    ui.painter().hline(rect.x_range(), rect.bottom(), hair(s.line));
    let place = Rect::from_min_size(rect.min + vec2(space::M, (ROW_H - SMALL.y) / 2.0), SMALL);
    let thumb = t.thumb(ui.ctx(), &r.path).map(|[small, _]| small);
    picture(ui, place, thumb.as_ref(), found.gone);

    let ink = if found.gone { s.text_2 } else { s.text };
    let (high, low) = (rect.top() + 20.0, rect.top() + 40.0);
    let edge = star.left();
    line_to(ui, edge, if state.is_some() { high } else { rect.center().y }, &when, ui_type::BODY, ink);
    if let Some((state, tone)) = state {
        line_to(ui, edge, low, state, ui_type::SMALL, tone.text());
    }
    let beside = bar::text_width(ui, &when, ui_type::BODY).max(state.map_or(0.0, |(w, _)| bar::text_width(ui, w, ui_type::SMALL)));
    let x = place.right() + space::L;
    let mut end = edge - beside;
    // The columns stand under one another whatever the words at the right are, each where the name keeps its room beside it. The
    // card says what does not fit.
    let columns = edge - beside.max(WHEN_W);
    if columns - REVISION_W - x >= LEAST_NAME {
        end = columns - REVISION_W;
        line_at(ui, end, rect.center().y, &revision, ui_type::BODY, s.text_2, REVISION_W - space::L);
        if end - NUMBER_W - x >= LEAST_NAME {
            end -= NUMBER_W;
            // One of them alone stands in the middle.
            let (number, customer) = if r.number.is_empty() { (&r.customer, &r.number) } else { (&r.number, &r.customer) };
            line_at(ui, end, if customer.is_empty() { rect.center().y } else { high }, number, ui_type::BODY, s.text_2, NUMBER_W - space::L);
            line_at(ui, end, low, customer, ui_type::SMALL, s.text_2, NUMBER_W - space::L);
        }
    }
    let room = (end - space::L - x).max(0.0);
    line_at(ui, x, high, &r.name, ui_type::BODY_EMPHASIS, ink, room);
    line_at(ui, x, low, &end_of(ui, folder, ui_type::SMALL, room), ui_type::SMALL, s.text_2, room);
    let mark = if r.star || hot(&star_resp) { s.accent_text } else { s.text_3 };
    star_at(ui, star.center(), r.star, ecad_widgets::color(mark));
    resp.on_hover_text(&r.path);
    star_resp.on_hover_text(tr!("shell.home.keep_at_top"));
}

/// A star, filled when `on`.
fn star_at(ui: &egui::Ui, at: egui::Pos2, on: bool, ink: Color32) {
    const POINTS: usize = 10;
    let tip = size::ICON / 2.0;
    let points: Vec<egui::Pos2> = (0..POINTS)
        .map(|i| {
            at + egui::Vec2::angled(i as f32 * std::f32::consts::TAU / POINTS as f32 - std::f32::consts::FRAC_PI_2)
                * if i % 2 == 0 { tip } else { tip * 0.45 }
        })
        .collect();
    if on {
        // It is not convex: triangles about its centre.
        let mut fill = egui::Mesh::default();
        fill.colored_vertex(at, ink);
        points.iter().for_each(|p| fill.colored_vertex(*p, ink));
        (0..POINTS as u32).for_each(|i| fill.add_triangle(0, i + 1, (i + 1) % POINTS as u32 + 1));
        ui.painter().add(egui::Shape::mesh(fill));
    }
    ui.painter().add(egui::Shape::closed_line(points, Stroke::new(line::HAIRLINE_PX, ink)));
}

/// A page's picture, or a sheet in outline where there is none; paler for a file that is not there.
pub(super) fn picture(ui: &egui::Ui, rect: Rect, shown: Option<&egui::TextureHandle>, dim: bool) {
    match shown {
        Some(tex) => {
            let tint = if dim { NO_TINT.gamma_multiply(DIM) } else { NO_TINT };
            ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
        None => outline(ui, rect),
    }
    ui.painter().rect_stroke(rect, 0.0, hair(ecad_widgets::SHELL.line), StrokeKind::Outside);
}

/// A sheet with nothing to show of it: its frame and title block.
fn outline(ui: &egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    let rule = hair(s.line_strong);
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.panel));
    let sheet = rect.shrink(rect.height() * 0.05);
    ui.painter().rect_stroke(sheet, 0.0, rule, StrokeKind::Inside);
    let block = Rect::from_min_max(pos2(sheet.right() - sheet.width() * 0.42, sheet.bottom() - sheet.height() * 0.2), sheet.max);
    ui.painter().rect_stroke(block, 0.0, rule, StrokeKind::Inside);
    ui.painter().hline(block.x_range(), block.center().y, rule);
    ui.painter().vline(block.left() + block.width() * 0.6, block.y_range(), rule);
}

/// The picked project: its picture, what it is and what can be done with it.
fn card_of(t: &mut App, ui: &mut egui::Ui, card: Rect, p: &Picked, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let r = &p.entry;
    ui.painter().rect(card, ecad_widgets::style::corner(radius::TILE), ecad_widgets::color(s.bg), hair(s.line), StrokeKind::Inside);
    let inner = card.shrink(space::XL);
    let gap = space::L;
    let buttons = if p.found.gone { 2.0 } else { 5.0 };
    let foot = inner.bottom() - buttons * STEP_H - (buttons - 1.0) * gap;
    // The words between the picture and the buttons.
    let facts = [
        space::L,
        ui_type::SMALL.line,
        space::M,
        ui_type::OBJECT.line,
        space::XS,
        ui_type::SMALL.line,
        space::XS,
        ui_type::SMALL.line,
        space::S,
        size::CONTROL_SMALL,
        space::L,
    ];
    let high = (foot - inner.top() - facts.iter().sum::<f32>()).min(inner.width() / SHEET);
    let mut y = inner.top();
    if high >= LEAST_PICTURE {
        let place = Rect::from_min_size(inner.min, vec2(inner.width(), high));
        let place = Rect::from_center_size(place.center(), vec2((high * SHEET).min(inner.width()), high));
        if !(p.open && live(t, ui, place)) {
            let kept = t.thumb(ui.ctx(), &r.path).map(|[_, large]| large);
            picture(ui, place, kept.as_ref(), p.found.gone);
        }
        y = place.bottom() + space::L;
    }
    let (x, room) = (inner.left(), inner.width());
    let mut next = |ui: &egui::Ui, text: &str, style: TypeStyle, ink, after: f32| {
        line_at(ui, x, y + style.line / 2.0, text, style, ink, room);
        ui.interact(Rect::from_min_size(pos2(x, y), vec2(room, style.line)), ui.scope_id().with(("fact", y as i32)), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        y += style.line + after;
        y
    };
    let page = if r.page.is_empty() { String::new() } else { tr!("shell.home.page_where_you_stopped", page = r.page.clone()) };
    next(ui, &page, ui_type::SMALL, s.text_3, space::M);
    next(ui, &r.name, ui_type::OBJECT, s.text, space::XS);
    let place = match (p.sample, r.path.is_empty(), p.found.gone) {
        (true, ..) => tr!("shell.home.a_sample").to_string(),
        (_, true, _) => tr!("shell.home.no_file_yet").to_string(),
        (_, _, true) => end_of(ui, &r.path, ui_type::SMALL, room),
        _ => end_of(ui, folder_of(&r.path), ui_type::SMALL, room),
    };
    next(ui, &dotted(&[&r.number, &r.customer, &revision_words(r)]), ui_type::SMALL, s.text_2, space::XS);
    let y = next(ui, &place, ui_type::SMALL, s.text_2, space::S);
    let below = Rect::from_min_max(pos2(x, y), pos2(inner.right(), foot));
    if p.found.gone {
        crate::shell::in_rect(ui, below, "ecad.home.gone", |ui| prim::note(ui, tr!("shell.home.file_gone"), Tone::Error));
    } else {
        let line = Rect::from_min_size(below.min, vec2(room, size::CONTROL_SMALL));
        let across = egui::UiBuilder::new().id_salt("ecad.home.pills").max_rect(line).layout(egui::Layout::left_to_right(egui::Align::Center));
        ui.scope_builder(across, |ui| {
            words(ui, &tr!("library.review.n_page", n = r.pages as u64), ui_type::BODY, s.text_2);
            pills(ui, r.checks);
        });
    }

    let mut top = foot;
    let mut full = || {
        let r = Rect::from_min_size(pos2(x, top), vec2(room, STEP_H));
        top = r.bottom() + gap;
        r
    };
    let halves = |r: Rect| {
        let w = (r.width() - space::M) / 2.0;
        [Rect::from_min_size(r.min, vec2(w, r.height())), Rect::from_min_max(pos2(r.right() - w, r.top()), r.max)]
    };
    let path = || r.path.clone();
    let left = if p.found.gone {
        if next_step(ui, full(), &Step::new(FIND_FILE, Icon::Search, tr!("shell.home.find_file")).main()) {
            todo.push(Do::FindFile(path()));
        }
        // With no copy there is nothing to open: the button is not there.
        p.found.copies.then(|| (Step::new(DAILY_COPY, Icon::History, tr!("shell.home.open_daily_copy")), Do::DailyCopy(path())))
    } else {
        if next_step(ui, full(), &Step::new(OPEN_PROJECT, Icon::Pencil, tr!("shell.home.carry_on")).fact(&r.page).main()) {
            todo.push(if p.open { Do::CarryOn } else { Do::OpenFile(path()) });
        }
        let checks = checks_words(r.checks);
        if next_step(ui, full(), &Step::new(AT_CHECKS, Icon::Checks, tr!("shell.home.open_at_checks")).fact(&checks)) {
            todo.push(if p.open { Do::OwnChecks } else { Do::OpenAt(path(), OpensAt::Checks) });
        }
        // The open project with no file of its own on the list has neither a folder nor a row.
        if r.path.is_empty() {
            return;
        }
        let how = tr!("shell.home.use_as_template_how");
        if next_step(ui, full(), &Step::new(TEMPLATE, Icon::NewPage, tr!("shell.home.use_as_template")).fact(how)) {
            todo.push(Do::UseAsTemplate(path()));
        }
        let [left, right] = halves(full());
        if next_step(ui, left, &Step::new(RENAME, Icon::Edit, tr!("devices.panel.rename"))) {
            todo.push(Do::AskRename(path()));
        }
        if next_step(ui, right, &Step::new(PROPERTIES, Icon::Properties, tr!("commands.actions.properties"))) {
            todo.push(properties(p.open, path()));
        }
        Some((Step::new(SHOW_FOLDER, Icon::Folder, tr!("shell.home.show_in_folder")), Do::ShowFolder(path())))
    };
    let [first, second] = halves(full());
    let off = Step::new(TAKE_OFF, Icon::Close, tr!("shell.home.take_off")).why(p.open.then_some(tr!("shell.home.open_one_stays")));
    let mut off_at = second;
    match left {
        Some((step, act)) => {
            if next_step(ui, first, &step) {
                todo.push(act);
            }
        }
        None => off_at = first.union(second),
    }
    if next_step(ui, off_at, &off) {
        todo.push(Do::TakeOff(path()));
    }
}

/// Errors and warnings as pills, when they are known.
fn pills(ui: &mut egui::Ui, checks: Option<(usize, usize)>) {
    match checks {
        None => {}
        Some((0, 0)) => {
            prim::pill(ui, tr!("shell.home.no_checks"), Tone::Ok);
        }
        Some((e, w)) => {
            if e > 0 {
                prim::pill(ui, &tr!("cables.list.n_error", n = e as u64), Tone::Error);
            }
            if w > 0 {
                prim::pill(ui, &tr!("shell.home.n_warning", n = w as u64), Tone::Warning);
            }
        }
    }
}

/// The page shown of the open project, as it is now. Whether there is one.
fn live(t: &mut App, ui: &mut egui::Ui, rect: Rect) -> bool {
    let (Some(page), Some(project)) = (t.panel.active, t.project.clone()) else { return false };
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(ecad_model::palette::sheet::PAPER.sheet));
    let mut kept = t.shell.home.picture.take().filter(|(shown, _)| *shown == page).unwrap_or_else(|| (page, Preview::new(page, None, None)));
    kept.1.update(&project, &mut t.cad.session);
    kept.1.paint_in(ui, rect.shrink(1.0));
    t.shell.home.picture = Some(kept);
    ui.painter().rect_stroke(rect, 0.0, hair(ecad_widgets::SHELL.line), StrokeKind::Outside);
    true
}

/// Nothing worked on here yet: what to start with.
fn first(ui: &mut egui::Ui, body: Rect, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let block = Rect::from_center_size(body.center() - vec2(0.0, body.height() * 0.07), vec2(FIRST.x.min(body.width()), FIRST.y));
    crate::shell::in_rect(ui, block, "ecad.home.first", |ui| {
        words(ui, tr!("shell.home.no_project_yet"), ui_type::OBJECT, s.text);
        words(ui, tr!("shell.home.listed_here"), ui_type::BODY, s.text_2);
        ui.add_space(space::L);
        let mut step = |step: Step<'_>, act: Do| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STEP_H), Sense::hover());
            if next_step(ui, rect, &step) {
                todo.push(act);
            }
        };
        let (new, open) = (crate::text::label(title_bar::NEW), crate::text::label(title_bar::OPEN));
        step(Step::new("ecad.home.first.new", Icon::Plus, new).fact(tr!("shell.home.a_name_and_a_folder")).main(), Do::AskNew);
        step(Step::new("ecad.home.first.open", Icon::Folder, open).fact(tr!("shell.home.a_file_you_have")), Do::Open);
        step(Step::new("ecad.home.first.guide", Icon::Book, tr!("shell.home.guide_quick")).fact(tr!("shell.home.step_by_step")), Do::QuickStart);
    });
}
