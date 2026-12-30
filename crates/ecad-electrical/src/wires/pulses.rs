//! The test pulses said in a project, and those the outputs drawn on a potential give it.

use std::collections::BTreeSet;

use ecad_model::objects::test_pulse::{PointPulse, PulseUse, TestPulse};
use ecad_model::{ConnectionPointId, DeviceId, Document, Node, PotentialId};

use crate::checks::{About, Fill, Sentence};

/// What a connection point or a channel does with its test pulse, as a list and a panel show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub pulse_use: PulseUse,
    pub name: String,
    /// The device that sends it, by its tag, when that is another one than its own; no tag when it is no longer in the project.
    pub from: Option<(DeviceId, Option<String>)>,
}

impl Shown {
    pub fn of(doc: &Document, p: &PointPulse) -> Shown {
        let tag = |d: DeviceId| doc.devices().contains_key(&d).then(|| crate::devices::tags::tag_words(doc, d));
        Shown { pulse_use: p.pulse_use, name: p.name.to_string(), from: p.from.map(|d| (d, tag(d))) }
    }

    /// `gives T1`, `expects T1 of -K3`.
    pub fn said(&self) -> Sentence {
        let pulse = match &self.from {
            Some((d, Some(tag))) => {
                Sentence::new("{pulse} of {device}").with("pulse", self.name.clone()).with("device", Fill::name(About::Device(*d), tag.clone()))
            }
            Some((_, None)) | None => Sentence::subject(self.name.clone()),
        };
        match self.pulse_use {
            PulseUse::Gives => Sentence::new("gives {pulse}").with("pulse", pulse),
            PulseUse::Expects => Sentence::new("expects {pulse}").with("pulse", pulse),
        }
    }
}

/// What channel `index` of slot `slot` says of a test pulse.
pub fn of_channel(doc: &Document, slot: DeviceId, index: u32) -> Option<Shown> {
    crate::plc::edit::slot_of(doc, slot)?.channel(index)?.test_pulse.as_ref().map(|p| Shown::of(doc, p))
}

/// What device `c` says of test pulses: each pulse, whether it is given or expected, and the point it is at. A channel's is its
/// first point; one not drawn has none.
pub(crate) fn said(doc: &Document, c: DeviceId) -> Vec<(TestPulse, PulseUse, Option<ConnectionPointId>)> {
    let points = doc.connection_points_of(c).filter_map(|(t, x)| x.test_pulse.as_ref().map(|p| (p.pulse(c), p.pulse_use, Some(t))));
    let mut out: Vec<_> = points.collect();
    let channels = crate::plc::edit::slot_of(doc, c).map(|slot| slot.channels()).unwrap_or_default();
    let channels: Vec<_> = channels.into_iter().filter_map(|(i, ch)| Some((i, ch.test_pulse.as_ref()?))).collect();
    if !channels.is_empty() {
        let drawn = crate::plc::channels::points(doc, c);
        let at = |i: &u32| drawn.get(i).and_then(|v| v.first()).map(|(_, t, _)| *t);
        out.extend(channels.iter().map(|(i, p)| (p.pulse(c), p.pulse_use, at(i))));
    }
    out
}

/// Whether device `c` says anything of a test pulse.
pub(crate) fn says_any(doc: &Document, c: DeviceId) -> bool {
    let of_channel = || crate::plc::edit::slot_of(doc, c).is_some_and(|slot| slot.channels().iter().any(|(_, ch)| ch.test_pulse.is_some()));
    doc.connection_points_of(c).any(|(_, x)| x.test_pulse.is_some()) || of_channel()
}

/// Every point and channel that gives a test pulse: the pulse, and the point it comes out at.
fn given(doc: &Document) -> impl Iterator<Item = (TestPulse, Option<ConnectionPointId>)> + '_ {
    doc.devices().keys().flat_map(|c| said(doc, *c)).filter(|(_, u, _)| *u == PulseUse::Gives).map(|(p, _, t)| (p, t))
}

/// The pulses of the project, to pick one of: those an output gives, then those a potential names.
pub fn known(doc: &Document) -> BTreeSet<TestPulse> {
    let named = doc.settings().wiring.potentials.iter().filter_map(|p| p.test_pulse.clone());
    given(doc).map(|(p, _)| p).chain(named).collect()
}

/// Every name a point, a channel or a potential says of a pulse, given or expected.
pub fn names(doc: &Document) -> BTreeSet<String> {
    let named = doc.settings().wiring.potentials.iter().filter_map(|p| p.test_pulse.as_ref()).map(|p| p.name.to_string());
    doc.devices().keys().flat_map(|c| said(doc, *c)).map(|(p, ..)| p.name.to_string()).chain(named).collect()
}

/// The pulses that outputs drawn on the nets of potential `p` give: with one, the potential's own is not read.
pub fn drawn_on(doc: &Document, p: PotentialId) -> BTreeSet<TestPulse> {
    let conn = doc.connectivity();
    let on = |t: ConnectionPointId| {
        let net = conn.net_of(&Node::ConnectionPoint(t)).and_then(|n| conn.net(n));
        net.and_then(|net| ecad_model::connectivity::wiring::net_potential(doc, net).id) == Some(p)
    };
    given(doc).filter(|(_, t)| t.is_some_and(on)).map(|(pulse, _)| pulse).collect()
}
