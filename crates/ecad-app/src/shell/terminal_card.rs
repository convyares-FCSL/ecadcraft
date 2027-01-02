//! Terminal's lines in the tool card: the strip, the type, one terminal or a line across wires, and the next number.
//!
//! The choices are the tool's ([`ecad_engine::terminal_strips::next::Choice`], a session default of the project), so the
//! terminal under the pointer follows them at once, and what is typed at the prompt shows here. Space changes between
//! one terminal and a line. The window keeps the last strip and type for the next session.
//!
//! Update map: what the lines say is read from the project when its change count or the choice moved.

use ecad_electrical::terminal_strips::strip_of;
use ecad_electrical::terminal_strips::terminal_blocks::{self as tt, BlockType};
use ecad_engine::terminal_strips::next::{Choice, Onto, placed_last};
use ecad_model::{Definition, DeviceId};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, TreeItem, TreePick, row};
use ecad_widgets::prim::{self, Segmented, Tone};
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, vec2};
use serde::{Deserialize, Serialize};

use crate::shell::app::App;

/// The command whose choices these are.
pub(crate) const TOOL: &str = "terminalblocks";
/// The action that starts with a line across wires; every other start places one at a click.
const ACROSS: &str = "place.terminal_blocks";
/// The stable ids of the lines.
pub const STRIP: &str = "ecad.terminal.strip";
pub const TYPES: &str = "ecad.terminal.types";
pub const LEVEL: &str = "ecad.terminal.level";
pub const PLACE: &str = "ecad.terminal.place";
pub const NUMBER: &str = "ecad.terminal.number";
/// The most levels shown as buttons side by side.
const BUTTONS: usize = crate::shell::tool_card::BUTTONS;
/// A type's picture, and the room under it for two lines of its name.
const PICTURE_H: f32 = 46.0;
const NAME_H: f32 = 32.0;
const NUMBER_W: f32 = 80.0;

/// What is kept for the next session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub strip: Option<DeviceId>,
    /// The type's key word.
    pub terminal_type: String,
}

/// The boxes' text while they are typed in, and what the lines were last read from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Boxes {
    running: bool,
    strip: String,
    number: String,
    read: Option<(u64, Choice, Shown)>,
}

/// What the lines say of the project.
#[derive(Debug, Clone)]
struct Shown {
    /// The strip's tag, and whether it is one still to be made.
    tag: String,
    new: bool,
    strips: Vec<TreeItem>,
    /// Every type, and the picture of those at hand.
    types: Vec<(&'static BlockType, Option<Definition>)>,
    levels: Vec<String>,
    /// The next number, empty where the one typed can't be taken, and why it can't.
    next: String,
    refused: Option<String>,
}

/// Whether a type is a picture on the card: one with one level, of a symbol of its own. The others are in the list.
fn at_hand(t: &BlockType) -> bool {
    !t.multi() && t.is_of_its_symbol()
}

impl Shown {
    fn read(p: &ecad_engine::Project, c: &Choice) -> Shown {
        let doc = p.ledger.document();
        let mut strips: Vec<TreeItem> = doc
            .devices()
            .iter()
            .filter(|(_, d)| d.device_type.as_strip().is_some())
            .map(|(id, d)| TreeItem {
                depth: 0,
                above: String::new(),
                tag: ecad_electrical::devices::tags::tag_words(doc, *id),
                note: d.description.as_ref().map(ToString::to_string).unwrap_or_default(),
            })
            .collect();
        strips.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.tag, &b.tag));
        let (next, refused) = match c.next(doc) {
            Ok(n) => (n, None),
            Err(e) => (String::new(), Some(e.to_string())),
        };
        Shown {
            tag: c.tag(p),
            new: c.on(doc).is_none(),
            strips,
            types: tt::types(doc)
                .iter()
                .map(|t| (*t, at_hand(t).then(|| tt::symbol(doc, t, Some(1)).ok().map(|d| (*d).clone())).flatten()))
                .collect(),
            levels: c.on(doc).map_or_else(|| c.block_type(doc).builtin_level_names(), |strip| tt::level_names(doc, strip, c.block_type(doc))),
            next,
            refused,
        }
    }
}

