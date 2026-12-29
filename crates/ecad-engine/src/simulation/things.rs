//! What a person works and watches of a circuit being tried: how each thing is worked, what it reads, what went wrong, where it is
//! drawn, and a name for it that outlasts the trial.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::cables::words::{conductor_colour_in, wire_colours};
use ecad_electrical::circuits::simulation::model::{Kind, Moves, Names, Part, Thing};
use ecad_electrical::circuits::simulation::read::{Is, Read};
use ecad_electrical::circuits::simulation::run::{About, Act, Open, Source, State, Timing, What};
use ecad_electrical::circuits::simulation::signals::{Span, Value};
use ecad_electrical::circuits::simulation::solve::Drawn;
use ecad_electrical::devices::tags;
use ecad_electrical::plc::{channels, edit};
use ecad_electrical::references::devices::classify::connection_point_points;
use ecad_electrical::styles::wire::WireDraws;
use ecad_electrical::symbols::reps;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind};
use ecad_model::palette::{Color, Sheet};
use ecad_model::{ConnectionPointId, DeviceId, Form, PageId, PotentialId, Pt, Subject, WireId};
use serde::{Deserialize, Serialize};

use super::{NotDone, Refused, Trial};
use crate::project::Project;

/// How a person works a thing.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// It stays as it is put: a disconnect, a switch, a sensor, an output of a PLC.
    Toggle { on: bool },
    /// It trips too. `on`: how it is switched; `None` for one that cannot be, an overload relay.
    Breaker { on: Option<bool>, tripped: bool },
    /// It springs back when it is let go.
    Hold { held: bool },
    /// It turns through so many positions, counted from 0.
    Turn { at: u32, positions: u32 },
    /// It is set to a value: a sensor that gives one, an analogue output.
    Value { at: f64, takes: Span },
}

/// What a thing shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// `coil`: it pulls in and lets go.
    Device {
        state: State,
        coil: bool,
        drawn: Option<Drawn>,
        time: Option<Timing>,
    },
    /// A channel of a PLC card. `forced`: a person says what it reads.
    Channel {
        on: bool,
        forced: bool,
    },
    /// What a sensor or an analogue output gives, or an analogue input reads. `forced`: a person says what it reads.
    Value {
        value: Value,
        forced: bool,
    },
    Wire {
        volts: f64,
        amps: f64,
        complete: bool,
        cut: bool,
    },
    Mains {
        there: bool,
    },
}

/// Something that went wrong and still is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trouble {
    pub thing: Thing,
    pub what: Happened,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Happened {
    ByItself(What),
    /// A person tripped it.
    Tripped,
    /// A person burnt it out.
    BurntOut,
}

/// A thing by what the project keeps of it, so that the next trial finds it again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kept {
    Device {
        device: DeviceId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Output {
        device: DeviceId,
        channel: u32,
    },
    Input {
        device: DeviceId,
        channel: u32,
    },
    Wire(WireId),
    /// By the potential of its first line.
    Mains(PotentialId),
}

impl Trial {
    /// What `thing` is called on the drawing.
    pub fn name(&self, thing: Thing) -> String {
        self.named.name(thing)
    }

    /// How a person works `thing`. `None`: there is no way to, but to make a fault in it.
    pub fn control(&self, thing: Thing) -> Option<Control> {
        if let (Some(at), Some(takes)) = (self.run().set_to(thing), self.takes(thing)) {
            return Some(Control::Value { at, takes });
        }
        let part = match thing {
            Thing::Part(part) => part,
            Thing::Output(part, channel) => return self.run().output(part, channel).map(|on| Control::Toggle { on }),
            Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => return None,
        };
        use ecad_electrical::circuits::simulation::model::Hand;
        let device = self.run().circuit().devices.get(part.0)?;
        let state = self.run().state(part)?;
        let on = state == State::On;
        match device.kind.as_ref()? {
            Kind::Disconnect | Kind::Sensor | Kind::FedSensor(_) => Some(Control::Toggle { on }),
            Kind::Breaker(_) => {
                let switches = device.ways.iter().any(|w| w.moves == Moves::WithDevice);
                Some(Control::Breaker { on: switches.then_some(on), tripped: state == State::Tripped })
            }
            Kind::Hand(Hand::SpringsBack) => Some(Control::Hold { held: on }),
            Kind::Hand(Hand::Stays) => Some(Control::Toggle { on }),
            Kind::Hand(Hand::Turns { positions }) => {
                Some(Control::Turn { at: if let State::At { position } = state { position } else { 0 }, positions: *positions })
            }
            Kind::Drive(_) => Some(Control::Breaker { on: None, tripped: state == State::Tripped }),
            Kind::Passthrough
            | Kind::Release(_)
            | Kind::Coil(_)
            | Kind::Impulse(_)
            | Kind::Latching(_)
            | Kind::Timer(_)
            | Kind::SafetyRelay(_)
            | Kind::Card(_)
            // Its value is what is worked.
            | Kind::Transmitter(_)
            | Kind::Supply(_)
            | Kind::Load(_) => None,
        }
    }

