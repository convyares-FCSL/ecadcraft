//! What a person is asked of a device that a kind is given to, and its contacts tried before the kind is used.
//!
//! # Semantics
//! - [`Asked`] is the device as the form shows it: its symbol, its points by their labels, what it can be, and how many devices are drawn with
//!   the same symbol. A point with no label, or one that two of them share, cannot be named, so it is only counted.
//! - A form is filled in from the marks of the points ([`Drawn::first_form`]) and held against the drawing ([`Drawn::wrong_in`]).
//! - **Tried** ([`stands_of`], [`contacts`]): each way as it stands at rest, in, tripped, or in a position. No circuit is needed for it, so it
//!   works while something is missing in the form still.
//!
//! Excluded: which kinds there are and what each needs ([`ecad_electrical::circuits::simulation::setup::kinds`]).

use std::collections::BTreeSet;

use ecad_electrical::circuits::simulation::model::{Names, Thing, TimerFunction};
use ecad_electrical::circuits::simulation::read::wrong_kinds;
use ecad_electrical::circuits::simulation::script::Wrong;
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, GivenWay, KindName, Of, WayMoves, can_be, proposal};
use ecad_electrical::devices::tags;
use ecad_electrical::references::devices::classify::connection_point_points;
use ecad_electrical::symbols::catalogue::of_definition;
use ecad_model::objects::devices::PoleKind;
use ecad_model::{Definition, DeviceId, Representation, Subject};

use super::drawn::Drawn;

/// A device that a kind is given to, as the form shows it.
#[derive(Debug, Clone)]
pub struct Asked {
    pub device: DeviceId,
    pub name: String,
    pub words: String,
    /// Its points by their labels: those of its symbol in their order, then the rest.
    pub labels: Vec<String>,
    /// How many of its points cannot be named.
    pub unnamed: usize,
    /// Its symbol, when that is one of the person's own and has all its points, with how many devices are drawn with it.
    pub symbol: Option<(String, usize)>,
    /// What it is drawn with.
    pub drawn: Option<Definition>,
    /// What it can be, the likeliest first.
    pub can_be: Vec<KindName>,
}

/// How a device stands while its contacts are tried in the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// It never moves.
    Always,
    Rest,
    /// A button or a switch is worked.
    Pressed,
    /// A coil is in, at first.
    In,
    /// The same after its time.
    InLater,
    /// It has let go, and its time still runs.
    LetGo,
    Off,
    On,
    Tripped,
    /// Counted from 0.
    Position(u32),
}

/// Two points that a device joins or keeps apart, by their labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub ends: [String; 2],
    pub closed: bool,
}

impl Drawn {
    /// What a symbol of the project's own is called. `None`: a built-in one, or no symbol.
    fn own_symbol(&self, r: &Representation) -> Option<(String, &Definition)> {
        let (d, _) = tags::rep_definition(self.doc(), r)?;
        let name = || d.defaults.key.as_ref().map_or_else(|| d.name.to_string(), ToString::to_string);
        of_definition(d).is_none().then(|| (name(), d))
    }

