//! What stands over the page of a trial, as it is drawn: a [`Tile`] for the circuit and one for the PLC, and a [`Need`] under them for each thing that
//! waits for the person. [`super::bar`] and [`crate::plc_link`] say what is in them.
//!
//! # Semantics
//! - A tile keeps its size and its place whatever it says. Its figure keeps the room of the widest it gets, so that nothing beside it moves.
//! - Where there is no room words are cut, and whole under the pointer. Before the first line is, the parts of a figure stand one over the
//!   other, and one that is only a note goes.
//! - A row stands over the page, which stays where it is.
//! - [`tell`] tells a screen reader what is new, not what goes on.

use std::collections::BTreeSet;

use ecad_model::DeviceId;
use ecad_model::palette::Color;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Button, IconButton, Tone};
use ecad_widgets::tokens::ui_type::TypeStyle;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

/// How high a tile is: two lines of words with room round them, and no more, as the page has the rest.
pub(crate) const TILE_H: f32 = 46.0;
/// The coloured edge of a tile.
const EDGE_W: f32 = 5.0;
/// Under this much room no words stand beside the state.
const LEAST_W: f32 = 40.0;
/// The width of the field for the supply.
const FIELD_W: f32 = 190.0;
/// The id of the field for the supply.
pub(crate) const SUPPLY: &str = "ecad.simulation.supply";

/// The figure at the right end of a tile.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figure {
    pub(crate) strong: String,
    pub(crate) small: String,
    /// The widest that `strong` usually gets.
    pub(crate) room: &'static str,
}

/// How one of the two stands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tile {
    pub(crate) heading: &'static str,
    /// The state, in a word or two.
    pub(crate) word: &'static str,
    pub(crate) tone: Tone,
    pub(crate) lines: [String; 2],
    /// Of the first line. Neutral: as all words.
    pub(crate) first: Tone,
    pub(crate) figure: Option<Figure>,
}

impl Tile {
    pub(crate) fn new(heading: &'static str, word: &'static str, tone: Tone, lines: [String; 2]) -> Tile {
        Tile { heading, word, tone, lines, first: Tone::Neutral, figure: None }
    }

    /// The words beside the state, in one line.
    pub(crate) fn words(&self) -> String {
        let lines = self.lines.iter().filter(|line| !line.is_empty());
        lines.cloned().collect::<Vec<_>>().join(" \u{b7} ")
    }

    /// Its figure, in one line.
    pub(crate) fn figure_words(&self) -> String {
        self.figure.as_ref().map(|figure| format!("{} {}", figure.strong, figure.small).trim().to_owned()).unwrap_or_default()
    }

    /// What of it is news, and how it is told. Its figures are none.
    pub(crate) fn news(&self) -> (String, String) {
        let result = if self.first == Tone::Neutral { "" } else { self.lines[0].as_str() };
        let key = format!("{} {} {:?} {result}", self.heading, self.word, self.tone);
        (key, format!("{}: {}. {}", self.heading, self.word, self.words()))
    }