    /// Whether `thing` answers to what a person does: a coil, a load, an input of a PLC. A sensor is worked, and answers to nothing.
    pub fn answers(&self, thing: Thing) -> bool {
        let part = match thing {
            Thing::Part(part) => part,
            Thing::Input(..) => return true,
            Thing::Output(..) | Thing::Wire(_) | Thing::Mains(_) => return false,
        };
        match self.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()) {
            Some(Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_) | Kind::SafetyRelay(_) | Kind::Load(_)) => true,
            Some(Kind::Release(_) | Kind::Drive(_)) => true,
            Some(
                Kind::Passthrough
                | Kind::Disconnect
                | Kind::Breaker(_)
                | Kind::Hand(_)
                | Kind::Sensor
                | Kind::FedSensor(_)
                | Kind::Transmitter(_)
                | Kind::Card(_)
                | Kind::Supply(_),
            )
            | None => false,
        }
    }

    /// What `thing` shows now. `None`: the circuit has no such thing.
    pub fn reading(&self, thing: Thing) -> Option<Reading> {
        let run = self.run();
        if let Some(value) = run.value(thing) {
            let forced = matches!(thing, Thing::Input(part, channel) if run.forced_to(part, channel).is_some());
            return Some(Reading::Value { value, forced });
        }
        Some(match thing {
            Thing::Part(part) => {
                let kind = run.circuit().devices.get(part.0)?.kind.as_ref();
                let coil = matches!(kind, Some(Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_)));
                Reading::Device { state: run.state(part)?, coil, drawn: run.drawn(part), time: run.timing(part) }
            }
            Thing::Output(part, channel) => Reading::Channel { on: run.output(part, channel)?, forced: false },
            Thing::Input(part, channel) => Reading::Channel { on: run.input(part, channel)?, forced: run.forced(part, channel).is_some() },
            Thing::Wire(id) => {
                let current = run.wire(id)?;
                let ends = run.circuit().wires.iter().find(|w| w.id == id)?.ends;
                let volts = ends.into_iter().map(|p| run.volts(p).size()).fold(0.0, f64::max);
                Reading::Wire { volts, amps: current.amps(), complete: current.complete, cut: run.is_cut(id) }
            }
            Thing::Mains(mains) => {
                run.circuit().mains.get(mains)?;
                Reading::Mains { there: run.has_mains(mains) }
            }
        })
    }

    /// What is wrong now: what opened or broke before the rest, and the newest of each first.
    pub fn troubles(&self) -> Vec<Trouble> {
        let of = |about: About| match about {
            About::Device(part) => Thing::Part(part),
            About::Wire(wire) => Thing::Wire(wire),
            About::Mains(mains) => Thing::Mains(mains),
        };
        let mut out: Vec<Trouble> =
            self.run().notices().iter().rev().map(|n| Trouble { thing: of(n.about), what: Happened::ByItself(n.what) }).collect();
        let said: BTreeSet<Thing> = out.iter().map(|t| t.thing).collect();
        for i in 0..self.run().circuit().devices.len() {
            let thing = Thing::Part(Part(i));
            let what = match self.run().state(Part(i)) {
                Some(State::Tripped) => Happened::Tripped,
                Some(State::Broken) => Happened::BurntOut,
                Some(
                    State::Unknown
                    | State::Joined
                    | State::Off
                    | State::On
                    | State::PulledIn
                    | State::Lit
                    | State::Working
                    | State::Turning { .. }
                    | State::Jammed
                    | State::At { .. }
                    | State::WaitsForReset
                    | State::WaitsForFeedback
                    | State::WaitsForChannel,
                )
                | None => continue,
            };
            if !said.contains(&thing) {
                out.push(Trouble { thing, what });
            }
        }
        let is_open = |t: &Trouble| match t.thing {
            Thing::Part(part) => matches!(self.run().state(part), Some(State::Tripped | State::Broken)),
            Thing::Mains(mains) => !self.run().has_mains(mains),
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) => false,
        };
        out.sort_by_key(|t| !is_open(t));
        out
    }

    /// What feeds the circuit, each mains and each device that makes a supply, and whether it is there.
    pub fn sources(&self) -> Vec<(Thing, bool)> {
        let mains = (0..self.run().circuit().mains.len()).map(|m| (Thing::Mains(m), self.run().has_mains(m)));
        let devices = self.run().circuit().devices.iter().enumerate();
        let supplies = devices.filter(|(_, d)| matches!(d.kind, Some(Kind::Supply(_)))).map(|(i, _)| Part(i));
        mains.chain(supplies.map(|p| (Thing::Part(p), !self.lost.contains(&Source::Supply(p))))).collect()
    }

    /// Takes a supply away, or gives it back.
    ///
    /// # Errors
    /// As [`Trial::act`]; `thing` feeds nothing.
    pub fn lose(&mut self, thing: Thing, is_lost: bool) -> Result<(), NotDone> {
        let source = match thing {
            Thing::Mains(mains) => Source::Mains(mains),
            Thing::Part(part) => Source::Supply(part),
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) => return Err(Refused::NotThisKind.into()),
        };
        self.act(if is_lost { Act::Lose(source) } else { Act::GiveBack(source) })
    }

    /// Whether [`Trial::mend_all`] has something to put right.
    pub fn is_faulty(&self) -> bool {
        !self.cut_wires().is_empty() || !self.failed.is_empty() || !self.lost.is_empty() || !self.stopped().is_empty()
    }

    fn cut_wires(&self) -> Vec<WireId> {
        self.run().circuit().wires.iter().map(|w| w.id).filter(|w| self.run().is_cut(*w)).collect()
    }

    /// What tripped, shut down, broke or jammed.
    fn stopped(&self) -> Vec<Thing> {
        let parts = (0..self.run().circuit().devices.len()).map(Part);
        let parts = parts.filter(|p| matches!(self.run().state(*p), Some(State::Tripped | State::Broken | State::Jammed)));
        let mains = (0..self.run().circuit().mains.len()).filter(|m| !self.run().has_mains(*m));
        parts.map(Thing::Part).chain(mains.map(Thing::Mains)).collect()
    }

    /// Puts right all that was made wrong or went wrong: wires, devices and supplies are whole again, and what tripped is on.
    pub fn mend_all(&mut self) {
        // What one of these has already put right refuses the next, and that is no harm.
        let mut acts: Vec<Act> = self.cut_wires().into_iter().map(Act::MendWire).collect();
        acts.extend(self.failed.iter().copied().map(Act::Mend));
        acts.extend(self.lost.iter().copied().map(Act::GiveBack));
        for thing in self.stopped() {
            match thing {
                Thing::Part(part) => {
                    let kind = self.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref());
                    match kind {
                        Some(Kind::Breaker(_)) => acts.extend([Act::Reset(part), Act::Switch { device: part, on: true }]),
                        Some(Kind::Supply(_)) => acts.push(Act::GiveBack(Source::Supply(part))),
                        Some(Kind::Drive(_)) => acts.extend([Act::Reset(part), Act::Mend(part)]),
                        Some(
                            Kind::Passthrough
                            | Kind::Disconnect
                            | Kind::Hand(_)
                            | Kind::Sensor
                            | Kind::FedSensor(_)
                            | Kind::Transmitter(_)
                            | Kind::Coil(_)
                            | Kind::Impulse(_)
                            | Kind::Latching(_)
                            | Kind::Timer(_)
                            | Kind::SafetyRelay(_)
                            | Kind::Card(_)
                            | Kind::Load(_)
                            | Kind::Release(_),
                        )
                        | None => acts.push(Act::Mend(part)),
                    }
                }
                Thing::Mains(mains) => acts.push(Act::GiveBack(Source::Mains(mains))),
                Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) => {}
            }
        }
        for act in acts {
            let _ = self.act(act);
        }
    }

    /// `thing` as it is kept for the next trial.
    pub fn kept(&self, thing: Thing) -> Option<Kept> {
        let device = |part: Part| self.run().circuit().devices.get(part.0).map(|d| d.id);
        Some(match thing {
            Thing::Part(part) => Kept::Device { device: device(part)?, part: self.read.part_of(part.0).map(str::to_string) },
            Thing::Output(part, channel) => Kept::Output { device: device(part)?, channel },
            Thing::Input(part, channel) => Kept::Input { device: device(part)?, channel },
            Thing::Wire(wire) => Kept::Wire(wire),
            Thing::Mains(mains) => Kept::Mains(self.run().circuit().mains.get(mains)?.lines.first()?.potential),
        })
    }

    /// The thing `kept` stands for. `None`: the drawing has it no more.
    pub fn thing_of(&self, kept: &Kept) -> Option<Thing> {
        let parts = |device: &DeviceId| self.read.devices_of(*device).iter().copied();
        let found = match kept {
            Kept::Device { device, part } => Thing::Part(Part(parts(device).find(|i| self.read.part_of(*i) == part.as_deref())?)),
            Kept::Output { device, channel } => parts(device).map(|i| Thing::Output(Part(i), *channel)).find(|t| self.reading(*t).is_some())?,
            Kept::Input { device, channel } => parts(device).map(|i| Thing::Input(Part(i), *channel)).find(|t| self.reading(*t).is_some())?,
            Kept::Wire(wire) => Thing::Wire(*wire),
            Kept::Mains(p) => {
                let is_it = |m: &ecad_electrical::circuits::simulation::model::Mains| m.lines.first().is_some_and(|l| l.potential == *p);
                Thing::Mains(self.run().circuit().mains.iter().position(is_it)?)
            }
        };
        self.reading(found).map(|_| found)
    }
}

