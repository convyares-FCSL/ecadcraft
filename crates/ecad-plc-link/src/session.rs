//! Working a PLC beside the caller: values go in, answers come out, and nothing waits.
//!
//! # Semantics
//! - A session has a thread of its own. [`Session::give`] and [`Session::latest`] only take and copy what is kept between the two, which is
//!   never held during a call to the PLC.
//! - **One round** writes the values given (all, or those that changed), then reads every name. A name that was given no value is not written.
//! - **Any trouble ends the connection.** The session says what it was ([`Standing::Broken`]), waits, connects again, looks every name up
//!   again and writes every value again. The last values read stay, with an age that grows.
//! - **What only a person can put right** ([`Trouble::needs_a_person`]) is not tried again: the session stands as it is until it is given another plan, stopped or ended.
//! - **Another plan** can take the place of the one it has ([`Session::replan`]) on the connection there is: no name but those of the new plan is
//!   written from then on, and what is written no more goes back to 0 or FALSE in the next round. The address stays the approved one.
//! - While the PLC lacks a name of the plan, it is asked as often as for its state whether its program was changed, and the names are looked up again.
//! - A PLC whose program does not run is such a trouble: nothing is written to it, and its values are not taken as fresh.
//! - **Stopping** ends the thread after the call to the PLC that is under way, which a driver answers in bounded time. No write starts after
//!   it. What was written stays in the PLC as it is.
//! - **Pausing** ([`Session::pause`]) leaves every value as it is on both sides and asks the PLC nothing, but what was written is still this
//!   session's to take back: a plan that has a name no more puts it back to 0 also then, and so does the end.
//! - **Ending** ([`Session::end`]) is stopping with one last round, which writes 0 or FALSE to every name that was written, on whichever
//!   connection. It does so whatever the PLC is doing, connects again once if it has to, and gives up after the time it was given.
//!   A name the PLC has no more is no failure. An [`Ending`] tells how it went, also after the session is dropped.
//! - Another session on the same PLC begins with [`Session::start_after`], so that a last round never undoes what the new one wrote.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::address::Approved;
use crate::pace::{Cycles, Meter, Pace};
use crate::plan::{Kept, LeftOut, Plan, SHORTEST_REST, Sending, Timing, key};
use crate::plc::{Assignment, Channel, CycleNames, PlcConnection, PlcDriver, PlcReader, PlcState, Trouble, Variable, VariableKind};
use crate::time::{Bell, Time};
use crate::value::{Value, ValueType};

/// A PLC being worked. Dropping it stops it, without waiting for the end.
pub struct Session {
    shared: Arc<Shared>,
    bell: Bell,
    thread: JoinHandle<()>,
}

/// How a session stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It has not finished a round yet.
    Connecting,
    /// Its last round went well.
    Working,
    /// Something went wrong, and it tries again after a pause.
    Broken(Trouble),
    /// It has ended.
    Ended,
}

/// The latest a session knows.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    /// How it stands.
    pub standing: Standing,
    /// The values last read, in the order of the plan and with its names. A name that is left out has none.
    pub values: Vec<Assignment>,
    /// How long ago they were asked for. `None`: nothing was read yet.
    pub age: Option<Duration>,
    /// The names of the plan the PLC could not offer, as of the last connection.
    pub left_out: Vec<LeftOut>,
    /// How many rounds went well.
    pub rounds: u64,
    /// How long the last of them took.
    pub took: Option<Duration>,
    /// How long ago the trouble began. `None`: there is none.
    pub broken_for: Option<Duration>,
    /// The names that are written on this connection, as the plan has them, each with the type it has in the PLC.
    pub writes: Vec<Channel>,
    /// How fast the PLC goes. `None`: it does not say, or it is too early to tell.
    pub pace: Option<Pace>,
}

/// How a session ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It was stopped: what it wrote stays in the PLC.
    LeftAsItWas,
    /// All it wrote is 0 or FALSE again.
    PutBack,
    /// Its last round failed: some of what it wrote can be in the PLC still.
    NotPutBack(Trouble),
}

