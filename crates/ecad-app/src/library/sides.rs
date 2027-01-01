//! The three sides of a symbol in the builder: **Symbol** with its smart options, **Panel**, and **How it works**.
//!
//! # Semantics
//! - The sides are tabs beside the builder's card ([`tabs`]). Symbol is drawn by [`super::builder`]; the other two are drawn here ([`show`]), each
//!   with its fields at the right ([`details`]).
//! - A smart option is a button until it is added, so a plain symbol shows none of their fields ([`smart_options`]).
//! - In How it works a click on a contact closes or opens it in the position that is picked.
//! - Every change is one step that the draft's undo takes back.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::{CutOutShape, Mounting, RailProfile};
use ecad_model::palette::{Color, Sheet};
use ecad_model::{Primitive, Pt};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Button, Segmented, Tone};
use ecad_widgets::tokens::{line, size, space, ui_type};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, pos2, vec2};

use super::builder::{Builder, OUTLINE_MM, PAPER_MARGIN, RING_PX};
use super::details::section;
use super::draft::{Draft, Shape, fmt_mm, slot_sample};
use super::panel_side::{self, MOST_MM};
use super::smart::{self, Allowed, Direction, Numbers, Repeat, Role, WorkedBy, role_at, set_role_at};
use super::works::{self, Is, NAME_CHARS, Ready};
use crate::sketch::{Place, paint_shape, paint_text};

/// Stable ids.
pub const TABS: &str = "library.builder.sides";
pub const ADD_CONTACTS: &str = "library.browser.contacts";
pub const ADD_REPEAT: &str = "library.smart.repeat";
pub const MORE: &str = "library.smart.more";
pub const FEWER: &str = "library.smart.fewer";
pub const TAKE_REPEAT: &str = "library.smart.repeat.take";
pub const ROLE: &str = "library.smart.role";
pub const ALLOWED: &str = "library.smart.allowed";
pub const SPACING: &str = "shell.toggles.spacing";
pub const ADD_POSITION: &str = "library.works.position.add";
pub const TAKE_POSITION: &str = "library.works.position.take";
pub const POSITIONS: &str = "simulation.field.positions";
pub const BEHIND: &str = "library.panel.behind";
pub const HOLE: &str = "library.panel.hole";
pub const RAIL_AT: &str = "library.panel.rail_at";
pub const TERMINALS: &str = "library.panel.terminals";
pub const ADD_ALL: &str = "library.panel.add_all";

/// How high the cards with what comes of a repeat are, and their row.
const RESULT_H: f32 = 132.0;
const RESULTS_H: f32 = RESULT_H + 48.0;
/// In less than this the results would leave no room to draw.
const RESULTS_FROM: f32 = 560.0;
/// The widest the tabs are.
const TABS_W: f32 = 320.0;
const NUMBER_W: f32 = 84.0;
const NAME_W: f32 = 56.0;
const CHOICE_W: f32 = 176.0;
/// The part of a contact that a click works, from its middle, millimetres.
const CONTACT: [f64; 4] = [-3.2, 4.4, -3.4, 3.4];
/// How strong what repeats is drawn a second time.
const FAINT: f32 = 0.3;
/// How strong the ground of a contact under the pointer is, and that of a front.
const UNDER_POINTER: f32 = 0.1;
const FRONT: f32 = 0.35;
/// How strong a line of the measuring grid is beside its heavier ones.
const LIGHT: f32 = 0.45;
/// How big a terminal is on the panel side, millimetres.
const TERMINAL_MM: f64 = 2.2;

/// How high a line of text is for capitals 1 high.
const CAPITALS: f32 = 1.4;

/// A side of the symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Symbol,
    Panel,
    Works,
}

impl Side {
    pub const ALL: [Side; 3] = [Side::Symbol, Side::Panel, Side::Works];

    pub fn words(self) -> &'static str {
        match self {
            Side::Symbol => tr!("commands.actions.symbol"),
            Side::Panel => tr!("wires.rating.panel"),
            Side::Works => tr!("library.sides.works"),
        }
    }
}

fn c32(c: Color) -> Color32 {
    ecad_widgets::color(c)
}

fn font(px: f32) -> egui::FontId {
    ecad_widgets::style::ui_font(px)
}

/// The sides as tabs, beside the builder's `card` or under it where there is no room. Where they are.
pub(super) fn tabs(ui: &mut egui::Ui, rect: Rect, card: Rect, b: &mut Builder) -> Rect {
    let beside = pos2(card.right() + space::M, card.top());
    let at = if beside.x + TABS_W < rect.right() { beside } else { pos2(card.left(), card.bottom() + space::S) };
    let names = Side::ALL.map(Side::words);
    let mut now = Side::ALL.iter().position(|s| *s == b.side).unwrap_or_default();
    let shown = ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(TABS_W, size::CONTROL))), |ui| {
        let r = Segmented::new(&mut now, &names).name(TABS).show(ui);
        prim::author_id(&r.response, TABS);
        r.response.rect
    });
    let side = Side::ALL.get(now).copied().unwrap_or_default();
    if side != b.side {
        b.side = side;
        b.entry = None;
        b.at_cursor = None;
        if side == Side::Works {
            b.position = b.draft.shape.works.rest();
        }
    }
    shown.inner
}

// ---------------------------------------------------------------- the Symbol side

/// The colour of what `role` draws.
fn role_ink(role: Role) -> Color32 {
    let s = ecad_widgets::SHELL;
    match role {
        Role::Repeats => c32(s.accent),
        Role::Between => c32(s.connect),
        Role::Stretches => c32(s.warning),
        Role::End => c32(s.ok),
    }
}

/// What graphic `i` is drawn with: `ink`, or the colour of its role while something repeats.
pub(super) fn ink_of(shape: &Shape, i: usize, ink: Color32) -> Color32 {
    shape.repeat.as_ref().and_then(|_| role_at(&shape.roles.graphics, i)).map_or(ink, role_ink)
}

/// The room left for drawing in `rect`, over what comes of a repeat.
pub(super) fn drawing_rect(rect: Rect, draft: &Draft) -> Rect {
    let has_results = draft.shape.repeat.is_some() && rect.height() > RESULTS_FROM;
    if has_results { Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - RESULTS_H)) } else { rect }
}

