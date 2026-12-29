//! The wire a potential takes, picked in Wiring ▸ Potentials: what each part of it offers, in the table's cells and in the
//! panel beside it, and what the panel shows of the potential picked: its wire type, colour, smallest size, look and, on a
//! safety potential, its test pulse. A blank part of the look says where the one that holds comes from.
//!
//! Every pick is one `wiresettings` line ([`super::potentials::Potentials`]), so what it does to the wires is asked first.
//!
//! **Update map:** none. [`Offers`] is read with the table's rows after each commit; the pulses of the project only while a
//! safety potential is picked.

use std::rc::Rc;

use ecad_electrical::styles::wire::{CATALOGUE, LineShown, LookFrom, size_lines};
use ecad_electrical::wires::commands::nets::{PotentialRowParam, PotentialSetting, PulseParam};
use ecad_electrical::wires::pulses;
use ecad_model::connectivity::wiring::{LabelForm, PotentialKind};
use ecad_model::geometry::colour::{ColourWords, ConductorColour};
use ecad_model::geometry::units::{Mm, number_text};
use ecad_model::objects::styles::wire::{LineColour, LineType, RouteLabelForm, RouteLabels};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Document, PotentialId, StyleRef, Word};
use ecad_text_macros::tr;
use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
use ecad_widgets::table::ColumnId;
use eframe::egui;

use super::potentials::{COLOUR, LINE, SMALLEST_SIZE, WIRE_TYPE, line_words, size_text};
use crate::error::AppError;
use crate::inspector::widgets as w;
use crate::reports::report::DASH;
use crate::workspace::detail::{DETAIL_FIELD, FieldStore, prop_row, read, swatch};

/// The parts of the look that only the panel shows, and the test pulse. They are set as a cell of the table is.
pub const THICKNESS: ColumnId = ColumnId(18);
pub const LINE_COLOUR: ColumnId = ColumnId(19);
pub const LABELS: ColumnId = ColumnId(20);
pub const LABEL_FORM: ColumnId = ColumnId(21);
pub const TEST_PULSE: ColumnId = ColumnId(22);

/// The stable id of a part's box in the panel; its list's rows have it with a dot and their value.
pub fn author(col: ColumnId) -> String {
    let key = match col {
        WIRE_TYPE => "wire_type",
        COLOUR => "colour",
        SMALLEST_SIZE => "smallest_size",
        LINE => "line_type",
        THICKNESS => "line_weight",
        LINE_COLOUR => "line_colour",
        LABELS => "label_rule",
        LABEL_FORM => "label_form",
        _ => "test_pulse",
    };
    format!("{DETAIL_FIELD}.potential.{key}")
}

/// The thicknesses offered, in millimetres; any other is typed.
const THICKNESSES: [f64; 9] = [0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1.0, 1.4, 2.0];

/// Between a pulse's name and its device in a pick's value.
const OF: char = ',';

/// A wire type to pick, with the sizes it is made in and the colours of each.
#[derive(Debug, Clone, PartialEq)]
struct TypeOffer {
    id: String,
    name: String,
    sizes: Vec<(WireSize, Vec<Colours>)>,
}

/// What the project has to pick from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offers {
    types: Vec<TypeOffer>,
    /// How the project writes colours.
    words: ColourWords,
}

fn item(text: impl Into<String>, value: impl Into<String>) -> PickItem {
    PickItem { text: text.into(), value: value.into(), ..PickItem::default() }
}

/// A list that also takes a value of the person's own, `ask` saying what is typed.
fn own(ask: &str) -> Option<Own> {
    Some(Own { label: tr!("plc.offers.custom").into(), ask: ask.into() })
}

impl Offers {
    /// The project's wire types with their sizes: one pass over the types.
    pub(crate) fn read(doc: &Document) -> Offers {
        let of_type = |id: StyleRef, name: String| {
            let sizes = size_lines(doc, &id).into_iter().map(|l| (l.size, l.colours.into_iter().map(|c| c.colours).collect())).collect();
            TypeOffer { id: id.text(), name, sizes }
        };
        let types = ecad_model::registry::styles::rows(doc, &CATALOGUE).into_iter().map(|r| of_type(r.id, r.name)).collect();
        Offers { types, words: doc.settings().wiring.colour_style() }
    }