impl Project {
    /// What `thing` does in the plant, as the drawing says it: a device's description, a channel's. Blank when it says nothing.
    pub fn trial_words(&self, thing: Thing) -> String {
        let (doc, Some(trial)) = (self.ledger.document(), self.trial()) else { return String::new() };
        let device = |part: Part| trial.run().circuit().devices.get(part.0).map(|d| d.id);
        let words = match thing {
            Thing::Part(part) => device(part).map(|d| tags::description(doc, d)),
            Thing::Output(part, n) | Thing::Input(part, n) => device(part).and_then(|d| {
                let channel = edit::slot_of(doc, d)?.channel(n.saturating_sub(channels::first_number(doc, d)))?;
                channel.text.as_ref().map(ToString::to_string).or_else(|| channel.plc_variable.as_ref().map(ToString::to_string))
            }),
            Thing::Wire(_) => None,
            Thing::Mains(mains) => trial.run().circuit().mains.get(mains).map(|m| {
                let names = m.lines.iter().map(|l| doc.settings().wiring.potential_name(l.potential));
                names.collect::<Vec<_>>().join(", ")
            }),
        };
        words.unwrap_or_default()
    }

    /// Where `thing` is drawn: its main symbol, on `near` when that is not told or drawn there.
    pub fn trial_place(&self, thing: Thing, near: Option<PageId>) -> Option<(PageId, Pt)> {
        let trial = self.trial()?;
        let circuit = trial.run().circuit();
        let points: Vec<ConnectionPointId> = match thing {
            Thing::Part(part) => return self.symbol_place(circuit.devices.get(part.0)?.id, near),
            Thing::Output(part, n) => {
                let ways = &circuit.devices.get(part.0)?.ways;
                let own = |p: &usize| ways.iter().filter(|w| w.ends.contains(p)).count() == 1;
                let of = ways.iter().filter(|w| w.moves == Moves::Channel(n)).flat_map(|w| w.ends);
                points_at(&trial.read, of.filter(own))
            }
            Thing::Input(part, n) => {
                let Some(Kind::Card(card)) = &circuit.devices.get(part.0)?.kind else { return None };
                points_at(&trial.read, card.inputs.iter().filter(|i| i.channel == n).flat_map(|i| i.ends))
            }
            Thing::Wire(id) => points_at(&trial.read, circuit.wires.iter().filter(|w| w.id == id).flat_map(|w| w.ends)),
            Thing::Mains(_) => return None,
        };
        self.point_place(&points, near)
    }

