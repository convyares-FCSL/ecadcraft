//! Home's Recover view: the work ECAD keeps that is not in a file, with the piece picked beside it. It is in the side list only
//! while there is some, and one banner over the recent projects leads to it ([`banner`]).
//!
//! # Semantics
//! - Two kinds stand in one list, the one changed last first ([`Left`]): a project with a file that did not get all of the
//!   work, and one that never had a file.
//! - A start counts the second kind by the names of their journals; they are read when this view is opened.
//! - **Recover** opens the project. **Discard…** is for one that never had a file, and asks first.
//! - One that is open in another window or program stays in the list and says so.

use ecad_engine::recents::looks::Work;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, StrokeKind, pos2, vec2};

use super::list::{self, CARD_H, CARD_PART, CARD_W, LEAST_PICTURE, ROW_H, SHEET, end_of, hair, line_at, line_to, picture, when_words};
use super::{Do, RECOVER_BANNER, RECOVER_DISCARD, RECOVER_DO, RECOVER_GO, RECOVER_ROW, STEP_H, Step, View, folder_of, next_step, words};
use crate::shell::app::App;
use crate::shell::recents::{Left, LeftIn};

/// The one banner over the recent projects, while there is work to recover: how much there is, and the way to it.
pub(super) fn banner(t: &App, ui: &mut egui::Ui, w: f32, todo: &mut Vec<Do>) {
    let n = t.left_count();
    if n == 0 {
        return;
    }
    let s = ecad_widgets::SHELL;
    let (head, rest) = (tr!("shell.home.n_to_recover", n = n as u64), tr!("shell.home.recover_why"));
    let (rect, strip) = ui.allocate_exact_size(vec2(w, size::CONTROL + 2.0 * space::M), Sense::hover());
    let ground = ecad_widgets::color(Tone::Warning.ground());
    ui.painter().rect(rect, ecad_widgets::style::corner(radius::TILE), ground, hair(s.warning), StrokeKind::Inside);
    let inner = rect.shrink2(vec2(space::L, 0.0));
    let across = egui::Layout::right_to_left(egui::Align::Center);
    let mut row = ui.new_child(egui::UiBuilder::new().id_salt(RECOVER_BANNER).max_rect(inner).layout(across));
    let go = row.add(prim::Button::new(tr!("shell.home.go_to_recover")).kind(Kind::Primary));
    prim::author_id(&go, RECOVER_GO);
    if go.clicked() {
        todo.push(Do::View(View::Recover));
    }
    let end = go.rect.left() - space::L;
    let x = inner.left() + line_at(ui, inner.left(), rect.center().y, &head, ui_type::BODY_EMPHASIS, s.text, end - inner.left()) + space::M;
    line_at(ui, x, rect.center().y, rest, ui_type::BODY, s.text, (end - x).max(0.0));
    let all = format!("{head}. {rest}");
    strip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &all));
    prim::author_id(&strip, RECOVER_BANNER);
    strip.on_hover_text(&all);
    ecad_widgets::live::announce_new(ui.ctx(), RECOVER_BANNER, &all);
    ui.add_space(space::XL - space::XS);
}

/// The view.
pub(super) fn view(t: &mut App, ui: &mut egui::Ui, todo: &mut Vec<Do>) {
    let ctx = ui.ctx().clone();
    t.look_at_all(&ctx);
    let find = t.shell.home.search.trim().to_lowercase();
    let all: Vec<Left> = t.left().into_iter().filter(|l| find.is_empty() || l.name.to_lowercase().contains(&find)).collect();
    ui.add_space(space::XL);
    let body = ui.available_rect_before_wrap();
    let body = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - space::XL));
    if all.is_empty() {
        let none = if find.is_empty() { tr!("shell.home.nothing_to_recover") } else { tr!("shell.home.no_match") };
        return words(ui, none, ui_type::BODY, ecad_widgets::SHELL.text_2);
    }
    let picked = t.shell.home.recovering.as_deref().and_then(|k| all.iter().position(|l| l.key() == k)).unwrap_or(0);
    let card = (body.width() * CARD_PART).clamp(CARD_W[0], CARD_W[1]);
    let rows = Rect::from_min_max(body.min, pos2((body.right() - card - space::XXL).max(body.left()), body.bottom()));
    crate::shell::in_rect(ui, rows, "ecad.home.recover", |ui| {
        list::heading(ui, tr!("shell.home.work_to_recover"), Some((tr!("shell.home.last_changed"), space::L)));
        ui.spacing_mut().item_spacing.y = 0.0;
        ecad_widgets::paging::list(ui, egui::Id::unique("ecad.home.recover.rows"), all.len(), ROW_H, None, |ui, i| {
            if let Some(l) = all.get(i) {
                row(t, ui, i, l, i == picked, todo);
            }
        });
    });
    let card = Rect::from_min_max(pos2(body.right() - card, body.top()), pos2(body.right(), body.bottom().min(body.top() + CARD_H)));
    if let Some(l) = all.get(picked) {
        crate::shell::in_rect(ui, card, "ecad.home.recover.card", |ui| card_of(t, ui, card, l, todo));
    }
}

