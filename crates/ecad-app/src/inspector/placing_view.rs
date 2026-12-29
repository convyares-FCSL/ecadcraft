//! Placing a device: while Place Symbol runs, the Device card describes the device about to be placed, and is where it is
//! given all that can be given before the click ([`crate::shell::placing`]):
//!
//! - **Set here:** another symbol (Change, P), how it is turned, the tag of a new device, its contacts, and what the
//!   symbol is placed as: a new device, or one more symbol of a device that takes it. Another device than those listed,
//!   and a slot's node, are asked in the tool card.
//! - **Read here:** the function and location it has once the page is clicked ([`crate::shell::app::App::placing_at`]),
//!   and what the click changes.

use ecad_electrical::locations::{Located, Source};
use ecad_electrical::symbols;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, space, ui_type};
use eframe::egui::{self, Sense, Stroke, pos2, vec2};

use crate::inspector::{InspectorAction, fields, widgets as w};
use crate::library::search::Choice;
use crate::shell::app::App;
use crate::shell::placing::{Field, Offer, OwnSymbol, Refused, Step, joined_in, labels_in, tag_in, turn_in};

/// A change line's mark: the tick, its stroke, px, and the column it sits in.
const TICK: [egui::Vec2; 3] = [egui::vec2(-4.5, 0.0), egui::vec2(-1.5, 3.0), egui::vec2(4.5, -3.5)];
const MARK_PX: f32 = 1.6;
const MARK_COLUMN: f32 = 26.0;
/// The height of the pill at a row's right.
const PILL_H: f32 = 20.0;

/// The stable id (author id) of the list of what a click changes.
pub const CHANGES: &str = "ecad.inspector.placing.changes";
/// The stable id (author id) of the field for the contacts of the device being placed.
pub const CONTACTS: &str = "ecad.inspector.placing.contacts";
/// The stable ids (author ids) of its tag, of Change, of how it is turned, of the tool's options (`.rotate`, `.mirror`,
/// `.device`, `.node`) and of the list of what it can be placed as (`.0`: a new device).
pub const TAG: &str = "ecad.inspector.placing.tag";
pub const CHANGE: &str = "ecad.inspector.placing.change";
pub const TURNED: &str = "ecad.inspector.placing.turned";
pub const OPTION: &str = "ecad.inspector.placing.option";
pub const PLACE_AS: &str = "ecad.inspector.placing.as";
/// The tool's options given here, in its own words.
const ROTATE: &str = "Rotate";
const MIRROR: &str = "Mirror";
const DEVICE: &str = "Device";
const NODE: &str = "Node";
/// What a device not placed yet shows.
pub(crate) const NOT_PLACED: &str = "not placed yet";

/// What the inspector knows about the device being placed.
#[derive(Debug, Clone)]
pub(crate) struct Placing {
    /// `-K02` (a new device) or `-K01` (another symbol of it); `None` until the tool names it.
    pub tag: Option<String>,
    /// The symbol joins an existing device.
    pub joins: bool,
    pub symbol: Option<&'static symbols::Starter>,
    /// The project's own symbol, where it is one.
    pub own: Option<OwnSymbol>,
    /// The function and the location it has once the page is clicked where the pointer is.
    pub at: Option<[Located; 2]>,
    /// The description of the device it joins.
    pub description: String,
    /// The labels its points get, as the tool says them; empty: the symbol's own.
    pub labels: Vec<String>,
    /// The tag it gets when none is typed.
    pub next: Option<String>,
    /// Its contacts, when its kind of device has some.
    pub offer: Option<Offer>,
    /// What was typed here and refused.
    pub refused: Option<Refused>,
    /// How its symbol is turned: degrees, and whether it is mirrored.
    pub turned: (u16, bool),
    /// What the tool can be asked now.
    pub options: Vec<String>,
    /// What the symbol can be placed as.
    pub choices: Vec<Choice>,
}

impl Placing {
    /// Whether the tool can be asked `option` now.
    fn can(&self, option: &str) -> bool {
        self.options.iter().any(|o| o == option)
    }

    fn refused_in(&self, field: Field) -> Option<&Refused> {
        self.refused.as_ref().filter(|r| r.field == field)
    }

    /// The symbol's name, in the language shown.
    fn name(&self) -> &str {
        crate::shell::placing::placed_name(self.own.as_ref(), self.symbol)
    }

    /// The click makes (or adds to) a tagged device: the symbol is not tagless (a junction, a
    /// continuation) and the tool names its tag.
    pub(crate) fn makes_device(&self) -> bool {
        self.tag.is_some() && self.symbol.is_none_or(|s| s.kind != symbols::Kind::Tagless)
    }

