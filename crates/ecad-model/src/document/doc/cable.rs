//! Cables and their cores.

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::naming::id::{CableId, ConnectionPointId, CoreId, IdAllocator, RouteId, WireId};

use super::{Properties, document::*, drawing::*};
use crate::document::op::Op;

/// Where a cable core is: stored, never worked out from the
/// connections on read.
///
/// # Semantics
/// - `Unplaced`: the core is on no line yet.
/// - `Route`: the core is on a drawn line that carries no wire yet (a loose line); `landed` is the
///   connection point of the one end that has landed, when exactly one has.
/// - `Wire`: the core is that wire. The command that lands a line's second end moves its cores
///   from the route to the wire it forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorePosition {
    Unplaced,
    Route { route: RouteId, landed: Option<ConnectionPointId> },
    Wire(WireId),
}

impl CorePosition {
    /// The wire, when the core is on one.
    pub fn wire(self) -> Option<WireId> {
        match self {
            CorePosition::Wire(w) => Some(w),
            CorePosition::Unplaced | CorePosition::Route { .. } => None,
        }
    }

    /// The route, when the core is on a line with no wire yet.
    pub fn route(self) -> Option<RouteId> {
        match self {
            CorePosition::Route { route, .. } => Some(route),
            CorePosition::Unplaced | CorePosition::Wire(_) => None,
        }
    }
}

/// What a cable core is for: stored apart from where it is, never
/// worked out from its position.
///
/// # Semantics
/// - `InUse`: the core is meant to carry a conductor. One left [`CorePosition::Unplaced`] is an
///   open core (a check).
/// - `Spare`: the core is ticked **Not used**; it may stay unplaced.
/// - `Drain`: the core is the cable's drain, the bare conductor in contact with its screen; it
///   carries a conductor like an in-use core (one left unplaced is an open core) and is drawn
///   from the screen with the drain label (`wiring.cable_drain_label`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    #[default]
    InUse,
    Spare,
    Drain,
}

/// The longest core label.
pub const MAX_CORE_LABEL: usize = 32;

/// A core's label: `1`, `BN`, `GNYE`.
pub type CoreLabel = crate::naming::text::Text<MAX_CORE_LABEL>;

/// One core of a cable: the cable's cores are its whole core set, so a core the
/// cable offers but no line carries yet is stored, [`CorePosition::Unplaced`].
///
/// # Semantics
/// `id` is the core's own in its cable: it stays when the core is relabelled or moves to another line, so what
/// names the core (a slash that shows it, [`Form::Slash`](super::drawing::Form::Slash)) follows it.
/// `colours`, when set, are the core's own; `None` takes them from the cable type by core order.
/// `size`, when set, is the core's own cross-section, over the cable's offer and its cable type.
/// `group` is the pair or triple the core belongs to in a grouped offer.
/// `line` is the drawn line a core on a wire runs along: lines alike between two points each carry the core of their own, and a core
/// goes with its line. `None` for a core put on its wire with no line named, and while `position` is the line itself.
/// `purpose` and `position` are independent: a spare core may sit on a line, an in-use core may be
/// unplaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Core {
    pub id: CoreId,
    pub label: Option<CoreLabel>,
    pub colours: Option<crate::objects::wire::Colours>,
    pub purpose: Purpose,
    pub position: CorePosition,
    /// The line it runs along, once it is on a wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<RouteId>,
    /// The core's named points on the cable's references: one connection
    /// point per reference end, positioned by that reference's representation. Every point listed
    /// here joins the others, so a line landing on one page's point and a line landing on the other
    /// page's are one net, and the wire runs from device point to device point across the pages.
    /// They are aids: never a wire's end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<ConnectionPointId>,
    /// The core's own cross-section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<crate::objects::wire::WireSize>,
    /// Its group (pair or triple) in a grouped offer, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u16>,
}