    /// The devices drawn with the symbol, or the device, that `of` names.
    pub fn devices_for(&self, of: &Of) -> Vec<DeviceId> {
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
        let doc = self.doc();
        let mut is_it: Box<dyn FnMut(&DeviceId) -> bool + '_> = match of {
            Of::Symbol(name) => Box::new(move |c| {
                doc.representations_of(Subject::Device(*c)).any(|(_, r)| self.own_symbol(r).is_some_and(|(own, _)| same(&own, name)))
            }),
            Of::Device(name) => Box::new(move |c| tags::tag_shown_of(doc, *c).is_some_and(|tag| same(&tag, name))),
        };
        doc.devices().keys().filter(|c| is_it(c)).copied().collect()
    }

    /// `device` as the form shows it. `None`: there is no such device, or nothing can be given to it, as to a slot of a PLC.
    pub fn asked(&self, device: DeviceId) -> Option<Asked> {
        let doc = self.doc();
        let can_be = can_be(doc, device);
        if can_be.is_empty() {
            return None;
        }
        let all: BTreeSet<_> = doc.connection_points_of(device).map(|(t, _)| t).collect();
        let shown = |r: &Representation| connection_point_points(doc, device, r).into_iter().map(|(t, _)| t).collect::<BTreeSet<_>>();
        let drawn = || doc.representations_of(Subject::Device(device)).map(|(_, r)| r);
        let own = drawn().filter(|r| shown(r) == all).find_map(|r| self.own_symbol(r));
        let most = || drawn().filter_map(|r| Some(tags::rep_definition(doc, r)?.0)).max_by_key(|d| d.connection_points.len());
        let definition = own.as_ref().map(|(_, d)| *d).or_else(most);

        let named = |label: Option<&str>| label.map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
        let points: Vec<String> = doc.connection_points_of(device).filter_map(|(_, x)| named(x.label.as_deref())).collect();
        let is_one = |label: &String| points.iter().filter(|l| *l == label).count() == 1;
        let of_symbol = definition.into_iter().flat_map(|d| &d.connection_points).filter_map(|x| named(x.label.as_deref()));
        let mut labels: Vec<String> = Vec::new();
        for label in of_symbol.chain(points.iter().cloned()).filter(is_one) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        let symbol = own.map(|(name, _)| {
            let count = self.devices_for(&Of::Symbol(name.clone())).len();
            (name, count)
        });
        Some(Asked {
            device,
            name: tags::tag_shown_of(doc, device).unwrap_or_default(),
            words: tags::description(doc, device),
            unnamed: all.len().saturating_sub(labels.len()),
            labels,
            symbol,
            drawn: definition.cloned(),
            can_be,
        })
    }

    /// The form for a device as one of kind `is`, filled in from the marks of its points, or empty where these say nothing.
    pub fn first_form(&self, asked: &Asked, is: KindName) -> GivenKind {
        let of = asked.symbol.as_ref().map_or_else(|| Of::Device(asked.name.clone()), |(name, _)| Of::Symbol(name.clone()));
        proposal(self.doc(), asked.device, is).unwrap_or_else(|| GivenKind::new(of, is))
    }

    /// All that is wrong with `form`, by itself and on this drawing.
    pub fn wrong_in(&self, form: &GivenKind) -> Vec<Wrong> {
        wrong_kinds(self.doc(), std::slice::from_ref(form)).into_iter().map(|(_, why)| why).collect()
    }

    /// Which of `kinds` is heard for the device: one for the device itself, else one for its symbol.
    pub fn given_to<'k>(&self, device: DeviceId, kinds: &'k [GivenKind]) -> Option<&'k GivenKind> {
        let is_for = |kind: &&GivenKind| self.devices_for(&kind.of).contains(&device);
        let of_device = kinds.iter().filter(|kind| matches!(kind.of, Of::Device(_)));
        let of_symbol = kinds.iter().filter(|kind| matches!(kind.of, Of::Symbol(_)));
        of_device.chain(of_symbol).find(is_for)
    }

    /// The device that a part, or a channel of it, belongs to.
    pub fn device_of(&self, thing: Thing) -> Option<DeviceId> {
        let part = match thing {
            Thing::Part(part) | Thing::Output(part, _) | Thing::Input(part, _) => part,
            Thing::Wire(_) | Thing::Mains(_) => return None,
        };
        self.run().circuit().devices.get(part.0).map(|d| d.id)
    }

    /// The device that `name` stands for.
    pub fn device_called(&self, name: &str) -> Option<DeviceId> {
        let names: &dyn Names = self.names();
        names.find(name).and_then(|thing| self.device_of(thing))
    }
}

