//! A trial joined to a PLC: the drawing plays the machine for a real program.
//!
//! # Semantics
//! - **Joined by name.** Each PLC channel has a variable in the project ([`channels`]). What an input of the PLC reads in the circuit is written
//!   to its variable, as it is forced where it is; what the program gives is set on the output, as a click does. That happens once in each call
//!   of [`Trial::advance`], and in each step. An analogue value goes over a [`scale`].
//! - An analogue input with no value, as on a card without its supply, is 0 in the PLC. A thermometer whose wire is broken reads a tenth of
//!   its range over the high end, one that is shorted as much under the low end.
//! - The names are checked at each connection, so another program or another type of a variable needs nothing of a person.
//! - **An output that the PLC works a person can't** ([`NotDone::PlcWorks`]). One whose variable the PLC does not have stays the person's. A
//!   fault can be made in both, and stays until it is mended.
//! - **The PLC has stopped:** its outputs are off in the circuit, which goes on. When it runs again they are as it gives them.
//! - **The link is lost:** everything stays as it was on both sides, and the circuit goes on. The link comes back by itself.
//! - **The trial is paused, or a test drives it:** nothing goes over the link, and everything stays as it was on both sides.
//! - **The end** is [`Trial::leave_plc`], and just so the end of the trial, however it ends. The outputs are off in the circuit and the
//!   person's again, and every input that was written is 0 or FALSE in the PLC, in a last round beside the window that has [`LAST_ROUND`].
//!   [`Project::plc_ending`] tells how it went. A program that closes waits for it ([`Ending::wait`]), as its threads end with it.
//! - **How fast the PLC goes** is measured where it tells its cycles. A trial that matches it ([`Trial::match_plc_speed`]) goes as fast as it was
//!   measured, within [`SPEEDS`], and stands while the program does, as at a breakpoint. While no speed is known, also of a PLC that stopped
//!   or is lost, it goes at its own.
//! - What the app shows is told as data ([`LinkState`], [`Now`]).
//!
//! Excluded: talking to a PLC (`ecad-plc-link`), the way to one, which whoever joins it brings, and the person's yes to its address.
//!
//! [`NotDone::PlcWorks`]: super::NotDone::PlcWorks

pub mod channels;
pub mod scale;
pub mod suggest;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_plc_link::address::Approved;
use ecad_plc_link::pace::Pace;
use ecad_plc_link::plan::{LeftOut, Plan, PlanFault, Sending, Timing};
use ecad_plc_link::plc::{Assignment, PlcDriver, PlcState, Trouble, Variable, Wanted};
use ecad_plc_link::session::{End, Ending, Latest, NoThread, Session, Standing};
use ecad_plc_link::time::Time;
use ecad_plc_link::value::{Value, ValueType};
use ecad_simulation::held::Kept;
use ecad_simulation::model::Thing;
use ecad_simulation::run::{Act, Run};
use ecad_simulation::signals::{Side, Span};

use super::{SPEEDS, Trial};
use crate::project::Project;
use channels::{Direction, PlcChannel, Stands, key, rows};
use scale::Scale;

/// How long the last round may take before it is given up.
pub const LAST_ROUND: Duration = Duration::from_secs(5);

/// How far beyond its range a thermometer reads that is broken or shorted, as a part of the range.
const PROBE_FAILED: f64 = 0.1;

/// What a trial is joined with.
pub struct Join {
    /// The way to the PLC.
    pub driver: Box<dyn PlcDriver>,
    /// The PLC a person said yes to.
    pub to: Approved,
    /// The scales of a person's own, for some of the analogue channels.
    pub scales: BTreeMap<Kept, Scale>,
    pub timing: Timing,
    pub time: Box<dyn Time>,
}

impl Join {
    /// With no scale of one's own, the usual timing and the clock of the computer.
    pub fn new(driver: Box<dyn PlcDriver>, to: Approved) -> Join {
        Join { driver, to, scales: BTreeMap::new(), timing: Timing::default(), time: Box::new(Clock(Instant::now())) }
    }
}

/// The clock of the computer.
struct Clock(Instant);

impl Time for Clock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// Why a trial was not joined.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotJoined {
    #[error("No simulation runs.")]
    NoTrial,
    #[error(transparent)]
    Plan(#[from] PlanFault),
    #[error(transparent)]
    NoThread(#[from] NoThread),
}

/// How the link stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkState {
    /// It has not worked yet. `trouble`: the last go failed, and it tries again.
    Connecting {
        trouble: Option<Trouble>,
    },
    Working,
    /// The PLC answers, and its program does not run.
    Stopped(PlcState),
    /// It worked, and tries again by itself.
    Lost {
        trouble: Trouble,
        since: Duration,
    },
    /// It stopped by itself.
    Ended(Option<End>),
}