/// Why a value was not taken.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The name is not one the session may write.
    #[error("{0} is not a name this session may write")]
    NotListed(String),
    /// The value is of another type.
    #[error("{name} takes {wanted}, not {given}")]
    OtherType {
        /// The name.
        name: String,
        /// The type in the plan.
        wanted: ValueType,
        /// The type of the value.
        given: ValueType,
    },
    /// The value is of a type that is none of those the name may have.
    #[error("{name} does not take {given}")]
    NoneOf {
        /// The name.
        name: String,
        /// The type of the value.
        given: ValueType,
    },
    /// The value is no number, or has no end.
    #[error("the value for {0} is not a number")]
    NoNumber(String),
}

/// The computer gave no thread to work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the link to the PLC could not be started: close other programs and try again")]
pub struct NoThread;

struct Shared {
    timing: Timing,
    sending: Sending,
    time: Box<dyn Time>,
    board: Mutex<Board>,
    /// Until when the last round may take. `None`: none was asked for.
    put_back_until: Mutex<Option<Duration>>,
    end: Mutex<Option<End>>,
    ended: Condvar,
}

/// What the caller and the thread leave for each other.
struct Board {
    plan: Arc<Plan>,
    /// The place in the plan of each name that may be written.
    places: HashMap<String, usize>,
    is_paused: bool,
    /// For each name the plan writes, the value last given.
    given: Vec<Option<Value>>,
    standing: Standing,
    values: Vec<Assignment>,
    asked_at: Option<Duration>,
    left_out: Vec<LeftOut>,
    rounds: u64,
    took: Option<Duration>,
    broken_at: Option<Duration>,
    writes: Vec<Channel>,
    pace: Option<Pace>,
    names: Arc<[Variable]>,
}

impl Board {
    fn place(&self, given: &Assignment) -> Result<usize, Refused> {
        let not_listed = || Refused::NotListed(given.name.clone());
        let place = *self.places.get(&key(&given.name)).ok_or_else(not_listed)?;
        let kinds = self.plan.writes().get(place).map(|wanted| wanted.kinds.as_slice()).ok_or_else(not_listed)?;
        if !kinds.contains(&given.value.kind()) {
            return Err(match *kinds {
                [wanted] => Refused::OtherType { name: given.name.clone(), wanted, given: given.value.kind() },
                _ => Refused::NoneOf { name: given.name.clone(), given: given.value.kind() },
            });
        }
        if !given.value.is_sound() {
            return Err(Refused::NoNumber(given.name.clone()));
        }
        Ok(place)
    }
}

impl Shared {
    /// How it ended. The first word on it stands.
    fn finish(&self, end: End) {
        self.board().standing = Standing::Ended;
        self.end.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(end);
        self.ended.notify_all();
    }

    fn plan(&self) -> Arc<Plan> {
        Arc::clone(&self.board().plan)
    }