    fn with_id(&self, id: Option<&str>) -> Option<&TypeOffer> {
        self.types.iter().find(|t| Some(t.id.as_str()) == id)
    }

    /// The name of `r`'s wire type; its ID when the project has it no more, empty for none.
    pub(crate) fn type_name(&self, r: &PotentialSetting) -> String {
        self.with_id(r.wire_type.as_deref()).map(|t| crate::text::label(&t.name).to_string()).or_else(|| r.wire_type.clone()).unwrap_or_default()
    }

    /// `r`'s colour as the project writes it; empty for none.
    pub(crate) fn colour(&self, r: &PotentialSetting) -> String {
        r.colour.as_ref().map(|c| c.shown(self.words)).unwrap_or_default()
    }

    /// What part `col` of `r`'s wire can be; the blank one is first.
    pub(crate) fn picks(&self, r: &PotentialSetting, col: ColumnId) -> PickList {
        let none = item(tr!("cables.editor.none"), "");
        let as_type = item(tr!("settings.potential_wire.as_the_wire_type"), "");
        match col {
            WIRE_TYPE => self.wire_types(none),
            COLOUR => self.colours(r.wire_type.as_deref(), r.smallest_size, none),
            SMALLEST_SIZE => self.sizes(r.wire_type.as_deref(), size_text(r), none),
            LINE => {
                let all = [LineType::Continuous, LineType::Dashed, LineType::Dashdot].map(|l| item(line_words(l.word()), l.word()));
                PickList { items: std::iter::once(as_type).chain(all).collect(), find: find(), ..PickList::default() }
            }
            THICKNESS => {
                let all = THICKNESSES.map(|mm| item(thickness(mm), thickness(mm)));
                let now = r.look.line_weight.map(|v| thickness(v.0)).unwrap_or_default();
                typed(std::iter::once(as_type).chain(all).collect(), tr!("settings.potential_wire.type_a_thickness"), now)
            }
            LINE_COLOUR => {
                let one = singles().map(|c| self.colour_item(&c, tr!("settings.potential_wire.one_colour")));
                let usual = [LineColour::Ink, LineColour::Wire].map(|c| item(self.drawn_in(c), c.word()));
                PickList { items: std::iter::once(as_type).chain(usual).chain(one).collect(), find: find(), ..PickList::default() }
            }
            LABELS => {
                let all = [RouteLabels::Net, RouteLabels::Each, RouteLabels::None, RouteLabels::Project].map(|l| item(label_words(l), l.word()));
                PickList { items: std::iter::once(as_type).chain(all).collect(), find: find(), ..PickList::default() }
            }
            LABEL_FORM => {
                let all = [RouteLabelForm::Above, RouteLabelForm::Inline, RouteLabelForm::Project].map(|l| item(form_words(l), l.word()));
                PickList { items: std::iter::once(as_type).chain(all).collect(), find: find(), ..PickList::default() }
            }
            _ => PickList::default(),
        }
    }

    /// The project's wire types, after `first`.
    fn wire_types(&self, first: PickItem) -> PickList {
        let types = self.types.iter().map(|t| item(crate::text::label(&t.name), &t.id));
        PickList {
            items: std::iter::once(first).chain(types).collect(),
            find: tr!("settings.potential_wire.find_a_wire_type").into(),
            ..PickList::default()
        }
    }

    /// The sizes wire type `of` is made in, after `first`, and any typed; `now` is the one held.
    fn sizes(&self, of: Option<&str>, now: String, first: PickItem) -> PickList {
        let sizes = self.with_id(of).into_iter().flat_map(|t| t.sizes.iter()).map(|(s, _)| item(s.shown(), s.shown()));
        typed(std::iter::once(first).chain(sizes).collect(), tr!("settings.potential_wire.type_a_size"), now)
    }

