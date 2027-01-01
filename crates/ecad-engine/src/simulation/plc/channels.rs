//! The PLC channels of the drawing, and how each stands with the variables of a PLC.
//!
//! # Semantics
//! - The digital and analogue channels of every card are listed, node by node, but for a spare one with no variable: nothing is drawn or said
//!   of it.
//! - An input of the PLC is written to it, an output is read from it. The variable is the one the channel has in the drawing, compared without
//!   regard to capitals.
//! - A digital channel takes `BOOL` or `BIT`, an analogue one any number.
//! - **A safety channel is not joined.** Its program is one of its own, which a variable of the ordinary program does not work, so it stays as
//!   it is without a PLC.
//! - Two inputs with one variable are not joined, neither of them: each would write it. An output can share its variable.
//! - **A channel that a person switched off** is neither written nor read, and keeps nothing from the others: its variable can be that of another
//!   input.
//! - The lists of the PLC workspace have every such channel ([`listed`]), and hold its variable against the names alone ([`PlcNames::stands`]).
//! - While no names of a PLC are known a channel with a variable is [`Stands::NotChecked`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ecad_electrical::checks::marks;
use ecad_electrical::plc::{address, iolist, node, signals};
use ecad_model::Document;
use ecad_model::objects::plc::{ChannelSafety, Signal};
use ecad_model::objects::signal_range::SignalRange;
use ecad_plc_link::plc::{Variable, VariableKind};
use ecad_plc_link::value::ValueType;
use ecad_simulation::held::Kept;
use ecad_simulation::model::{Names, Thing};
use ecad_simulation::names::Named;
use ecad_simulation::signals::Span;

use super::super::Trial;
use super::super::drawn::Drawn;
use super::suggest::{Goes, Likeness, Suggestion, Vocabulary};
use crate::project::Project;

/// Which way the value of a channel goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// An input of the PLC: the drawing writes it.
    ToPlc,
    /// An output of the PLC: the drawing reads it.
    FromPlc,
}

/// A digital or an analogue channel of a PLC in the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct PlcChannel {
    /// What it is known by, whatever it is called.
    pub id: Kept,
    pub direction: Direction,
    /// `I0.0`, as the drawing shows it.
    pub address: Option<String>,
    /// What it does.
    pub text: Option<String>,
    /// The name the project has for it in the program of the PLC.
    pub variable: Option<String>,
    pub signal: Signal,
    /// What its value stands for: `0..10 bar`.
    pub range: Option<SignalRange>,
    /// The values of its signal, for an analogue one whose signal is known.
    pub span: Option<Span>,
    pub is_safety: bool,
    /// The channel in the circuit. `None`: it is not tried, as one with no way back for its current.
    pub(super) thing: Option<Thing>,
}

const DIGITAL: [ValueType; 2] = [ValueType::Bool, ValueType::Bit];
const NUMBERS: [ValueType; 10] = [
    ValueType::Sint,
    ValueType::Usint,
    ValueType::Int,
    ValueType::Uint,
    ValueType::Dint,
    ValueType::Udint,
    ValueType::Lint,
    ValueType::Ulint,
    ValueType::Real,
    ValueType::Lreal,
];

impl PlcChannel {
    /// Whether it has a value and is not only on or off.
    pub fn is_analogue(&self) -> bool {
        matches!(self.signal, Signal::AnalogIn(_) | Signal::AnalogOut(_))
    }

    /// The types its variable can have.
    pub fn kinds(&self) -> &'static [ValueType] {
        if self.is_analogue() { &NUMBERS } else { &DIGITAL }
    }

    /// Whether the circuit has it and it is no safety channel.
    pub(super) fn can_be_joined(&self) -> bool {
        !self.is_safety && self.thing.is_some() && (self.span.is_some() || !self.is_analogue())
    }
}

