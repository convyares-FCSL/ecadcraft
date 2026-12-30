//! What new wires are given, as lines of the tool card: the potential each takes, and their type, colour and size. Multi-wire
//! and Wire have the same lines.
//!
//! A potential brings its wire: the colour and size it gives stand beside it. What is set here instead is by hand on the wires
//! drawn, and says so; what nothing sets stays blank.

use ecad_electrical::wires::by_hand::{self, ByHand};
use ecad_electrical::wires::commands::potentials;
use ecad_electrical::wires::multi::Conductor;
use ecad_electrical::wires::multi::takes::{Pick, Takes};
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::{Document, PotentialId, StyleRef, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Decor, Select, TextEntry, read_text, row};
use ecad_widgets::pick::{PickItem, PickList};
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use crate::shell::app::App;

/// The stable ids of the lines; a potential's ends in its wire's word where there are several.
pub const POTENTIAL: &str = "ecad.wire.card.potential";
pub const NEW: &str = "ecad.wire.card.new";
pub const BRINGS: &str = "ecad.wire.card.brings";
pub const TYPE: &str = "ecad.wire.card.type";
pub const COLOUR: &str = "ecad.wire.card.colour";
pub const SIZE: &str = "ecad.wire.card.size";
/// What cannot be so, under the box it is typed in.
pub const WRONG: &str = "ecad.wire.card.wrong";
/// The columns of the wire's word and of what its potential brings.
const WORD_W: f32 = 24.0;
const BRINGS_W: f32 = 116.0;
/// The column of the word Size, between the colour's box and its own.
const SIZE_W: f32 = 56.0;

/// One wire, as its line shows it.
#[derive(Debug, Clone)]
pub(crate) struct Wire {
    /// What it is (`L1`); empty for a wire drawn alone.
    pub word: &'static str,
    /// The name a new potential for it starts with, where practice gives one.
    pub usual_name: &'static str,
    /// The kind of potential it takes, where that is known.
    pub kind: Option<PotentialKind>,
    pub takes: Takes,
    /// The colour of the wire drawn, and its size.
    colour: Option<String>,
    size: Option<String>,
    /// The wire type its potential gives.
    wire_type: Option<StyleRef>,
}

impl Wire {
    /// One of a set: conductor `c`.
    pub(crate) fn of_set(doc: &Document, c: Conductor, takes: Takes, by_hand: &ByHand) -> Wire {
        Wire { usual_name: c.usual_name(), ..Wire::of(doc, c.word(), Some(c.kind()), takes, by_hand) }
    }

    pub(crate) fn of(doc: &Document, word: &'static str, kind: Option<PotentialKind>, takes: Takes, by_hand: &ByHand) -> Wire {
        let row = if let Takes::Is(id) = &takes { doc.settings().wiring.by_id(*id) } else { None };
        let words = doc.settings().wiring.colour_style();
        Wire {
            word,
            usual_name: "",
            kind,
            colour: by_hand.colours_on(doc, row.map(|r| r.name.as_str())).map(|c| c.shown(words)),
            size: by_hand.size.or(row.and_then(|r| r.smallest_size)).map(|s| s.shown()),
            wire_type: row.and_then(|r| r.wire_type.clone()),
            takes,
        }
    }
}

/// What the lines are read from the project once for.
#[derive(Debug, Clone)]
pub(crate) struct Table {
    /// The potentials in their stored order, each with its kind.
    potentials: Vec<(PotentialId, String, Option<PotentialKind>)>,
    types: Vec<(StyleRef, String)>,
}

impl Table {
    pub(crate) fn of(doc: &Document) -> Table {
        let types = ecad_model::registry::styles::rows(doc, &ecad_electrical::styles::wire::CATALOGUE);
        Table {
            potentials: doc.settings().wiring.potentials.iter().map(|p| (p.id, p.name.to_string(), p.kind)).collect(),
            types: types.into_iter().map(|r| (r.id, r.name)).collect(),
        }
    }

    fn type_name(&self, id: &StyleRef) -> Option<&str> {
        self.types.iter().find(|(t, _)| t == id).map(|(_, n)| n.as_str())
    }
}

/// The text of the boxes while they are typed in: a colour or a size that does not read stays as typed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Typed {
    /// The tool they are typed for.
    tool: String,
    colour: String,
    size: String,
}

