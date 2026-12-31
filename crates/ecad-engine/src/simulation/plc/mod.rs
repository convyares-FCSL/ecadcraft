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
//! - **Nothing goes over any more** after [`Trial::leave_plc`], and just so after the end of the trial, however it ends. Everything stays as it was
//!   on both sides, and the outputs are the person's again. The connection is kept for the next trial or the next [`Project::join_plc`], which goes on
//!   with what the circuit has then.
//! - **The end** is [`Project::disconnect_plc`], and just so the end of the project. The outputs that the PLC worked are off in the circuit, and every
//!   input that was written since the first joining is 0 or FALSE in the PLC, in a last round beside the window that has [`LAST_ROUND`].
//!   [`Project::plc_ending`] tells how it went. A program that closes waits for it ([`Ending::wait`]), as its threads end with it.
//! - **What a person says of the channels** can change on the way ([`Project::follow_plc`]): their scales, and which are switched off. The PLC has it
//!   from the next round on. A variable that is written no more goes back to 0 or FALSE once, also while nothing else goes over. An output that is
//!   switched off is off in the circuit, and the person's until the PLC works it again.
//! - **The variables stay as they are while values go over** ([`NAMES_REFUSAL`]). They can change while nothing does, whether a trial runs or not.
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

use std::collections::{BTreeMap, BTreeSet, HashMap};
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

/// Why no channel can be given another variable while values go over.
pub const NAMES_REFUSAL: &str = "Turn PLC live off to change names.";

/// How far beyond its range a thermometer reads that is broken or shorted, as a part of the range.
const PROBE_FAILED: f64 = 0.1;

/// What a person says of the channels besides the drawing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Own {
    /// The channels that are switched off.
    pub off: BTreeSet<Kept>,
    /// The scales of a person's own, for some of the analogue channels.
    pub scales: BTreeMap<Kept, Scale>,
}

/// What a trial is joined with.
pub struct Join {
    /// The way to the PLC.
    pub driver: Box<dyn PlcDriver>,
    /// The PLC a person said yes to.
    pub to: Approved,
    pub own: Own,
    pub timing: Timing,
    pub time: Box<dyn Time>,
}

impl Join {
    /// With every channel on, no scale of one's own, the usual timing and the clock of the computer.
    pub fn new(driver: Box<dyn PlcDriver>, to: Approved) -> Join {
        Join { driver, to, own: Own::default(), timing: Timing::default(), time: clock() }
    }
}

/// The clock of the computer.
pub fn clock() -> Box<dyn Time> {
    Box::new(Clock(Instant::now()))
}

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
    /// Those that are not, of all that can be and are not switched off.
    pub not_joined: Vec<Kept>,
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

/// The session that trials work a PLC with, one after the other. It ends with its last holder, in a last round.
struct Held(Session);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.end(LAST_ROUND);
    }
}

/// What a project keeps of the PLC while no trial is joined to it.
#[derive(Default)]
pub(crate) struct Line {
    held: Option<Arc<Held>>,
    /// The PLC it is.
    to: Option<Approved>,
    timing: Timing,
    /// The end of that session, or of the one before.
    ending: Option<Ending>,
}

/// A trial's link to a PLC. While there is one the session goes on, and it is paused after.
pub(super) struct Link {
    held: Arc<Held>,
    timing: Timing,
    bound: Bound,
    /// The rounds whose answers were taken.
    heard: u64,
    pace: Option<Pace>,
    is_matching: bool,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.held.0.pause();
    }
}

/// The channels that a link writes and reads.
#[derive(Default)]
struct Bound {
    inputs: Vec<Input>,
    outputs: Vec<Output>,
    /// All that can be joined and are not switched off, whether they have a variable or not.
    wanted: Vec<Kept>,
}