/// How a channel stands with a PLC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    /// It is a safety channel, which is not joined.
    Safety,
    /// The circuit does not have it, so there is nothing to write or to work.
    NotTried,
    /// A person switched it off.
    Off,
    /// It has no variable.
    NoName,
    /// Other inputs have the same variable.
    SameName(Vec<Kept>),
    /// It has a variable, and the names of the PLC are not known.
    NotChecked,
    /// The PLC has no such variable.
    Missing,
    /// The variable has a type that the channel can't take.
    DoesNotFit { found: String },
    /// The variable is a constant.
    Constant,
    /// The channel is an input of the PLC, and the PLC lets its variable be read and not written.
    ReadOnly,
    /// The PLC has it, with this type.
    Matched(ValueType),
}

/// A channel, how it stands, and what could be its variable.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub channel: PlcChannel,
    pub stands: Stands,
    /// For one with no variable, or with one the PLC does not have.
    pub suggestion: Option<Suggestion>,
}

/// Which part of the variables a channel is offered one is in, the best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// It is free, and goes the way of the channel: its name says so, or is like the text of the channel.
    Fitting,
    /// It is free.
    Other,
    /// Another channel has it.
    Taken(Kept),
}

/// The names of a PLC, ready to look up. Making it goes through all of them once: keep it as long as the list stays the same.
#[derive(Debug, Default)]
pub struct PlcNames {
    list: Arc<[Variable]>,
    by_key: HashMap<String, usize>,
    vocabulary: Vocabulary,
}

impl PlcNames {
    pub fn of(list: Arc<[Variable]>) -> PlcNames {
        let by_key = list.iter().enumerate().map(|(place, variable)| (key(&variable.name), place)).collect();
        PlcNames { by_key, vocabulary: Vocabulary::of(&list), list }
    }

    /// All of them, as the PLC lists them.
    pub fn list(&self) -> &Arc<[Variable]> {
        &self.list
    }

    /// The variable of that name.
    pub fn find(&self, name: &str) -> Option<&Variable> {
        self.list.get(*self.by_key.get(&key(name))?)
    }

    /// How the variable of `channel` stands with these names, whether the circuit has the channel or not.
    pub fn stands(&self, channel: &PlcChannel) -> Stands {
        if channel.is_safety {
            return Stands::Safety;
        }
        let Some(name) = &channel.variable else { return Stands::NoName };
        let Some(variable) = self.find(name) else { return Stands::Missing };
        match &variable.kind {
            VariableKind::Usable(kind) if !channel.kinds().contains(kind) => Stands::DoesNotFit { found: kind.to_string() },
            VariableKind::NotUsable(found) => Stands::DoesNotFit { found: found.clone() },
            VariableKind::Usable(_) if variable.constant => Stands::Constant,
            VariableKind::Usable(_) if variable.read_only && channel.direction == Direction::ToPlc => Stands::ReadOnly,
            VariableKind::Usable(kind) => Stands::Matched(*kind),
        }
    }

    /// What is suggested for the channels that have no variable, or one that is not there, by the place of each in `channels`. Safety channels and
    /// those of `off` are left out.
    pub fn suggested(&self, channels: &[PlcChannel], off: &BTreeSet<Kept>) -> Vec<(usize, Suggestion)> {
        let wants = |place: usize| {
            channels.get(place).is_some_and(|channel| !off.contains(&channel.id) && matches!(self.stands(channel), Stands::NoName | Stands::Missing))
        };
        let all = self.vocabulary.suggest(channels, &self.list, wants);
        all.into_iter().enumerate().filter_map(|(place, suggestion)| Some((place, suggestion?))).collect()
    }