    /// The header: the tag (or the symbol's name) and `Contactor coil · not placed yet`.
    pub(crate) fn head(&self) -> (String, String) {
        let name = self.name();
        if !self.makes_device() {
            return (name.to_string(), crate::text::label(NOT_PLACED).to_string());
        }
        let title = self.tag.clone().unwrap_or_else(|| name.to_string());
        let sub = match (&self.tag, self.joins) {
            (Some(t), true) => tr!(
                "inspector.placing_view.name_joins_t_not_placed",
                name = name.to_string(),
                t = t.to_string(),
                not_placed = crate::text::label(NOT_PLACED).to_string()
            ),
            _ => format!("{name} \u{b7} {}", crate::text::label(NOT_PLACED)),
        };
        (title, sub)
    }

    /// What the card's header says beside its name: `-K02 · Pump contactor`, as for a selected device.
    pub(crate) fn summary(&self) -> String {
        let name = self.name();
        match self.tag.as_ref().filter(|_| self.makes_device()) {
            None => name.to_string(),
            Some(t) if !self.joins => format!("{t} \u{b7} {name}"),
            Some(t) if self.description.is_empty() => t.clone(),
            Some(t) => format!("{t} \u{b7} {}", self.description),
        }
    }

    /// What the click changes, as (mark, words): `ok`, `free` or `warning`.
    pub(crate) fn changes(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        let device = self.makes_device();
        let tag = self.tag.clone().unwrap_or_default();
        if !device {
            // The symbol's name in the language shown; in English, lower case inside the sentence.
            let english = self.symbol.map_or("symbol", |s| s.name);
            let shown = crate::text::label(english);
            let name = if shown == english { english.to_lowercase() } else { shown.to_string() };
            out.push(("ok", tr!("inspector.placing_view.adds_the_name_where_you_click", name = name.to_string())));
        } else if self.joins {
            out.push(("ok", tr!("inspector.placing_view.adds_this_symbol_to_tag_where", tag = tag.to_string())));
        } else {
            out.push(("ok", tr!("inspector.placing_view.adds_device_tag_where_you_click", tag = tag.to_string())));
        }
        let labels = if self.labels.is_empty() { self.symbol.map(|s| s.labels()).unwrap_or_default() } else { self.labels.clone() };
        if !labels.is_empty() {
            let list = match labels.as_slice() {
                [one] => one.clone(),
                [rest @ .., last] => tr!("inspector.placing_view.rest_and_last", rest = rest.join(", ").to_string(), last = last.to_string()),
                [] => String::new(),
            };
            let words = if labels.len() == 1 {
                tr!("inspector.placing_view.one_joins_a_wire_end", list = list.to_string())
            } else {
                tr!("inspector.placing_view.many_join_a_wire_end", list = list.to_string())
            };
            out.push(("free", words));
        }
        if device && !self.joins {
            out.push(("warning", tr!("inspector.placing_view.checks_counts_tag_among_the_devices", tag = tag.to_string())));
        }
        out
    }
}

/// The device being placed, while Place Symbol runs.
pub(crate) fn of(t: &mut App) -> Option<Placing> {
    if t.placing_step() == Step::Idle {
        return None;
    }
    let choices = t.placing_choices();
    let (prompt, options) = t.cad.session.current_prompt().map(|p| (p.message.clone(), p.keywords.clone())).unwrap_or_default();
    let symbol = t.shell.tools.placing.symbol.map(symbols::catalogue::starter);
    let placing = &t.shell.tools.placing;
    let device = placing.device.as_ref().map(|(_, d)| d.clone()).unwrap_or_default();
    let offer = device.offer;
    let labels = Some(labels_in(&prompt)).filter(|l| !l.is_empty()).or_else(|| offer.as_ref().map(|o| o.labels.clone())).unwrap_or_default();
    Some(Placing {
        tag: tag_in(&prompt),
        joins: joined_in(&prompt).is_some(),
        symbol,
        own: placing.own.clone(),
        at: t.placing_at(),
        description: device.description,
        labels,
        next: device.next,
        offer,
        refused: placing.refused.clone(),
        turned: turn_in(&prompt),
        options,
        choices,
    })
}

/// Where a function or location shown for the device being placed comes from; empty for the device's own.
fn from_words(source: Source) -> &'static str {
    match source {
        Source::Device | Source::Override => "",
        Source::Parent(_) => crate::text::label("inherited"),
        Source::Box { .. } => tr!("devices.panel.from_box"),
        Source::Page(_) => tr!("inspector.placing_view.from_page"),
        Source::Project => tr!("inspector.device.from_project"),
        Source::None => tr!("properties.none"),
    }
}