impl App {
    /// The line of `wire`: the potential it takes, what that brings, and under it the name of a new one. `none` is the first
    /// choice, for a wire given no potential here. Returns what was picked.
    pub(crate) fn potential_line(
        &mut self, ui: &mut egui::Ui, label: &str, none: &str, table: &Table, wire: &Wire, pick: Option<&Pick>, wrong: Option<&str>,
    ) -> Option<Pick> {
        let id = |of: &str| if wire.word.is_empty() { of.to_string() } else { format!("{of}.{}", wire.word) };
        // Those of its kind first, each group in the stored order.
        let fits = |k: Option<PotentialKind>| wire.kind.is_some() && k == wire.kind;
        let mut offers: Vec<_> = table.potentials.iter().collect();
        offers.sort_by_key(|(_, _, k)| !fits(*k));
        let mut words = vec![none];
        words.extend(offers.iter().map(|(_, n, _)| n.as_str()));
        words.push(tr!("shell.wire_card.add_a_new_one"));
        let new = words.len() - 1;
        let adding = matches!(pick, Some(Pick::New(_)));
        let was = match &wire.takes {
            _ if adding => new,
            Takes::Is(p) => offers.iter().position(|(id, ..)| id == p).map_or(usize::MAX, |i| i + 1),
            Takes::New(_) => new,
            Takes::Without => 0,
            Takes::Several | Takes::Missing => usize::MAX,
        };
        let several;
        let blank = match wire.takes {
            Takes::Several => {
                several = tr!("shell.wire_card.pick_one_n_fit", n = offers.iter().filter(|(_, _, k)| fits(*k)).count());
                several.as_str()
            }
            _ => tr!("shell.wire_card.none_in_the_project"),
        };
        let name = if wire.word.is_empty() { label.to_string() } else { format!("{} {}", tr!("wires.detail.potential"), wire.word) };
        let mut at = was;
        row(ui, label, |ui| {
            if !wire.word.is_empty() {
                in_width(ui, WORD_W, |ui| prim::body(ui, wire.word, false));
            }
            let width = ui.available_width() - BRINGS_W - ui.spacing().item_spacing.x;
            Select::new(&mut at, &words, &name).author_id(&id(POTENTIAL)).placeholder(blank).width(width).show(ui);
            let brings: Vec<&str> = [&wire.colour, &wire.size].into_iter().flatten().map(String::as_str).collect();
            if !brings.is_empty() {
                let decor = Decor { swatch: wire.colour.as_deref().and_then(crate::wires::colour::swatch), ..Decor::default() };
                let words = brings.join(" ");
                prim::author_id(&read_text(ui, &words, decor, &words), &id(BRINGS));
            }
        });
        let mut to = None;
        let field = egui::Id::unique(id(NEW));
        if at != was {
            to = Some(match at.checked_sub(1).map(|i| offers.get(i)) {
                None => Pick::Without,
                Some(Some((id, ..))) => Pick::Of(*id),
                Some(None) => {
                    // The name practice gives it, where the project has none of that name yet.
                    let usual = wire.usual_name;
                    let taken = table.potentials.iter().any(|(_, n, _)| n.eq_ignore_ascii_case(usual));
                    ui.memory_mut(|m| m.request_focus(field));
                    Pick::New(if taken { String::new() } else { usual.to_string() })
                }
            });
        }
        if let (Some(Pick::New(name)), None) = (pick, &to) {
            let mut text = name.clone();
            row(ui, "", |ui| {
                let label = tr!("shell.wire_card.name_of_the_new_one");
                let r = TextEntry::new(&mut text, label).id(field).author_id(&id(NEW)).placeholder(label).width(ui.available_width()).show(ui);
                self.gives_the_keyboard_back(ui, &r);
                if let (Takes::Is(there), false) = (&wire.takes, r.has_focus()) {
                    // It is one of the project's by now: typed so, or added with the last wires.
                    to = Some(Pick::Of(*there));
                }
            });
            if text != *name {
                to = Some(Pick::New(text));
            }
            beside(ui, wrong);
        }
        to
    }