/// Where it is: the folder of its file, or that it never had one.
fn place_words(l: &Left) -> &str {
    match &l.at {
        LeftIn::File { path, .. } => folder_of(path),
        LeftIn::NoFile { .. } => tr!("shell.home.never_saved"),
    }
}

/// What a row says beside its time.
fn state_words(l: &Left) -> Option<&'static str> {
    match l.at {
        LeftIn::File { work: Work::Kept, .. } => Some(tr!("shell.home.not_all_in_file")),
        LeftIn::File { work: Work::Unsure, .. } => Some(tr!("shell.home.work_may_be_missing")),
        LeftIn::NoFile { in_use: true, .. } => Some(tr!("shell.home.open_elsewhere")),
        LeftIn::NoFile { .. } => None,
    }
}

fn row(t: &mut App, ui: &mut egui::Ui, i: usize, l: &Left, on: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let (place, when, state) = (place_words(l), when_words(l.worked_ms), state_words(l));
    let said: Vec<&str> = [l.name.as_str(), place, &when].into_iter().chain(state).filter(|w| !w.is_empty()).collect();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, said.join(", ")));
    prim::author_id(&resp, &format!("{RECOVER_ROW}{i}"));
    if resp.double_clicked() {
        todo.push(recover(l));
    } else if resp.clicked() {
        todo.push(Do::PickLeft(l.key().to_string()));
    }
    if on {
        prim::picked(ui.painter(), rect, 0.0);
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.hover));
    }
    ui.painter().hline(rect.x_range(), rect.bottom(), hair(s.line));
    let sheet = list::picture_in(rect);
    let thumb = l.path().and_then(|p| t.thumb(ui.ctx(), p)).map(|[small, _]| small);
    picture(ui, sheet, thumb.as_ref(), false);
    let (high, low, edge) = (rect.top() + 20.0, rect.top() + 40.0, rect.right() - space::L);
    line_to(ui, edge, if state.is_some() { high } else { rect.center().y }, &when, ui_type::BODY, s.text);
    if let Some(state) = state {
        line_to(ui, edge, low, state, ui_type::SMALL, Tone::Warning.text());
    }
    let wide = |text: &str, style| crate::shell::bar::text_width(ui, text, style);
    let beside = wide(&when, ui_type::BODY).max(state.map_or(0.0, |w| wide(w, ui_type::SMALL)));
    let x = sheet.right() + space::L;
    let room = (edge - beside - space::L - x).max(0.0);
    line_at(ui, x, high, &l.name, ui_type::BODY_EMPHASIS, s.text, room);
    line_at(ui, x, low, &end_of(ui, place, ui_type::SMALL, room), ui_type::SMALL, s.text_2, room);
    resp.on_hover_text(l.path().unwrap_or(place));
}

fn recover(l: &Left) -> Do {
    match &l.at {
        LeftIn::File { path, .. } => Do::OpenFile(path.clone()),
        LeftIn::NoFile { journal, .. } => Do::Unfiled(journal.clone()),
    }
}

