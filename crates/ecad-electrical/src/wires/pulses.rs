//! The test pulses said in a project, and those the outputs drawn on a potential give it.

use std::collections::BTreeSet;

use ecad_model::objects::test_pulse::{PulseUse, TestPulse};
use ecad_model::{ConnectionPointId, Document, Node, PotentialId};

/// Every point and channel that gives a test pulse: the pulse, and the points it comes out at. A channel's is its first point; one
/// not drawn has none.
fn given(doc: &Document) -> impl Iterator<Item = (TestPulse, Option<ConnectionPointId>)> + '_ {
    let gives = |p: &&ecad_model::objects::test_pulse::PointPulse| p.pulse_use == PulseUse::Gives;
    let points = doc.connection_points().iter().filter_map(move |(t, x)| {
        let pulse = x.test_pulse.as_ref().filter(gives)?;
        Some((pulse.pulse(x.device()?), Some(*t)))
    });
    let slots = doc.devices().keys().filter_map(|c| Some((*c, crate::plc::edit::slot_of(doc, *c)?)));
    let channels = slots.flat_map(move |(c, slot)| {
        let said: Vec<(u32, TestPulse)> =
            slot.channels().into_iter().filter_map(|(i, ch)| Some((i, ch.test_pulse.as_ref().filter(gives)?.pulse(c)))).collect();
        let drawn = if said.is_empty() { Default::default() } else { crate::plc::channels::points(doc, c) };
        said.into_iter().map(move |(i, p)| (p, drawn.get(&i).and_then(|v| v.first()).map(|(_, t, _)| *t))).collect::<Vec<_>>()
    });
    points.chain(channels)
}

/// The pulses of the project, to pick one of: those an output gives, then those a potential names.
pub fn known(doc: &Document) -> BTreeSet<TestPulse> {
    let named = doc.settings().wiring.potentials.iter().filter_map(|p| p.test_pulse.clone());
    given(doc).map(|(p, _)| p).chain(named).collect()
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