/// The body: Identity, Place as and What this click changes.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, p: &Placing, standard: &str, out: &mut Vec<InspectorAction>) {
    let full = cx.full;
    let mut folded = std::mem::take(&mut cx.insp.folded);
    let name = p.name();
    let device = p.makes_device();
    let summary = if device { p.tag.as_deref().unwrap_or("") } else { "" };
    w::section(ui, &mut folded, full, "placing-identity", tr!("cables.editor.identity"), summary, false, |ui| {
        // One label (the symbol and its standard), so it never reads as the library's tile.
        w::row(ui, tr!("commands.actions.symbol"), |ui| {
            let mut job = egui::text::LayoutJob::default();
            let fmt = |f, c| egui::TextFormat { font_id: f, color: c, ..Default::default() };
            job.append(name, 0.0, fmt(w::font(ui, ui_type::BODY), w::text()));
            let from = if p.own.is_some() { tr!("library.browser.this_project") } else { standard };
            job.append(&format!("  \u{b7} {from}"), 0.0, fmt(w::font(ui, ui_type::SMALL), w::text_3()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ecad_widgets::prim::keycap(ui, "P");
                let r = w::button(ui, tr!("shell.placing.change"), false, None);
                ecad_widgets::prim::author_id(&r, CHANGE);
                if r.clicked() {
                    out.push(InspectorAction::ChangeSymbol);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(job).truncate()));
            });
        });
        if p.can(ROTATE) && (p.symbol.is_some() || p.own.is_some()) {
            turn(ui, p, out);
        }
        // A junction or a continuation takes no tag.
        if let Some(tag) = p.tag.as_deref().filter(|_| device) {
            if !p.joins && cx.writable && p.can(ecad_engine::devices::GIVE_TAG) {
                typed_tag(ui, p, tag, out);
            } else {
                boxed(ui, tr!("cables.editor.tag"), tag, if p.joins { tr!("inspector.placing_view.joins") } else { "" }, TAG);
            }
        }
        // A junction or a continuation is nowhere of its own.
        let at = p.at.as_ref().filter(|_| p.symbol.is_none_or(|s| s.kind != symbols::Kind::Tagless));
        if let Some([function, location]) = at {
            for (label, l, key) in [(tr!("cables.editor.function"), function, "function"), (tr!("cables.editor.location"), location, "location")] {
                let value = if l.missing() { "?" } else { l.value.as_deref().unwrap_or_default() };
                boxed(ui, label, value, from_words(l.source), &format!("ecad.inspector.placing.{key}"));
            }
        }
        // Read, not an input: the description is set once the device is placed.
        if device && !p.joins {
            w::read(ui, tr!("cables.editor.description"), tr!("inspector.placing_view.set_it_once_placed"), "ecad.inspector.placing.description")
                .on_hover_text(tr!("inspector.placing_view.type_one_in_the_device_tab"));
        }
        // Its contacts, by the control its panel has once it is placed.
        if let Some(o) = &p.offer {
            contacts(ui, cx.writable, p, o, out);
        }
    });
    if !p.choices.is_empty() || p.can(NODE) {
        w::section(ui, &mut folded, full, "placing-as", tr!("inspector.placing_view.place_as"), "", false, |ui| place_as(ui, p, out));
    }
    w::section(ui, &mut folded, full, "placing-changes", tr!("inspector.placing_view.what_this_click_changes"), "", false, |ui| {
        let group = ui
            .scope(|ui| {
                for (mark, words) in p.changes() {
                    change_line(ui, mark, &words);
                }
            })
            .response;
        group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("inspector.placing_view.what_this_click_changes")));
        ecad_widgets::prim::author_id(&group, CHANGES);
    });
    cx.insp.folded = folded;
}

/// How the symbol is turned, with Rotate and Mirror.
fn turn(ui: &mut egui::Ui, p: &Placing, out: &mut Vec<InspectorAction>) {
    w::row(ui, tr!("inspector.placing_view.turned"), |ui| {
        let (degrees, mirrored) = p.turned;
        let words = match mirrored {
            true => tr!("inspector.placing_view.degrees_mirrored", n = degrees.to_string()),
            false => format!("{degrees}\u{b0}"),
        };
        for (icon, word, words) in [(Icon::Rotate, ROTATE, tr!("commands.actions.rotate")), (Icon::Mirror, MIRROR, tr!("commands.actions.mirror"))] {
            let r = ui.add(ecad_widgets::prim::IconButton::new(icon, words));
            option_id(&r, word);
            if r.on_hover_text(words).clicked() {
                out.push(InspectorAction::PlacingOption(word));
            }
        }
        let r = ui.label(w::rich(ui, words, ui_type::BODY, w::text()));
        ecad_widgets::prim::author_id(&r, TURNED);
    });
}