    pub(crate) fn show(&self, ui: &mut egui::Ui, place: Rect) {
        let s = ecad_widgets::SHELL;
        let ink = if self.tone == Tone::Neutral { s.text } else { self.tone.text() };
        let edge = if self.tone == Tone::Neutral { s.line_strong } else { self.tone.text() };
        plate(ui, place, s.panel, s.line);
        let strip = place.with_max_x(place.left() + EDGE_W);
        ui.painter().with_clip_rect(strip.intersect(ui.clip_rect())).rect_filled(
            place,
            ecad_widgets::style::corner(radius::TILE),
            ecad_widgets::color(edge),
        );
        ui.allocate_rect(place, egui::Sense::hover());

        let room = Rect::from_min_max(pos2(strip.right() + space::L, place.top()), pos2(place.right() - space::L, place.bottom()));
        let heading = self.heading.to_uppercase();
        let state_w = width(ui, &heading, ui_type::CAPTION).max(width(ui, self.word, ui_type::TITLE)).min(room.width());
        let high = ui_type::CAPTION.line + ui_type::TITLE.line;
        let state = Rect::from_min_size(pos2(room.left(), room.center().y - high / 2.0), vec2(state_w, high));
        let (head, word) = state.split_top_bottom_at_y(state.top() + ui_type::CAPTION.line);
        text(ui, head, &heading, ui_type::CAPTION, s.text_2);
        let word = text(ui, word, self.word, ui_type::TITLE, ink);

        let left = state.right() + space::L;
        let mut right = room.right();
        if let Some(figure) = &self.figure {
            let first_w = width(ui, &self.lines[0], ui_type::BODY);
            let [strong, small] = [width(ui, &figure.strong, ui_type::TITLE), width(ui, &figure.small, ui_type::BODY)];
            let strong_room = strong.max(width(ui, figure.room, ui_type::TITLE));
            let gap = if strong > 0.0 && small > 0.0 { space::S } else { 0.0 };
            let is_tight = left + first_w + space::L + strong_room + gap + small > right;
            if strong == 0.0 && is_tight {
                if let Some(word) = word {
                    word.on_hover_text(&figure.small);
                }
            } else if gap > 0.0 && is_tight {
                // One over the other.
                let [upper, lower] = halves(room);
                text(ui, upper.with_min_x(right - strong), &figure.strong, ui_type::TITLE, s.text);
                text(ui, lower.with_min_x(right - small), &figure.small, ui_type::BODY, s.text_2);
                right -= strong_room.max(small) + space::L;
            } else {
                text(ui, room.with_min_x(right - small), &figure.small, ui_type::BODY, s.text_2);
                let end = right - small - gap;
                text(ui, room.with_min_x(end - strong).with_max_x(end), &figure.strong, ui_type::TITLE, s.text);
                right -= strong_room + gap + small + space::L;
            }
        }
        if right - left < LEAST_W {
            return;
        }
        let lines = Rect::from_x_y_ranges(left..=right, room.y_range());
        let first = if self.first == Tone::Neutral { s.text } else { self.first.text() };
        if self.lines[1].is_empty() {
            text(ui, lines, &self.lines[0], ui_type::BODY, first);
            return;
        }
        let [upper, lower] = halves(lines);
        text(ui, upper, &self.lines[0], ui_type::BODY, first);
        text(ui, lower, &self.lines[1], ui_type::BODY, s.text_2);
    }
}

/// What a row is about, whatever its figures.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum About {
    /// Something wrong in the circuit, by its words without their figures.
    Trouble(String),
    /// The field for the supply.
    Supply,
    /// Lines that nothing feeds, though a supply was given.
    Unfed,
    /// The supply that the drawing does not say.
    Assumed,
    AllOff,
    /// A device that nothing is known of.
    Dead(DeviceId),
    /// How the PLC stands, where that is no tile.
    Plc,
    /// The inputs of the PLC that were not put back.
    PlcEnd,
    /// The channels with no variable.
    PlcNames,
    PlcSlow,
    /// The names that were matched.
    PlcMatched,
}

/// Something that waits for the person, in a row of its own. `D`: what its buttons do.
#[derive(Debug, Clone)]
pub(crate) struct Need<D> {
    pub(crate) about: About,
    pub(crate) tone: Tone,
    /// What is wrong.
    pub(crate) title: String,
    /// Where, and what to do.
    pub(crate) says: String,
    /// All that `says` stands for, under the pointer. Empty: `says` is all.
    pub(crate) whole: String,
    pub(crate) buttons: Vec<(&'static str, D)>,
    /// What the cross does. `None`: it has none.
    pub(crate) cross: Option<D>,
    /// What a click on its words does.
    pub(crate) leads: Option<D>,
    /// It has the field for the supply, and this is what its first button and Enter in the field do.
    pub(crate) field: Option<D>,
}

/// The supply that is typed in the row that asks for it, and why it was refused.
pub(crate) struct Typed<'a> {
    pub(crate) supply: &'a mut String,
    pub(crate) refused: Option<&'a str>,
}

impl<D: Clone> Need<D> {
    pub(crate) fn new(about: About, tone: Tone, title: impl Into<String>, says: impl Into<String>) -> Need<D> {
        Need { about, tone, title: title.into(), says: says.into(), whole: String::new(), buttons: Vec::new(), cross: None, leads: None, field: None }
    }