    /// Where what is open is drawn: the contact itself, on `near` when it is there.
    pub fn trial_open_place(&self, open: Open, near: Option<PageId>) -> Option<(PageId, Pt)> {
        match open {
            Open::Wire(wire) => self.trial_place(Thing::Wire(wire), near),
            Open::Way { device, way } => {
                let trial = self.trial()?;
                let ends = trial.run().circuit().devices.get(device.0)?.ways.get(way)?.ends;
                let points = points_at(&trial.read, ends.into_iter());
                self.point_place(&points, near).or_else(|| self.trial_place(Thing::Part(device), near))
            }
            Open::NotKnown(device) => self.trial_place(Thing::Part(device), near),
        }
    }

    /// What is open, by name: a contact with its two points (`-K1 13-14`), a wire by its ends.
    pub fn trial_open_name(&self, open: Open) -> String {
        let Some(trial) = self.trial() else { return String::new() };
        match open {
            Open::Wire(wire) => trial.name(Thing::Wire(wire)),
            Open::NotKnown(device) => trial.name(Thing::Part(device)),
            Open::Way { device, way } => {
                let name = trial.name(Thing::Part(device));
                let doc = self.ledger.document();
                let ends = trial.run().circuit().devices.get(device.0).and_then(|d| d.ways.get(way)).map(|w| w.ends);
                let points = points_at(&trial.read, ends.into_iter().flatten());
                let labels = points.iter().filter_map(|t| doc.connection_points().get(t)?.label.as_ref().map(ToString::to_string));
                let labels = labels.collect::<Vec<_>>().join("-");
                if labels.is_empty() { name } else { format!("{name} {labels}") }
            }
        }
    }