impl App {
    /// Whether Terminal runs.
    pub(crate) fn terminal_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// Change what Terminal places next.
    fn terminal_choice<R>(&mut self, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> Option<R> {
        self.project.clone()?.configure(&mut self.cad.session, f).ok()
    }

    /// Action `id` started Terminal: a line across wires, or one terminal at each click.
    pub(crate) fn terminal_started(&mut self, id: &str) {
        if self.terminal_running() {
            self.terminal_choice(|p| p.defaults.terminals.across = id == ACROSS);
        }
    }

    /// Space: one terminal, or a line across wires.
    pub(crate) fn terminal_turns(&mut self) {
        self.terminal_choice(|p| p.defaults.terminals.across = !p.defaults.terminals.across);
    }

    /// Gives the tool the strip and the type of the last session as it starts, where this one has placed none, and keeps
    /// those it has.
    pub(crate) fn follow_terminal(&mut self) {
        let running = self.terminal_running();
        let was = std::mem::replace(&mut self.shell.tools.terminal.running, running);
        if !running {
            return;
        }
        let last = self.shell.state.terminal.clone();
        let now = self.terminal_choice(|p| {
            if !was {
                let (strip, ty) = placed_last(p);
                let known = last.strip.filter(|c| strip.is_none() && strip_of(p.ledger.document(), *c).is_some());
                let c = &mut p.defaults.terminals;
                if let Some(strip) = known {
                    c.strip = Onto::Strip(strip);
                }
                if let Some(t) = tt::by_key_word(p.ledger.document(), &last.terminal_type).filter(|_| ty.is_none()) {
                    c.take_type(t);
                }
            }
            let c = &p.defaults.terminals;
            (c.on(p.ledger.document()), c.ty.key_word())
        });
        if let Some((strip, ty)) = now {
            let kept = &mut self.shell.state.terminal;
            kept.strip = strip.or(kept.strip);
            if kept.terminal_type != ty {
                kept.terminal_type = ty.to_string();
            }
        }
    }

    /// The lines.
    pub(crate) fn terminal_lines(&mut self, ui: &mut egui::Ui) {
        let kept = self.shell.tools.terminal.read.take();
        let read = self.terminal_choice(|p| {
            let (now, c) = (p.change_count(), &p.defaults.terminals);
            match kept {
                Some(k) if k.0 == now && k.1 == *c => k,
                _ => (now, c.clone(), Shown::read(p, c)),
            }
        });
        let Some((_, was, shown)) = read.clone() else { return };
        self.shell.tools.terminal.read = read;
        let mut choice = was.clone();
        self.strip_line(ui, &shown, &mut choice);
        types(ui, &shown, &mut choice);
        if choice.ty.multi() && choice.ty == was.ty {
            row(ui, tr!("terminal_strips.detail.level"), |ui| level(ui, &shown, &mut choice));
        }
        row(ui, tr!("library.browser.place"), |ui| {
            let mut at = usize::from(choice.across);
            Segmented::new(&mut at, &[tr!("shell.terminal.one"), tr!("shell.terminal.a_line_across_wires")]).name(PLACE).show(ui);
            choice.across = at == 1;
        });
        self.number_line(ui, &shown, &mut choice);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            prim::keycap(ui, egui::Key::Space.name());
            prim::body(ui, tr!("shell.terminal.changes_between_one_and_a_line"), true);
            prim::keycap(ui, tr!("commands.actions.esc"));
            prim::body(ui, tr!("shell.intent.finish"), true);
        });
        if choice != was {
            self.terminal_choice(|p| p.defaults.terminals = choice);
            ui.ctx().request_repaint();
        }
    }

    /// The strip: typed, or picked from those of the project. A tag no strip has makes a new one.
    fn strip_line(&mut self, ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
        let id = egui::Id::unique(STRIP);
        let typing = ui.memory(|m| m.has_focus(id));
        let mut text = if typing { std::mem::take(&mut self.shell.tools.terminal.strip) } else { shown.tag.clone() };
        // Why a tag can't be taken, if it can't.
        let take = |app: &mut App, text: &str, choice: &mut Choice| {
            let text = text.trim().to_string();
            let read = match text.is_empty() {
                true => Ok(Onto::New(None)),
                false => {
                    app.terminal_choice(|p| Choice::read_strip(p.ledger.document(), &text).map_err(|e| e.to_string())).unwrap_or(Err(String::new()))
                }
            };
            match read {
                Ok(strip) if strip != choice.strip => {
                    choice.strip = strip;
                    choice.position = None;
                    None
                }
                Ok(_) => None,
                Err(why) => Some(why),
            }
        };
        let mut wrong = if typing { take(self, &text, choice) } else { None };
        row(ui, tr!("terminal_strips.detail.strip"), |ui| {
            let entry = TextEntry::new(&mut text, tr!("terminal_strips.detail.strip")).id(id).author_id(STRIP).width(ui.available_width());
            let (r, list) = entry.placeholder(&shown.tag).invalid(wrong.as_deref()).show_choice(ui, tr!("shell.terminal.the_projects_strips"));
            if r.changed() {
                ui.ctx().request_repaint();
            }
            self.gives_the_keyboard_back(ui, &r);
            let mut picked = None;
            let next_strip = tr!("shell.ribbon.new_strip");
            egui::Popup::menu(&list).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                let pick = TreePick::new(&shown.strips, if shown.new { "" } else { &shown.tag }, "ecad.terminal.strips");
                picked = pick.placeholder(tr!("shell.terminal.find_or_type_a_new_tag")).none(Some(next_strip)).add('-', next_strip).show(ui);
                if picked.is_some() {
                    ui.close();
                }
            });
            if let Some(tag) = picked {
                // The first row picks nothing: a new strip by the next free tag.
                wrong = take(self, &tag, choice);
                self.command.focus_drawing = true;
            }
        });
        if let Some(why) = wrong.as_deref().filter(|w| !w.is_empty()) {
            row(ui, "", |ui| prim::note(ui, why, Tone::Error));
        } else if shown.new {
            row(ui, "", |ui| prim::note(ui, &tr!("shell.terminal.new_strip_made_with_its_first", tag = shown.tag.clone()), Tone::Ok));
        }
        self.shell.tools.terminal.strip = text;
    }

    /// The number the next terminal gets: typed, or the next free one.
    fn number_line(&mut self, ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
        let id = egui::Id::unique(NUMBER);
        let mut text = std::mem::take(&mut self.shell.tools.terminal.number);
        let next = shown.next.as_str();
        if !ui.memory(|m| m.has_focus(id)) {
            text = choice.position.clone().unwrap_or_else(|| next.to_string());
        }
        row(ui, tr!("shell.terminal.next_number"), |ui| {
            let entry = TextEntry::new(&mut text, tr!("shell.terminal.next_number")).id(id).author_id(NUMBER).width(NUMBER_W);
            let r = entry.char_limit(tt::MAX_POSITION_CHARS).placeholder(next).invalid(shown.refused.as_deref()).show(ui);
            if r.changed() {
                choice.position = tt::position_typed(&text).ok();
            }
            self.gives_the_keyboard_back(ui, &r);
        });
        if let Some(why) = &shown.refused {
            row(ui, "", |ui| prim::note(ui, why, Tone::Error));
        }
        self.shell.tools.terminal.number = text;
    }

    /// Enter in a box of the card is that box's: the page has the keyboard again, and the tool asks what it asked.
    pub(crate) fn gives_the_keyboard_back(&mut self, ui: &egui::Ui, r: &egui::Response) {
        if r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            self.command.focus_drawing = true;
        }
    }
}

