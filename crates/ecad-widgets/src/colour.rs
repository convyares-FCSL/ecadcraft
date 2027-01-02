//! The one picker of the colour of a wire or a core: the usual colours as tiles, each a small picture of the wire with its
//! name, and under them a mix of the person's own, its colours in order.
//!
//! It is what a [`crate::pick::PickList`] with a [`Mix`] shows when it opens, in a box, a table's cell or under a typed
//! entry ([`crate::pick::drop_under`]). The words are the caller's.
//!
//! # Keys
//! The field has the keyboard while it is open. A code or a name typed (`GN/YE`, `red`) shows as the mix, and Enter takes it;
//! text that is no colour is handed on as typed, so that where it goes says why. Up and Down move along the tiles.

use ecad_model::objects::wire::Colours;
use ecad_model::palette::Color;
use ecad_model::palette::wire::WireColors;
use egui::{Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use crate::pick::PickItem;
use crate::prim::{accessible, author_id};
use crate::style::corner;
use crate::tokens::{line, radius, size, space, ui_type};
use crate::{color, fonts};

/// How wide the picker is, and its tiles in a row.
pub(crate) const WIDTH: f32 = 442.0;
const ACROSS: usize = 3;
/// The picture of a wire: on a tile, and of the mix.
const PICTURE: egui::Vec2 = vec2(28.0, 8.0);
const MIXED: egui::Vec2 = vec2(110.0, 10.0);
/// A base colour's square, and the column of the words before them.
const SQUARE: f32 = 17.0;
const PLACE_W: f32 = 114.0;
/// A dash of a picture, in its heights.
const DASH: f32 = 0.9;

/// What a mix is made of, and the words of its part of the picker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mix {
    /// The base colours: each its name, its code as the value, and its swatch.
    pub bases: Vec<PickItem>,
    /// `Other`, and what it says beside it (`up to three, in order`).
    pub title: String,
    pub how: String,
    /// `First`, `Second`, `Third`: as many as a mix can have colours.
    pub places: Vec<String>,
    /// Takes the second or third colour out (`none`).
    pub none: String,
    /// The button that takes the mix (`Use`).
    pub take: String,
}

impl Mix {
    /// The places in [`Mix::bases`] of the colours `text` names, in order, by code or by name; `None` where it names none, or
    /// more than a mix has.
    pub fn read(&self, text: &str) -> Option<Vec<usize>> {
        let of = |w: &str| {
            let w = w.to_lowercase();
            self.bases.iter().position(|b| b.text.to_lowercase() == w || b.value.to_lowercase() == w)
        };
        let parts = text.split(['/', '-', '+', ' ', ',']).filter(|p| !p.is_empty());
        let named = parts.map(of).collect::<Option<Vec<_>>>().filter(|v| !v.is_empty());
        let coded = || Colours::parse(text)?.list().iter().map(|c| of(&c.to_string())).collect::<Option<Vec<_>>>();
        named.or_else(coded).filter(|v| v.len() <= self.places.len())
    }

    /// The mix `of` as it is picked: its codes in order (`WH/BU/RD`).
    pub fn value(&self, of: &[usize]) -> String {
        of.iter().filter_map(|i| self.bases.get(*i)).map(|b| b.value.as_str()).collect::<Vec<_>>().join("/")
    }

    fn colours(&self, of: &[usize]) -> Option<WireColors> {
        WireColors::of(of.iter().filter_map(|i| Some(self.bases.get(*i)?.swatch?.solid)))
    }
}

/// Paints `of` as a piece of wire filling `r`, dashed as a page draws it, in a thin outline that keeps black and white in
/// sight on either theme.
pub fn wire_picture(p: &Painter, r: Rect, of: WireColors) {
    p.rect_filled(r, corner(1.0), color(of.solid));
    let over: Vec<Color> = of.list().skip(1).collect();
    let dash = r.height() * DASH;
    // It starts on the first colour, then the others in order.
    for (i, c) in over.iter().enumerate() {
        let mut x = r.left() + dash * (i + 1) as f32;
        while x < r.right() {
            p.rect_filled(Rect::from_min_max(pos2(x, r.top()), pos2((x + dash).min(r.right()), r.bottom())), corner(0.0), color(*c));
            x += dash * (over.len() + 1) as f32;
        }
    }
    p.rect_stroke(r, corner(1.0), Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line_strong)), StrokeKind::Outside);
}

/// The tiles of `items` (each its place in the list and the item), a title over each group; one with no colour of its own
/// has a row to itself. `keys` is the place the keys are on and whether it is brought into view now, `current` the value held. The place clicked.
pub(crate) fn tiles(ui: &mut Ui, author: &str, items: &[(usize, &PickItem)], keys: (Option<usize>, bool), current: &str) -> Option<usize> {
    let (at, moved) = keys;
    let mut clicked = None;
    let gap = space::XS;
    let mut group = "";
    let mut rest = items;
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    while let Some((_, first)) = rest.first() {
        if first.group != group {
            group = &first.group;
            ui.add_space(space::XS);
            if !group.is_empty() {
                crate::prim::caption(ui, group);
            }
        }
        let across = if first.swatch.is_none() { 1 } else { ACROSS };
        let same = |i: &PickItem| i.group == first.group && i.swatch.is_none() == first.swatch.is_none();
        let n = rest.iter().take(across).take_while(|(_, i)| same(i)).count();
        let (row, after) = rest.split_at(n.max(1));
        rest = after;
        let width = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
        ui.horizontal(|ui| {
            for (i, item) in row {
                let r = tile(ui, item, width, at == Some(*i), item.value == current);
                author_id(&r, &format!("{author}.{}", item.value));
                if at == Some(*i) && moved {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    clicked = Some(*i);
                }
            }
        });
    }
    clicked
}