/// Paints what the smart options draw themselves: the contacts, and the second of what repeats, faint.
pub(super) fn paint_smart(p: &egui::Painter, place: Place, shape: &Shape, sheet: &Sheet) {
    let stroke = |ink: Color32| Stroke::new((OUTLINE_MM as f32 * place.scale).max(1.0), ink);
    let ring = |at: Pt, ink: Color32| _ = p.circle_stroke(place.to_screen(at), RING_PX / 2.0, Stroke::new(line::ICON_STROKE_PX, ink));
    if let Some(repeat) = &shape.repeat {
        let (one, two) = (smart::repeated(shape, 1), smart::repeated(shape, 2));
        let faint = c32(sheet.ink).gamma_multiply(FAINT);
        // Only what is there again: what moved out is seen in what comes of it.
        let is_again = |i: usize| role_at(&shape.roles.graphics, i) == Some(Role::Repeats);
        for (_, g) in shape.graphics.iter().enumerate().filter(|(i, _)| is_again(*i)) {
            let by = match repeat.direction {
                Direction::Across => Pt::new(repeat.spacing, 0.0),
                Direction::Down => Pt::new(0.0, -repeat.spacing),
            };
            paint_shape(p, place, &super::draft::moved(&g.shape, by), stroke(faint), false);
        }
        two.points.iter().skip(one.points.len()).for_each(|t| ring(t.at, c32(sheet.connection_point).gamma_multiply(FAINT)));
    }
    let only = Shape { graphics: Vec::new(), points: Vec::new(), repeat: None, ..shape.clone() };
    let made = works::made(&only, None);
    made.graphics.iter().for_each(|g| paint_shape(p, place, g, stroke(c32(sheet.ink)), false));
    made.points.iter().for_each(|t| ring(t.at, c32(sheet.connection_point)));
}

/// Where the millimetres of `shape` are so that it fills `rect`, no larger than `most`.
fn fitted(shape: &Shape, rect: Rect, most: f32) -> Place {
    let mut all: Vec<Primitive> = shape.graphics.iter().map(|g| g.shape.clone()).collect();
    all.extend(shape.points.iter().map(|p| Primitive::Point { at: p.at }));
    let (lo, hi) = ecad_model::geometry::geom::extents(&all).unwrap_or((Pt::new(-5.0, -5.0), Pt::new(5.0, 5.0)));
    // Labels stand at the right of their terminals.
    let (w, h) = ((hi.x - lo.x + 4.0).max(6.0) as f32, (hi.y - lo.y + 1.0).max(6.0) as f32);
    let scale = (rect.width() / w).min(rect.height() / h).min(most);
    let middle = Pt::new((lo.x + hi.x + 2.0) / 2.0, (lo.y + hi.y) / 2.0);
    Place { origin: pos2(rect.center().x - middle.x as f32 * scale, rect.center().y + middle.y as f32 * scale), scale }
}

/// Paints a whole symbol with its terminals and their labels. What is not in `same` is in the colour of a choice.
fn paint_made(p: &egui::Painter, place: Place, made: &Shape, same: Option<&Shape>, sheet: &Sheet) {
    for g in &made.graphics {
        let is_same = same.is_none_or(|same| same.graphics.contains(g));
        let ink = c32(if is_same { sheet.ink } else { sheet.selection });
        let width = (OUTLINE_MM as f32 * place.scale).max(1.0) * if is_same { 1.0 } else { 1.4 };
        paint_shape(p, place, g, Stroke::new(width, ink), false);
    }
    for t in &made.points {
        let at = place.to_screen(t.at);
        p.circle(at, (0.45 * place.scale).clamp(1.5, RING_PX / 2.0), c32(sheet.sheet), Stroke::new(line::HAIRLINE_PX, c32(sheet.connection_point)));
        let Some(label) = &t.label else { continue };
        let (up, align) = if t.at.y >= 0.0 { (1.3, Align2::LEFT_CENTER) } else { (-1.0, Align2::LEFT_CENTER) };
        p.text(at + vec2(0.8 * place.scale, up * place.scale), align, label, font((2.2 * place.scale).max(8.0)), c32(sheet.ink));
    }
}