fn option_id(r: &egui::Response, word: &str) {
    ecad_widgets::prim::author_id(r, &format!("{OPTION}.{}", word.to_lowercase()));
}

/// What the symbol is placed as: a new device, or one more symbol of a device that takes it; then what the tool card asks.
fn place_as(ui: &mut egui::Ui, p: &Placing, out: &mut Vec<InspectorAction>) {
    for (i, c) in p.choices.iter().enumerate() {
        let on = if p.joins { c.device.is_some() && c.device == p.tag } else { c.device.is_none() };
        let words = c.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let r = ui.radio(on, w::rich(ui, words, ui_type::BODY, w::text()));
        ecad_widgets::prim::author_id(&r, &format!("{PLACE_AS}.{i}"));
        if r.clicked() {
            out.push(InspectorAction::PlaceAs(c.clone()));
        }
    }
    ui.horizontal(|ui| {
        let asked = [
            (DEVICE, tr!("inspector.placing_view.another_device"), !p.choices.is_empty()),
            (NODE, tr!("inspector.placing_view.node_and_slot"), true),
        ];
        for (word, words, shown) in asked {
            if !shown || !p.can(word) {
                continue;
            }
            let r = w::button(ui, words, false, None);
            option_id(&r, word);
            if r.clicked() {
                out.push(InspectorAction::PlacingOption(word));
            }
        }
    });
}

/// The tag of the new device, typed before the click; emptied, it is the next free one again.
fn typed_tag(ui: &mut egui::Ui, p: &Placing, tag: &str, out: &mut Vec<InspectorAction>) {
    let hint = if p.next.as_deref() == Some(tag) { tr!("inspector.placing_view.next_free") } else { "" };
    let value = p.refused_in(Field::Tag).map_or(tag, |r| &r.typed);
    let label = tr!("cables.editor.tag");
    let row = ecad_electrical::properties::Row::rw("tag", label, value.to_string());
    given(ui, p, Field::Tag, &row, hint, TAG, out);
}

/// The field of `row`, for `field` of the device being placed, with why what was typed in it was refused.
fn given(ui: &mut egui::Ui, p: &Placing, field: Field, row: &ecad_electrical::properties::Row, hint: &str, id: &str, out: &mut Vec<InspectorAction>) {
    let refused = p.refused_in(field);
    let typed = fields::typed(ui, row, &row.label, hint, id, "placing", refused.is_some());
    if let Some(r) = refused {
        fields::refusal(ui, &r.why);
    }
    // The Enter that ends the edit is the field's: the tool would take it as done.
    if typed.ended {
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    out.push(InspectorAction::PlacingTyped(field, typed.typing));
    out.extend(typed.commit.map(|text| InspectorAction::Placing(field, text)));
}

/// The device's contacts, typed before the click.
fn contacts(ui: &mut egui::Ui, writable: bool, p: &Placing, o: &Offer, out: &mut Vec<InspectorAction>) {
    let label = tr!("inspector.device.contacts_offered");
    if !writable {
        w::read(ui, label, if o.contacts.is_empty() { &o.parts } else { &o.contacts }, CONTACTS);
        return;
    }
    // What was refused stays in the field to put right.
    let value = p.refused_in(Field::Contacts).map_or(&o.contacts, |r| &r.typed);
    // With none of its own, its parts' show faint.
    let parts = value.is_empty() && !o.parts.is_empty();
    let shown = if parts { &o.parts } else { value };
    let row = ecad_electrical::properties::Row {
        inherited: parts,
        ..ecad_electrical::properties::Row::rw(ecad_electrical::references::devices::parse::CONTACTS_KEY, label, shown.clone())
    };
    let whose = if parts { tr!("inspector.device.the_parts") } else { "" };
    given(ui, p, Field::Contacts, &row, whose, CONTACTS, out);
}

/// A value read from the tool or the page, in a box with where it comes from at the right; named by its row's
/// `label` and what it says, with the stable id `id`.
fn boxed(ui: &mut egui::Ui, label: &str, value: &str, hint: &str, id: &str) {
    w::row(ui, label, |ui| {
        let width = ui.available_width();
        let rect = w::field_box(ui, width);
        let r = ui.interact(rect, egui::Id::unique(id), Sense::hover());
        let spoken = [value, hint].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {spoken}")));
        ecad_widgets::prim::author_id(&r, id);
        let p = ui.painter();
        p.text(pos2(rect.left() + space::M, rect.center().y), egui::Align2::LEFT_CENTER, value, w::font(ui, ui_type::BODY), w::text_2());
        if !hint.is_empty() {
            let g = p.layout_no_wrap(hint.to_string(), w::font(ui, ui_type::SMALL), w::text_3());
            let pill = egui::Rect::from_min_size(
                pos2(rect.right() - space::S - g.size().x - ecad_widgets::tokens::space::L, rect.center().y - PILL_H / 2.0),
                vec2(g.size().x + ecad_widgets::tokens::space::L, PILL_H),
            );
            p.rect_stroke(
                pill,
                ecad_widgets::style::corner(ecad_widgets::tokens::radius::pill(pill.height())),
                Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong)),
                egui::StrokeKind::Inside,
            );
            p.galley(pill.center() - g.size() / 2.0, g, w::text_3());
        }
    });
}