impl Core {
    /// An in-use core on wire `w`.
    pub fn on_wire(w: WireId, label: Option<CoreLabel>) -> Self {
        Core::at(CorePosition::Wire(w), label)
    }

    /// An in-use core on no line yet.
    pub fn unplaced(label: Option<CoreLabel>) -> Self {
        Core::at(CorePosition::Unplaced, label)
    }

    /// An in-use core at `position`. Its id comes from what it is made of, so an edit gives the same one each time;
    /// [`Cable::add_core`] gives it another when its cable has that id already.
    pub fn at(position: CorePosition, label: Option<CoreLabel>) -> Self {
        let place = match position {
            CorePosition::Unplaced => 0,
            CorePosition::Route { route, .. } => route.0,
            CorePosition::Wire(w) => w.0,
        };
        let text = label.as_ref().map_or("", |l| l.as_str());
        // FNV-1a over the label and the place.
        let seed = text.bytes().chain(place.to_le_bytes()).fold(0xCBF2_9CE4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3));
        Core {
            id: IdAllocator::seeded(seed).fresh(),
            label,
            colours: None,
            purpose: Purpose::InUse,
            position,
            line: None,
            through: Vec::new(),
            size: None,
            group: None,
        }
    }

    /// The label's text, when it has one.
    pub fn label_str(&self) -> Option<&str> {
        self.label.as_ref().map(CoreLabel::as_str)
    }

    /// Whether the core is ticked Not used.
    pub fn is_spare(&self) -> bool {
        self.purpose == Purpose::Spare
    }

    /// Whether the core is the cable's drain.
    pub fn is_drain(&self) -> bool {
        self.purpose == Purpose::Drain
    }

    /// The core once its line is gone (a write rule, never a read): a labelled or spare core is one
    /// of the cable's core set and stays, unplaced; an unlabelled in-use core was only that line's
    /// membership and goes. `None` too when `others` already hold an unplaced core of that label.
    pub fn off_line(&self, others: &[Core]) -> Option<Core> {
        // A core with named points on the cable's references stays: they are placed there.
        if self.label.is_none() && !self.is_spare() && self.through.is_empty() {
            return None;
        }
        let taken = self.label.is_some() && others.iter().any(|o| o.position == CorePosition::Unplaced && o.label == self.label);
        (!taken).then(|| Core { position: CorePosition::Unplaced, line: None, ..self.clone() })
    }

    /// The wire this core is, when it is one.
    pub fn wire(&self) -> Option<WireId> {
        self.position.wire()
    }

    /// The core at `position`, reached along line `along`.
    #[must_use]
    pub fn placed(self, position: CorePosition, along: Option<RouteId>) -> Core {
        Core { position, line: along.filter(|_| position.wire().is_some()), ..self }
    }

    /// The line the core is drawn on: the one its wire runs along, or its own while it has no wire.
    pub fn drawn_on(&self) -> Option<RouteId> {
        self.line.or(self.route())
    }

    /// The route this core is on, when it has no wire yet.
    pub fn route(&self) -> Option<RouteId> {
        self.position.route()
    }
}

/// The style-choice index key of a cable's cable type ([`Cable::cable_type`]); never a property.
pub const CABLE_TYPE_KEY: &str = "cable_type";

crate::word_enum! {
    /// How a cable is drawn on its pages: a slash across its cores with its tag and type beside it, or as text, each
    /// core reading its cable, core and size along it (`-W01 / BN1 / 1.5`) with no slash. The project's
    /// `wiring.cable_form` gives a cable with none of its own.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum CableForm {
        /// The slash (shown traditional or as a fan).
        #[default]
        Slash,
        /// A line of text along each core.
        Text,
    }
}