/// What comes of the repeat with few, some and many, under the drawing.
pub(super) fn results(ui: &mut egui::Ui, whole: Rect, drawing: Rect, b: &Builder, sheet: &Sheet) {
    let Some(repeat) = b.draft.shape.repeat.as_ref().filter(|_| drawing.height() < whole.height()) else { return };
    let s = ecad_widgets::SHELL;
    let row = Rect::from_min_max(pos2(whole.left(), drawing.bottom()), whole.max);
    let p = ui.painter_at(row);
    p.rect_filled(row, 0.0, c32(s.panel));
    p.hline(row.x_range(), row.top(), Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    p.text(row.min + vec2(space::L, space::M), Align2::LEFT_TOP, tr!("library.smart.what_comes"), font(ui_type::BODY.size), c32(s.text));
    let counts = repeat.allowed.shown();
    // Each as wide as what it shows needs.
    let share = |n: usize| if repeat.direction == Direction::Across { n as f32 + 1.0 } else { 1.0 };
    let all: f32 = counts.iter().map(|n| share(*n)).sum();
    let room = row.width() - 2.0 * space::L - space::S * counts.len().saturating_sub(1) as f32;
    let mut x = row.left() + space::L;
    for n in counts {
        let width = room * share(n) / all;
        let card = Rect::from_min_size(pos2(x, row.bottom() - RESULT_H - space::S), vec2(width, RESULT_H));
        x += width + space::S;
        p.rect_filled(card, 4.0, c32(sheet.sheet));
        p.text(card.min + vec2(space::S, space::XS), Align2::LEFT_TOP, n.to_string(), font(ui_type::SMALL.size), c32(sheet.ink_2));
        let mut shape = b.draft.shape.clone();
        if let Some(r) = &mut shape.repeat {
            r.count = n;
        }
        let made = works::made(&shape, None);
        let inner = Rect::from_min_max(card.min + vec2(space::XL, space::S), card.max - vec2(space::S, space::S));
        paint_made(&ui.painter_at(card), fitted(&made, inner, 6.0), &made, None, sheet);
    }
}

/// A number typed in millimetres; what it is now, once it reads and is another.
fn typed_mm(ui: &mut egui::Ui, typed: &mut BTreeMap<&'static str, String>, id: &'static str, name: &str, now: f64) -> Option<f64> {
    let mut text = typed.get(id).cloned().unwrap_or_else(|| fmt_mm(now));
    let read = |text: &str| text.trim().replace(',', ".").parse::<f64>().ok().filter(|x| *x > 0.0 && *x <= MOST_MM);
    let wrong = read(&text).is_none().then(|| tr!("library.smart.a_length"));
    let r = TextEntry::new(&mut text, name).author_id(id).number("mm").width(NUMBER_W).invalid(wrong).show(ui);
    let to = r.changed().then(|| read(&text)).flatten().filter(|x| (x - now).abs() > 1e-9);
    if r.changed() {
        typed.insert(id, text);
    }
    if r.lost_focus() {
        typed.remove(id);
    }
    to
}

/// A small line in the second colour.
fn says(ui: &mut egui::Ui, words: &str) {
    prim::note(ui, words, Tone::Neutral);
}

fn button(ui: &mut egui::Ui, words: &str, id: &str, off: Option<&str>) -> bool {
    let mut button = Button::new(words).small();
    if let Some(why) = off {
        button = button.disabled(why);
    }
    let r = ui.add(button);
    prim::author_id(&r, id);
    r.clicked() && off.is_none()
}

/// The smart options of Symbol, at the right: what is added with its fields, and a button for what is not.
pub(super) fn smart_options(ui: &mut egui::Ui, b: &mut Builder) {
    if b.draft.shape.contacts.is_some() {
        contact_fields(ui, b);
    }
    if b.draft.shape.repeat.is_some() {
        repeat_fields(ui, b);
    }
    if b.draft.shape.contacts.is_some() && b.draft.shape.repeat.is_some() {
        return;
    }
    section(ui, tr!("library.smart.options"));
    if b.draft.shape.contacts.is_none() {
        ui.horizontal(|ui| {
            if button(ui, tr!("library.smart.add_contacts"), ADD_CONTACTS, None) {
                b.draft.step();
                works::add_contacts(&mut b.draft.shape);
            }
            says(ui, tr!("library.smart.contacts_are"));
        });
    }
    if b.draft.shape.repeat.is_none() {
        let is_empty = b.draft.shape.graphics.is_empty() && b.draft.shape.points.is_empty();
        ui.horizontal(|ui| {
            if button(ui, tr!("library.smart.add_repeat"), ADD_REPEAT, is_empty.then(|| tr!("library.smart.draw_first"))) {
                let repeat = Repeat::default();
                b.draft.step();
                b.draft.shape.roles = smart::first_roles(&b.draft.shape, &b.draft.selected, &repeat);
                b.draft.shape.repeat = Some(repeat);
            }
            says(ui, tr!("library.smart.repeat_is"));
        });
    }
}

fn contact_fields(ui: &mut egui::Ui, b: &mut Builder) {
    section(ui, tr!("library.browser.contacts"));
    let (names, rest) = (b.draft.shape.works.names(), b.draft.shape.works.rest());
    let has_two = names.len() == 2;
    let Some(contacts) = b.draft.shape.contacts.clone() else { return };
    let mut turned = None;
    for (i, contact) in contacts.list.iter().enumerate() {
        let at_rest = contact.closed_in.contains(&rest);
        ui.horizontal(|ui| {
            let labels = smart::contact_labels(i, at_rest).join(" ");
            prim::body(ui, &format!("{}   {labels}", i + 1), false);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Of more than two positions it is How it works that says where each closes.
                if has_two {
                    let name = tr!("library.smart.contact_at_rest", contact = (i + 1).to_string());
                    let mut now = usize::from(at_rest);
                    let r = Segmented::new(&mut now, &[tr!("library.smart.open"), tr!("library.smart.closed")]).name(&name).show(ui);
                    prim::author_id(&r.response, &format!("library.smart.contact.{}", i + 1));
                    if now != usize::from(at_rest) {
                        turned = Some(i);
                    }
                } else {
                    ui.add_space(space::S);
                    says(ui, &works::closed_words(contact, &names));
                }
            });
        });
    }
    if let Some(i) = turned {
        b.draft.step();
        works::click(&mut b.draft.shape, i, rest);
    }
    ui.horizontal(|ui| {
        if button(ui, tr!("library.smart.more"), MORE, None) {
            b.draft.step();
            works::add_contact(&mut b.draft.shape);
        }
        if button(ui, tr!("library.smart.fewer"), FEWER, None) {
            b.draft.step();
            works::remove_contact(&mut b.draft.shape);
        }
    });
    prim::property_row(ui, tr!("shell.toggles.spacing"), |ui| {
        if let Some(to) = typed_mm(ui, &mut b.typed, "library.smart.contacts.spacing", tr!("shell.toggles.spacing"), contacts.spacing) {
            b.draft.step();
            if let Some(c) = &mut b.draft.shape.contacts {
                c.spacing = to;
            }
        }
    });
    prim::property_row(ui, tr!("library.smart.worked_by"), |ui| {
        let all = [WorkedBy::Nothing, WorkedBy::Push, WorkedBy::Turn];
        let mut now = all.iter().position(|w| *w == contacts.worked_by).unwrap_or_default();
        let words = [tr!("checks.which.nothing"), tr!("library.smart.by_push"), tr!("library.smart.by_turn")];
        let r = Segmented::new(&mut now, &words).name(tr!("library.smart.worked_by")).show(ui);
        prim::author_id(&r.response, "library.smart.worked_by");
        if let Some(to) = all.get(now).copied().filter(|to| *to != contacts.worked_by) {
            b.draft.step();
            if let Some(c) = &mut b.draft.shape.contacts {
                c.worked_by = to;
            }
        }
    });
}

/// What a picked piece can do when there are more, `None` first: it is drawn once.
const ROLES: [Option<Role>; 5] = [None, Some(Role::Repeats), Some(Role::Between), Some(Role::Stretches), Some(Role::End)];

fn role_words(role: Option<Role>) -> &'static str {
    match role {
        None => tr!("library.smart.role_once"),
        Some(Role::Repeats) => tr!("library.smart.role_repeats"),
        Some(Role::Between) => tr!("library.smart.role_between"),
        Some(Role::Stretches) => tr!("library.smart.role_stretches"),
        Some(Role::End) => tr!("library.smart.role_end"),
    }
}

/// The roles of the picked graphics and points.
fn picked_roles(draft: &Draft) -> Vec<Option<Role>> {
    let graphics = draft.shape.graphics.len();
    let points = draft.shape.points.len();
    let of = |i: &usize| match i.checked_sub(graphics) {
        None => role_at(&draft.shape.roles.graphics, *i),
        Some(i) => role_at(&draft.shape.roles.points, i),
    };
    draft.selected.iter().filter(|i| **i < graphics + points).map(of).collect()
}

/// Gives the picked pieces the role `to`.
///
/// # Errors
/// None of them can do that.
fn give_role(draft: &mut Draft, to: Option<Role>) -> Result<(), &'static str> {
    let graphics = draft.shape.graphics.len();
    let fits = |draft: &Draft, i: usize| match (to, i.checked_sub(graphics)) {
        (Some(Role::Stretches), None) => draft.shape.graphics.get(i).is_some_and(|g| smart::can_stretch(&g.shape)),
        // A terminal has no side to move, and lies between nothing.
        (Some(Role::Stretches | Role::Between), Some(_)) => false,
        (_, None) => true,
        (_, Some(i)) => i < draft.shape.points.len(),
    };
    let all: BTreeSet<usize> = draft.selected.iter().copied().filter(|i| fits(draft, *i)).collect();
    if all.is_empty() {
        return Err(if to == Some(Role::Stretches) { tr!("library.smart.cannot_stretch") } else { tr!("library.smart.cannot_lie_between") });
    }
    draft.step();
    for i in all {
        match i.checked_sub(graphics) {
            None => set_role_at(&mut draft.shape.roles.graphics, i, to),
            Some(i) => set_role_at(&mut draft.shape.roles.points, i, to),
        }
    }
    Ok(())
}