impl Bound {
    /// Those of `channels` as `own` has them, and the plan for them.
    fn of(channels: &[PlcChannel], own: &Own, timing: Timing) -> Result<(Bound, Plan), PlanFault> {
        let mut bound = Bound::default();
        // By the key of the name: the first way it is written, and the types it may have.
        let (mut writes, mut reads): (BTreeMap<String, Wanted>, BTreeMap<String, Wanted>) = Default::default();
        for row in rows(channels, None, &own.off) {
            if row.channel.can_be_joined() && row.stands != Stands::Off {
                bound.wanted.push(row.channel.id.clone());
            }
            if row.stands != Stands::NotChecked {
                continue;
            }
            let PlcChannel { id, direction, variable: Some(name), span, thing: Some(thing), .. } = row.channel.clone() else { continue };
            let list = if direction == Direction::ToPlc { &mut writes } else { &mut reads };
            let wanted = list.entry(key(&name)).or_insert_with(|| Wanted { name, kinds: Vec::new() });
            for kind in row.channel.kinds() {
                if !wanted.kinds.contains(kind) {
                    wanted.kinds.push(*kind);
                }
            }
            let (name, scale) = (wanted.name.clone(), own.scales.get(&id).copied());
            match direction {
                Direction::ToPlc => bound.inputs.push(Input { id, thing, name, span, scale, kind: None, given: None }),
                Direction::FromPlc => bound.outputs.push(Output { id, thing, name, span, scale, gives: Gives::Nothing }),
            }
        }
        // Everything each round: a program that began anew has forgotten what it was given.
        let plan = Plan::of_any_type(writes.into_values().collect(), reads.into_values().collect(), timing, Sending::Everything)?;
        Ok((bound, plan))
    }

    /// Whether `other` has the same channels, to the same scales.
    fn is_as(&self, other: &Bound) -> bool {
        self.inputs.iter().map(|i| (&i.id, i.scale)).eq(other.inputs.iter().map(|i| (&i.id, i.scale)))
            && self.outputs.iter().map(|o| (&o.id, o.scale)).eq(other.outputs.iter().map(|o| (&o.id, o.scale)))
    }

    /// Goes on with what `was` knows of the channels that are on still. Gives those that are not and that the PLC worked.
    fn follow(&mut self, was: Bound) -> Vec<Output> {
        for input in &mut self.inputs {
            let Some(old) = was.inputs.iter().find(|old| old.id == input.id) else { continue };
            input.kind = old.kind;
            input.given = old.given.filter(|_| old.scale == input.scale);
        }
        let mut left = Vec::new();
        for old in was.outputs.into_iter().filter(|old| old.gives != Gives::Nothing) {
            match self.outputs.iter_mut().find(|new| new.id == old.id) {
                Some(new) => new.gives = old.gives,
                None => left.push(old),
            }
        }
        left
    }
}

impl Link {
    fn new(held: Arc<Held>, bound: Bound, timing: Timing) -> Link {
        Link { held, timing, bound, heard: 0, pace: None, is_matching: false }
    }

    /// Has the PLC work to the `channels` as they are now. Gives the outputs that it works no more.
    fn follow(&mut self, channels: &[PlcChannel], own: &Own) -> Vec<Output> {
        // Its names are the keys of a map, which is all that a plan refuses.
        let Ok((mut bound, plan)) = Bound::of(channels, own, self.timing) else { return Vec::new() };
        if bound.is_as(&self.bound) {
            self.bound.wanted = bound.wanted;
            return Vec::new();
        }
        let left = bound.follow(std::mem::take(&mut self.bound));
        self.held.0.replan(plan);
        // The others go on without a gap.
        let kept: Vec<Assignment> = bound.inputs.iter().filter_map(|i| Some(Assignment::new(i.name.clone(), i.given?))).collect();
        let _ = self.held.0.give(&kept);
        self.bound = bound;
        left
    }

    /// Takes what the PLC said last.
    fn hear(&mut self) {
        let Latest { standing, values, rounds, writes, pace, .. } = self.held.0.latest();
        self.pace = pace;
        match standing {
            Standing::Working if rounds != self.heard => {
                self.heard = rounds;
                let kinds: HashMap<&str, ValueType> = writes.iter().map(|channel| (channel.name.as_str(), channel.kind)).collect();
                self.bound.inputs.iter_mut().for_each(|input| input.kind = kinds.get(input.name.as_str()).copied());
                let values: HashMap<&str, Value> = values.iter().map(|given| (given.name.as_str(), given.value)).collect();
                for output in &mut self.bound.outputs {
                    // One name can be that of a digital and of an analogue output, and fits one of them.
                    let value = values.get(output.name.as_str()).copied().filter(|value| value.number().is_some() == output.span.is_some());
                    output.gives = value.map_or(Gives::Nothing, Gives::Is);
                }
            }
            Standing::Broken(Trouble::NotRunning(_)) => self.bound.outputs.iter_mut().for_each(|output| output.gives = Gives::Off),
            Standing::Connecting | Standing::Working | Standing::Broken(_) | Standing::Ended => {}
        }
    }