    fn put_back_until(&self) -> Option<Duration> {
        *self.put_back_until.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn break_off(&self, trouble: Trouble) {
        let now = self.time.now();
        let mut board = self.board();
        board.standing = Standing::Broken(trouble);
        board.broken_at.get_or_insert(now);
        board.pace = None;
    }

    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Where each name that `plan` writes stands in it.
fn places(plan: &Plan) -> HashMap<String, usize> {
    plan.writes().iter().enumerate().map(|(place, wanted)| (key(&wanted.name), place)).collect()
}

impl Session {
    /// Starts working that PLC to that plan.
    ///
    /// # Errors
    /// [`NoThread`] when the computer gives no thread. A PLC that can't be reached is no error here: [`Session::latest`] tells it.
    pub fn start(driver: Box<dyn PlcDriver>, to: Approved, plan: Plan, time: Box<dyn Time>) -> Result<Session, NoThread> {
        Session::start_after(None, driver, to, plan, time)
    }

    /// [`Session::start`], which connects only when the session of `before` is over. That one is to be stopped or ended: this one can't end before it.
    ///
    /// # Errors
    /// As [`Session::start`].
    pub fn start_after(
        before: Option<Ending>, driver: Box<dyn PlcDriver>, to: Approved, plan: Plan, time: Box<dyn Time>,
    ) -> Result<Session, NoThread> {
        let (timing, sending) = (plan.timing(), plan.sending());
        let board = Board {
            given: vec![None; plan.writes().len()],
            places: places(&plan),
            is_paused: false,
            plan: Arc::new(plan),
            standing: Standing::Connecting,
            values: Vec::new(),
            asked_at: None,
            left_out: Vec::new(),
            rounds: 0,
            took: None,
            broken_at: None,
            writes: Vec::new(),
            pace: None,
            names: Arc::default(),
        };
        let shared = Arc::new(Shared {
            timing,
            sending,
            time,
            board: Mutex::new(board),
            put_back_until: Mutex::new(None),
            end: Mutex::new(None),
            ended: Condvar::new(),
        });
        let bell = Bell::default();
        let worker = Worker { shared: Arc::clone(&shared), bell: bell.clone(), driver, to, before, written: HashMap::new() };
        let thread = std::thread::Builder::new().name("plc-link".to_owned()).spawn(move || worker.work()).map_err(|_| NoThread)?;
        Ok(Session { shared, bell, thread })
    }

    /// Works to `plan` from the next round on, on the connection there is, as often as before. Every value is to be given again: until it is, the PLC
    /// keeps the one it has. A name that was written and is none the new plan writes goes back to 0 or FALSE.
    pub fn replan(&self, plan: Plan) {
        let mut board = self.shared.board();
        board.given = vec![None; plan.writes().len()];
        board.places = places(&plan);
        board.values.retain(|old| plan.reads().iter().any(|wanted| wanted.name == old.name));
        board.plan = Arc::new(plan);
        drop(board);
        // A paused one takes back what is written no more.
        self.bell.look_again();
    }

    /// Leaves everything as it is on both sides, from the end of the round that is under way on.
    pub fn pause(&self) {
        self.shared.board().is_paused = true;
    }

    /// Goes on after [`Session::pause`], to `plan` and as one that has just begun: it is [`Standing::Connecting`] until its first round.
    pub fn resume(&self, plan: Plan) {
        {
            let mut board = self.shared.board();
            board.is_paused = false;
            board.standing = Standing::Connecting;
            board.values.clear();
            (board.asked_at, board.took, board.broken_at, board.pace) = (None, None, None, None);
            board.rounds = 0;
        }
        self.replan(plan);
    }

    /// Hands in values to write from the next round on. A name keeps its value until it is given another.
    ///
    /// # Errors
    /// Every value that is [`Refused`]. None of the values is taken then.
    pub fn give(&self, values: &[Assignment]) -> Result<(), RefusedValues> {
        let mut board = self.shared.board();
        let mut taken = Vec::new();
        let mut refused = Vec::new();
        for given in values {
            match board.place(given) {
                Ok(place) => taken.push((place, given.value)),
                Err(why) => refused.push(why),
            }
        }
        if !refused.is_empty() {
            return Err(RefusedValues(refused));
        }
        for (place, value) in taken {
            if let Some(slot) = board.given.get_mut(place) {
                *slot = Some(value);
            }
        }
        Ok(())
    }

    /// The latest answer, with its age.
    pub fn latest(&self) -> Latest {
        let now = self.shared.time.now();
        let board = self.shared.board();
        Latest {
            standing: board.standing.clone(),
            values: board.values.clone(),
            age: board.asked_at.map(|asked| now.saturating_sub(asked)),
            left_out: board.left_out.clone(),
            rounds: board.rounds,
            took: board.took,
            broken_for: board.broken_at.map(|since| now.saturating_sub(since)),
            writes: board.writes.clone(),
            pace: board.pace,
        }
    }

    /// All the names the PLC had at the last connection. The same `Arc` until it is connected to again.
    pub fn names(&self) -> Arc<[Variable]> {
        Arc::clone(&self.shared.board().names)
    }

    /// Tells it to end with a last round that takes back what it wrote, and returns at once. The round begins nothing new once `within`
    /// went by; the call that is under way then ends in its own time. It does nothing to a session that was stopped before.
    pub fn end(&self, within: Duration) {
        if !self.bell.has_rung() {
            let until = self.shared.time.now().saturating_add(within);
            *self.shared.put_back_until.lock().unwrap_or_else(PoisonError::into_inner) = Some(until);
            self.bell.ring();
        }
    }

    /// Tells how it ends, for whoever still wants to know when the session is gone.
    pub fn ending(&self) -> Ending {
        Ending(Arc::clone(&self.shared))
    }

    /// Tells it to end, and returns at once.
    pub fn stop(&self) {
        self.bell.ring();
    }

    /// Whether its thread has ended.
    pub fn is_over(&self) -> bool {
        self.thread.is_finished()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.bell.ring();
    }
}

/// The end of a session.
#[derive(Clone)]
pub struct Ending(Arc<Shared>);

impl Ending {
    /// How the session ended. `None`: it has not.
    pub fn how(&self) -> Option<End> {
        self.0.end.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// [`Ending::how`], once it has ended or this long went by. For a program that is about to close: its threads end with it.
    pub fn wait(&self, at_most: Duration) -> Option<End> {
        let end = self.0.end.lock().unwrap_or_else(PoisonError::into_inner);
        self.0.ended.wait_timeout_while(end, at_most, |end| end.is_none()).unwrap_or_else(PoisonError::into_inner).0.clone()
    }
}

impl std::fmt::Debug for Ending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Ending").field(&self.how()).finish()
    }
}

/// The values that were not taken, each with the reason.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
pub struct RefusedValues(pub Vec<Refused>);

/// The part of a session that runs on its thread.
struct Worker {
    shared: Arc<Shared>,
    bell: Bell,
    driver: Box<dyn PlcDriver>,
    to: Approved,
    before: Option<Ending>,
    /// What was written on any connection and not taken back, as the PLC spells it, by its key.
    written: HashMap<String, Channel>,
}

/// How long a session waits for another to end before it looks again.
const WAIT: Duration = Duration::from_secs(1);

/// Says that the session has ended, however its thread ends.
struct SaysEnded(Arc<Shared>);

impl Drop for SaysEnded {
    fn drop(&mut self) {
        self.0.finish(End::NotPutBack(Trouble::NotUnderstood("the link stopped by itself".to_owned())));
    }
}

/// Whether to go on.
#[derive(PartialEq, Eq)]
enum Next {
    GoOn,
    Stop,
}

impl Worker {
    fn work(mut self) {
        let _says_ended = SaysEnded(Arc::clone(&self.shared));
        // Also when it was stopped by now: whoever waits for this one waits for that one too.
        while self.before.as_ref().is_some_and(|before| before.wait(WAIT).is_none()) {}
        let mut open = None;
        while !self.bell.has_rung() {
            let plan = self.shared.plan();
            match self.connected() {
                Ok(still) => open = Some(still),
                Err(trouble) => {
                    let is_over = trouble.needs_a_person();
                    self.shared.break_off(trouble);
                    if is_over {
                        // Another plan is a person going live anew.
                        self.bell.wait_until(|| !Arc::ptr_eq(&plan, &self.shared.plan()));
                        continue;
                    }
                    self.shared.time.rest(&self.bell, self.shared.timing.again.max(SHORTEST_REST));
                    if self.written.is_empty() {
                        self.wait_paused(None);
                    }
                }
            }
        }
        let end = self.last_round(open);
        self.shared.finish(end);
    }