/// A cable groups existing conductors.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Merge3)]
pub struct Cable {
    /// Its tag (`-W01`) and what it is (the identity of the cable), as [`Device::tag`](super::device::Device::tag).
    pub tag: crate::naming::tag::TagSlot,
    /// What it is for, in words (`setprop` key `description`).
    pub description: Option<crate::objects::devices::Description>,
    #[merge(with = crate::merge::fields::props)]
    pub properties: Properties,
    /// The whole core set, in core order.
    #[merge(with = crate::merge::fields::cores)]
    pub cores: Vec<Core>,
    /// The cores it offers (`7G1.5`); `None` takes its cable type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "cores")]
    pub offer: Option<crate::objects::styles::cable::CoreOffer>,
    /// Its cable type (a style of catalogue `cable`): what its size, colours and
    /// shield come from when it has none of its own. A reference to no type is kept (a check row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<crate::objects::styles::StyleRef>,
    /// The cable's own shield; `None` takes its cable type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<crate::objects::styles::cable::Shield>,
    /// The cable's own rating inputs; each overrides the project's.
    #[serde(default, skip_serializing_if = "crate::objects::wire::CableInputs::is_empty")]
    #[merge(label = "rating inputs")]
    pub rating: crate::objects::wire::CableInputs,
    /// The current drawn through it, as typed (the design current, Ib).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_drawn: Option<crate::geometry::units::Amps>,
    /// The device named as its protection (`rating {protected_by}`), over the trace's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_by: Option<crate::objects::wire::ProtectedBy>,
    /// The device at the cable's From end (`cableedit {swap_ends}` writes it); the other cores are placed by what they land
    /// on. `None`, or a device no core lands on, leaves the end to the way the cable is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_end: Option<crate::DeviceId>,
    /// What is bought (`None`: no part chosen yet; its cable type's then). Its quantity is the length ordered, in
    /// metres, which may be more than [`Cable::length`] (a drum).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(with = crate::merge::part::cable_part)]
    pub part: Option<Box<crate::objects::parts::PartLine>>,
    /// How it is supplied (premade, or cut from a reel); `None` takes its cable type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplied: Option<crate::objects::styles::cable::Supplied>,
    /// Its run length in metres: what the cable-type list sums and a volt drop uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::metres)]
    pub length: Option<crate::objects::loose_part::Qty>,
    /// Its values of a cable's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[merge(with = crate::merge::fields::user)]
    pub user: crate::objects::user::UserValues,
    /// What each end is planned to be: its gland and the location and function it is at; left out while none is set.
    /// (Boxed: it keeps every op small.)
    #[serde(default, skip_serializing_if = "CableEnds::is_empty")]
    #[merge(show = cable_ends_shown)]
    pub ends: Box<CableEnds>,
    /// How it is drawn ([`CableForm`]); `None` follows the project's `wiring.cable_form`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "drawn as")]
    pub form: Option<CableForm>,
}

/// The key of the glands picked on a cable's ends in the document's index of style users.
pub const GLAND_KEY: &str = "gland";
/// The word an end marked as having no gland is typed and shown by.
pub const NO_GLAND: &str = "none";

/// The gland at one end of a cable.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndGland {
    /// Chosen by rule for the cable, worked out whenever it is read and never stored.
    #[default]
    Chosen,
    /// None is fitted there: the end is a connector's, or goes into trunking.
    None,
    /// This gland type, picked by hand: it stays when the cable changes.
    Type(crate::StyleRef),
}

impl EndGland {
    /// Whether it is chosen by rule.
    pub fn is_chosen(&self) -> bool {
        *self == EndGland::Chosen
    }

    /// The gland type picked by hand.
    pub fn picked(&self) -> Option<&crate::StyleRef> {
        match self {
            EndGland::Type(t) => Some(t),
            EndGland::Chosen | EndGland::None => None,
        }
    }

    /// As text: the picked type's ID or [`NO_GLAND`]; `None` when it is chosen by rule.
    pub fn text(&self) -> Option<String> {
        match self {
            EndGland::Chosen => None,
            EndGland::None => Some(NO_GLAND.to_string()),
            EndGland::Type(t) => Some(t.text()),
        }
    }