    /// What a wire of type `of` and size `size` can be in part `col` ([`WIRE_TYPE`], [`COLOUR`] or [`SMALLEST_SIZE`]), its
    /// potential's first; `now` is its own size.
    pub(crate) fn of_wire(&self, col: ColumnId, of: Option<&str>, size: Option<WireSize>, now: String) -> PickList {
        let given = item(tr!("wires.taken.give_back"), "");
        match col {
            WIRE_TYPE => self.wire_types(given),
            COLOUR => self.colours(of, size, given),
            _ => self.sizes(of, now, given),
        }
    }

    fn colour_item(&self, c: &Colours, group: &str) -> PickItem {
        PickItem { group: group.into(), swatch: swatch(&c.to_string()), ..item(c.shown(self.words), c.to_string()) }
    }

    /// The colours wire type `of` has in `size`, after `first`, then every other one, then any mix typed.
    fn colours(&self, of: Option<&str>, size: Option<WireSize>, first: PickItem) -> PickList {
        let line = self.with_id(of).zip(size).and_then(|(t, size)| Some((t, size, &t.sizes.iter().find(|(s, _)| *s == size)?.1)));
        let made: &[Colours] = line.map_or(&[], |(_, _, colours)| colours);
        let group = line.map(|(t, size, _)| tr!("settings.potential_wire.made_in", wire_type = t.name.clone(), size = size.shown()));
        let others = if made.is_empty() { "" } else { tr!("settings.potential_wire.other_colours") };
        let rest = Colours::parse("GN/YE").into_iter().chain(singles()).filter(|c| !made.contains(c));
        let items = made.iter().map(|c| self.colour_item(c, group.as_deref().unwrap_or_default()));
        PickList {
            items: std::iter::once(first).chain(items).chain(rest.map(|c| self.colour_item(&c, others))).collect(),
            own: own(tr!("settings.potential_wire.type_a_colour")),
            find: tr!("settings.potential_wire.find_a_colour").into(),
            typed: None,
        }
    }

    /// Where a part of the look of `r`'s wires comes from, in words.
    fn from(&self, r: &PotentialSetting, from: LookFrom) -> String {
        match from {
            LookFrom::Potential => tr!("cables.editor.set_here").into(),
            LookFrom::WireType => tr!("settings.potential_wire.from_type", wire_type = self.type_name(r)),
            LookFrom::Project => tr!("settings.potential_wire.from_the_project").into(),
            LookFrom::Builtin => crate::settings::standards_list::source_word(ecad_model::registry::Source::Builtin).into(),
        }
    }

    /// `Dashed`, and `Dashed (from Control wire)` where `r` leaves it blank: its line pattern, as `line` has it.
    pub(crate) fn pattern(&self, r: &PotentialSetting, line: &LineShown) -> String {
        let words = line_words(line.line_type.0);
        if r.look.line_type.is_some() { words.into() } else { format!("{words} ({})", self.from(r, line.line_type.1)) }
    }

    /// What a line is drawn in, in words.
    fn drawn_in(&self, c: LineColour) -> String {
        match c {
            LineColour::Ink => tr!("settings.potential_wire.black").into(),
            LineColour::Wire => tr!("settings.potential_wire.the_wires_colour").into(),
            LineColour::Colour(c) => c.shown(self.words).to_string(),
        }
    }
}

/// Each base colour alone.
fn singles() -> impl Iterator<Item = Colours> {
    ConductorColour::ALL.iter().filter_map(|c| Colours::new(vec![*c]))
}

/// A list whose field takes a value: `now` is the one held.
fn typed(items: Vec<PickItem>, ask: &str, now: String) -> PickList {
    PickList { items, own: own(ask), find: ask.into(), typed: Some(now) }
}

fn find() -> String {
    tr!("settings.potential_wire.find").into()
}

/// `0.35 mm`: a line's thickness is in millimetres on every sheet.
fn thickness(mm: f64) -> String {
    format!("{} mm", number_text(mm, ""))
}

fn label_words(l: RouteLabels) -> &'static str {
    match l {
        RouteLabels::Net => tr!("settings.sheets.one_per_net"),
        RouteLabels::Each => tr!("settings.sheets.every_wire"),
        RouteLabels::None => tr!("cables.editor.none"),
        RouteLabels::Project => tr!("settings.potential_wire.as_the_project"),
    }
}