    /// Writes 0 or FALSE to all that was written, if that was asked for.
    fn last_round(&mut self, mut open: Option<Box<dyn PlcConnection>>) -> End {
        let Some(until) = self.shared.put_back_until() else { return End::LeftAsItWas };
        if self.written.is_empty() {
            return End::PutBack;
        }
        let mut trouble = Trouble::GoneAway;
        // The connection there is can be void, and then a new one is made.
        for _ in 0..2 {
            match self.put_back(open.take(), until) {
                Ok(()) => return End::PutBack,
                Err(why) if why.needs_a_person() => return End::NotPutBack(why),
                Err(why) => trouble = why,
            }
        }
        End::NotPutBack(trouble)
    }

    fn put_back(&mut self, open: Option<Box<dyn PlcConnection>>, until: Duration) -> Result<(), Trouble> {
        let shared = Arc::clone(&self.shared);
        let in_time = || if shared.time.now() < until { Ok(()) } else { Err(Trouble::GoneAway) };
        in_time()?;
        let mut plc = match open {
            Some(open) => open,
            None => {
                let mut plc = self.driver.connect(&self.to)?;
                in_time()?;
                self.find_written(&plc.names()?);
                plc
            }
        };
        let zeros: Vec<Assignment> = self.written.values().map(zero).collect();
        in_time()?;
        if zeros.is_empty() { Ok(()) } else { plc.write(&zeros) }
    }