fn repeat_fields(ui: &mut egui::Ui, b: &mut Builder) {
    section(ui, tr!("library.smart.repeat"));
    let Some(now) = b.draft.shape.repeat.clone() else { return };
    let mut to = now.clone();
    // What is picked, first: it is what a person does next.
    let roles = picked_roles(&b.draft);
    if let Some(first) = roles.first().copied() {
        let is_one = roles.iter().all(|r| *r == first);
        prim::property_row(ui, tr!("library.smart.picked"), |ui| {
            let words = ROLES.map(role_words);
            let was = if is_one { ROLES.iter().position(|r| *r == first).unwrap_or_default() } else { usize::MAX };
            let mut at = was;
            let placeholder = tr!("library.smart.several");
            Select::new(&mut at, &words, tr!("library.smart.picked")).author_id(ROLE).placeholder(placeholder).width(CHOICE_W).show(ui);
            if at != was
                && let Some(role) = ROLES.get(at)
            {
                b.refusal = give_role(&mut b.draft, *role).err().map(str::to_string);
            }
        });
    } else {
        says(ui, tr!("library.smart.pick_a_part"));
    }
    for role in ROLES.into_iter().flatten() {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(space::M, space::M), Sense::hover());
            ui.painter().circle_filled(dot.center(), space::XS, role_ink(role));
            says(
                ui,
                match role {
                    Role::Repeats => tr!("library.smart.repeats_is"),
                    Role::Between => tr!("library.smart.between_is"),
                    Role::Stretches => tr!("library.smart.stretches_is"),
                    Role::End => tr!("library.smart.end_is"),
                },
            );
        });
    }
    prim::property_row(ui, tr!("library.smart.goes"), |ui| {
        let mut at = usize::from(now.direction == Direction::Down);
        let words = [tr!("library.smart.across"), tr!("library.smart.down")];
        let r = Segmented::new(&mut at, &words).name(tr!("library.smart.goes")).show(ui);
        prim::author_id(&r.response, "library.smart.direction");
        to.direction = if at == 1 { Direction::Down } else { Direction::Across };
    });
    prim::property_row(ui, tr!("shell.toggles.spacing"), |ui| {
        if let Some(mm) = typed_mm(ui, &mut b.typed, SPACING, tr!("shell.toggles.spacing"), now.spacing) {
            to.spacing = mm;
        }
    });
    prim::property_row(ui, tr!("library.smart.how_many"), |ui| {
        let mut text = b.typed.get(ALLOWED).cloned().unwrap_or_else(|| now.allowed.text());
        let wrong = Allowed::parse(&text).is_none().then(|| tr!("library.smart.how_many_reads"));
        let r = TextEntry::new(&mut text, tr!("library.smart.how_many")).author_id(ALLOWED).width(CHOICE_W).invalid(wrong).show(ui);
        r.clone().on_hover_text(tr!("library.smart.how_many_reads"));
        if r.changed() {
            if let Some(allowed) = Allowed::parse(&text) {
                to.count = allowed.nearest(now.count);
                to.allowed = allowed;
            }
            b.typed.insert(ALLOWED, text);
        }
        if r.lost_focus() {
            b.typed.remove(ALLOWED);
        }
    });
    prim::property_row(ui, tr!("library.smart.starts_with"), |ui| {
        let (below, above) = (now.allowed.below(now.count), now.allowed.above(now.count));
        let none = tr!("library.smart.no_other_number");
        if button(ui, "\u{2212}", "library.smart.count.fewer", below.is_none().then_some(none)) {
            to.count = below.unwrap_or(now.count);
        }
        prim::body(ui, &now.count.to_string(), false);
        if button(ui, "+", "library.smart.count.more", above.is_none().then_some(none)) {
            to.count = above.unwrap_or(now.count);
        }
    });
    prim::property_row(ui, tr!("library.smart.numbers"), |ui| {
        let all = [Numbers::CountOn, Numbers::ByTens, Numbers::Behind, Numbers::Alike];
        let words = [
            tr!("library.smart.numbers_count"),
            tr!("library.smart.numbers_tens"),
            tr!("library.smart.numbers_behind"),
            tr!("library.smart.numbers_alike"),
        ];
        let mut at = all.iter().position(|n| *n == now.numbers).unwrap_or_default();
        Select::new(&mut at, &words, tr!("library.smart.numbers")).author_id("library.smart.numbers").width(CHOICE_W).show(ui);
        to.numbers = all.get(at).copied().unwrap_or_default();
    });
    if to != now {
        b.draft.step();
        b.draft.shape.repeat = Some(to);
    }
    if button(ui, tr!("library.smart.take_repeat"), TAKE_REPEAT, None) {
        b.draft.step();
        b.draft.shape.repeat = None;
        b.draft.shape.roles = Default::default();
    }
    prim::note(ui, &tr!("library.smart.saved_with", n = now.count.to_string()), Tone::Warning);
}

// ---------------------------------------------------------------- Panel and How it works

/// Draws the side that is shown, Panel or How it works, in `rect`.
pub(super) fn show(ui: &mut egui::Ui, rect: Rect, b: &mut Builder, sheet: &Sheet) {
    ui.painter_at(rect).rect_filled(rect, 0.0, c32(ecad_widgets::SHELL.bg));
    match b.side {
        Side::Symbol => {}
        Side::Panel => panel(ui, rect, b, sheet),
        Side::Works => works_side(ui, rect, b, sheet),
    }
}

/// The fields of the side that is shown, Panel or How it works.
pub(super) fn details(ui: &mut egui::Ui, b: &mut Builder) {
    match b.side {
        Side::Symbol => {}
        Side::Panel => panel_fields(ui, b),
        Side::Works => works_fields(ui, b),
    }
}