/// The types: those at hand as pictures, and all of them in a list.
fn types(ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
    // Earth last: the others are what a circuit's wires land on.
    let mut hand: Vec<_> = shown.types.iter().filter(|(t, _)| at_hand(t)).collect();
    hand.sort_by_key(|(t, _)| t.pe_level.is_some());
    let width = ((ui.available_width() - space::S * (hand.len().max(1) - 1) as f32) / hand.len().max(1) as f32).floor();
    let mut taken = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        for (t, symbol) in &hand {
            if tile(ui, width, t, symbol.as_ref(), *t == choice.ty) {
                taken = Some(*t);
            }
        }
    });
    row(ui, tr!("shell.terminal.all_types"), |ui| {
        let names: Vec<&str> = shown.types.iter().map(|(t, _)| crate::text::label(t.name)).collect();
        let mut at = shown.types.iter().position(|(t, _)| *t == choice.ty).unwrap_or(usize::MAX);
        let select = Select::new(&mut at, &names, tr!("shell.terminal.all_types")).author_id(TYPES).width(ui.available_width());
        if select.show(ui).changed() {
            taken = shown.types.get(at).map(|(t, _)| *t);
        }
    });
    if let Some(t) = taken.filter(|t| *t != choice.ty) {
        choice.take_type(t);
    }
}