    /// Looks what was written up among the `names` of a new connection. What the PLC has no more, or can take no more, is forgotten.
    fn find_written(&mut self, names: &[Variable]) {
        if self.written.is_empty() {
            return;
        }
        let was = std::mem::take(&mut self.written);
        for variable in names.iter().filter(|variable| !variable.constant && !variable.read_only) {
            let key = key(&variable.name);
            if let VariableKind::Usable(kind) = variable.kind
                && was.contains_key(&key)
            {
                self.written.insert(key, Channel::new(variable.name.clone(), kind));
            }
        }
    }

    /// The rounds of `plan` on a connection whose PLC has `names`, and what is known of them now.
    fn rounds(&self, plan: Arc<Plan>, names: &Arc<[Variable]>) -> Round {
        let checked = plan.check(names);
        let round = Round::new(&checked.writes, &checked.reads, plan, self.shared.time.now());
        let mut board = self.shared.board();
        board.values.retain(|old| round.names.contains(&old.name));
        board.left_out = checked.left_out;
        board.names = Arc::clone(names);
        board.writes = round.writes.iter().map(|due| Channel::new(due.name.clone(), due.channel.kind)).collect();
        drop(board);
        round
    }

    /// Works one connection until the session is stopped, and gives it back then, or until something goes wrong.
    fn connected(&mut self) -> Result<Box<dyn PlcConnection>, Trouble> {
        let mut plc = self.driver.connect(&self.to)?;
        runs(plc.as_mut())?;
        let mut program = plc.program()?;
        let mut asked_at = self.shared.time.now();
        let mut names: Arc<[Variable]> = plc.names()?.into();
        self.find_written(&names);
        let mut round = self.rounds(self.shared.plan(), &names);
        round.meter = plc.cycles().and_then(|cycles| Metered::of(&cycles, &names));
        loop {
            let plan = self.shared.plan();
            if !Arc::ptr_eq(&plan, &round.plan) {
                round = Round { state_at: round.state_at, meter: round.meter, ..self.rounds(plan, &names) };
            }
            if self.shared.board().is_paused {
                let left = self.left_by(&round);
                if !left.is_empty() && !self.bell.has_rung() {
                    plc.write(&left)?;
                    left.iter().for_each(|zero| drop(self.written.remove(&key(&zero.name))));
                }
                self.wait_paused(Some(&round));
                if self.bell.has_rung() {
                    return Ok(plc);
                }
                continue;
            }
            let started = self.shared.time.now();
            // A change while the program runs can bring what was missing, and leave the connection as it is.
            let is_missing = !self.shared.board().left_out.is_empty();
            if is_missing && started.saturating_sub(asked_at) >= self.shared.timing.state && !self.bell.has_rung() {
                asked_at = started;
                let now = plc.program()?;
                if now != program {
                    program = now;
                    names = plc.names()?.into();
                    self.find_written(&names);
                    round = Round { state_at: round.state_at, meter: round.meter, ..self.rounds(round.plan, &names) };
                }
            }
            if self.round(plc.as_mut(), &mut round, started)? == Next::Stop {
                return Ok(plc);
            }
            let took = self.shared.time.now().saturating_sub(started);
            {
                let mut board = self.shared.board();
                if !Arc::ptr_eq(&board.plan, &round.plan) {
                    // It was given another plan meanwhile, whose first round is the next.
                    continue;
                }
                board.standing = Standing::Working;
                board.rounds += 1;
                board.took = Some(took);
                board.broken_at = None;
            }
            self.shared.time.rest(&self.bell, self.shared.timing.round.saturating_sub(took).max(SHORTEST_REST));
        }
    }