/// The groups of things a symbol can be, each with the first kind in it.
fn groups() -> [(&'static str, &'static str, &'static [Is]); 5] {
    [
        ("switch", tr!("library.works.is_switch"), &[Is::Switch]),
        ("breaker", tr!("library.works.is_breaker"), &[Is::Breaker]),
        ("coil", tr!("library.works.is_coil"), &[Is::Coil]),
        ("load", tr!("library.works.is_load"), &[Is::Lamp, Is::Motor, Is::Load]),
        ("sensor", tr!("library.works.is_sensor"), &[Is::Sensor]),
    ]
}

/// The row under the card: what it is.
fn kinds(ui: &mut egui::Ui, row: Rect, b: &mut Builder) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            prim::body(ui, tr!("library.works.it_is"), false);
            for (id, words, all) in groups() {
                let is_on = b.draft.shape.works.is.is_some_and(|is| all.contains(&is));
                let r = ui.add(Button::new(words).small().selected(is_on));
                prim::author_id(&r, &format!("library.works.is.{id}"));
                if let Some(is) = all.first().filter(|_| r.clicked() && !is_on) {
                    b.draft.step();
                    works::set_is(&mut b.draft.shape, *is);
                    b.position = b.draft.shape.works.rest();
                }
            }
        });
    });
}

fn works_side(ui: &mut egui::Ui, rect: Rect, b: &mut Builder, sheet: &Sheet) {
    let top = rect.top() + space::L + PAPER_MARGIN;
    let row = Rect::from_min_size(pos2(rect.left() + space::L, top - space::S), vec2(rect.width() - 2.0 * space::L, size::CONTROL));
    kinds(ui, row, b);
    let positions = row.translate(vec2(0.0, size::CONTROL + space::M));
    let names = b.draft.shape.works.names();
    b.position = b.position.min(names.len().saturating_sub(1));
    let has_contacts = b.draft.shape.contacts.is_some();
    if b.draft.shape.works.is.is_some() && has_contacts {
        ui.scope_builder(egui::UiBuilder::new().max_rect(positions), |ui| {
            ui.horizontal_centered(|ui| {
                prim::body(ui, tr!("inspector.layout_tab.position"), false);
                let words: Vec<&str> = names.iter().map(String::as_str).collect();
                let r = Segmented::new(&mut b.position, &words).name(tr!("inspector.layout_tab.position")).show(ui);
                prim::author_id(&r.response, POSITIONS);
                let now = names.get(b.position).cloned().unwrap_or_default();
                prim::body(ui, &tr!("library.works.click_a_contact", position = now), true);
            });
        });
    }
    let paper = Rect::from_min_max(pos2(rect.left() + space::L, positions.bottom() + space::M), rect.max - vec2(space::L, space::L));
    ui.painter_at(rect).rect_filled(paper, 4.0, c32(sheet.sheet));
    let p = ui.painter_at(paper);
    let inner = paper.shrink(space::XXL);
    let words = |words: &str| {
        _ = p.text(paper.center_bottom() - vec2(0.0, space::L), Align2::CENTER_BOTTOM, words, font(ui_type::BODY.size), c32(sheet.ink_2))
    };
    let rest = works::made(&b.draft.shape, None);
    if b.draft.shape.works.is.is_none() {
        paint_made(&p, fitted(&rest, inner, 24.0), &rest, None, sheet);
        words(tr!("library.works.say_what_it_is"));
        return;
    }
    let made = works::made(&b.draft.shape, Some(b.position));
    // It stands still while it is worked: the place is that of the symbol at rest.
    let place = fitted(&rest, inner, 24.0);
    let is_load = matches!(b.draft.shape.works.is, Some(Is::Lamp | Is::Motor | Is::Load));
    let clicked = if is_load { None } else { contact_clicks(ui, &p, place, b, &names, sheet) };
    paint_made(&p, place, &made, Some(&rest), sheet);
    pointer(&p, place, b, sheet);
    if let Some(i) = clicked {
        b.draft.step();
        works::click(&mut b.draft.shape, i, b.position);
    }
    words(if is_load {
        tr!("library.works.a_load_has_no_positions")
    } else if has_contacts {
        tr!("library.works.at_rest_is_printed")
    } else {
        tr!("library.works.contacts_are_in_symbol")
    });
}

/// The contacts as they are clicked: the one that was.
fn contact_clicks(ui: &mut egui::Ui, p: &egui::Painter, place: Place, b: &Builder, names: &[String], sheet: &Sheet) -> Option<usize> {
    let contacts = b.draft.shape.contacts.as_ref()?;
    let [left, right, low, high] = CONTACT;
    let mut clicked = None;
    for (i, contact) in contacts.list.iter().enumerate() {
        let at = Pt::new(contacts.at[0] + smart::contact_x(contacts, i), contacts.at[1]);
        let corner = |x: f64, y: f64| place.to_screen(Pt::new(at.x + x, at.y + y));
        let area = Rect::from_two_pos(corner(left, low), corner(right, high));
        let r = ui.interact(area, egui::Id::unique(("library.works.contact", i)), Sense::click());
        let is_closed = contact.closed_in.contains(&b.position);
        let state = if is_closed { tr!("library.smart.closed") } else { tr!("library.smart.open") };
        let name = tr!("library.works.contact_stands", contact = (i + 1).to_string(), state = state);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_closed, &name));
        prim::author_id(&r, &format!("library.works.contact.{}", i + 1));
        if r.hovered() {
            p.rect_filled(area, 4.0, c32(sheet.selection).gamma_multiply(UNDER_POINTER));
            p.rect_stroke(area, 4.0, Stroke::new(line::HAIRLINE_PX, c32(sheet.selection)), egui::StrokeKind::Inside);
        }
        let r = r.on_hover_text(works::closed_words(contact, names));
        if r.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// The arrow at the position a switch with a scale stands in. It is not drawn on a page.
fn pointer(p: &egui::Painter, place: Place, b: &Builder, sheet: &Sheet) {
    let works = &b.draft.shape.works;
    let Some(contacts) = b.draft.shape.contacts.as_ref().filter(|c| works.has_scale() && c.worked_by == WorkedBy::Turn) else { return };
    let tip = smart::scale_at(b.position, works.positions.len());
    let at = |x: f64, y: f64| place.to_screen(Pt::new(contacts.at[0] + tip.x + x, contacts.at[1] + tip.y + y));
    let corners: Vec<Pos2> = vec![at(0.0, -0.25), at(0.45, -1.1), at(-0.45, -1.1)];
    p.add(egui::Shape::convex_polygon(corners, c32(sheet.selection), Stroke::NONE));
}