    /// Gives the PLC what its inputs read in `run`.
    fn give(&mut self, run: &Run) {
        let mut changed = Vec::new();
        for input in &mut self.bound.inputs {
            let Some(value) = input.kind.and_then(|kind| input.reads(run, kind)) else { continue };
            if input.given != Some(value) {
                input.given = Some(value);
                changed.push(Assignment::new(input.name.clone(), value));
            }
        }
        if !changed.is_empty() {
            // Each is of a name and a type of the plan and is a number, which is all that is refused.
            let _ = self.held.0.give(&changed);
        }
    }

    fn status(&self) -> PlcStatus {
        let latest = self.held.0.latest();
        let since = latest.broken_for.unwrap_or_default();
        let state = match latest.standing {
            Standing::Connecting => LinkState::Connecting { trouble: None },
            Standing::Working => LinkState::Working,
            Standing::Broken(Trouble::NotRunning(state)) => LinkState::Stopped(state),
            Standing::Broken(trouble) if latest.rounds == 0 => LinkState::Connecting { trouble: Some(trouble) },
            Standing::Broken(trouble) => LinkState::Lost { trouble, since },
            Standing::Ended => LinkState::Ended(self.held.0.ending().how()),
        };
        let inputs = self.bound.inputs.iter().filter(|input| input.kind.is_some()).map(|input| &input.id);
        let outputs = self.bound.outputs.iter().filter(|output| matches!(output.gives, Gives::Is(_))).map(|output| &output.id);
        let joined: BTreeSet<&Kept> = inputs.chain(outputs).collect();
        PlcStatus {
            state,
            joined: joined.len(),
            not_joined: self.bound.wanted.iter().filter(|id| !joined.contains(id)).cloned().collect(),
            took: latest.took,
            pace: latest.pace,
            is_matching_speed: self.is_matching,
            left_out: latest.left_out,
        }
    }

