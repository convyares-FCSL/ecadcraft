//! What a wire of the drawing takes from its potential and its wire type, its core's included. What a wire type is stands in
//! [`crate::styles::wire`].
//!
//! # Which one wins
//! - A wire's type, colour and size, each on its own: set by hand on the wire, else its net's potential's, else blank
//!   ([`WireFrom`]).
//! - On a net that joins a return to earth each wire takes those of its own side ([`ecad_model::connectivity::earthing`]).
//! - A net with no potential of its own, such as past a breaker, a fuse or a contact, takes those of the one potential that
//!   feeds it ([`crate::circuits::supply::feeding`]); of none where two do.
//! - A cable core takes no type, colour or size from a potential: its core is its colour.
//! - The look of the line, each part on its own: the potential's, else the wire type's, else the project's.

use crate::styles::wire::{CATALOGUE, LineShown, size_line};
use ecad_model::connectivity::earthing::Sides;
use ecad_model::objects::styles::wire::{LineColour, LineLook};
use ecad_model::objects::styles::wire_sizes::SizeLine;
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Document, NetKey, PageId, PotentialId, StyleRef, WireId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

/// Where a wire's type, colour or size comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFrom {
    /// Set by hand on the wire.
    Hand,
    /// Its net's potential's (`from 24V`).
    Potential(PotentialId),
    /// That of the one potential that feeds its net, which has none of its own (`from L1, which feeds it`).
    FedBy(PotentialId),
}

/// A conductor's resolved look.
#[derive(Debug, Clone, PartialEq)]
pub struct WireDraw {
    pub wire_type: Option<StyleRef>,
    /// Where its type comes from; `None` with no type.
    pub from: Option<WireFrom>,
    /// Its colours and its size, each with where it comes from.
    pub colour: Option<(Colours, WireFrom)>,
    pub cross_section: Option<(WireSize, WireFrom)>,
    /// What its route is drawn in: the insulation colour, ink, or one colour.
    pub line_colour: LineColour,
    /// `continuous`, `dashed`, `dashdot`.
    pub line_type: &'static str,
    /// Millimetres.
    pub line_weight: f64,
    /// `net`, `each` or `none` (the project's rule resolved).
    pub label_rule: String,
    /// How its label is drawn: its potential's form, else its type's, else the project's.
    pub label_form: ecad_model::connectivity::wiring::LabelForm,
}

impl WireDraw {
    /// The colours a route is drawn in: the insulation colours for `wire`, none for `ink`, else the
    /// line colour.
    pub fn route_code(&self) -> Option<Colours> {
        match self.line_colour {
            LineColour::Wire => self.colour.as_ref().map(|c| c.0.clone()),
            LineColour::Ink => None,
            LineColour::Colour(c) => Colours::new(vec![c]),
        }
    }

    /// Its colours in their stored words (`GN/YE`).
    pub fn colour_text(&self) -> Option<String> {
        self.colour.as_ref().map(|(c, _)| c.to_string())
    }

    /// Its size as stored (`2.5`, `18 AWG`).
    pub fn size_text(&self) -> Option<String> {
        self.cross_section.map(|(s, _)| s.to_string())
    }

    /// The part number of its size and colour in its wire type; `None` when the type gives none.
    pub(crate) fn part_no(&self, doc: &Document) -> Option<String> {
        self.of_colour(&self.line(doc)?)?.manufacturer_part_no.as_ref().map(ToString::to_string)
    }

    /// What `line`, the line of its size, says of its colour.
    pub(crate) fn of_colour<'a>(&self, line: &'a SizeLine) -> Option<&'a ecad_model::objects::styles::wire_sizes::SizeColour> {
        line.colour(&self.colour.as_ref()?.0)
    }

    /// The line of its size in its wire type; `None` when it has no type or no size, or the type has no such line.
    pub(crate) fn line(&self, doc: &Document) -> Option<SizeLine> {
        size_line(doc, self.wire_type.as_ref()?, self.cross_section?.0)
    }
}

/// What the wires of a project take from their potentials, for many of them (a page, a report): what feeds a net is worked out
/// once, when first asked for.
#[derive(Debug, Default)]
pub struct WireDraws {
    /// What the project's wire labels show.
    pub label_shows: crate::defaults::wires::LabelShows,
    /// The potential each net asked for takes its wire from.
    nets: Mutex<BTreeMap<NetKey, Option<WireFrom>>>,
}

