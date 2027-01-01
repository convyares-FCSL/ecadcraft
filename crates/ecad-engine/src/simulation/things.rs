//! What a person works and watches of a circuit being tried: how each thing is worked, what it reads, what went wrong, where it is
//! drawn, and a name for it that outlasts the trial.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::cables::words::{conductor_colour_in, wire_colours};
use ecad_electrical::devices::tags;
use ecad_electrical::plc::{channels, edit};
use ecad_electrical::references::devices::classify::connection_point_points;
use ecad_electrical::styles::wire::WireDraws;
use ecad_electrical::symbols::catalogue::of_definition;
use ecad_electrical::symbols::reps;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind};
use ecad_model::naming::words::Word;
use ecad_model::objects::behaviour::{FunctionKind, Springs};
use ecad_model::palette::{Color, Sheet};
use ecad_model::{ConnectionPointId, DeviceId, Form, PageId, PotentialId, Pt, Subject, Wire, WireId};
use ecad_simulation::held::Held;
pub use ecad_simulation::held::Kept;
use ecad_simulation::model::{Kind, Moves, Names, Part, Thing};
use ecad_simulation::names::PositionNames;
use ecad_simulation::read::{Is, Read};
use ecad_simulation::run::{Act, Open, Source, State, Timing};
use ecad_simulation::script::{Block, Step, Wrong, give};
use ecad_simulation::signals::{Beyond, Span, Value};
use ecad_simulation::solve::Drawn;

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

/// The positions of a selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Positions {
    /// The one it stands in, counted from 0.
    pub at: u32,
    pub count: u32,
    pub names: PositionNames,
    /// From which it goes back by itself.
    pub springs: Springs,
}

impl Positions {
    /// What position `at` is called.
    pub fn called(&self, at: u32) -> String {
        self.names.called(at)
    }
}