    /// The variables whose type `channel` can take, the likeliest first in each part. `all`: every channel of the drawing. Constants, which can't
    /// be joined, and what TwinCAT and its libraries bring are left out.
    pub fn offers(&self, channel: &PlcChannel, all: &[PlcChannel]) -> Vec<(Offer, String)> {
        let holders: BTreeMap<String, &Kept> =
            all.iter().filter(|other| other.id != channel.id).filter_map(|other| Some((key(other.variable.as_deref()?), &other.id))).collect();
        let part = |offer: &Offer| match offer {
            Offer::Fitting => 0,
            Offer::Other => 1,
            Offer::Taken(_) => 2,
        };
        let likeness = self.vocabulary.likeness(channel);
        let fits = self.list.iter().enumerate().filter(|(_, v)| {
            !v.constant
                && can_go(v, channel.direction)
                && !is_of_system(&v.name)
                && matches!(v.kind, VariableKind::Usable(kind) if channel.kinds().contains(&kind))
        });
        let mut offers: Vec<(Offer, Likeness, &str)> = fits
            .map(|(place, variable)| {
                let like = likeness.get(&place).copied().unwrap_or_default();
                let offer = if let Some(holder) = holders.get(&key(&variable.name)) {
                    Offer::Taken((*holder).clone())
                } else if like.goes == Goes::Alike || (like.goes == Goes::NotSaid && like.score > 0.0) {
                    Offer::Fitting
                } else {
                    Offer::Other
                };
                (offer, like, variable.name.as_str())
            })
            .collect();
        // Those that go the other way come last in their part.
        offers.sort_by(|(a, x, m), (b, y, n)| {
            let turned = |like: &Likeness| like.goes == Goes::Against;
            part(a).cmp(&part(b)).then(turned(x).cmp(&turned(y))).then(y.score.total_cmp(&x.score)).then(m.cmp(n))
        });
        offers.into_iter().map(|(offer, _, name)| (offer, name.to_owned())).collect()
    }
}

/// Whether a variable is one of the lists that TwinCAT, its libraries and its OPC UA server bring. A PLC does not tell, but these lists have the
/// same names everywhere.
pub fn is_of_system(name: &str) -> bool {
    if key(name).starts_with("configuration.gdspull.") {
        return true;
    }
    let list = key(name.split('.').next().unwrap_or(name));
    matches!(list.as_str(), "constants" | "global_version") || ["twincat_", "tc2_", "tc3_"].iter().any(|begins| list.starts_with(begins))
}

/// Whether the PLC lets a value go that way.
pub(super) fn can_go(variable: &Variable, way: Direction) -> bool {
    way == Direction::FromPlc || !variable.read_only
}

/// Two names with the same key are the same in a PLC.
pub(super) fn key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

/// How each of `channels` stands with the PLC that has `names`, those of `off` switched off. `None`: its names are not known.
pub fn rows(channels: &[PlcChannel], names: Option<&PlcNames>, off: &BTreeSet<Kept>) -> Vec<Row> {
    let mut writers: BTreeMap<String, Vec<&PlcChannel>> = BTreeMap::new();
    for channel in channels.iter().filter(|c| c.direction == Direction::ToPlc && c.can_be_joined() && !off.contains(&c.id)) {
        if let Some(name) = &channel.variable {
            writers.entry(key(name)).or_default().push(channel);
        }
    }
    let stands = |channel: &PlcChannel| {
        if channel.is_safety {
            return Stands::Safety;
        }
        if !channel.can_be_joined() {
            return Stands::NotTried;
        }
        if off.contains(&channel.id) {
            return Stands::Off;
        }
        let Some(name) = &channel.variable else { return Stands::NoName };
        if channel.direction == Direction::ToPlc {
            let others = writers.get(&key(name)).into_iter().flatten().filter(|other| other.id != channel.id);
            let others: Vec<Kept> = others.map(|other| other.id.clone()).collect();
            if !others.is_empty() {
                return Stands::SameName(others);
            }
        }
        let Some(names) = names else { return Stands::NotChecked };
        names.stands(channel)
    };
    let stand: Vec<Stands> = channels.iter().map(stands).collect();
    let wants = |place: usize| matches!(stand.get(place), Some(Stands::NoName | Stands::Missing));
    let suggested = names.map(|names| names.vocabulary.suggest(channels, &names.list, wants)).unwrap_or_default();
    let suggested = suggested.into_iter().chain(std::iter::repeat(None));
    let rows = channels.iter().zip(stand).zip(suggested);
    rows.map(|((channel, stands), suggestion)| Row { channel: channel.clone(), stands, suggestion }).collect()
}

