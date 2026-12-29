//! The sensors that give a value as a signal.
//!
//! # Semantics
//! - **What it gives** is its typed output signal. With none typed, or one of the person's own, nobody knows what is on its wires
//!   ([`Unknown::Signal`]). IO-Link is not tried ([`Unknown::NotTried`]).
//! - **Two points**, one marked + and one -, are a sensor its loop feeds. It gives a current: a voltage needs a supply beside it.
//! - **A supply of its own** is a point marked + and one marked -. A single other point is its signal, which goes back by the -. Two others
//!   are its signal when they are marked + and - themselves; the four are told apart by the side set on them (output). Anything else is
//!   [`Unknown::Points`]: which point is which is never taken from a name.
//! - **A thermometer** has all its points on its element. A plain symbol does not mark which is +, so one the wrong way round is not seen.
//! - The contacts of such a sensor move with nothing the simulation has ([`Unknown::Contact`]).

use ecad_model::objects::devices::Sensor;
use ecad_model::objects::plc::{AnalogSignal, Signal};

use super::*;
use crate::circuits::simulation::model::{Probe, Transmitter, Wired};
use crate::circuits::simulation::signals::{Carries, Span, carries};

impl Drawn<'_, '_> {
    pub(super) fn transmitter(&self, s: &Sensor) -> (Device, Option<String>) {
        let mut unknown = Vec::new();
        // A contact drawn with it is told in the same words as any that is not known.
        unknown.extend(self.symbols.iter().any(|s| self.is_contact(s)).then_some(Unknown::Contact));
        let signal = match &s.signal {
            Some(Signal::AnalogIn(signal)) => signal,
            Some(Signal::IoLink | Signal::Position(_) | Signal::Measurement(_)) => return self.nothing(unknown, Unknown::NotTried),
            Some(Signal::DigitalIn(_) | Signal::DigitalOut(_) | Signal::AnalogOut(_)) | None => return self.nothing(unknown, Unknown::Signal),
        };
        let (Some(carries), Some(takes)) = (carries(signal), Span::of_sensor(signal, s.range.as_ref())) else {
            return self.nothing(unknown, Unknown::Signal);
        };
        let wired = match carries {
            Carries::Temperature => self.thermometer(),
            Carries::Current | Carries::Voltage => self.by_wires(signal, s.supply, &mut unknown),
        };
        match wired {
            Some(wired) => self.whole(Some(Kind::Transmitter(Transmitter { signal: signal.clone(), takes, wired })), Vec::new(), unknown),
            None => self.nothing(Vec::new(), Unknown::Points),
        }
    }

    /// It lets nothing through, for want of `why`.
    pub(super) fn nothing(&self, mut unknown: Vec<Unknown>, why: Unknown) -> (Device, Option<String>) {
        unknown.push(why);
        self.whole(None, Vec::new(), unknown)
    }

    fn thermometer(&self) -> Option<Wired> {
        let own = self.own_points();
        let marked = if let [_, _] = own[..] { self.marked(&own) } else { None };
        let points: Vec<Point> = self.source.all(marked.as_ref().map_or(own.as_slice(), |pair| pair)).collect();
        (points.len() > 1).then_some(Wired::Thermometer(Probe { points, marked: marked.is_some() }))
    }

    fn by_wires(&self, signal: &AnalogSignal, supply: Option<RatedVoltage>, unknown: &mut Vec<Unknown>) -> Option<Wired> {
        let own = self.own_points();
        let volts = Volts::rated(supply);
        if own.len() == 2 {
            if carries(signal) != Some(Carries::Current) {
                return None;
            }
            let ends = self.source.both(self.marked(&own)?)?;
            unknown.extend(volts.size.is_none().then_some(Unknown::Volts));
            return Some(Wired::Loop(Feed { ends, rated: Rated { volts: volts.size, dc: volts.dc, amps: None } }));
        }
        let is_output = |t: &ConnectionPointId| self.source.doc.point_role(*t) == Some(PointRole::Output);
        let (outputs, others): (Vec<_>, Vec<_>) = own.iter().copied().partition(is_output);
        let [plus, minus] = self.marked(&others)?;
        let rest: Vec<ConnectionPointId> = others.into_iter().filter(|t| *t != plus && *t != minus).collect();
        // Where nothing says which is an output, it is what is no supply.
        let ends = match if outputs.is_empty() { rest } else { outputs }.as_slice() {
            [out] => [*out, minus],
            [a, b] => self.marked(&[*a, *b])?,
            _ => return None,
        };
        let (feed, ends) = (self.source.both([plus, minus])?, self.source.both(ends)?);
        Some(Wired::Fed { feed: Feed { ends: feed, rated: self.rated(volts, unknown) }, ends })
    }
}