fn works_fields(ui: &mut egui::Ui, b: &mut Builder) {
    let works = b.draft.shape.works.clone();
    prim::heading(ui, tr!("library.sides.works"));
    let Some(is) = works.is else {
        let is_edit = matches!(b.draft.source, super::draft::Source::Edit { .. });
        says(ui, if is_edit { tr!("library.works.stays_as_it_was") } else { tr!("library.works.not_needed") });
        return;
    };
    if let Is::Lamp | Is::Motor | Is::Load = is {
        let all = [Is::Lamp, Is::Motor, Is::Load];
        let mut at = all.iter().position(|x| *x == is).unwrap_or_default();
        let words = [tr!("simulation.kinds.lamp"), tr!("simulation.kinds.motor"), tr!("simulation.kinds.load")];
        Segmented::new(&mut at, &words).name(tr!("library.works.is_load")).show(ui);
        if let Some(to) = all.get(at).filter(|to| **to != is) {
            b.draft.step();
            works::set_is(&mut b.draft.shape, *to);
        }
        return;
    }
    if is == Is::Switch {
        positions(ui, b);
    }
    let names = works.names();
    if let Some(contacts) = &b.draft.shape.contacts {
        section(ui, tr!("library.browser.contacts"));
        for (i, contact) in contacts.list.iter().enumerate() {
            let labels = smart::contact_labels(i, contact.closed_in.contains(&works.rest())).join(" ");
            ui.horizontal(|ui| {
                prim::body(ui, &format!("{}   {labels}", i + 1), false);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| says(ui, &works::closed_words(contact, &names)));
            });
        }
    }
}

fn positions(ui: &mut egui::Ui, b: &mut Builder) {
    section(ui, tr!("simulation.field.positions"));
    ui.horizontal_wrapped(|ui| {
        for (i, ready) in Ready::ALL.into_iter().enumerate() {
            if button(ui, ready.words(), &format!("library.works.ready.{i}"), None) {
                b.draft.step();
                works::set_ready(&mut b.draft.shape, ready);
                b.position = b.draft.shape.works.rest();
            }
        }
    });
    let works = b.draft.shape.works.clone();
    for (i, position) in works.positions.iter().enumerate() {
        ui.horizontal(|ui| {
            let mut name = position.name.clone();
            let label = tr!("library.works.name_of", n = (i + 1).to_string());
            let id = format!("library.works.name.{i}");
            let r = TextEntry::new(&mut name, &label).author_id(&id).width(NAME_W).show(ui);
            if r.changed() {
                b.draft.step();
                if let Some(p) = b.draft.shape.works.positions.get_mut(i) {
                    p.name = name.chars().take(NAME_CHARS).collect();
                }
            }
            // At rest, or what it does when it is let go: one list, as it is never both.
            let to: Vec<usize> =
                (0..works.positions.len()).filter(|to| *to != i && works.positions.get(*to).is_some_and(|p| p.back.is_none())).collect();
            let is_gone_back_to = works.positions.iter().any(|p| p.back == Some(i));
            let mut words = vec![tr!("library.works.is_at_rest").to_string(), tr!("simulation.springs.stays").to_string()];
            if !is_gone_back_to && i != works.rest {
                let named = |to: &usize| works.positions.get(*to).map(|p| tr!("library.works.springs_back", position = p.name.clone()));
                words.extend(to.iter().filter_map(named));
            }
            let options: Vec<&str> = words.iter().map(String::as_str).collect();
            let was = match position.back {
                _ if i == works.rest => 0,
                None => 1,
                Some(back) => to.iter().position(|x| *x == back).map_or(1, |n| n + 2),
            };
            let mut at = was;
            let label = tr!("library.works.let_go_of", position = position.name.clone());
            let id = format!("library.works.back.{i}");
            Select::new(&mut at, &options, &label).author_id(&id).width(CHOICE_W).show(ui);
            if at != was {
                b.draft.step();
                match at.checked_sub(2) {
                    None if at == 0 => works::set_rest(&mut b.draft.shape, i),
                    // The one at rest stays: another is made the one at rest to change that.
                    None => _ = b.draft.shape.works.positions.get_mut(i).map(|p| p.back = None),
                    Some(n) => _ = b.draft.shape.works.positions.get_mut(i).map(|p| p.back = to.get(n).copied()),
                }
            }
        });
    }
    ui.horizontal(|ui| {
        let count = works.positions.len();
        if button(
            ui,
            tr!("library.works.add_position"),
            ADD_POSITION,
            (count >= works::MOST_POSITIONS).then(|| tr!("library.works.no_more_positions")),
        ) {
            b.draft.step();
            works::add_position(&mut b.draft.shape);
        }
        let why = if count <= 2 {
            Some(tr!("library.works.two_at_least"))
        } else {
            (works.rest + 1 == count).then(|| tr!("library.works.it_is_at_rest_there"))
        };
        if button(ui, tr!("library.smart.fewer"), TAKE_POSITION, why) {
            b.draft.step();
            works::remove_position(&mut b.draft.shape);
        }
    });
}