/// The piece picked: its picture where there is one, what it is, and what can be done with it.
fn card_of(t: &mut App, ui: &mut egui::Ui, card: Rect, l: &Left, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    ui.painter().rect(card, ecad_widgets::style::corner(radius::TILE), ecad_widgets::color(s.bg), hair(s.line), StrokeKind::Inside);
    let inner = card.shrink(space::XL);
    let discard = matches!(l.at, LeftIn::NoFile { .. });
    let buttons = if discard { 2.0 } else { 1.0 };
    let foot = inner.bottom() - buttons * STEP_H - (buttons - 1.0) * space::L;
    let how = match &l.at {
        LeftIn::File { work: Work::Kept, .. } => tr!("shell.home.recover_in_file"),
        LeftIn::File { work: Work::Unsure, .. } => tr!("shell.home.part_cannot_be_read"),
        LeftIn::NoFile { in_use: true, .. } => tr!("shell.home.unfiled_in_use"),
        LeftIn::NoFile { .. } => tr!("shell.home.recover_gets_file"),
    };
    let pages = l.pages.map(|n| tr!("library.review.n_page", n = n as u64)).unwrap_or_default();
    let place = end_of(ui, l.path().map_or(tr!("shell.home.never_saved"), |p| p), ui_type::SMALL, inner.width());
    let facts = [
        (l.name.as_str(), ui_type::OBJECT, s.text),
        (&place, ui_type::SMALL, s.text_2),
        (&when_words(l.worked_ms), ui_type::SMALL, s.text_2),
        (&pages, ui_type::SMALL, s.text_2),
    ];
    let how_h = 3.0 * ui_type::BODY.line;
    let text_h: f32 = facts.iter().map(|(_, style, _)| style.line + space::XS).sum::<f32>() + how_h + 2.0 * space::L;
    let high = (foot - inner.top() - text_h).min(inner.width() / SHEET);
    let mut y = inner.top();
    if high >= LEAST_PICTURE {
        let place = Rect::from_center_size(pos2(inner.center().x, y + high / 2.0), vec2((high * SHEET).min(inner.width()), high));
        let kept = l.path().and_then(|p| t.thumb(ui.ctx(), p)).map(|[_, large]| large);
        picture(ui, place, kept.as_ref(), false);
        y = place.bottom() + space::L;
    }
    for (text, style, ink) in facts.into_iter().filter(|(t, ..)| !t.is_empty()) {
        line_at(ui, inner.left(), y + style.line / 2.0, text, style, ink, inner.width());
        ui.interact(
            Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), style.line)),
            ui.scope_id().with(("fact", y as i32)),
            Sense::hover(),
        )
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        y += style.line + space::XS;
    }
    let below = Rect::from_min_max(pos2(inner.left(), y + space::S), pos2(inner.right(), foot - space::S));
    crate::shell::in_rect(ui, below, "ecad.home.recover.how", |ui| words(ui, how, ui_type::BODY, s.text));
    let step = |top: f32| Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), STEP_H));
    if next_step(ui, step(foot), &Step::new(RECOVER_DO, Icon::History, tr!("shell.home.recover")).main()) {
        todo.push(recover(l));
    }
    if let LeftIn::NoFile { journal, .. } = &l.at
        && next_step(ui, step(foot + STEP_H + space::L), &Step::new(RECOVER_DISCARD, Icon::Close, tr!("shell.home.discard")))
    {
        let when = when_words(l.worked_ms);
        let named = if when.is_empty() { l.name.clone() } else { format!("{} ({when})", l.name) };
        todo.push(Do::LetGo(journal.clone(), named));
    }
}

/// The count of the side list's row, on the ground of a warning.
pub(super) fn count(ui: &egui::Ui, row: Rect, n: usize) {
    let text = n.to_string();
    let w = crate::shell::bar::text_width(ui, &text, ui_type::SMALL);
    let at = Rect::from_center_size(
        pos2(row.right() - space::L - w / 2.0, row.center().y),
        vec2(w + 2.0 * space::M, ui_type::SMALL.line + line::HAIRLINE_PX),
    );
    ui.painter().rect_filled(at, at.height() / 2.0, ecad_widgets::color(Tone::Warning.ground()));
    line_at(ui, at.left() + space::M, at.center().y, &text, ui_type::SMALL, Tone::Warning.text(), w + 1.0);
}