    /// 0 for what was written and is none of what `round` writes.
    fn left_by(&self, round: &Round) -> Vec<Assignment> {
        self.written.iter().filter(|(name, _)| !round.may_write(name)).map(|(_, channel)| zero(channel)).collect()
    }

    /// Waits as long as the session is paused and has the plan of `round`.
    fn wait_paused(&self, round: Option<&Round>) {
        self.bell.wait_until(|| {
            let board = self.shared.board();
            !board.is_paused || round.is_some_and(|round| !Arc::ptr_eq(&board.plan, &round.plan))
        });
    }

    fn round(&mut self, plc: &mut dyn PlcConnection, round: &mut Round, started: Duration) -> Result<Next, Trouble> {
        // With nothing to read, only the state tells that the PLC is still there.
        if round.asked.is_empty() || started.saturating_sub(round.state_at) >= self.shared.timing.state {
            if self.bell.has_rung() {
                return Ok(Next::Stop);
            }
            runs(plc)?;
            round.state_at = started;
        }
        let mut values = {
            let board = self.shared.board();
            // Values for another plan than that of this round wait for the next.
            if Arc::ptr_eq(&board.plan, &round.plan) { round.due(&board.given, self.shared.sending) } else { Vec::new() }
        };
        let left = self.left_by(round);
        values.extend(left.iter().cloned());
        if self.bell.has_rung() {
            return Ok(Next::Stop);
        }
        if !values.is_empty() {
            // Before they are: some of a write that fails can have arrived.
            let channels = values.iter().map(|given| (key(&given.name), Channel::new(given.name.clone(), given.value.kind())));
            self.written.extend(channels);
            plc.write(&values)?;
            left.iter().for_each(|zero| drop(self.written.remove(&key(&zero.name))));
        }
        if self.bell.has_rung() {
            return Ok(Next::Stop);
        }
        let cycles = round.meter.iter().flat_map(|meter| meter.asked.iter());
        let asked: Vec<Channel> = round.asked.iter().chain(cycles).cloned().collect();
        if !asked.is_empty() {
            let asked_at = self.shared.time.now();
            let mut answer = plc.read(&asked)?;
            let took = self.shared.time.now().saturating_sub(asked_at);
            let of_cycles = answer.split_off(round.asked.len().min(answer.len()));
            let values = round.named(&answer)?;
            // What it said was so somewhere between the question and the answer.
            let pace = round.meter.as_mut().and_then(|meter| meter.take(asked_at.saturating_add(took / 2), &of_cycles));
            let mut board = self.shared.board();
            if !round.asked.is_empty() && Arc::ptr_eq(&board.plan, &round.plan) {
                board.values = values;
                board.asked_at = Some(asked_at);
            }
            board.pace = pace;
        }
        Ok(Next::GoOn)
    }
}

/// 0 or FALSE for `channel`.
fn zero(channel: &Channel) -> Assignment {
    Assignment::new(channel.name.clone(), channel.kind.zero())
}

pub(crate) fn runs(plc: &mut dyn PlcReader) -> Result<(), Trouble> {
    match plc.state()? {
        PlcState::Running => Ok(()),
        state @ (PlcState::Stopped | PlcState::Config | PlcState::NoProgram | PlcState::Other(_)) => Err(Trouble::NotRunning(state)),
    }
}

/// What the rounds of one connection share. A new connection starts a new one, so everything is written again.
struct Round {
    plan: Arc<Plan>,
    writes: Vec<Due>,
    /// The names to read, as the PLC spells them.
    asked: Vec<Channel>,
    /// The same names, as the plan has them.
    names: Vec<String>,
    /// When the PLC last said that it runs.
    state_at: Duration,
    /// `None`: this PLC does not tell its cycles.
    meter: Option<Metered>,
}

/// A name to write.
struct Due {
    /// Its place in the plan.
    place: usize,
    /// The name as the plan has it.
    name: String,
    /// The name as the PLC spells it, and its type there.
    channel: Channel,
    /// The value last written.
    written: Option<Value>,
}

/// The names that tell the cycles of the PLC, and what they said so far.
struct Metered {
    /// The count and the length.
    asked: [Channel; 2],
    unit: Duration,
    meter: Meter,
}

impl Metered {
    /// `None`: the PLC does not have both names.
    fn of(cycles: &CycleNames, names: &[Variable]) -> Option<Metered> {
        let find = |name: &str| {
            let name = key(name);
            let found = names.iter().find(|variable| key(&variable.name) == name)?;
            (found.kind == VariableKind::Usable(ValueType::Udint)).then(|| Channel::new(found.name.clone(), ValueType::Udint))
        };
        Some(Metered { asked: [find(&cycles.count)?, find(&cycles.length)?], unit: cycles.unit, meter: Meter::default() })
    }