    /// What [`EndGland::text`] wrote; `None` for text that is neither.
    pub fn parse(text: &str) -> Option<EndGland> {
        if text.trim() == NO_GLAND { Some(EndGland::None) } else { crate::StyleRef::parse(text).map(EndGland::Type) }
    }
}

/// What one end of a cable is planned to be.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndPlan {
    #[serde(default, skip_serializing_if = "EndGland::is_chosen")]
    pub gland: EndGland,
    /// The cable's shield is connected inside, past the gland: a gland for a cable without a shield is then right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shield_inside: bool,
    /// Which of the cable's shields are earthed at this end; `None` while nobody said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield_earthed: Option<crate::objects::styles::cable::Shield>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<crate::naming::id::LocationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<crate::naming::id::FunctionId>,
    /// The network port it plugs into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<crate::objects::network::CablePort>,
}

impl EndPlan {
    pub fn is_empty(&self) -> bool {
        *self == EndPlan::default()
    }
}

/// A cable's two ends as planned: `from` and `to`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableEnds {
    #[serde(default, skip_serializing_if = "EndPlan::is_empty")]
    pub from: EndPlan,
    #[serde(default, skip_serializing_if = "EndPlan::is_empty")]
    pub to: EndPlan,
}

impl CableEnds {
    /// The gland types picked by hand, each once.
    pub fn picked_glands(&self) -> impl Iterator<Item = &crate::StyleRef> {
        let (from, to) = (self.from.gland.picked(), self.to.gland.picked());
        from.into_iter().chain(to.filter(|t| from != Some(*t)))
    }

    pub fn is_empty(&self) -> bool {
        self.from.is_empty() && self.to.is_empty()
    }

    /// The end a key names (`from`, `to`).
    fn end_mut(&mut self, side: &str) -> Option<&mut EndPlan> {
        match side {
            "from" => Some(&mut self.from),
            "to" => Some(&mut self.to),
            _ => None,
        }
    }

    fn end(&self, side: &str) -> Option<&EndPlan> {
        match side {
            "from" => Some(&self.from),
            "to" => Some(&self.to),
            _ => None,
        }
    }
}

/// A cable's planned ends in words, as a merge shows them.
fn cable_ends_shown(e: &impl std::ops::Deref<Target = CableEnds>, _: &[&crate::Document]) -> String {
    let side = |p: &EndPlan| p.gland.text().unwrap_or_else(|| if p.is_empty() { "none".to_string() } else { "set".to_string() });
    format!("from {}, to {}", side(&e.from), side(&e.to))
}

/// The end and the field a planned-end key names: `gland.from`, `end.to.location`.
fn end_key(key: &str) -> Option<(&str, &str)> {
    if let Some(side) = key.strip_prefix("gland.") {
        return Some((side, "gland"));
    }
    let rest = key.strip_prefix("end.")?;
    let (side, field) = rest.split_once('.')?;
    matches!(field, "location" | "function" | "shield_inside" | "shield_earthed").then_some((side, field))
}