/// Where the wires of net `n` take what is not set by hand: its own potential, else the one potential that feeds it, and the
/// nets read to tell that (none for a net with a potential of its own).
pub(crate) fn taken_from(doc: &Document, n: NetKey) -> (Option<WireFrom>, BTreeSet<NetKey>) {
    let Some(net) = doc.connectivity().net(n) else { return (None, BTreeSet::new()) };
    if let Some(id) = ecad_model::connectivity::wiring::net_potential(doc, net).id {
        return (Some(WireFrom::Potential(id)), BTreeSet::new());
    }
    let (potentials, mut passed) = crate::circuits::supply::feeding(&crate::circuits::paths::Paths::new(doc), n);
    passed.remove(&n);
    let mut all = potentials.into_iter();
    let one = all.next().filter(|_| all.next().is_none());
    (one.map(WireFrom::FedBy), passed)
}

impl WireFrom {
    /// The potential it names; none for a value set by hand.
    pub fn potential(self) -> Option<PotentialId> {
        match self {
            WireFrom::Hand => None,
            WireFrom::Potential(id) | WireFrom::FedBy(id) => Some(id),
        }
    }

    /// `value` as shown, with where it comes from when that is not the wire itself: `2.5 (from L1, which feeds it)`.
    pub(crate) fn said(self, doc: &Document, value: String) -> crate::checks::Sentence {
        use crate::checks::Sentence;
        let said = match self {
            WireFrom::Hand => return Sentence::subject(value),
            WireFrom::Potential(_) => Sentence::new("{value} (from {potential})"),
            WireFrom::FedBy(_) => Sentence::new("{value} (from {potential}, which feeds it)"),
        };
        said.with("value", value).with("potential", self.row(doc).map(|p| p.name.to_string()).unwrap_or_default())
    }

    /// The row of the potential it names; none for a value set by hand.
    fn row(self, doc: &Document) -> Option<&ecad_model::connectivity::wiring::PotentialDef> {
        doc.settings().wiring.by_id(self.potential()?)
    }
}

impl WireDraws {
    /// For the wires of `doc`, so a loop over many (a page, a report, the checks) builds this once and asks it per wire.
    pub fn new(doc: &Document) -> Self {
        WireDraws::of(doc, BTreeMap::new())
    }

    /// As [`WireDraws::new`], where `nets` is known to take from.
    pub(crate) fn of(doc: &Document, nets: BTreeMap<NetKey, Option<WireFrom>>) -> Self {
        WireDraws { label_shows: crate::defaults::wires::label_shows(doc), nets: Mutex::new(nets) }
    }

    /// Where wire `c` takes from what is not set by hand on it.
    pub fn given(&self, doc: &Document, c: WireId) -> Option<WireFrom> {
        let n = doc.connectivity().net_of_conductor(c)?;
        let side = Sides::on(doc, n).and_then(|sides| sides.of_wire(c));
        side.map(WireFrom::Potential).or_else(|| self.of_net(doc, n))
    }