fn form_words(l: RouteLabelForm) -> &'static str {
    match l {
        RouteLabelForm::Above => tr!("inspector.texts.above"),
        RouteLabelForm::Inline => tr!("panels.labels.inline"),
        RouteLabelForm::Project => tr!("settings.potential_wire.as_the_project"),
    }
}

/// `T1 of -K3`; its name alone when nobody said which device sends it.
fn pulse_words(p: &PulseParam) -> String {
    match &p.from {
        Some(d) => tr!("settings.potential_wire.pulse_of", name = p.name.clone(), device = d.clone()),
        None => p.name.clone(),
    }
}

fn pulse_value(p: &PulseParam) -> String {
    p.from.as_ref().map_or_else(|| p.name.clone(), |d| format!("{}{OF} {d}", p.name))
}

/// Set part `col` of `row`'s wire to `value`, blank for none of its own.
///
/// # Errors
/// A value the part does not take, in words. What the command reads itself (a colour, a size) it refuses itself.
pub(crate) fn set(row: &mut PotentialRowParam, col: ColumnId, value: &str) -> Result<(), AppError> {
    let v = Some(value.trim()).filter(|v| !v.is_empty());
    fn word<T: Word>(v: Option<&str>) -> Option<T> {
        v.and_then(T::parse)
    }
    match col {
        WIRE_TYPE => row.wire_type = v.map(str::to_string),
        COLOUR => row.colour = v.map(str::to_string),
        LINE => row.look.line_type = word(v),
        THICKNESS => {
            let number = |t: &str| t.trim_end_matches("mm").trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite());
            let wrong = |t: &str| AppError::refused(tr!("settings.potential_wire.not_a_thickness", text = t.to_string()));
            row.look.line_weight = v.map(|t| number(t).map(Mm).ok_or_else(|| wrong(t))).transpose()?;
        }
        LINE_COLOUR => row.look.line_colour = v.and_then(LineColour::parse),
        LABELS => row.look.label_rule = word(v),
        LABEL_FORM => row.look.label_form = word(v),
        TEST_PULSE => {
            row.test_pulse = v.map(|t| {
                let (name, from) = t.split_once(OF).map_or((t, None), |(name, from)| (name, Some(from.trim())));
                PulseParam { name: name.trim().into(), from: from.filter(|f| !f.is_empty()).map(str::to_string) }
            });
        }
        _ => {}
    }
    Ok(())
}

/// The test pulses a safety potential is shown with.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Pulses {
    /// Those said in the project, to pick one of.
    known: Vec<PulseParam>,
    /// Those the outputs drawn on it give: its own is not read then.
    drawn: Vec<PulseParam>,
}

impl Pulses {
    /// The pulses of the project and of potential `id`: one pass over the points and channels.
    pub(crate) fn read(doc: &Document, id: PotentialId) -> Pulses {
        let of = |all: std::collections::BTreeSet<ecad_model::objects::test_pulse::TestPulse>| {
            let from = |d| doc.devices().contains_key(&d).then(|| ecad_electrical::devices::tags::tag_words(doc, d));
            all.into_iter().map(|p| PulseParam { name: p.name.to_string(), from: p.from.and_then(from) }).collect::<Vec<_>>()
        };
        Pulses { known: of(pulses::known(doc)), drawn: of(pulses::drawn_on(doc, id)) }
    }
}

/// The wire of the potential picked, as the panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    /// Its row in the table.
    pub(crate) row: usize,
    pub(crate) is: PotentialSetting,
    pub(crate) offers: Rc<Offers>,
    /// How its lines are drawn, each part with where it comes from.
    pub(crate) line: LineShown,
    pub(crate) pulses: Pulses,
}