/// A type as its symbol on the sheet with its name below. Whether it was pressed.
fn tile(ui: &mut egui::Ui, width: f32, t: &BlockType, symbol: Option<&Definition>, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let name = crate::text::label(t.name);
    let (r, resp) = ui.allocate_exact_size(vec2(width, PICTURE_H + NAME_H + 2.0 * space::S), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    prim::author_id(&resp, &format!("ecad.terminal.type.{}", t.key_word()));
    let p = ui.painter_at(r);
    let edge = if on {
        s.accent
    } else if resp.hovered() {
        s.line_strong
    } else {
        s.line
    };
    p.rect(
        r,
        ecad_widgets::style::corner(radius::FIELD),
        ecad_widgets::color(if on { s.accent_soft } else { s.raised }),
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(edge)),
        egui::StrokeKind::Inside,
    );
    let sheet = &ecad_model::palette::sheet::PAPER;
    let picture = Rect::from_min_size(r.min + egui::Vec2::splat(space::S), vec2(width - 2.0 * space::S, PICTURE_H));
    p.rect_filled(picture, ecad_widgets::style::corner(radius::FIELD), ecad_widgets::color(sheet.sheet));
    if let Some(d) = symbol {
        crate::library::browser::paint_symbol(&p, picture.shrink(space::S), d, ecad_widgets::color(sheet.ink), None);
    }
    let font = crate::shell::bar::font(ui, ui_type::SMALL);
    let mut words = egui::text::LayoutJob::simple(name.to_string(), font, ecad_widgets::color(s.text), width - 2.0 * space::XS);
    words.halign = egui::Align::Center;
    words.wrap.max_rows = 2;
    let words = p.layout_job(words);
    let room = Rect::from_min_max(egui::pos2(r.left(), picture.bottom()), r.max);
    let at = egui::pos2(room.center().x, room.center().y - words.size().y / 2.0);
    p.galley(at, words, ecad_widgets::color(s.text));
    resp.on_hover_text(name).clicked()
}

/// The level of a type of several, or the whole terminal.
fn level(ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
    ui.spacing_mut().interact_size.y = size::CONTROL;
    let words: Vec<&str> = shown.levels.iter().map(String::as_str).chain([tr!("shell.terminal.whole_terminal")]).collect();
    let whole = shown.levels.len();
    let was = choice.level.and_then(|n| usize::try_from(n).ok()?.checked_sub(1)).unwrap_or(whole);
    let mut at = was;
    if words.len() <= BUTTONS {
        Segmented::new(&mut at, &words).name(LEVEL).show(ui);
    } else {
        Select::new(&mut at, &words, tr!("terminal_strips.detail.level")).author_id(LEVEL).width(ui.available_width()).show(ui);
    }
    if at != was {
        choice.level = (at < whole).then(|| u32::try_from(at + 1).unwrap_or(1));
        choice.position = None;
    }
}
