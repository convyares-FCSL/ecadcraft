//! The drawing as the circuit that is tried, read apart from any trial: what a test and a setup name in it, and what nothing is known of.
//!
//! # Semantics
//! - It is of the project as it was when it was read, whatever is changed after. Whoever keeps it reads it again then.
//! - It is a [`Ground`] for tests: with another supply coming in, or other kinds given, the drawing is read again.

use std::sync::Arc;

use ecad_electrical::circuits::simulation::model::{Circuit, Figures, Kind, Names, Part, Thing, Unknown};
use ecad_electrical::circuits::simulation::names::Named;
use ecad_electrical::circuits::simulation::read::{Assumed, read_given, wrong_kinds};
use ecad_electrical::circuits::simulation::record::{Shown, shown_of};
use ecad_electrical::circuits::simulation::run::Run;
use ecad_electrical::circuits::simulation::script::{Ground, Refusal, Runner, Script, Step, Wrong, steps_for};
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, can_be, held_kinds};
use ecad_electrical::circuits::simulation::setup::{Place, Setup, WrongSetup};
use ecad_electrical::devices::tags;
use ecad_model::connectivity::supply::Supply;
use ecad_model::{DeviceId, Document};

use super::Trial;

/// A drawing read as a circuit.
pub struct Drawn {
    doc: Arc<Document>,
    supply: Option<Supply>,
    /// What a person says devices are.
    kinds: Vec<GivenKind>,
    /// The circuit at rest.
    rest: Trial,
}

/// A thing of a circuit by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub thing: Thing,
    pub name: String,
    /// What it does in the plant, as the drawing says it.
    pub words: String,
}

/// A device nothing is known of: nothing flows through it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grey {
    pub device: DeviceId,
    pub name: String,
    pub words: String,
    /// The symbol it is drawn with.
    pub symbol: String,
    /// What the drawing does not say, and where to say it.
    pub missing: Vec<Unknown>,
    /// A person can say what it does.
    pub can_give: bool,
}

impl std::fmt::Debug for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drawn").field("supply", &self.supply).finish_non_exhaustive()
    }
}

impl Drawn {
    /// `doc` with this supply coming in where it does not say one, and devices of these kinds.
    pub fn new(doc: Arc<Document>, supply: Option<Supply>, kinds: &[GivenKind]) -> Drawn {
        let read = read_given(&doc, &Assumed { incoming: supply }, kinds);
        let named = Named::of(&doc, &read);
        Drawn { rest: Trial::standing(&doc, read, named, Figures::default().into()), doc, supply, kinds: kinds.to_vec() }
    }

    pub(super) fn doc(&self) -> &Document {
        &self.doc
    }

    pub fn names(&self) -> &dyn Names {
        &self.rest.named
    }

    /// The circuit at rest.
    pub fn run(&self) -> &Run {
        self.rest.run()
    }

    /// The circuit at rest, for all that is asked of one that is tried: what a thing is called, how it is kept, what it can show.
    pub fn rest(&self) -> &Trial {
        &self.rest
    }

    /// Every device, channel, wire and mains that a name stands for, in the order of the circuit.
    pub fn things(&self) -> Vec<Listed> {
        let circuit = self.run().circuit();
        let parts = circuit.devices.iter().enumerate().flat_map(|(i, d)| {
            let channels = if let Some(Kind::Card(_)) = d.kind { self.channels(Part(i)) } else { Vec::new() };
            std::iter::once(Thing::Part(Part(i))).chain(channels)
        });
        let wires = circuit.wires.iter().map(|w| Thing::Wire(w.id));
        let mains = (0..circuit.mains.len()).map(Thing::Mains);
        parts.chain(mains).chain(wires).map(|thing| Listed { thing, name: self.rest.named.name(thing), words: self.words(thing) }).collect()
    }

