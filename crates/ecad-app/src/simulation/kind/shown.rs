//! The symbol of the device drawn large, with its points and their labels, and its contacts as they stand while they are tried.

use ecad_electrical::symbols::graphics::bounds;
use ecad_engine::simulation::given::{Asked, Contact, Stands, contacts, stands_of};
use ecad_model::objects::behaviour::Springs;
use ecad_model::{Definition, Pt};
use ecad_simulation::setup::kinds::GivenKind;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Segmented};
use ecad_widgets::tokens::{hue, line, radius, space, ui_type};
use eframe::egui::{self, Align2, Rect, Shape, Stroke, StrokeKind, vec2};

use super::words;
use crate::library::browser::{fitted, paint_symbol};

/// How high the symbol is, at most and as a part of the room.
const HIGH: f32 = 300.0;
const PART: f32 = 0.55;
/// Round the symbol, for the labels of its points.
const ROUND: f32 = 34.0;
const DOT: f32 = 3.0;
/// From a point to its label.
const ASIDE: f32 = 7.0;
/// Points nearer to each other than this have small labels.
const CLOSE: f32 = 32.0;
/// The dashes of a contact that is open.
const DASH: [f32; 2] = [3.0, 4.0];

/// Draws the symbol, and what works its contacts: `at` is how it stands, by its place in [`stands_of`]. `under`: how it goes back by itself
/// where the form does not say it.
pub(super) fn show(ui: &mut egui::Ui, asked: &Asked, form: &GivenKind, under: Option<&Springs>, at: &mut usize) {
    let all = stands_of(form);
    let stands = all.get(*at).or(all.first()).copied();
    let tried = stands.map(|s| contacts(form, s)).unwrap_or_default();
    let high = (ui.available_height() * PART).min(HIGH);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), egui::Sense::hover());
    let s = ecad_widgets::SHELL;
    let edge = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
    ui.painter().rect(rect, ecad_widgets::style::corner(radius::INSET_CARD), ecad_widgets::color(s.raised), edge, StrokeKind::Inside);
    match &asked.drawn {
        Some(d) => symbol(ui, rect.shrink(ROUND), d, &tried),
        None => _ = ui.put(rect, egui::Label::new(tr!("simulation.kind.no_symbol")).wrap()),
    }
    ui.add_space(space::M);
    prim::heading(ui, tr!("simulation.kind.try"));
    try_it(ui, form, &all, stands, &tried, at);
    let springs = form.springs.as_ref().or(under);
    let back = stands.and_then(|s| if let Stands::Position(position) = s { springs?.back_from(position) } else { None });
    if let Some(back) = back {
        wrapped(ui, &tr!("simulation.springs.goes_back", back = back.to_string()), s_2());
    }
}

fn try_it(ui: &mut egui::Ui, form: &GivenKind, all: &[Stands], stands: Option<Stands>, tried: &[Contact], at: &mut usize) {
    if stands.is_none() {
        prim::body(ui, tr!("simulation.kind.nothing_moves"), true);
        return;
    }
    if all.len() > 1 {
        let names: Vec<String> = all.iter().map(|s| words::stands(form.is, *s)).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut place = (*at).min(all.len() - 1);
        ui.add_space(space::XS);
        Segmented::new(&mut place, &names).name("ecad.simulation.kind.try").show(ui);
        *at = place;
        ui.add_space(space::S);
    }
    if tried.is_empty() {
        let says = if form.ways.is_empty() && form.joins.is_empty() { tr!("simulation.kind.no_ways_yet") } else { tr!("simulation.kind.pick_way") };
        wrapped(ui, says, s_2());
        return;
    }
    let listed = |closed: bool| {
        let of = tried.iter().filter(|c| c.closed == closed).map(|c| c.ends.join("-"));
        Some(of.collect::<Vec<_>>().join(", ")).filter(|l| !l.is_empty()).unwrap_or_else(|| tr!("properties.none").to_string())
    };
    wrapped(ui, &tr!("simulation.kind.joined", points = listed(true)), ecad_widgets::SHELL.ok);
    wrapped(ui, &tr!("simulation.kind.apart", points = listed(false)), s_2());
}

fn s_2() -> ecad_model::palette::Color {
    ecad_widgets::SHELL.text_2
}

fn wrapped(ui: &mut egui::Ui, words: &str, ink: ecad_model::palette::Color) {
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(ecad_widgets::color(ink))).wrap());
}

/// The symbol in `rect`: its shapes, its contacts over them, its points with their labels outside.
fn symbol(ui: &egui::Ui, rect: Rect, d: &Definition, tried: &[Contact]) {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let Some(place) = fitted(rect, d) else { return };
    let p = ui.painter();
    paint_symbol(p, rect, d, c32(s.text_2), None);
    let point = |label: &str| d.connection_points.iter().find(|x| x.label.as_deref().map(str::trim) == Some(label)).map(|x| place.to_screen(x.at));
    let green = if s.dark { hue::GREEN.dark } else { hue::GREEN.light };
    // What is joined lies over what is apart.
    for closed in [false, true] {
        for contact in tried.iter().filter(|c| c.closed == closed) {
            let [Some(a), Some(b)] = [&contact.ends[0], &contact.ends[1]].map(|l| point(l)) else { continue };
            if closed {
                p.line_segment([a, b], Stroke::new(line::CURRENT_BAR_PX, c32(green)));
            } else {
                let stroke = Stroke::new(line::HAIRLINE_PX, c32(s.text_3));
                p.extend(Shape::dashed_line(&[a, b], stroke, DASH[0], DASH[1]));
            }
        }
    }
    let (lo, hi) = bounds(d);
    let middle = Pt::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y));
    let spread = |of: fn(&Pt) -> f64| d.connection_points.iter().map(|x| of(&x.at)).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (across, up) = (spread(|p| p.x), spread(|p| p.y));
    // Smaller where the points stand close together.
    let near =
        |a: &Pt| d.connection_points.iter().map(|b| (b.at.x - a.x).abs().max((b.at.y - a.y).abs())).filter(|far| *far > 0.0).fold(f64::MAX, f64::min);
    let least = d.connection_points.iter().map(|x| near(&x.at)).fold(f64::MAX, f64::min) as f32 * place.scale;
    let font = ecad_widgets::fonts::font(ui.ctx(), if least < CLOSE { ui_type::MICRO } else { ui_type::BODY_EMPHASIS });
    for x in &d.connection_points {
        let at = place.to_screen(x.at);
        p.circle_filled(at, DOT, c32(s.text));
        let Some(label) = &x.label else { continue };
        // Outside: over the top and under the foot of the symbol, beside it at its sides.
        let is_at = |v: f64, (lo, hi): (f64, f64)| v - lo < 0.5 || hi - v < 0.5;
        let is_beside = is_at(x.at.x, across) && !is_at(x.at.y, up);
        let (off, align) = match (is_beside, x.at.x < middle.x, x.at.y < middle.y) {
            (true, true, _) => (vec2(-ASIDE, 0.0), Align2::RIGHT_CENTER),
            (true, false, _) => (vec2(ASIDE, 0.0), Align2::LEFT_CENTER),
            (false, _, true) => (vec2(0.0, ASIDE), Align2::CENTER_TOP),
            (false, _, false) => (vec2(0.0, -ASIDE), Align2::CENTER_BOTTOM),
        };
        p.text(at + off, align, label.as_str(), font.clone(), c32(s.text));
    }
}