    /// The lines of the type, colour and size of `wires`. Whether `by_hand` changed.
    pub(crate) fn by_hand_lines(&mut self, ui: &mut egui::Ui, table: &Table, wires: &[Wire], by_hand: &mut ByHand) -> bool {
        let was = by_hand.clone();
        let from = tr!("shell.wire_card.from_the_potential");
        let hint = |own: bool| if own { tr!("wires.taken.by_hand") } else { "" };
        // The one type they all take from their potentials, by its name.
        let first = wires.first().and_then(|w| w.wire_type.as_ref()).filter(|t| wires.iter().all(|w| w.wire_type.as_ref() == Some(*t)));
        let brought = first.and_then(|t| table.type_name(t)).map(|t| tr!("shell.wire_card.type_from_the_potential", name = t.to_string()));
        let mut words = vec![brought.as_deref().unwrap_or(from)];
        words.extend(table.types.iter().map(|(_, n)| n.as_str()));
        let mut at = by_hand.wire_type.as_ref().and_then(|t| table.types.iter().position(|(x, _)| x == t)).map_or(0, |i| i + 1);
        let label = tr!("settings.potentials.wire_type");
        let own = hint(at > 0);
        row(ui, label, |ui| {
            Select::new(&mut at, &words, label).author_id(TYPE).hint(own).width(ui.available_width()).show(ui);
        });
        by_hand.wire_type = at.checked_sub(1).and_then(|i| table.types.get(i)).map(|(t, _)| t.clone());

        let mut typed = std::mem::take(&mut self.shell.tools.wire_typed);
        let tool = self.cad.session.running.as_ref().map(|r| r.id.to_string()).unwrap_or_default();
        if typed.tool != tool {
            typed = Typed { tool, ..Typed::default() };
        }
        follow(&mut typed.colour, by_hand.colours.as_ref(), by_hand::colours);
        follow(&mut typed.size, by_hand.size.as_ref(), by_hand::size);
        let mut wrong = [None, None];
        let (colour, size_word) = (tr!("cables.list.colour"), tr!("cables.list.size"));
        row(ui, colour, |ui| {
            // The two boxes share what the word between them leaves.
            let width = ((ui.available_width() - SIZE_W) / 2.0 - ui.spacing().item_spacing.x).max(SIZE_W);
            let own = by_hand.colours.is_some();
            let offers = crate::wires::colour::list(Some(PickItem { text: from.into(), ..PickItem::default() }), None, typed.colour.clone());
            self.typed_box(ui, colour, COLOUR, &mut typed.colour, own, width, Some(&offers));
            wrong[0] = given(&typed.colour, by_hand::colours, &mut by_hand.colours);
            ui.allocate_ui_with_layout(vec2(SIZE_W, size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_width(SIZE_W);
                prim::body(ui, size_word, true);
            });
            let own = by_hand.size.is_some();
            self.typed_box(ui, size_word, SIZE, &mut typed.size, own, width, None);
            wrong[1] = given(&typed.size, by_hand::size, &mut by_hand.size);
        });
        for why in wrong.iter().flatten() {
            beside(ui, Some(why));
        }
        self.shell.tools.wire_typed = typed;
        *by_hand != was
    }

    /// A box for a value by hand; blank, it says where the value comes from. `own`: its text reads. `offers`: the colours
    /// its chevron opens.
    #[allow(clippy::too_many_arguments)]
    fn typed_box(&mut self, ui: &mut egui::Ui, label: &str, id: &str, text: &mut String, own: bool, width: f32, offers: Option<&PickList>) {
        let blank = text.trim().is_empty();
        let hint = if own && !blank { tr!("wires.taken.by_hand") } else { "" };
        let now = text.clone();
        let entry = TextEntry::new(text, label).author_id(id).placeholder(tr!("shell.wire_card.potentials")).hint(hint);
        let entry = entry.invalid((!blank && !own).then_some("")).width(width);
        let entry = entry.swatch(crate::wires::colour::swatch(&now).filter(|_| offers.is_some()));
        let (r, picked) = in_width(ui, width, |ui| match offers {
            Some(offers) => crate::wires::colour::entry(ui, entry, offers, &now, id),
            None => (entry.show(ui), None),
        });
        self.gives_the_keyboard_back(ui, &r);
        if let Some(picked) = picked {
            *text = picked;
        }
    }
}

/// Makes `text` say `value`, unless it is one that does not read: that stays as typed.
fn follow<T: PartialEq + ToString>(text: &mut String, value: Option<&T>, read: impl Fn(&str) -> Result<T, ecad_electrical::CmdError>) {
    match (value, read(text).ok()) {
        (Some(v), was) if was.as_ref() != Some(v) => *text = v.to_string(),
        (None, Some(_)) => text.clear(),
        _ => {}
    }
}

/// Puts what `text` reads as in `to`, nothing for a blank one. Why it does not read, if it does not.
fn given<T>(text: &str, read: impl Fn(&str) -> Result<T, ecad_electrical::CmdError>, to: &mut Option<T>) -> Option<String> {
    let (value, why) = match text.trim() {
        "" => (None, None),
        t => match read(t) {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e.to_string())),
        },
    };
    *to = value;
    why
}

/// Why a potential cannot be added by the name typed; nothing for a name one has already, which is taken.
pub(crate) fn name_wrong(doc: &Document, pick: Option<&Pick>) -> Option<String> {
    let Some(Pick::New(name)) = pick else { return None };
    if name.trim().is_empty() || doc.settings().wiring.potential(name.trim()).is_some() {
        return None;
    }
    potentials::add(doc, &[(name, PotentialKind::Phase)]).err().map(|e| e.to_string())
}

/// `add` in a piece of the line `width` wide, whatever it takes of it.
pub(crate) fn in_width<T>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> T) -> T {
    let across = egui::Layout::left_to_right(egui::Align::Center);
    let piece = ui.allocate_ui_with_layout(vec2(width, size::CONTROL), across, |ui| {
        ui.set_min_width(width);
        add(ui)
    });
    piece.inner
}

/// What cannot be so, under the box it is typed in.
fn beside(ui: &mut egui::Ui, why: Option<&str>) {
    if let Some(why) = why {
        row(ui, "", |ui| prim::author_id(&prim::note(ui, crate::text::label(why), Tone::Error), WRONG));
        ui.add_space(space::XS);
    }
}