    /// The first page that draws one of `points`, `near` before the others, and where.
    fn point_place(&self, points: &[ConnectionPointId], near: Option<PageId>) -> Option<(PageId, Pt)> {
        let doc = self.ledger.document();
        let pages = near.into_iter().chain(doc.page_order().iter().copied());
        pages.into_iter().find_map(|page| points.iter().find_map(|t| Some((page, connection_point_position(doc, page, *t)?))))
    }

    /// Where `device` is drawn: its main symbol, else one on `near`, else any.
    pub fn symbol_place(&self, device: DeviceId, near: Option<PageId>) -> Option<(PageId, Pt)> {
        let doc = self.ledger.document();
        let head = reps::head(doc, device);
        let of = doc.representations_of(Subject::Device(device)).filter(|(_, r)| !matches!(r.form, Form::Footprint(_)));
        let drawn = of.filter_map(|(id, r)| {
            let points: Vec<Pt> = connection_point_points(doc, device, r).into_iter().map(|(_, p)| p).collect();
            let n = points.len() as f64;
            let middle = points.iter().fold(Pt::new(0.0, 0.0), |a, p| Pt::new(a.x + p.x / n, a.y + p.y / n));
            (n > 0.0).then_some((id, r.page, middle))
        });
        drawn.min_by_key(|(id, page, _)| (Some(*id) != head, Some(*page) != near)).map(|(_, page, at)| (page, at))
    }

    /// The colour the wires of each line potential are drawn in on `sheet`, where the project gives them one that is not plain ink.
    pub fn trial_colours(&self, sheet: &Sheet) -> BTreeMap<PotentialId, Color> {
        let doc = self.ledger.document();
        let draws = WireDraws::new(doc);
        let mut by_wire: BTreeMap<PotentialId, Vec<(Color, usize)>> = BTreeMap::new();
        for (id, w) in doc.wires() {
            let Some(potential) = w.potential else { continue };
            let Some(colours) = conductor_colour_in(doc, &draws, *id).and_then(|code| wire_colours(&code, sheet)) else { continue };
            let of = by_wire.entry(potential).or_default();
            match of.iter_mut().find(|(c, _)| *c == colours.solid) {
                Some((_, n)) => *n += 1,
                None => of.push((colours.solid, 1)),
            }
        }
        by_wire.into_iter().filter_map(|(p, of)| Some((p, of.into_iter().max_by_key(|(_, n)| *n)?.0))).filter(|(_, c)| *c != sheet.ink).collect()
    }

    /// The potentials that carry current out in what is drawn, in the order of the project's table.
    pub fn trial_lines(&self) -> Vec<PotentialId> {
        let doc = self.ledger.document();
        let mut used: BTreeSet<PotentialId> = doc.wires().values().filter_map(|w| w.potential).collect();
        if let Some(trial) = self.trial() {
            used.extend(trial.run().circuit().mains.iter().flat_map(|m| &m.lines).map(|l| l.potential));
        }
        let goes_out = |p: &&PotentialDef| !matches!(p.kind, Some(PotentialKind::Return | PotentialKind::Earth));
        doc.settings().wiring.potentials.iter().filter(goes_out).map(|p| p.id).filter(|p| used.contains(p)).collect()
    }
}

fn points_at(read: &Read, of: impl Iterator<Item = usize>) -> Vec<ConnectionPointId> {
    of.filter_map(|p| if let Some(Is::Point(t)) = read.points.get(p) { Some(*t) } else { None }).collect()
}