/// The digital and analogue channels of `doc` as its lists have them: spare ones too, and those that no circuit has.
pub fn listed(doc: &Document) -> Vec<PlcChannel> {
    channels(doc, None)
}

/// The channels of `doc`, with the things they are in the circuit that `named` names. `None`: as [`listed`].
pub(super) fn channels(doc: &Document, named: Option<&Named>) -> Vec<PlcChannel> {
    let mut out = Vec::new();
    let mut blocks = BTreeMap::new();
    let nodes = node::nodes(doc).into_iter().map(Some).chain([None]);
    let mut met = BTreeSet::new();
    for slot in nodes.flat_map(|node| node::slots_of(doc, node)).filter(|slot| met.insert(*slot)) {
        let Some(made) = ecad_electrical::plc::edit::slot_of(doc, slot) else { continue };
        let is_rated = signals::safety_of(doc, slot).is_rated();
        for i in 0..made.channel_count() {
            let Some(signal) = made.signal_of(i) else { continue };
            let (direction, id, span) = match signal {
                Signal::DigitalIn(_) => (Direction::ToPlc, Kept::Input { device: slot, channel: i }, None),
                Signal::AnalogIn(of) => (Direction::ToPlc, Kept::Input { device: slot, channel: i }, Span::of_signal(of)),
                Signal::DigitalOut(_) => (Direction::FromPlc, Kept::Output { device: slot, channel: i }, None),
                Signal::AnalogOut(of) => (Direction::FromPlc, Kept::Output { device: slot, channel: i }, Span::of_signal(of)),
                Signal::IoLink | Signal::Position(_) | Signal::Measurement(_) => continue,
            };
            let own = made.channel(i);
            let text = |of: Option<String>| of.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
            let variable = text(own.and_then(|c| c.plc_variable.as_ref()).map(ToString::to_string));
            let said = text(own.and_then(|c| c.text.as_ref()).map(ToString::to_string));
            let thing = named.and_then(|named| named.with_id(&id));
            // Nothing is drawn or said of a spare one.
            if variable.is_none() && (named.is_some() && thing.is_none() && said.is_none() || own.is_some_and(|c| c.not_used)) {
                continue;
            }
            let (address, _) = address::shown(doc, slot, i, address::of_channel(doc, slot, i, None, &mut blocks).0);
            out.push(PlcChannel {
                id,
                direction,
                address,
                text: said,
                variable,
                signal: signal.clone(),
                range: own.and_then(|c| c.range.clone()),
                span,
                is_safety: made.safety_of(i, is_rated) == Some(ChannelSafety::Safety),
                thing,
            });
        }
    }
    out
}

impl Drawn {
    /// The PLC channels of the drawing.
    pub fn plc_channels(&self) -> Vec<PlcChannel> {
        channels(self.doc(), Some(&self.rest().named))
    }

    /// What `channel` is, as its checks are looked for.
    pub fn checked_as(&self, channel: &PlcChannel) -> marks::Row {
        match &channel.id {
            Kept::Input { device, channel } | Kept::Output { device, channel } => iolist::row_of(self.doc(), *device, *channel),
            Kept::Device { .. } | Kept::Wire(_) | Kept::Mains(_) => marks::Row::new(),
        }
    }
}

impl Trial {
    /// The PLC channels of `project`, which this is a trial of.
    pub fn plc_channels(&self, project: &Project) -> Vec<PlcChannel> {
        channels(project.ledger.document(), Some(&self.named))
    }
}