/// One line of What this click changes: a tick, a ring (stays free) or a warning, then the words.
fn change_line(ui: &mut egui::Ui, mark: &str, words: &str) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::XS);
    let top = ui.cursor().top();
    let at = pos2(ui.cursor().left() + 8.0, top + 9.0);
    let p = ui.painter();
    match mark {
        "ok" => {
            let c = ecad_widgets::color(s.ok);
            p.line_segment([at + TICK[0], at + TICK[1]], Stroke::new(MARK_PX, c));
            p.line_segment([at + TICK[1], at + TICK[2]], Stroke::new(MARK_PX, c));
        }
        "free" => {
            p.circle_stroke(at, 4.5, Stroke::new(MARK_PX, ecad_widgets::color(s.connect)));
        }
        _ => w::severity_mark(p, at, ecad_electrical::checks::Severity::Warning),
    }
    let width = ui.available_width() - MARK_COLUMN;
    ui.horizontal(|ui| {
        ui.add_space(MARK_COLUMN);
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Label::new(w::rich(ui, words, ui_type::BODY, w::text())).wrap());
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_coil_says_what_the_click_adds_and_leaves() {
        let p = Placing {
            tag: Some("-K02".into()),
            joins: false,
            symbol: Some(symbols::catalogue::starter(symbols::StarterKey::Coil)),
            own: None,
            at: None,
            description: String::new(),
            labels: Vec::new(),
            next: None,
            offer: None,
            refused: None,
            turned: (0, false),
            options: Vec::new(),
            choices: Vec::new(),
        };
        let (title, sub) = p.head();
        assert_eq!(title, "-K02");
        assert!(sub.ends_with(NOT_PLACED), "{sub}");
        let c = p.changes();
        assert_eq!(c.first().map(|x| x.0), Some("ok"));
        assert!(c[0].1.contains("Adds device -K02"), "{c:?}");
        assert!(c.iter().any(|(m, w)| *m == "free" && w.contains("A1 and A2")), "{c:?}");
        assert!(c.iter().any(|(m, _)| *m == "warning"), "a new device has no part number yet");
    }

    #[test]
    fn a_symbol_joining_a_device_adds_no_device() {
        let prompt = "Specify insertion point (joins -K01 as 43/44, rotation 0)";
        let symbol = Some(symbols::catalogue::starter(symbols::StarterKey::No));
        let p = Placing {
            tag: Some("-K01".into()),
            joins: true,
            symbol,
            own: None,
            at: None,
            description: String::new(),
            labels: labels_in(prompt),
            next: None,
            offer: None,
            refused: None,
            turned: (0, false),
            options: Vec::new(),
            choices: Vec::new(),
        };
        let c = p.changes();
        assert!(c.iter().any(|(_, w)| w.contains("43 and 44")), "its own numbers: {c:?}");
        assert!(c[0].1.contains("to -K01"), "{c:?}");
        assert!(c.iter().all(|(m, _)| *m != "warning"), "{c:?}");
        assert!(p.head().1.contains("joins -K01"));
    }

    /// A continuation makes no device and takes no tag.
    #[test]
    fn a_tagless_symbol_announces_no_device() {
        let p = Placing {
            tag: None,
            joins: false,
            symbol: symbols::catalogue::by_key("continuation"),
            own: None,
            at: None,
            description: String::new(),
            labels: Vec::new(),
            next: None,
            offer: None,
            refused: None,
            turned: (0, false),
            options: Vec::new(),
            choices: Vec::new(),
        };
        assert!(!p.makes_device());
        let c = p.changes();
        assert!(c.iter().all(|(m, w)| *m != "warning" && !w.contains("device")), "{c:?}");
        assert_eq!(p.head().1, NOT_PLACED);
    }
}