/// What a thing shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// `coil`: it pulls in and lets go. `positions`: what those of a selector are called.
    Device {
        state: State,
        coil: bool,
        drawn: Option<Drawn>,
        time: Option<Timing>,
        positions: PositionNames,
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
        /// It is beyond the range of its signal.
        beyond: Option<Beyond>,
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

impl Trial {
    /// Every device, channel, mains and wire, in the order of the circuit.
    pub fn things(&self) -> Vec<Thing> {
        let circuit = self.run().circuit();
        let parts = circuit.devices.iter().enumerate().flat_map(|(i, d)| {
            let channels = if let Some(Kind::Card(_)) = d.kind { self.channels(Part(i)) } else { Vec::new() };
            std::iter::once(Thing::Part(Part(i))).chain(channels)
        });
        let wires = circuit.wires.iter().map(|w| Thing::Wire(w.id));
        parts.chain((0..circuit.mains.len()).map(Thing::Mains)).chain(wires).collect()
    }

    fn channels(&self, part: Part) -> Vec<Thing> {
        let Some(d) = self.run().circuit().devices.get(part.0) else { return Vec::new() };
        let Some(Kind::Card(card)) = &d.kind else { return Vec::new() };
        let outputs = d.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some(Thing::Output(part, n)) } else { None });
        let values = card.value_outputs.iter().map(|x| Thing::Output(part, x.channel));
        let inputs = card.inputs.iter().map(|x| x.channel).chain(card.value_inputs.iter().map(|x| x.channel)).map(|n| Thing::Input(part, n));
        let mut all: Vec<Thing> = outputs.chain(values).chain(inputs).collect();
        all.dedup();
        all
    }

    /// What is called `name`, or has the id that `held` has.
    pub fn thing_held(&self, held: &Held) -> Option<Thing> {
        held.thing(&self.named).ok()
    }

    /// Every block of a test for `thing`: the step it makes, or why it does not fit.
    pub fn blocks_for(&self, thing: Thing) -> Vec<(Block, Result<Step, Wrong>)> {
        Block::ALL.iter().map(|block| (*block, block.for_thing(self.run(), &self.named, thing))).collect()
    }

    /// `step` about `thing` ([`give`]).
    ///
    /// # Errors
    /// Such a step does not fit that thing.
    pub fn give(&self, step: &Step, thing: Thing) -> Result<Step, Wrong> {
        give(step, self.run(), &self.named, thing)
    }

    /// What the positions of the selector `part` are called. Empty: the drawing does not say, or it is none.
    fn positions(&self, part: Part) -> PositionNames {
        Names::positions(&self.named, part).cloned().unwrap_or_default()
    }

    /// What the positions are called that `step` turns something to ([`Step::positions`]).
    pub fn positions_of(&self, step: &Step) -> PositionNames {
        step.positions(&self.named)
    }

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
        use ecad_simulation::model::Hand;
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
            Kind::Hand(Hand::Turns { positions, .. }) => {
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
            return Some(Reading::Value { value, forced, beyond: run.beyond(thing) });
        }
        Some(match thing {
            Thing::Part(part) => {
                let kind = run.circuit().devices.get(part.0)?.kind.as_ref();
                let coil = matches!(kind, Some(Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_)));
                Reading::Device { state: run.state(part)?, coil, drawn: run.drawn(part), time: run.timing(part), positions: self.positions(part) }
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

    pub(super) fn cut_wires(&self) -> Vec<WireId> {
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
                        Some(Kind::Drive(_)) => acts.extend([Act::Reset(part), Act::Mend(thing)]),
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
                        | None => acts.push(Act::Mend(thing)),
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

    /// The inputs of PLC cards that a person has read something.
    fn forced(&self) -> impl Iterator<Item = (Part, u32)> {
        let run = self.run();
        let devices = run.circuit().devices.iter().enumerate();
        let cards = devices.filter_map(|(at, device)| if let Some(Kind::Card(card)) = &device.kind { Some((Part(at), card)) } else { None });
        let inputs = cards.flat_map(|(part, card)| {
            let digital = card.inputs.iter().map(|input| input.channel);
            digital.chain(card.value_inputs.iter().map(|input| input.channel)).map(move |channel| (part, channel))
        });
        inputs.filter(|(part, channel)| run.forced(*part, *channel).is_some() || run.forced_to(*part, *channel).is_some())
    }

    /// Whether an input of a PLC card is forced.
    pub fn is_forcing(&self) -> bool {
        self.forced().next().is_some()
    }

    /// Lets go of every input of a PLC card that is forced: each reads its signal again.
    ///
    /// # Errors
    /// While a test runs.
    pub fn release_all(&mut self) -> Result<(), NotDone> {
        let forced: Vec<(Part, u32)> = self.forced().collect();
        forced.into_iter().try_for_each(|(device, channel)| self.act(Act::Force { device, channel, value: None }))
    }

    /// `thing` as it is kept for the next trial.
    pub fn kept(&self, thing: Thing) -> Option<Kept> {
        self.named.id(thing)
    }

    /// The thing `kept` stands for. `None`: the drawing has it no more.
    pub fn thing_of(&self, kept: &Kept) -> Option<Thing> {
        self.named.with_id(kept)
    }
}

impl Project {
    /// What `thing` of the circuit `trial` does in the plant, as the drawing says it: a device's description, a channel's. Blank when it says nothing.
    pub fn trial_words(&self, trial: &Trial, thing: Thing) -> String {
        let doc = self.ledger.document();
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

    /// The positions of a selector, as the trial works it. `None`: it is none.
    ///
    /// # Semantics
    /// One of two that stays is a switch, and counts where it is drawn as a selector or its positions have names.
    pub fn trial_positions(&self, trial: &Trial, thing: Thing) -> Option<Positions> {
        use ecad_simulation::model::Hand;
        let Thing::Part(part) = thing else { return None };
        let doc = self.ledger.document();
        let device = trial.run().circuit().devices.get(part.0)?;
        let (count, at, springs, turns) = match (device.kind.as_ref()?, trial.run().state(part)?) {
            (Kind::Hand(Hand::Turns { positions, springs, .. }), State::At { position }) => (*positions, position, springs.clone(), true),
            (Kind::Hand(Hand::Stays), state) => (2, u32::from(state == State::On), Springs::AllStay, false),
            _ => return None,
        };
        let names = trial.positions(part);
        // An emergency stop stays too, and has no positions to speak of; a built-in symbol that stays is never one.
        let is_selector = || {
            let lead = reps::lead(doc, device.id).and_then(|rep| doc.representations().get(&rep));
            let symbol = lead.and_then(|rep| tags::rep_definition(doc, rep)).map(|(symbol, _)| symbol);
            symbol.is_some_and(|symbol| symbol.behaviour.main.kind == Some(FunctionKind::Switch) && of_definition(symbol).is_some())
        };
        (turns || !names.is_empty() || is_selector()).then_some(Positions { at, count, names, springs })
    }

    /// Where `thing` of the circuit `trial` is drawn: its main symbol, on `near` when that is not told or drawn there.
    pub fn trial_place(&self, trial: &Trial, thing: Thing, near: Option<PageId>) -> Option<(PageId, Pt)> {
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

    /// Where `thing` is drawn for a page that names it: as [`Project::trial_place`], of a channel with no place of its own its card, and of a mains
    /// the first wire on one of its lines.
    pub fn thing_place(&self, trial: &Trial, thing: Thing) -> Option<(PageId, Pt)> {
        self.trial_place(trial, thing, None).or_else(|| match thing {
            Thing::Output(part, _) | Thing::Input(part, _) => self.trial_place(trial, Thing::Part(part), None),
            Thing::Mains(mains) => {
                let lines = &trial.run().circuit().mains.get(mains)?.lines;
                let first = lines.first()?.potential;
                let on_it = |(id, w): (&WireId, &Wire)| (w.potential == Some(first)).then_some(*id);
                let wires: BTreeSet<WireId> = self.ledger.document().wires().iter().filter_map(on_it).collect();
                let ends = trial.run().circuit().wires.iter().filter(|w| wires.contains(&w.id)).flat_map(|w| w.ends);
                let points = points_at(&trial.read, ends);
                let (page, _) = self.point_place(&points, None)?;
                // Of several on that page the one a reader comes to first: the highest, then the one at the left.
                let on_page = points.iter().filter_map(|t| connection_point_position(self.ledger.document(), page, *t));
                on_page.min_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x))).map(|at| (page, at))
            }
            Thing::Part(_) | Thing::Wire(_) => None,
        })
    }

    /// Where what is open is drawn: the contact itself, on `near` when it is there.
    pub fn trial_open_place(&self, open: Open, near: Option<PageId>) -> Option<(PageId, Pt)> {
        let trial = self.trial()?;
        match open {
            Open::Wire(wire) => self.trial_place(trial, Thing::Wire(wire), near),
            Open::Way { device, way } => {
                let ends = trial.run().circuit().devices.get(device.0)?.ways.get(way)?.ends;
                let points = points_at(&trial.read, ends.into_iter());
                self.point_place(&points, near).or_else(|| self.trial_place(trial, Thing::Part(device), near))
            }
            Open::NotKnown(device) => self.trial_place(trial, Thing::Part(device), near),
        }
    }

    /// A connection point by name: `-X1:4`, of an arrow `→24V`.
    pub fn trial_point_name(&self, t: ConnectionPointId) -> String {
        let doc = self.ledger.document();
        let Some(point) = doc.connection_points().get(&t) else { return String::new() };
        if let Some(arrow) = point.owner.aid() {
            return format!("\u{2192}{}", ecad_electrical::continuations::display_name(doc, arrow));
        }
        let tag = point.device().map(|device| tags::tag_words(doc, device)).unwrap_or_default();
        format!("{tag}:{}", ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(doc, t))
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
            let Some(colours) = conductor_colour_in(doc, &draws, *id).and_then(|code| wire_colours(doc.colours(), &code, sheet)) else { continue };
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
        let goes_out = |p: &&PotentialDef| p.may_feed() || p.kind == Some(PotentialKind::Neutral);
        doc.settings().wiring.potentials.iter().filter(goes_out).map(|p| p.id).filter(|p| used.contains(p)).collect()
    }
}

fn points_at(read: &Read, of: impl Iterator<Item = usize>) -> Vec<ConnectionPointId> {
    of.filter_map(|p| if let Some(Is::Point(t)) = read.points.get(p) { Some(*t) } else { None }).collect()
}