    /// Draws it at `place`. What was pressed.
    pub(crate) fn show(&self, ui: &mut egui::Ui, place: Rect, typed: Option<Typed<'_>>) -> Option<D> {
        let s = ecad_widgets::SHELL;
        let edge = if self.tone == Tone::Neutral { s.line_strong } else { self.tone.text() };
        plate(ui, place, self.tone.ground().over(s.panel), edge);
        ui.allocate_rect(place, egui::Sense::hover());
        let mut pressed = None;
        let row = place.shrink2(vec2(space::L, space::XXS));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        ui.set_clip_rect(place.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.x = space::M;
        // From the right, so that the words are cut and not the buttons.
        if let Some(does) = &self.cross
            && ui.add(IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked()
        {
            pressed = Some(does.clone());
        }
        for (words, does) in self.buttons.iter().rev() {
            if ui.add(Button::new(words).small()).clicked() {
                pressed = Some(does.clone());
            }
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let sense = if self.leads.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
            let mut words = |ui: &mut egui::Ui, words: &str, style, ink| {
                let shown = ui.add(egui::Label::new(rich(ui, words, style, ink)).truncate().sense(sense));
                if let Some(leads) = &self.leads
                    && shown.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr!("simulation.line.to_check")).clicked()
                {
                    pressed = Some(leads.clone());
                }
            };
            let Some((typed, uses)) = typed.zip(self.field.as_ref()) else {
                words(ui, &self.title, ui_type::BODY_EMPHASIS, s.text);
                if ui.available_width() < LEAST_W {
                    return;
                }
                if !self.whole.is_empty() {
                    let says = egui::Label::new(rich(ui, &self.says, ui_type::BODY, s.text)).truncate().show_tooltip_when_elided(false);
                    ui.add(says).on_hover_text(&self.whole);
                } else if !self.says.is_empty() {
                    words(ui, &self.says, ui_type::BODY, s.text);
                }
                return;
            };
            let label = tr!("simulation.line.supply");
            let button_w = 2.0 * size::CONTROL;
            let leave = FIELD_W + button_w + width(ui, label, ui_type::BODY) + 4.0 * space::M;
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - leave).max(0.0));
                words(ui, &self.title, ui_type::BODY_EMPHASIS, s.text);
            });
            words(ui, label, ui_type::BODY, s.text);
            let field = TextEntry::new(typed.supply, label).author_id(SUPPLY).width(FIELD_W).invalid(typed.refused).show(ui);
            ui.add_space(space::M);
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let used = ui.add(Button::new(tr!("simulation.line.use")).kind(prim::Kind::Primary).small()).clicked();
            if let Some(why) = typed.refused {
                words(ui, why, ui_type::BODY, s.error);
            }
            if entered || used {
                pressed = Some(uses.clone());
            }
        });
        pressed
    }
}

/// The room of a row at `place`, and that of the one under it.
pub(crate) fn below(place: Rect) -> Rect {
    place.translate(vec2(0.0, place.height() + space::XS))
}

/// Tells a screen reader those of `now` that were not there in the last frame, each by its key. `source`: who tells.
pub(crate) fn tell(ctx: &egui::Context, source: &str, now: impl IntoIterator<Item = (String, String)>) {
    let id = egui::Id::unique(source);
    let was: BTreeSet<String> = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let (mut keys, mut news) = (BTreeSet::new(), Vec::new());
    for (key, words) in now {
        if !was.contains(&key) {
            news.push(words);
        }
        keys.insert(key);
    }
    if keys != was {
        ctx.data_mut(|d| d.insert_temp(id, keys));
    }
    if !news.is_empty() {
        ecad_widgets::live::announce(ctx, &news.join(". "));
    }
}

/// The ground of a tile or a row, with its hairline.
fn plate(ui: &egui::Ui, place: Rect, ground: Color, edge: Color) {
    let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(edge));
    ui.painter().rect(place, ecad_widgets::style::corner(radius::TILE), ecad_widgets::color(ground), edge, egui::StrokeKind::Inside);
}

fn rich(ui: &egui::Ui, words: &str, style: TypeStyle, ink: Color) -> RichText {
    RichText::new(words).font(ecad_widgets::fonts::font(ui.ctx(), style)).color(ecad_widgets::color(ink))
}

/// How wide `words` are, up to a whole point.
fn width(ui: &egui::Ui, words: &str, style: TypeStyle) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    let font = ecad_widgets::fonts::font(ui.ctx(), style);
    ui.painter().layout_no_wrap(words.to_owned(), font, egui::Color32::PLACEHOLDER).size().x.ceil() + 1.0
}

/// The places of two lines of words in `place`.
fn halves(place: Rect) -> [Rect; 2] {
    let middle = place.center().y;
    [place.with_min_y(middle - ui_type::BODY.line).with_max_y(middle), place.with_min_y(middle).with_max_y(middle + ui_type::BODY.line)]
}

/// One line of words in the middle of the height of `place`, from its left. `None`: there are none.
fn text(ui: &mut egui::Ui, place: Rect, words: &str, style: TypeStyle, ink: Color) -> Option<egui::Response> {
    if words.is_empty() {
        return None;
    }
    let words = rich(ui, words, style, ink);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)));
    Some(ui.add(egui::Label::new(words).truncate()))
}