impl Panel {
    /// Its rows. Returns the part that was picked, and what as.
    pub(crate) fn show(&self, ui: &mut egui::Ui, store: &FieldStore, title: &str, writable: bool) -> Option<(ColumnId, String)> {
        let mut out = None;
        let mut part = |ui: &mut egui::Ui, col, label: &str, now: String, shown: String, hint: String| {
            let list = if col == TEST_PULSE { self.pulse_list() } else { self.offers.picks(&self.is, col) };
            let shown = if shown.is_empty() { DASH.to_string() } else { shown };
            let bar = match col {
                COLOUR => swatch(&now),
                LINE_COLOUR => swatch(self.line.line_colour.0.word()),
                _ => None,
            };
            let picked = w::row(ui, label, |ui| {
                let pick = PickSelect::new(&list, &now, &shown, label).hint(&hint).swatch(bar);
                ui.add_enabled_ui(writable, |ui| pick.author_id(&author(col)).show(ui)).inner.picked
            });
            if let Some(Picked::Item(v) | Picked::Own(v)) = picked
                && v != now
            {
                out = Some((col, v));
            }
        };
        let is = &self.is;
        let none = String::new;
        part(ui, WIRE_TYPE, tr!("settings.potentials.wire_type"), is.wire_type.clone().unwrap_or_default(), self.offers.type_name(is), none());
        let colour = is.colour.as_ref().map(ToString::to_string).unwrap_or_default();
        part(ui, COLOUR, tr!("cables.list.colour"), colour, self.offers.colour(is), none());
        part(ui, SMALLEST_SIZE, tr!("settings.potentials.smallest_size"), size_text(is), size_text(is), none());
        let (l, look) = (&self.line, &is.look);
        let word = |w: Option<&'static str>| w.unwrap_or_default().to_string();
        let now = word(look.line_type.map(Word::word));
        part(ui, LINE, tr!("settings.potentials.line_drawn"), now, line_words(l.line_type.0).into(), self.offers.from(is, l.line_type.1));
        let now = look.line_weight.map(|v| thickness(v.0)).unwrap_or_default();
        part(ui, THICKNESS, tr!("settings.potential_wire.thickness"), now, thickness(l.line_weight.0), self.offers.from(is, l.line_weight.1));
        let now = word(look.line_colour.map(|c| c.word()));
        part(ui, LINE_COLOUR, tr!("frames.line_colour"), now, self.offers.drawn_in(l.line_colour.0), self.offers.from(is, l.line_colour.1));
        let rule = RouteLabels::parse(&l.label_rule.0).map(label_words).unwrap_or_default();
        part(ui, LABELS, tr!("settings.sheets.labels"), word(look.label_rule.map(Word::word)), rule.into(), self.offers.from(is, l.label_rule.1));
        let form = form_words(if l.label_form.0 == LabelForm::Inline { RouteLabelForm::Inline } else { RouteLabelForm::Above });
        part(
            ui,
            LABEL_FORM,
            tr!("settings.potential_wire.label_place"),
            word(look.label_form.map(Word::word)),
            form.into(),
            self.offers.from(is, l.label_form.1),
        );
        if is.kind == Some(PotentialKind::Safety) {
            let label = tr!("settings.potential_wire.test_pulse");
            let drawn = !self.pulses.drawn.is_empty();
            if drawn {
                let all = self.pulses.drawn.iter().map(pulse_words).collect::<Vec<_>>().join(", ");
                prop_row(ui, &read(label, all).hint_text(tr!("wires.detail.from_the_drawing")));
            }
            // One of its own beside one drawn is not read: it stays in sight, to be taken off.
            if !drawn || is.test_pulse.is_some() {
                let hint = if drawn { tr!("settings.potential_wire.not_read").to_string() } else { none() };
                let (now, shown) = is.test_pulse.as_ref().map(|p| (pulse_value(p), pulse_words(p))).unwrap_or_default();
                part(ui, TEST_PULSE, label, now, shown, hint);
            }
        }
        if let Some(e) = store.refused_in(title) {
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        out
    }

    fn pulse_list(&self) -> PickList {
        let known = self.pulses.known.iter().map(|p| item(pulse_words(p), pulse_value(p)));
        PickList {
            items: std::iter::once(item(tr!("cables.editor.none"), "")).chain(known).collect(),
            own: own(tr!("settings.potential_wire.type_a_pulse")),
            find: tr!("settings.potential_wire.find_a_pulse").into(),
            typed: None,
        }
    }
}