/// One tile: the picture of the wire, then its name.
fn tile(ui: &mut Ui, item: &PickItem, width: f32, at: bool, ticked: bool) -> Response {
    let s = crate::SHELL;
    let (rect, r) = ui.allocate_exact_size(vec2(width, size::CONTROL), Sense::click());
    accessible(&r, || WidgetInfo::selected(egui::accesskit::Role::ListBoxOption, true, ticked, &item.text), None);
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let p = ui.painter();
    p.rect_filled(rect, corner(radius::FIELD), color(if r.hovered() { s.hover } else { s.raised }));
    if at {
        crate::prim::picked(p, rect, radius::FIELD);
    }
    let edge = if ticked { Stroke::new(line::FOCUS_RING_PX, color(s.accent)) } else { Stroke::new(line::HAIRLINE_PX, color(s.line)) };
    p.rect_stroke(rect, corner(radius::FIELD), edge, StrokeKind::Inside);
    let mut x = rect.left() + space::M;
    if let Some(of) = item.swatch {
        wire_picture(p, Rect::from_min_size(pos2(x, rect.center().y - PICTURE.y / 2.0), PICTURE), of);
        x += PICTURE.x + space::S;
    }
    let g = crate::table::cells::fitted(ui, &item.text, ui_type::BODY, color(s.text), rect.right() - space::XS - x);
    ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color(s.text));
    if item.swatch.is_some() { r.on_hover_text(&item.value) } else { r }
}

/// The colours of `mix` picked one after another into `of`, and what they make. Whether it is taken.
pub(crate) fn mixer(ui: &mut Ui, author: &str, mix: &Mix, of: &mut Vec<usize>) -> bool {
    let s = crate::SHELL;
    ui.separator();
    ui.horizontal(|ui| {
        crate::prim::body(ui, &mix.title, false);
        crate::prim::body(ui, &mix.how, true);
    });
    ui.spacing_mut().item_spacing = vec2(space::XXS + 1.0, 0.0);
    for (n, place) in mix.places.iter().enumerate() {
        ui.horizontal(|ui| {
            // As high with its link as without one.
            ui.set_height(size::CONTROL);
            let (label, _) = ui.allocate_exact_size(vec2(PLACE_W, SQUARE), Sense::hover());
            let g = ui.painter().layout_no_wrap(place.clone(), fonts::font(ui.ctx(), ui_type::BODY), color(s.text_2));
            ui.painter().galley(pos2(label.left(), label.center().y - g.size().y / 2.0), g, color(s.text_2));
            // A place opens once the one before it has its colour.
            let open = n <= of.len();
            for (i, b) in mix.bases.iter().enumerate() {
                let on = of.get(n) == Some(&i);
                let sense = if open { Sense::click() } else { Sense::hover() };
                let (r, resp) = ui.allocate_exact_size(vec2(SQUARE, SQUARE), sense);
                let name = format!("{place}: {}", b.text);
                accessible(&resp, || WidgetInfo::selected(egui::accesskit::Role::RadioButton, open, on, &name), None);
                author_id(&resp, &format!("{author}.{}.{}", n + 1, b.value));
                if let Some(c) = b.swatch {
                    let ink = color(c.solid);
                    let ink = if open { ink } else { ink.gamma_multiply(crate::tokens::fade::SOFT) };
                    ui.painter().rect_filled(r.shrink(2.0), corner(2.0), ink);
                }
                let edge = match (on, open && resp.hovered()) {
                    (true, _) => Stroke::new(line::FOCUS_RING_PX, color(s.accent)),
                    (false, true) => Stroke::new(line::HAIRLINE_PX, color(s.text)),
                    (false, false) => Stroke::new(line::HAIRLINE_PX, color(if open { s.line_strong } else { s.line })),
                };
                ui.painter().rect_stroke(if on { r } else { r.shrink(1.5) }, corner(3.0), edge, StrokeKind::Inside);
                if resp.clicked() {
                    match of.get_mut(n) {
                        Some(c) => *c = i,
                        None => of.push(i),
                    }
                }
                resp.on_hover_text(&b.text);
            }
            if n > 0 && of.len() > n {
                let r = crate::control::link(ui, &mix.none);
                author_id(&r, &format!("{author}.{}.none", n + 1));
                if r.clicked() {
                    of.truncate(n);
                }
            }
        });
    }
    let mut taken = false;
    ui.add_space(space::XS);
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL_SMALL);
        let (r, _) = ui.allocate_exact_size(MIXED, Sense::hover());
        if let Some(c) = mix.colours(of) {
            wire_picture(ui.painter(), r, c);
        }
        ui.add_space(space::S);
        let value = mix.value(of);
        author_id(&crate::prim::body(ui, if value.is_empty() { crate::control::EMPTY } else { &value }, false), &format!("{author}.mix"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = ui.add_enabled(!of.is_empty(), crate::prim::Button::new(&mix.take).small());
            author_id(&r, &format!("{author}.own"));
            taken = r.clicked();
        });
    });
    taken
}