/// The ways to be mounted, in the order they are picked from; nobody has said it is the first.
fn mounts() -> [(Option<Mounting>, &'static str); 6] {
    [
        (None, tr!("cables.editor.earth_not_said")),
        (Some(Mounting::Rail), tr!("library.panel.on_rail")),
        (Some(Mounting::Plate), tr!("library.panel.on_plate")),
        (Some(Mounting::Door), tr!("library.panel.in_door")),
        (Some(Mounting::Wall), tr!("library.panel.in_wall")),
        (Some(Mounting::Elsewhere), tr!("library.panel.elsewhere")),
    ]
}

/// The grid at the front's own scale, over the whole paper, so that a size can be counted. It starts at the front's lower left corner.
/// What one square is, in mm.
fn measure(p: &egui::Painter, paper: Rect, front: Rect, scale: f32, sheet: &Sheet) -> f64 {
    let (square, heavy) = panel_side::squares(scale);
    let (step, every) = (square as f32 * scale, (heavy / square).round() as i32);
    let from = front.left_bottom();
    let ink = |i: i32| Stroke::new(line::HAIRLINE_PX, c32(sheet.grid).gamma_multiply(if i % every == 0 { 1.0 } else { LIGHT }));
    for i in ((paper.left() - from.x) / step).ceil() as i32..=((paper.right() - from.x) / step).floor() as i32 {
        p.vline(from.x + i as f32 * step, paper.y_range(), ink(i));
    }
    for i in ((paper.top() - from.y) / step).ceil() as i32..=((paper.bottom() - from.y) / step).floor() as i32 {
        p.hline(paper.x_range(), from.y + i as f32 * step, ink(i));
    }
    square
}

/// What a terminal is called: its label, else the key of its connection point.
fn terminal_name(point: &ecad_model::ConnectionPointDef) -> String {
    point.label.as_ref().map_or_else(|| point.key.to_string(), ToString::to_string)
}

/// The tag a panel layout would write on the front, where it writes it beside `terminals`, in millimetres of the device.
pub(super) fn tag_on_front(b: &Builder, doc: &ecad_model::Document) -> ecad_engine::panel::draw::TagOnFront {
    let side = &b.draft.shape.stands;
    let points = b.draft.made().points;
    let taken = |(seat, point): (ecad_model::Seat, &ecad_model::ConnectionPointDef)| {
        let (at, way) = (side.at(&points, seat), panel_side::way(seat.edge()));
        let half = TERMINAL_MM.max(0.8 * terminal_name(point).chars().count() as f64);
        let end = Pt::new(at.x - way.x * 3.0 * TERMINAL_MM, at.y - way.y * 3.0 * TERMINAL_MM);
        (Pt::new(at.x.min(end.x) - half, at.y.min(end.y) - TERMINAL_MM), Pt::new(at.x.max(end.x) + half, at.y.max(end.y) + TERMINAL_MM))
    };
    let taken: Vec<_> = side.placed(&points).into_iter().map(taken).collect();
    let [width, height] = side.front();
    let size = ecad_model::objects::panel::Size2::new(width, height);
    let hole = side.hole.filter(|_| side.goes_through());
    ecad_engine::panel::draw::tag_on_front(doc, size, hole.as_ref(), &taken, &sample_tag(b))
}

fn sample_tag(b: &Builder) -> String {
    slot_sample(ecad_model::naming::tag::TAG_KEY, &b.draft.prefix, false)
}

/// The front at its real proportions, with its tag and its terminals. A click adds the next terminal there while they are on.
fn panel(ui: &mut egui::Ui, rect: Rect, b: &mut Builder, sheet: &Sheet) {
    let paper = Rect::from_min_max(pos2(rect.left() + space::L, rect.top() + PAPER_MARGIN), rect.max - vec2(space::L, space::L));
    ui.painter_at(rect).rect_filled(paper, 4.0, c32(sheet.sheet));
    let p = ui.painter_at(paper);
    let points = b.draft.made().points;
    let side = b.draft.shape.stands.clone();
    let [width, height] = side.front();
    let room = paper.shrink(2.0 * space::XXL);
    let scale = (room.width() / width as f32).min(room.height() / height as f32).min(14.0);
    let place = Place { origin: paper.center(), scale };
    let front = Rect::from_center_size(paper.center(), vec2(width as f32, height as f32) * scale);
    // The rail runs on behind the front, to both sides.
    if side.is_on_a_rail() {
        let middle = front.bottom() - side.rail_at.unwrap_or(height / 2.0) as f32 * scale;
        let half = RailProfile::default().width().0 as f32 * scale / 2.0;
        p.rect_filled(Rect::from_x_y_ranges(paper.x_range(), middle - half..=middle + half), 0.0, c32(sheet.grid).gamma_multiply(LIGHT));
        for y in [middle - half, middle + half] {
            p.hline(paper.x_range(), y, Stroke::new(line::HAIRLINE_PX, c32(sheet.ink_2)));
        }
        p.rect_filled(front, 2.0, c32(sheet.sheet));
    }
    p.rect_filled(front, 2.0, c32(sheet.grid).gamma_multiply(FRONT));
    let square = measure(&p, paper, front, scale, sheet);
    p.rect_stroke(front, 2.0, Stroke::new(line::EMPHASIS_PX, c32(sheet.ink)), egui::StrokeKind::Middle);
    let words = tr!("library.panel.grid", mm = fmt_mm(square));
    p.text(paper.right_top() + vec2(-space::M, space::M), Align2::RIGHT_TOP, words, font(ui_type::BODY.size), c32(sheet.ink_2));
    if let Some(hole) = side.hole.filter(|_| side.goes_through()) {
        let stroke = Stroke::new(line::HAIRLINE_PX, c32(sheet.ink_2));
        let size = hole.extent();
        match hole {
            CutOutShape::Round { diameter } => _ = p.circle_stroke(paper.center(), diameter.0 as f32 * scale / 2.0, stroke),
            CutOutShape::Rect { .. } => {
                let r = Rect::from_center_size(paper.center(), vec2(size.width.0 as f32, size.height.0 as f32) * scale);
                p.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
            }
        }
    }
    let words = match side.width.zip(side.height) {
        Some((w, h)) => format!("{} \u{00d7} {} mm", fmt_mm(w), fmt_mm(h)),
        None => tr!("library.panel.no_size", width = fmt_mm(width), height = fmt_mm(height)),
    };
    p.text(front.center_bottom() + vec2(0.0, space::XXL), Align2::CENTER_TOP, words, font(ui_type::BODY.size), c32(sheet.ink_2));
    if let Some(tag) = b.front_tag {
        let px = tag.height as f32 * scale * CAPITALS;
        let (at, turn, align) = match tag.place {
            Some((at, turn)) => (place.to_screen(at), turn, ecad_model::TextHAlign::Center),
            // No room on it: a layout writes it beside the device, with a line to it.
            None => {
                let edge = pos2(front.right(), front.center().y);
                let end = edge + vec2(space::XXL, -space::XXL);
                p.line_segment([edge, end], Stroke::new(line::HAIRLINE_PX, c32(sheet.ink_2)));
                (end + vec2(space::XS, 0.0), 0.0, ecad_model::TextHAlign::Left)
            }
        };
        paint_text(&p, at, &sample_tag(b), px, turn, align, ecad_model::TextVAlign::Middle, c32(sheet.ink));
    }
    let r = ui.interact(paper, egui::Id::unique("library.panel.front"), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, tr!("wires.rating.panel")));
    prim::author_id(&r, "library.panel.front");
    for (seat, point) in side.placed(&points) {
        let at = place.to_screen(side.at(&points, seat));
        let radius = TERMINAL_MM as f32 * scale;
        let ink = c32(sheet.ink);
        p.circle(at, radius, c32(sheet.sheet), Stroke::new(line::HAIRLINE_PX, ink));
        let slot = vec2(radius, -radius) * 0.65;
        p.line_segment([at - slot, at + slot], Stroke::new(line::HAIRLINE_PX, ink));
        let way = panel_side::way(seat.edge());
        let way = vec2(way.x as f32, -way.y as f32);
        p.text(at - way * radius * 1.9, Align2::CENTER_CENTER, terminal_name(point), font((2.6 * scale).clamp(9.0, 22.0)), ink);
    }
    if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked() && side.has_terminals) {
        let mut to = side;
        if to.add(&points, place.to_mm(at)) {
            b.draft.step();
            b.draft.shape.stands = to;
        }
    }
}