thread_local! {
    static SEARCHED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many cores this thread has looked at to find one ([`Cable::place_of`]): what a test counts to see that an edit of
/// many cores does not search the cable once for each.
pub fn cores_searched() -> u64 {
    SEARCHED.with(std::cell::Cell::get)
}

impl Cable {
    /// Add `core` after the cable's others, with an id none of them has. Its id.
    pub fn add_core(&mut self, mut core: Core) -> CoreId {
        let mut ids = IdAllocator::seeded_after(self.cores.len() as u64, core.id.0);
        while self.cores.iter().any(|m| m.id == core.id) {
            core.id = ids.fresh();
        }
        let id = core.id;
        self.cores.push(core);
        id
    }

    /// Core `id`.
    pub fn core(&self, id: CoreId) -> Option<&Core> {
        self.cores.get(self.place_of(|m| m.id == id)?)
    }

    /// The place of the first core that is `wanted`, looking at one after another. For one core: an edit of many keeps a
    /// map, or asks the document's index ([`Document::cable_point`]).
    pub fn place_of(&self, wanted: impl Fn(&Core) -> bool) -> Option<usize> {
        let place = self.cores.iter().position(wanted);
        let looked_at = place.map_or(self.cores.len(), |i| i + 1);
        SEARCHED.with(|n| n.set(n.get() + looked_at as u64));
        place
    }

    /// Its tag as text.
    pub fn tag(&self) -> Option<&str> {
        self.tag.tag()
    }

    /// Its description as text.
    pub fn description(&self) -> Option<&str> {
        self.description.as_ref().map(|t| t.as_str())
    }

    /// Whether its tag is fixed.
    pub fn is_fixed(&self) -> bool {
        self.tag.is_fixed()
    }

    /// Whether its tag is provisional.
    pub fn is_provisional(&self) -> bool {
        self.tag.is_provisional()
    }

    /// Its tag as drawn: a provisional tag with its `?` ([`crate::naming::tag::shown`]).
    pub fn tag_shown(&self) -> Option<String> {
        self.tag.shown()
    }

    /// Its tag's identity in the tag index.
    pub fn tag_key(&self) -> Option<crate::naming::tag::Key> {
        self.tag.key()
    }

    /// The text `setprop`'s key `key` names on this cable: its tag, its description, else the
    /// property. (The fixed flag is not text: [`Cable::value`].)
    pub fn get(&self, key: &str) -> Option<&str> {
        use crate::objects::devices::{DATASHEET_KEY, LINK_KEY, MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
        match key {
            crate::naming::tag::TAG_KEY => self.tag(),
            crate::objects::devices::DESCRIPTION_KEY => self.description(),
            // Its part's fields, by the words the lists use.
            MANUFACTURER_KEY => self.part.as_ref().and_then(|p| p.manufacturer()),
            MANUFACTURER_PART_NO_KEY => self.part.as_ref().and_then(|p| p.manufacturer_part_no()),
            SUPPLIER_KEY => self.part.as_ref().and_then(|p| p.supplier()),
            SUPPLIER_PART_NO_KEY => self.part.as_ref().and_then(|p| p.supplier_part_no()),
            DATASHEET_KEY => self.part.as_ref().and_then(|p| p.datasheet()),
            LINK_KEY => self.part.as_ref().and_then(|p| p.link()),
            // An end's gland, location and function are ids and its shield a tick: [`Cable::value`] gives them as text.
            k if end_key(k).is_some() => None,
            _ => self.properties.get(key).map(String::as_str),
        }
    }

    /// The value key `key` names as stored text ([`Cable::get`]).
    pub fn value(&self, key: &str) -> Option<String> {
        match end_key(key) {
            Some((s, "location")) => self.ends.end(s).and_then(|e| e.location).map(|id| id.hex()),
            Some((s, "function")) => self.ends.end(s).and_then(|e| e.function).map(|id| id.hex()),
            Some((s, "gland")) => self.ends.end(s).and_then(|e| e.gland.text()),
            Some((s, "shield_inside")) => self.ends.end(s).filter(|e| e.shield_inside).map(|_| crate::naming::words::flag_word(true).to_string()),
            Some((s, "shield_earthed")) => self.ends.end(s).and_then(|e| e.shield_earthed).map(|x| crate::Word::word(x).to_string()),
            _ => self.get(key).map(str::to_string),
        }
    }

    /// Set the value key `key` names (`None`, or text blank once trimmed, clears it): the tag (as
    /// [`Cable::tag`] holds it: bare text, kept in the state it has, automatic if it had none), the
    /// description, else the property.
    ///
    /// # Errors
    /// The [`crate::naming::text::TextError`] of a tag or description that is too long or holds a
    /// hidden character.
    pub fn set_value(&mut self, key: &str, value: Option<&str>) -> std::result::Result<(), crate::naming::text::TextError> {
        let trimmed = value.map(str::trim).filter(|v| !v.is_empty());
        match key {
            crate::naming::tag::TAG_KEY => {
                let state = self.tag.state().unwrap_or_default();
                self.tag = crate::naming::tag::TagSlot::new(trimmed.map(crate::naming::tag::Tag::new).transpose()?, state);
            }
            crate::objects::devices::DESCRIPTION_KEY => {
                self.description = trimmed.map(crate::objects::devices::Description::new).transpose()?;
            }
            k if end_key(k).is_some() => {
                let Some((side, field)) = end_key(k) else { return Ok(()) };
                let id = |t: &str| u128::from_str_radix(t, 16).ok();
                let Some(e) = self.ends.end_mut(side) else { return Ok(()) };
                match field {
                    "gland" => e.gland = trimmed.and_then(EndGland::parse).unwrap_or_default(),
                    "shield_inside" => e.shield_inside = trimmed.and_then(crate::naming::words::flag).unwrap_or(false),
                    "shield_earthed" => e.shield_earthed = trimmed.and_then(crate::Word::parse),
                    "location" => e.location = trimmed.and_then(id).map(crate::naming::id::LocationId),
                    _ => e.function = trimmed.and_then(id).map(crate::naming::id::FunctionId),
                }
            }
            _ => {
                match value {
                    Some(v) => self.properties.insert(key.to_string(), v.to_string()),
                    None => self.properties.remove(key),
                };
            }
        }
        Ok(())
    }
}

/// The ops making cable `from` part of cable `into` (Make them one): its members join
/// (after `into`'s own; a wire in both stays once), its drawings show `into`, and it is deleted.
/// `doc` needs a current index (its drawings are found through it). Used by the merge and by
/// `setprop`'s merge choice alike.
///
/// # Errors
/// A missing cable, or `from == into`.
pub fn join_cables(doc: &Document, from: CableId, into: CableId) -> std::result::Result<Vec<Op>, crate::ParseError> {
    if from == into {
        return Err(crate::ParseError::invalid(crate::Parsed::CableJoin, "A cable cannot be merged with itself."));
    }
    let a = doc.cables.get(&from).ok_or(crate::ParseError::NotFound(crate::Noun::Cable))?;
    let b = doc.cables.get(&into).ok_or(crate::ParseError::NotFound(crate::Noun::Cable))?;
    let mut ops = Vec::new();
    let mut joined = b.clone();
    // The core of `into` each core of `from` becomes: the slashes that show it follow.
    let mut now: std::collections::BTreeMap<CoreId, CoreId> = std::collections::BTreeMap::new();
    for mem in &a.cores {
        // A line in both stays once; an unplaced core joins only when `into` has no core of its label.
        let same = b.cores.iter().find(|x| if mem.position == CorePosition::Unplaced { x.label == mem.label } else { x.position == mem.position });
        let id = match same {
            Some(x) => x.id,
            None => joined.add_core(mem.clone()),
        };
        now.insert(mem.id, id);
    }
    for (n, v) in &a.user {
        joined.user.entry(*n).or_insert_with(|| v.clone());
    }
    let mut empty = a.clone();
    empty.cores.clear();
    ops.extend(Op::modify_cable(from, a, empty.clone()));
    ops.extend(Op::modify_cable(into, b, joined));
    for (rid, r) in doc.representations_of(Subject::Cable(from)) {
        ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
        let form = match &r.form {
            Form::Slash { cores } => Form::Slash { cores: cores.iter().filter_map(|c| now.get(c).copied()).collect() },
            other => other.clone(),
        };
        ops.push(Op::LinkRepresentation { id: rid, rep: crate::Representation { subject: Subject::Cable(into), form, ..r.clone() } });
    }
    ops.push(Op::DeleteCable { id: from, cable: empty });
    Ok(ops)
}