/// The link as the app shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlcStatus {
    pub state: LinkState,
    /// How many channels are joined to a variable now.
    pub joined: usize,
    /// How long the last round took.
    pub took: Option<Duration>,
    /// How fast the PLC goes. `None`: it is not known.
    pub pace: Option<Pace>,
    pub is_matching_speed: bool,
    /// The names that this PLC does not offer, with the reason.
    pub left_out: Vec<LeftOut>,
}

/// What a joined channel has in the PLC.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    pub id: Kept,
    pub value: Value,
    /// The value of an analogue output is beyond the range of its signal, and stops at the end of it in the circuit.
    pub beyond: Option<Side>,
}

/// An input of the PLC.
struct Input {
    id: Kept,
    thing: Thing,
    name: String,
    span: Option<Span>,
    scale: Option<Scale>,
    /// Its type in the PLC, as of the last connection. `None`: it is not joined.
    kind: Option<ValueType>,
    given: Option<Value>,
}

/// An output of the PLC.
struct Output {
    id: Kept,
    thing: Thing,
    name: String,
    span: Option<Span>,
    scale: Option<Scale>,
    gives: Gives,
}

/// What the PLC has for an output.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Gives {
    /// The PLC does not have it: it is the person's.
    Nothing,
    /// The PLC has stopped.
    Off,
    Is(Value),
}

/// A trial's link to a PLC. Dropping it ends it, with a last round.
pub(super) struct Link {
    session: Session,
    inputs: Vec<Input>,
    outputs: Vec<Output>,
    /// The rounds whose answers were taken.
    heard: u64,
    pace: Option<Pace>,
    is_matching: bool,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.session.end(LAST_ROUND);
    }
}

impl Link {
    fn start(channels: &[PlcChannel], join: Join, before: Option<Ending>) -> Result<Link, NotJoined> {
        let Join { driver, to, scales, timing, time } = join;
        let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
        // By the key of the name: the first way it is written, and the types it may have.
        let (mut writes, mut reads): (BTreeMap<String, Wanted>, BTreeMap<String, Wanted>) = Default::default();
        for row in rows(channels, None).into_iter().filter(|row| row.stands == Stands::NotChecked) {
            let PlcChannel { id, direction, variable: Some(name), span, thing: Some(thing), .. } = row.channel.clone() else { continue };
            let list = if direction == Direction::ToPlc { &mut writes } else { &mut reads };
            let wanted = list.entry(key(&name)).or_insert_with(|| Wanted { name, kinds: Vec::new() });
            for kind in row.channel.kinds() {
                if !wanted.kinds.contains(kind) {
                    wanted.kinds.push(*kind);
                }
            }
            let (name, scale) = (wanted.name.clone(), scales.get(&id).copied());
            match direction {
                Direction::ToPlc => inputs.push(Input { id, thing, name, span, scale, kind: None, given: None }),
                Direction::FromPlc => outputs.push(Output { id, thing, name, span, scale, gives: Gives::Nothing }),
            }
        }
        // Everything each round: a program that began anew has forgotten what it was given.
        let plan = Plan::of_any_type(writes.into_values().collect(), reads.into_values().collect(), timing, Sending::Everything)?;
        let session = Session::start_after(before, driver, to, plan, time)?;
        Ok(Link { session, inputs, outputs, heard: 0, pace: None, is_matching: false })
    }

    /// Takes what the PLC said last.
    fn hear(&mut self) {
        let Latest { standing, values, rounds, writes, pace, .. } = self.session.latest();
        self.pace = pace;
        match standing {
            Standing::Working if rounds != self.heard => {
                self.heard = rounds;
                let kinds: HashMap<&str, ValueType> = writes.iter().map(|channel| (channel.name.as_str(), channel.kind)).collect();
                self.inputs.iter_mut().for_each(|input| input.kind = kinds.get(input.name.as_str()).copied());
                let values: HashMap<&str, Value> = values.iter().map(|given| (given.name.as_str(), given.value)).collect();
                for output in &mut self.outputs {
                    // One name can be that of a digital and of an analogue output, and fits one of them.
                    let value = values.get(output.name.as_str()).copied().filter(|value| value.number().is_some() == output.span.is_some());
                    output.gives = value.map_or(Gives::Nothing, Gives::Is);
                }
            }
            Standing::Broken(Trouble::NotRunning(_)) => self.outputs.iter_mut().for_each(|output| output.gives = Gives::Off),
            Standing::Connecting | Standing::Working | Standing::Broken(_) | Standing::Ended => {}
        }
    }