    fn channels(&self, part: Part) -> Vec<Thing> {
        use ecad_electrical::circuits::simulation::model::Moves;
        let Some(d) = self.run().circuit().devices.get(part.0) else { return Vec::new() };
        let Some(Kind::Card(card)) = &d.kind else { return Vec::new() };
        let outputs = d.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some(Thing::Output(part, n)) } else { None });
        let values = card.value_outputs.iter().map(|x| Thing::Output(part, x.channel));
        let inputs = card.inputs.iter().map(|x| x.channel).chain(card.value_inputs.iter().map(|x| x.channel)).map(|n| Thing::Input(part, n));
        let mut all: Vec<Thing> = outputs.chain(values).chain(inputs).collect();
        all.dedup();
        all
    }

    fn words(&self, thing: Thing) -> String {
        let device = match thing {
            Thing::Part(part) => self.run().circuit().devices.get(part.0),
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => None,
        };
        device.map(|d| tags::description(&self.doc, d.id)).unwrap_or_default()
    }

    /// The steps that can be added to a test for `thing`, the best first.
    pub fn steps_for(&self, thing: Thing) -> Vec<Step> {
        steps_for(self.run(), &self.rest.named, thing)
    }

    /// Whether `thing` is a sensor, that can follow a device.
    pub fn is_sensor(&self, thing: Thing) -> bool {
        let Thing::Part(part) = thing else { return false };
        let kind = self.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref());
        matches!(kind, Some(Kind::Sensor | Kind::FedSensor(_) | Kind::Transmitter(_)))
    }

    /// Whether `thing` is a device that is on and off by itself, so that a sensor can follow it.
    pub fn can_be_followed(&self, thing: Thing) -> bool {
        matches!(thing, Thing::Part(_)) && !self.is_sensor(thing) && shown_of(self.run(), thing).contains(&Shown::OnOff)
    }

    /// Each device nothing is known of, once.
    pub fn grey(&self) -> Vec<Grey> {
        let mut out: Vec<Grey> = Vec::new();
        for (i, d) in self.run().circuit().devices.iter().enumerate().filter(|(_, d)| d.kind.is_none()) {
            if let Some(known) = out.iter_mut().find(|g| g.device == d.id) {
                known.missing.extend(d.unknown.iter().filter(|u| !known.missing.contains(u)).copied().collect::<Vec<_>>());
                continue;
            }
            let name = tags::tag_shown_of(&self.doc, d.id).unwrap_or_else(|| self.rest.named.name(Thing::Part(Part(i))));
            let symbol = tags::symbol_name(&self.doc, d.id).unwrap_or_default();
            let missing = d.unknown.clone();
            let can_give = !can_be(&self.doc, d.id).is_empty();
            out.push(Grey { device: d.id, name, words: tags::description(&self.doc, d.id), symbol, missing, can_give });
        }
        out
    }

    /// All that is wrong with this setup on the drawing, each with its place ([`Setup::wrongs`]). The supply and the kinds it leaves open are
    /// those the drawing was read with.
    pub fn wrong_setup(&self, setup: &Setup) -> Vec<(Place, Wrong)> {
        let mut whole = Setup { supply: setup.supply.or(self.supply), ..setup.clone() };
        whole.kinds.extend(self.kinds.iter().filter(|kind| !setup.kinds.iter().any(|own| own.of.is(&kind.of))).cloned());
        whole.wrongs(&mut Beside { drawn: self, other: None })
    }

    /// Whether the circuit takes `script` with `settings` under its own setup.
    ///
    /// # Errors
    /// [`Refusal`] with every step, and every part of the setup, that it does not.
    pub fn check_test(&self, script: &Script, settings: &Setup) -> Result<(), Refusal> {
        let whole = self.over(script, settings);
        self.check_kinds(&whole.setup.kinds)?;
        if (whole.setup.supply, &whole.setup.kinds) != (self.supply, &self.kinds) {
            let other = Drawn::new(self.doc.clone(), whole.setup.supply, &whole.setup.kinds);
            return Runner::new(other.run().circuit(), &Setup::default(), whole, &other.rest.named).map(|_| ());
        }
        Runner::new(self.run().circuit(), &Setup::default(), whole, &self.rest.named).map(|_| ())
    }

    fn check_kinds(&self, kinds: &[GivenKind]) -> Result<(), Refusal> {
        let wrong = wrong_kinds(&self.doc, kinds);
        if wrong.is_empty() { Ok(()) } else { Err(refused_kinds(wrong)) }
    }

    /// Each of `scripts` with the id and the name everything in it has now, with `settings` under its own setup. What is not found stays as
    /// it is. Those with one supply and the same kinds follow each other best: the drawing is read once for them.
    pub fn held(&self, scripts: &[Script], settings: &Setup) -> Vec<Script> {
        let mut on = Beside { drawn: self, other: None };
        scripts.iter().map(|script| script.held_on(&mut on, settings)).collect()
    }

    /// [`Drawn::held`] of a setup alone.
    pub fn held_setup(&self, setup: &Setup) -> Setup {
        setup.held_on(&mut Beside { drawn: self, other: None })
    }

    /// `script` with `settings` under its own setup.
    pub fn over(&self, script: &Script, settings: &Setup) -> Script {
        Script { setup: script.setup.over(settings, &self.rest.named), ..script.clone() }
    }
}

/// A refusal of kinds that are given, each with its place among them.
pub fn refused_kinds(wrong: Vec<(usize, Wrong)>) -> Refusal {
    Refusal::Setup(wrong.into_iter().map(|(place, why)| WrongSetup { at: Place::Kind(place).to_string(), why }).collect())
}

/// A drawing that stays as it was read: with another supply or other kinds it is read again beside it.
struct Beside<'d> {
    drawn: &'d Drawn,
    other: Option<Drawn>,
}

impl Ground for Beside<'_> {
    fn with(&mut self, supply: Option<Supply>, kinds: &[GivenKind]) -> (&Circuit, &dyn Names) {
        let is_so = |of: &Drawn| supply == of.supply && kinds == of.kinds;
        if !is_so(self.drawn) && !self.other.as_ref().is_some_and(is_so) {
            self.other = Some(Drawn::new(self.drawn.doc.clone(), supply, kinds));
        }
        let on = self.other.as_ref().filter(|other| is_so(other)).unwrap_or(self.drawn);
        (on.run().circuit(), &on.rest.named)
    }

    fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
        self.drawn.wrong_kinds(kinds)
    }

    fn held_kinds(&self, kinds: &[GivenKind]) -> Vec<GivenKind> {
        held_kinds(&self.drawn.doc, kinds)
    }
}

impl Ground for Drawn {
    fn with(&mut self, supply: Option<Supply>, kinds: &[GivenKind]) -> (&Circuit, &dyn Names) {
        if supply != self.supply || kinds != self.kinds {
            *self = Drawn::new(self.doc.clone(), supply, kinds);
        }
        (self.run().circuit(), &self.rest.named)
    }

    fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
        wrong_kinds(&self.doc, kinds)
    }

    fn held_kinds(&self, kinds: &[GivenKind]) -> Vec<GivenKind> {
        held_kinds(&self.doc, kinds)
    }
}