/// How the device of `form` can stand, first as it is at rest. None: it has nothing that moves.
pub fn stands_of(form: &GivenKind) -> Vec<Stands> {
    let has_later = form.ways.iter().any(|w| w.moves == WayMoves::AfterItsTime);
    match form.is {
        KindName::Passthrough => vec![Stands::Always],
        KindName::Disconnect | KindName::Sensor | KindName::SwitchedSensor => vec![Stands::Off, Stands::On],
        KindName::Breaker | KindName::Fuse | KindName::ResidualCurrentDevice => vec![Stands::Off, Stands::On, Stands::Tripped],
        KindName::OverloadRelay => vec![Stands::Rest, Stands::Tripped],
        KindName::Button | KindName::Switch => vec![Stands::Rest, Stands::Pressed],
        KindName::Selector => (0..form.positions.unwrap_or_default().min(MOST_TRIED)).map(Stands::Position).collect(),
        KindName::Timer | KindName::SafetyRelay if has_later => {
            let is_off_delay = form.is == KindName::SafetyRelay || form.timing == Some(TimerFunction::OffDelay);
            vec![Stands::Rest, Stands::In, if is_off_delay { Stands::LetGo } else { Stands::InLater }]
        }
        KindName::Relay | KindName::LatchingRelay | KindName::PulseRelay | KindName::Timer | KindName::SafetyRelay => vec![Stands::Rest, Stands::In],
        KindName::Transmitter | KindName::PowerSupply | KindName::Lamp | KindName::Motor | KindName::Load => Vec::new(),
    }
}

/// The most positions that are tried one by one.
const MOST_TRIED: u32 = 12;

/// Whether the ways of `form` that move after its time have moved while it stands so.
fn is_later_moved(form: &GivenKind, stands: Stands) -> bool {
    let waits = form.is == KindName::Timer && matches!(form.timing, None | Some(TimerFunction::OnDelay));
    match stands {
        Stands::In => !waits,
        Stands::InLater => waits,
        Stands::LetGo => true,
        Stands::Always | Stands::Rest | Stands::Pressed | Stands::Off | Stands::On | Stands::Tripped | Stands::Position(_) => false,
    }
}

/// What the device of `form` joins and what it keeps apart while it stands so. A way with a point that is not said yet is left out.
pub fn contacts(form: &GivenKind, stands: Stands) -> Vec<Contact> {
    let at_once = matches!(stands, Stands::Pressed | Stands::In | Stands::InLater | Stands::On);
    let later = is_later_moved(form, stands);
    let of_way = |way: &GivenWay| {
        let is_closed = |at_rest: bool| match (stands, way.moves) {
            // Of a switch that turns the positions say it: the open side of a change-over is joined in them, and its closed side in the others.
            (Stands::Position(position), _) => way.closed_in.contains(&position) == (way.pole != PoleKind::Co || !at_rest),
            (_, WayMoves::Never) => true,
            (_, WayMoves::WithDevice) => at_rest != at_once,
            (_, WayMoves::AfterItsTime) => at_rest != later,
            (_, WayMoves::OnTrip) => at_rest != (stands == Stands::Tripped),
        };
        let pair = |a: usize, b: usize, closed: bool| {
            let point = |i: usize| way.points.get(i).map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
            Some(Contact { ends: [point(a)?, point(b)?], closed })
        };
        match way.pole {
            PoleKind::No => [pair(0, 1, is_closed(false)), None],
            PoleKind::Nc => [pair(0, 1, is_closed(true)), None],
            PoleKind::Co => [pair(0, 1, is_closed(true)), pair(0, 2, is_closed(false))],
        }
    };
    let joins = form.joins.iter().flat_map(|group| group.windows(2)).filter_map(|two| {
        let [a, b] = two else { return None };
        Some(Contact { ends: [a.trim().to_string(), b.trim().to_string()], closed: true }).filter(|c| c.ends.iter().all(|e| !e.is_empty()))
    });
    form.ways.iter().flat_map(of_way).flatten().chain(joins).collect()
}