    /// Gives the PLC what its inputs read in `run`.
    fn give(&mut self, run: &Run) {
        let mut changed = Vec::new();
        for input in &mut self.inputs {
            let Some(value) = input.kind.and_then(|kind| input.reads(run, kind)) else { continue };
            if input.given != Some(value) {
                input.given = Some(value);
                changed.push(Assignment::new(input.name.clone(), value));
            }
        }
        if !changed.is_empty() {
            // Each is of a name and a type of the plan and is a number, which is all that is refused.
            let _ = self.session.give(&changed);
        }
    }

    fn status(&self) -> PlcStatus {
        let latest = self.session.latest();
        let since = latest.broken_for.unwrap_or_default();
        let state = match latest.standing {
            Standing::Connecting => LinkState::Connecting { trouble: None },
            Standing::Working => LinkState::Working,
            Standing::Broken(Trouble::NotRunning(state)) => LinkState::Stopped(state),
            Standing::Broken(trouble) if latest.rounds == 0 => LinkState::Connecting { trouble: Some(trouble) },
            Standing::Broken(trouble) => LinkState::Lost { trouble, since },
            Standing::Ended => LinkState::Ended(self.session.ending().how()),
        };
        let inputs = self.inputs.iter().filter(|input| input.kind.is_some()).count();
        let outputs = self.outputs.iter().filter(|output| matches!(output.gives, Gives::Is(_))).count();
        PlcStatus {
            state,
            joined: inputs + outputs,
            took: latest.took,
            pace: latest.pace,
            is_matching_speed: self.is_matching,
            left_out: latest.left_out,
        }
    }

    fn now(&self) -> Vec<Now> {
        let inputs = self.inputs.iter().filter_map(|input| {
            input.kind?;
            Some(Now { id: input.id.clone(), value: input.given?, beyond: None })
        });
        let outputs = self.outputs.iter().filter_map(|output| {
            let Gives::Is(value) = output.gives else { return None };
            Some(Now { id: output.id.clone(), value, beyond: output.analogue(value).and_then(|(_, side)| side) })
        });
        inputs.chain(outputs).collect()
    }
}

impl Input {
    /// What it reads in `run`, for a variable of type `kind`.
    fn reads(&self, run: &Run, kind: ValueType) -> Option<Value> {
        let Thing::Input(part, channel) = self.thing else { return None };
        let Some(span) = &self.span else { return kind.switched(run.input(part, channel)?).ok() };
        match self.value(run, span) {
            Some(value) => scale::to_plc(value, kind, self.scale.unwrap_or_else(|| Scale::usual(kind, span))),
            None => Some(kind.zero()),
        }
    }

    /// What it reads of a signal over `span`, in its unit and also beyond it. `None`: nothing.
    fn value(&self, run: &Run, span: &Span) -> Option<f64> {
        if let Some(is) = run.value(self.thing).and_then(|value| value.is) {
            return Some(is);
        }
        let beyond = run.beyond(self.thing)?;
        let failed = PROBE_FAILED * (span.high - span.low);
        Some(beyond.is.is.unwrap_or(match beyond.side {
            Side::Over => span.high + failed,
            Side::Under => span.low - failed,
        }))
    }
}

impl Output {
    /// `value` in the unit of its signal, and the side it is beyond.
    fn analogue(&self, value: Value) -> Option<(f64, Option<Side>)> {
        let span = self.span.as_ref()?;
        scale::from_plc(value, span, self.scale.unwrap_or_else(|| Scale::usual(value.kind(), span)))
    }

    /// What is to be done to `run` so that it is as the PLC has it. `None`: it is, or it is the person's.
    fn due(&self, run: &Run) -> Option<Act> {
        let Thing::Output(device, channel) = self.thing else { return None };
        let Some(span) = &self.span else {
            let on = match self.gives {
                Gives::Nothing => return None,
                Gives::Off => false,
                Gives::Is(value) => value == value.kind().switched(true).ok()?,
            };
            return (run.output(device, channel) != Some(on)).then_some(Act::Output { device, channel, on });
        };
        let to = match self.gives {
            Gives::Nothing => return None,
            // 0, or the nearest its signal has to that.
            Gives::Off => 0.0_f64.clamp(span.low, span.high),
            Gives::Is(value) => self.analogue(value)?.0,
        };
        // Setting it would mend it. The value is set once a person did.
        let is_whole = run.failed_beyond(self.thing).is_none();
        (is_whole && run.set_to(self.thing) != Some(to)).then_some(Act::Set { thing: self.thing, to })
    }
}