    fn now(&self) -> Vec<Now> {
        let inputs = self.bound.inputs.iter().filter_map(|input| {
            input.kind?;
            Some(Now { id: input.id.clone(), value: input.given?, beyond: None })
        });
        let outputs = self.bound.outputs.iter().filter_map(|output| {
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
        let due: Vec<Act> = link.bound.outputs.iter().filter_map(|output| output.due(&self.run)).collect();
        self.worked.extend(link.bound.outputs.iter().filter(|output| output.gives != Gives::Nothing).map(|output| output.thing));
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
            self.lag = Default::default();
        }
    }

    /// Whether it is joined to a PLC, so that values go over.
    pub fn is_plc_live(&self) -> bool {
        self.plc.is_some()
    }

    /// Whether `thing` is an output that the PLC works, so that a person can't.
    pub fn is_worked_by_plc(&self, thing: Thing) -> bool {
        let outputs = self.plc.iter().flat_map(|link| &link.bound.outputs);
        outputs.filter(|output| output.gives != Gives::Nothing).any(|output| output.thing == thing)
    }

    /// How the link stands. `None`: it is joined to no PLC.
    pub fn plc_status(&self) -> Option<PlcStatus> {
        self.plc.as_ref().map(|link| link.status())
    }

    /// The names the PLC had at the last connection, the same `Arc` until the next one.
    pub fn plc_names(&self) -> Option<Arc<[Variable]>> {
        self.plc.as_ref().map(|link| link.held.0.names())
    }

    /// What each joined channel has in the PLC, as of the last frame.
    pub fn plc_now(&self) -> Vec<Now> {
        self.plc.as_ref().map(|link| link.now()).unwrap_or_default()
    }

    /// Has nothing go over any more. Everything stays as it is on both sides, and the outputs are the person's again.
    pub fn leave_plc(&mut self) {
        self.plc = None;
    }

    /// Puts what the PLC worked last and no person since at 0: of the outputs that `is_meant` says.
    fn put_out(&mut self, is_meant: impl Fn(Thing) -> bool) {
        // Those of a circuit that a test drives are the test's.
        if self.test.is_some() {
            return;
        }
        let meant: Vec<Thing> = self.worked.iter().copied().filter(|thing| is_meant(*thing)).collect();
        for thing in meant {
            self.worked.remove(&thing);
            let Thing::Output(device, channel) = thing else { continue };
            let act = match self.takes(thing) {
                Some(_) if self.run.failed_beyond(thing).is_some() => continue,
                // 0, or the nearest its signal has to that.
                Some(span) => Act::Set { thing, to: 0.0_f64.clamp(span.low, span.high) },
                None => Act::Output { device, channel, on: false },
            };
            self.do_all(vec![act]);
        }
    }
}

impl Project {
    /// Joins the trial to a PLC, in place of one it is joined to. It connects beside the window, and [`Trial::plc_status`] tells how that goes. Where
    /// the PLC is the one that was joined last and was not let go since, the connection there is goes on.
    ///
    /// # Errors
    /// [`NotJoined`] when no trial runs or the computer gives no thread. A PLC that can't be reached is no error here.
    pub fn join_plc(&mut self, join: Join) -> Result<(), NotJoined> {
        if self.display.trial.is_none() {
            return Err(NotJoined::NoTrial);
        }
        let is_same = self.display.plc.to.as_ref() == Some(&join.to) && self.display.plc.ending.as_ref().is_some_and(|ending| ending.how().is_none());
        if !is_same {
            self.disconnect_plc();
        }
        let trial = self.display.trial.as_deref_mut().ok_or(NotJoined::NoTrial)?;
        trial.leave_plc();
        let channels = channels::channels(self.ledger.document(), Some(&trial.named));
        let Join { driver, to, own, timing, time } = join;
        let (bound, plan) = Bound::of(&channels, &own, timing)?;
        let line = &mut self.display.plc;
        let held = match &line.held {
            Some(held) => {
                held.0.resume(plan);
                held.clone()
            }
            None => {
                let session = Session::start_after(line.ending.clone(), driver, to.clone(), plan, time)?;
                line.ending = Some(session.ending());
                let held = Arc::new(Held(session));
                (line.held, line.to, line.timing) = (Some(held.clone()), Some(to), timing);
                held
            }
        };
        trial.plc = Some(Box::new(Link::new(held, bound, line.timing)));
        Ok(())
    }

    /// Ends the link: the outputs that the PLC worked are off, and all that was written goes back to 0 beside this. [`Project::plc_ending`] tells
    /// how that goes. It does nothing where nothing was joined.
    pub fn disconnect_plc(&mut self) {
        if let Some(trial) = self.display.trial.as_deref_mut() {
            trial.leave_plc();
            trial.put_out(|_| true);
        }
        (self.display.plc.held, self.display.plc.to) = (None, None);
    }

    /// Whether a PLC was joined and not disconnected since: what was written is in it still.
    pub fn is_plc_held(&self) -> bool {
        self.display.plc.held.is_some()
    }

    /// Has the PLC work to `channels`, those of the project as it is now, and to what a person says of them. While nothing goes over, only what is
    /// written no more goes back to 0.
    pub fn follow_plc(&mut self, channels: &[PlcChannel], own: &Own) {
        let trial = self.display.trial.as_deref_mut();
        let is_joined = trial.as_ref().is_some_and(|trial| trial.plc.is_some());
        if let Some(trial) = trial {
            let left: Vec<Thing> = trial.plc.as_mut().map(|link| link.follow(channels, own)).unwrap_or_default().iter().map(|o| o.thing).collect();
            let off: BTreeSet<Thing> = own.off.iter().filter_map(|id| trial.thing_of(id)).collect();
            trial.put_out(|thing| left.contains(&thing) || off.contains(&thing));
        }
        if let (false, Some(held)) = (is_joined, &self.display.plc.held)
            && let Ok((_, plan)) = Bound::of(channels, own, self.display.plc.timing)
        {
            held.0.replan(plan);
        }
    }

    /// The end of the last link to a PLC. It says nothing while that works.
    pub fn plc_ending(&self) -> Option<&Ending> {
        self.display.plc.ending.as_ref()
    }
}