    /// Where the wires of net `n` take what is not set by hand ([`taken_from`]).
    fn of_net(&self, doc: &Document, n: NetKey) -> Option<WireFrom> {
        let kept = || self.nets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&n) {
            return *known;
        }
        let found = taken_from(doc, n).0;
        kept().insert(n, found);
        found
    }

    /// The wire type of conductor `c` and where it came from.
    pub fn wire_type(&self, doc: &Document, c: WireId) -> (Option<StyleRef>, Option<WireFrom>) {
        let own = doc.wires().get(&c).and_then(|x| x.wire_type.clone());
        if let Some(id) = own.filter(|id| ecad_model::registry::styles::exists(doc, &CATALOGUE, id)) {
            return (Some(id), Some(WireFrom::Hand));
        }
        if !doc.cables_of(c).is_empty() {
            return (None, None);
        }
        self.type_from(doc, self.given(doc, c))
    }

    /// The wire type a wire of `net` with none of its own has, and where it came from.
    pub(crate) fn wire_type_on(&self, doc: &Document, net: Option<NetKey>) -> (Option<StyleRef>, Option<WireFrom>) {
        self.type_from(doc, net.and_then(|n| self.of_net(doc, n)))
    }

    /// The wire type that `from` gives, with it.
    fn type_from(&self, doc: &Document, from: Option<WireFrom>) -> (Option<StyleRef>, Option<WireFrom>) {
        let id = from.and_then(|f| f.row(doc)).and_then(|p| p.wire_type.clone());
        match id.filter(|id| ecad_model::registry::styles::exists(doc, &CATALOGUE, id)) {
            Some(id) => (Some(id), from),
            None => (None, None),
        }
    }

    /// The colour and the size of wire `c`, no core of a cable, as [`WireDraws::draw`] has them, and the potential it takes from.
    pub(crate) fn of_cut(&self, doc: &Document, c: WireId) -> (Option<Colours>, Option<WireSize>, Option<PotentialId>) {
        let given = self.given(doc, c);
        let (colour, size) = colour_and_size(doc, c, given.and_then(|g| g.row(doc)).zip(given));
        (colour.map(|c| c.0), size.map(|s| s.0), given.and_then(WireFrom::potential))
    }

    /// The look of conductor `c`.
    pub fn draw(&self, doc: &Document, c: WireId) -> WireDraw {
        let (wire_type, from) = self.wire_type(doc, c);
        let core = !doc.cables_of(c).is_empty();
        let given = self.given(doc, c);
        let row = given.and_then(|g| g.row(doc));
        // A core takes the look of its potential's lines, and nothing else of it.
        let (colour, cross_section) = colour_and_size(doc, c, row.zip(given).filter(|_| !core));
        let none = LineLook::default();
        let line = LineShown::of(doc, wire_type.as_ref(), row.map_or(&none, |p| &p.look));
        let LineShown { line_colour: (line_colour, _), line_type: (line_type, _), line_weight: (line_weight, _), .. } = line;
        let (label_rule, label_form) = (line.label_rule.0, line.label_form.0);
        WireDraw { wire_type, from, colour, cross_section, line_colour, line_type, line_weight, label_rule, label_form }
    }
}

/// A value with where it comes from; `None` when nothing states it.
type Stated<T> = Option<(T, WireFrom)>;

/// The colour and the size of conductor `c`, each with where it comes from: its own, else of `wired`, the potential it takes from.
fn colour_and_size(
    doc: &Document, c: WireId, wired: Option<(&ecad_model::connectivity::wiring::PotentialDef, WireFrom)>,
) -> (Stated<Colours>, Stated<WireSize>) {
    let wire = doc.wires().get(&c);
    let own_colours = wire.and_then(|w| w.colours.clone()).map(|c| (c, WireFrom::Hand));
    let of_core = || crate::styles::cable::own_core_size(doc, c);
    let own_size = wire.and_then(|w| w.size).or_else(of_core).map(|s| (s, WireFrom::Hand));
    let colour = own_colours.or_else(|| wired.and_then(|(p, g)| Some((p.colours.clone()?, g))));
    (colour, own_size.or_else(|| wired.and_then(|(p, g)| Some((p.smallest_size?, g)))))
}

/// [`WireDraws::draw`] for one conductor: for a reader of a single wire; a loop over wires builds one [`WireDraws`] and
/// asks it.
pub fn wire_draw(doc: &Document, c: WireId) -> WireDraw {
    WireDraws::new(doc).draw(doc, c)
}

/// The wires whose wire type is `id`, their own or their potential's.
fn of_type<'a>(doc: &'a Document, id: &'a StyleRef) -> impl Iterator<Item = WireId> + 'a {
    let draws = WireDraws::new(doc);
    doc.wires().keys().copied().filter(move |w| draws.wire_type(doc, *w).0.as_ref() == Some(id))
}

/// How many wires are of wire type `id` and have none of their own.
pub(crate) fn given_type(doc: &Document, id: &StyleRef) -> usize {
    of_type(doc, id).filter(|w| doc.wires().get(w).is_some_and(|x| x.wire_type.is_none())).count()
}

/// The pages the wires of wire type `id` are on, their own type or their potential's: all that a change of the type reaches.
pub(crate) fn pages_of_type(doc: &Document, id: &StyleRef) -> BTreeSet<PageId> {
    of_type(doc, id).flat_map(|w| crate::wires::routes::wire_pages(doc, w)).collect()
}