impl Trial {
    /// Takes what the PLC said last. It moves nothing in the circuit.
    pub(super) fn hear_plc(&mut self) {
        if let Some(link) = &mut self.plc {
            link.hear();
        }
    }

    /// Sets the outputs that the PLC works as it has them.
    pub(super) fn take_from_plc(&mut self) {
        let Some(link) = self.plc.as_ref().filter(|_| self.test.is_none()) else { return };
        let due: Vec<Act> = link.outputs.iter().filter_map(|output| output.due(&self.run)).collect();
        self.do_all(due);
    }

    /// Hands the PLC what its inputs read now.
    pub(super) fn give_to_plc(&mut self) {
        if let Some(link) = self.plc.as_mut().filter(|_| self.test.is_none()) {
            link.give(&self.run);
        }
    }

    fn do_all(&mut self, acts: Vec<Act>) {
        for act in acts {
            // The circuit has the output, and the value is one of those it takes.
            let _ = self.done(act, None);
        }
    }

    /// How many times real time it goes: as the PLC while it matches that and its speed is known, else as it was set. 0: it stands with the
    /// PLC.
    pub fn goes_at(&self) -> f64 {
        let link = self.plc.as_ref().filter(|link| link.is_matching && self.test.is_none());
        match link.and_then(|link| link.pace) {
            Some(pace) if pace.speed > 0.0 => pace.speed.clamp(*SPEEDS.start(), *SPEEDS.end()),
            Some(_) => 0.0,
            None => self.speed,
        }
    }

    /// Whether it goes as fast as the PLC, from now on. It does nothing while there is no link.
    pub fn match_plc_speed(&mut self, on: bool) {
        if let Some(link) = &mut self.plc {
            link.is_matching = on;
        }
    }

    /// Whether `thing` is an output that the PLC works, so that a person can't.
    pub fn is_worked_by_plc(&self, thing: Thing) -> bool {
        let outputs = self.plc.iter().flat_map(|link| &link.outputs);
        outputs.filter(|output| output.gives != Gives::Nothing).any(|output| output.thing == thing)
    }

    /// How the link stands. `None`: it is joined to no PLC.
    pub fn plc_status(&self) -> Option<PlcStatus> {
        self.plc.as_ref().map(|link| link.status())
    }

    /// The names the PLC had at the last connection, the same `Arc` until the next one.
    pub fn plc_names(&self) -> Option<Arc<[Variable]>> {
        self.plc.as_ref().map(|link| link.session.names())
    }

    /// What each joined channel has in the PLC, as of the last frame.
    pub fn plc_now(&self) -> Vec<Now> {
        self.plc.as_ref().map(|link| link.now()).unwrap_or_default()
    }

    /// Ends the link. The outputs the PLC worked are off and the person's again; its inputs go back to 0 beside this.
    pub fn leave_plc(&mut self) {
        let Some(mut link) = self.plc.take() else { return };
        // Those of a circuit that a test drives are the test's.
        if self.test.is_none() {
            let worked = link.outputs.iter_mut().filter(|output| output.gives != Gives::Nothing);
            let due = worked.filter_map(|output| {
                output.gives = Gives::Off;
                output.due(&self.run)
            });
            let due = due.collect();
            self.do_all(due);
        }
    }
}

impl Project {
    /// Joins the trial to a PLC, in place of one it is joined to. It connects beside the window, and [`Trial::plc_status`] tells how that goes.
    ///
    /// # Errors
    /// [`NotJoined`] when no trial runs or the computer gives no thread. A PLC that can't be reached is no error here.
    pub fn join_plc(&mut self, join: Join) -> Result<(), NotJoined> {
        let trial = self.display.trial.as_deref_mut().ok_or(NotJoined::NoTrial)?;
        trial.leave_plc();
        let channels = channels::channels(self.ledger.document(), &trial.named);
        let link = Link::start(&channels, join, self.display.plc_ending.clone())?;
        self.display.plc_ending = Some(link.session.ending());
        trial.plc = Some(Box::new(link));
        Ok(())
    }

    /// The end of the last link to a PLC. It says nothing while that works.
    pub fn plc_ending(&self) -> Option<&Ending> {
        self.display.plc_ending.as_ref()
    }
}