    fn take(&mut self, at: Duration, answer: &[Value]) -> Option<Pace> {
        let [Value::Udint(count), Value::Udint(length)] = *answer else { return None };
        self.meter.take(at, Cycles { count, length: self.unit.saturating_mul(length) })
    }
}

impl Round {
    fn new(writes: &[Kept], reads: &[Kept], plan: Arc<Plan>, state_at: Duration) -> Round {
        let due = |kept: &Kept| {
            let name = plan.writes().get(kept.place).map_or_else(|| kept.channel.name.clone(), |wanted| wanted.name.clone());
            Due { place: kept.place, name, channel: kept.channel.clone(), written: None }
        };
        Round {
            writes: writes.iter().map(due).collect(),
            asked: reads.iter().map(|kept| kept.channel.clone()).collect(),
            names: reads.iter().filter_map(|kept| plan.reads().get(kept.place)).map(|channel| channel.name.clone()).collect(),
            plan,
            state_at,
            meter: None,
        }
    }

    /// Whether the name of that key is one the plan writes.
    fn may_write(&self, name: &str) -> bool {
        self.plan.writes().iter().any(|wanted| key(&wanted.name) == name)
    }

    /// The values this round writes. They count as written: when writing them fails, the connection ends and this goes with it.
    fn due(&mut self, given: &[Option<Value>], sending: Sending) -> Vec<Assignment> {
        let mut values = Vec::new();
        for Due { place, channel, written, .. } in &mut self.writes {
            // One of another type was given for the program that ran before.
            let Some(value) = given.get(*place).copied().flatten().filter(|value| value.kind() == channel.kind) else { continue };
            if sending == Sending::Everything || *written != Some(value) {
                *written = Some(value);
                values.push(Assignment::new(channel.name.clone(), value));
            }
        }
        values
    }

    /// The answer with the names of the plan, if it is what was asked for.
    fn named(&self, answer: &[Value]) -> Result<Vec<Assignment>, Trouble> {
        let fits = answer.len() == self.asked.len() && answer.iter().zip(&self.asked).all(|(value, channel)| value.kind() == channel.kind);
        if !fits {
            return Err(Trouble::NotUnderstood("the values read are not those asked for".to_owned()));
        }
        Ok(self.names.iter().zip(answer).map(|(name, value)| Assignment::new(name.clone(), *value)).collect())
    }
}