/// A length that may be blank; what it is now, once it reads and is another.
fn typed_length(
    ui: &mut egui::Ui, typed: &mut BTreeMap<&'static str, String>, id: &'static str, name: &str, now: Option<f64>,
) -> Option<Option<f64>> {
    let mut text = typed.get(id).cloned().unwrap_or_else(|| now.map(fmt_mm).unwrap_or_default());
    // A device may have nothing behind its door, and is never of no width.
    let least = if id == BEHIND { 0.0 } else { f64::MIN_POSITIVE };
    let read = |text: &str| match text.trim() {
        "" => Some(None),
        t => t.replace(',', ".").parse::<f64>().ok().filter(|x| (least..=MOST_MM).contains(x)).map(Some),
    };
    let wrong = read(&text).is_none().then(|| tr!("library.smart.a_length"));
    let r = TextEntry::new(&mut text, name).author_id(id).number("mm").width(NUMBER_W).invalid(wrong).show(ui);
    let to = r.changed().then(|| read(&text)).flatten().filter(|to| *to != now);
    if r.changed() {
        typed.insert(id, text);
    }
    if r.lost_focus() {
        typed.remove(id);
    }
    to
}

/// The hole in a door or a wall: a diameter, or a width and a height.
fn hole_field(ui: &mut egui::Ui, typed: &mut BTreeMap<&'static str, String>, hole: &mut Option<CutOutShape>) {
    let mut text = typed.get(HOLE).cloned().unwrap_or_else(|| hole.as_ref().map(ecad_electrical::panel::cut_out_text).unwrap_or_default());
    let read = |text: &str| if text.trim().is_empty() { Some(None) } else { CutOutShape::read(text).map(Some) };
    let wrong = read(&text).is_none().then(|| tr!("library.panel.a_hole"));
    let r = TextEntry::new(&mut text, tr!("library.panel.hole")).author_id(HOLE).number("mm").width(NUMBER_W).invalid(wrong).show(ui);
    if r.changed() {
        if let Some(to) = read(&text) {
            *hole = to;
        }
        typed.insert(HOLE, text);
    }
    if r.lost_focus() {
        typed.remove(HOLE);
    }
}

fn panel_fields(ui: &mut egui::Ui, b: &mut Builder) {
    prim::heading(ui, tr!("wires.rating.panel"));
    says(ui, tr!("library.panel.used_where_blank"));
    let now = b.draft.shape.stands.clone();
    let mut to = now.clone();
    prim::property_row(ui, tr!("library.panel.stands"), |ui| {
        let all = mounts();
        let words = all.map(|(_, words)| words);
        let mut at = all.iter().position(|(m, _)| *m == now.mounting).unwrap_or_default();
        Select::new(&mut at, &words, tr!("library.panel.stands")).author_id("library.panel.mount").width(CHOICE_W).show(ui);
        to.mounting = all.get(at).and_then(|(m, _)| *m);
    });
    let fields = [
        ("library.panel.width", tr!("settings.sheets.width"), &mut to.width),
        ("library.panel.height", tr!("settings.text_styles.height"), &mut to.height),
        ("library.panel.depth", tr!("panels.views.depth"), &mut to.depth),
        (RAIL_AT, tr!("library.panel.rail_at"), &mut to.rail_at),
        (BEHIND, tr!("library.panel.behind"), &mut to.behind),
    ];
    let is_shown = |id: &str| match id {
        RAIL_AT => now.is_on_a_rail(),
        BEHIND => now.goes_through(),
        _ => true,
    };
    for (id, words, value) in fields.into_iter().filter(|(id, ..)| is_shown(id)) {
        prim::property_row(ui, words, |ui| {
            if let Some(mm) = typed_length(ui, &mut b.typed, id, words, *value) {
                *value = mm;
            }
        });
    }
    if now.goes_through() {
        prim::property_row(ui, tr!("library.panel.hole"), |ui| hole_field(ui, &mut b.typed, &mut to.hole));
    }
    if now.is_half_a_size() {
        prim::note(ui, tr!("library.panel.half_a_size"), Tone::Warning);
    }
    terminal_fields(ui, &b.draft.made().points, &now, &mut to);
    if to != now {
        b.draft.step();
        b.draft.shape.stands = to;
    }
}

/// Whether the front has terminals, and which connection point of `points` each one there is.
fn terminal_fields(ui: &mut egui::Ui, points: &[ecad_model::ConnectionPointDef], now: &panel_side::PanelSide, to: &mut panel_side::PanelSide) {
    ui.add_space(space::M);
    let can = now.has_terminals || !points.is_empty();
    let mut is_on = now.has_terminals;
    let r = ecad_widgets::control::switch_row(ui, &mut is_on, tr!("reports.panel.terminals"), can);
    prim::author_id(&r, TERMINALS);
    if is_on != now.has_terminals {
        to.turn_terminals(is_on);
    }
    if points.is_empty() {
        says(ui, tr!("library.panel.no_terminals"));
    }
    if !now.has_terminals {
        return;
    }
    let names: Vec<String> = points.iter().map(terminal_name).collect();
    let words: Vec<&str> = names.iter().map(String::as_str).collect();
    for (i, (seat, point)) in now.placed(points).into_iter().enumerate() {
        let place = seat_words(seat);
        prim::property_row(ui, &place, |ui| {
            let was = points.iter().position(|p| p.key == point.key).unwrap_or_default();
            let mut at = was;
            Select::new(&mut at, &words, &tr!("library.panel.terminal_at", place = place.clone()))
                .author_id(&format!("library.panel.terminal.{i}"))
                .width(NUMBER_W)
                .show(ui);
            if let Some(other) = points.get(at).filter(|_| at != was) {
                to.allocate(&point.key, &other.key);
            }
            if button(ui, tr!("cables.editor.remove"), &format!("library.panel.remove.{i}"), None) {
                to.seats.remove(&point.key);
            }
        });
    }
    let waiting: Vec<String> = now.waiting(points).into_iter().map(terminal_name).collect();
    if let Some(next) = waiting.first() {
        says(ui, &tr!("library.panel.click_adds", terminal = next.clone()));
        says(ui, &tr!("library.panel.no_place_yet", terminals = waiting.join(", ")));
        if button(ui, tr!("library.panel.add_all"), ADD_ALL, None) {
            to.add_all(points);
        }
    }
}

/// Where a terminal is, in words: its edge and its place along it, and its row past the first.
fn seat_words(seat: ecad_model::Seat) -> String {
    use ecad_model::DeviceEdge as E;
    let edge = match seat.edge() {
        E::Top => tr!("panels.views.top"),
        E::Bottom => tr!("panels.views.bottom"),
        E::Left => tr!("inspector.texts.left"),
        E::Right => tr!("inspector.texts.right"),
    };
    match seat.row() {
        1 => format!("{edge} {}", seat.place()),
        row => format!("{edge} {}, {}", seat.place(), tr!("libraries.place.row", n = row.to_string())),
    }
}
