//! Working a PLC beside the caller: values go in, answers come out, and nothing waits.
//!
//! # Semantics
//! - A session has a thread of its own. [`Session::give`] and [`Session::latest`] only take and copy what is kept between the two, which is
//!   never held during a call to the PLC.
//! - **One round** writes the values given (all, or those that changed), then reads every name. A name that was given no value is not written.
//! - **Any trouble ends the connection.** The session says what it was ([`Standing::Broken`]), waits, connects again, looks every name up
//!   again and writes every value again. The last values read stay, with an age that grows.
//! - A PLC whose program does not run is such a trouble: nothing is written to it, and its values are not taken as fresh.
//! - **Stopping** ends the thread after the call to the PLC that is under way, which a driver answers in bounded time. No write starts after
//!   it. What was written stays in the PLC as it is.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::address::Approved;
use crate::plan::{Checked, LeftOut, Plan, SHORTEST_REST, Sending, key};
use crate::plc::{Assignment, Channel, PlcConnection, PlcDriver, PlcState, Trouble};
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
    /// The value is no number, or has no end.
    #[error("the value for {0} is not a number")]
    NoNumber(String),
}

/// The computer gave no thread to work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the link to the PLC could not be started: close other programs and try again")]
pub struct NoThread;

struct Shared {
    plan: Plan,
    time: Box<dyn Time>,
    board: Mutex<Board>,
}

/// What the caller and the thread leave for each other.
struct Board {
    /// For each name the plan writes, the value last given.
    given: Vec<Option<Value>>,
    standing: Standing,
    values: Vec<Assignment>,
    asked_at: Option<Duration>,
    left_out: Vec<LeftOut>,
    rounds: u64,
    took: Option<Duration>,
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Session {
    /// Starts working that PLC to that plan.
    ///
    /// # Errors
    /// [`NoThread`] when the computer gives no thread. A PLC that can't be reached is no error here: [`Session::latest`] tells it.
    pub fn start(driver: Box<dyn PlcDriver>, to: Approved, plan: Plan, time: Box<dyn Time>) -> Result<Session, NoThread> {
        let board = Board {
            given: vec![None; plan.writes().len()],
            standing: Standing::Connecting,
            values: Vec::new(),
            asked_at: None,
            left_out: Vec::new(),
            rounds: 0,
            took: None,
        };
        let shared = Arc::new(Shared { plan, time, board: Mutex::new(board) });
        let bell = Bell::default();
        let worker = Worker { shared: Arc::clone(&shared), bell: bell.clone(), driver, to };
        let thread = std::thread::Builder::new().name("plc-link".to_owned()).spawn(move || worker.work()).map_err(|_| NoThread)?;
        Ok(Session { shared, bell, thread })
    }

    /// Hands in values to write from the next round on. A name keeps its value until it is given another.
    ///
    /// # Errors
    /// Every value that is [`Refused`]. None of the values is taken then.
    pub fn give(&self, values: &[Assignment]) -> Result<(), RefusedValues> {
        let mut taken = Vec::new();
        let mut refused = Vec::new();
        for given in values {
            match self.place(given) {
                Ok(place) => taken.push((place, given.value)),
                Err(why) => refused.push(why),
            }
        }
        if !refused.is_empty() {
            return Err(RefusedValues(refused));
        }
        let mut board = self.shared.board();
        for (place, value) in taken {
            if let Some(slot) = board.given.get_mut(place) {
                *slot = Some(value);
            }
        }
        Ok(())
    }

    fn place(&self, given: &Assignment) -> Result<usize, Refused> {
        let asked = key(&given.name);
        let mut writes = self.shared.plan.writes().iter().enumerate();
        let (place, channel) = writes.find(|(_, channel)| key(&channel.name) == asked).ok_or_else(|| Refused::NotListed(given.name.clone()))?;
        if channel.kind != given.value.kind() {
            return Err(Refused::OtherType { name: given.name.clone(), wanted: channel.kind, given: given.value.kind() });
        }
        if !given.value.is_sound() {
            return Err(Refused::NoNumber(given.name.clone()));
        }
        Ok(place)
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
        }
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
}

/// Says that the session has ended, however its thread ends.
struct SaysEnded(Arc<Shared>);

impl Drop for SaysEnded {
    fn drop(&mut self) {
        self.0.board().standing = Standing::Ended;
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
        while !self.bell.has_rung() {
            if let Err(trouble) = self.connected() {
                self.shared.board().standing = Standing::Broken(trouble);
                self.shared.time.rest(&self.bell, self.shared.plan.timing().again.max(SHORTEST_REST));
            }
        }
    }

    /// Works one connection until the session is stopped or something goes wrong. Returning drops the connection.
    fn connected(&mut self) -> Result<(), Trouble> {
        let mut plc = self.driver.connect(&self.to)?;
        runs(plc.as_mut())?;
        let checked = self.shared.plan.check(&plc.names()?);
        let mut round = Round::new(&checked, &self.shared.plan, self.shared.time.now());
        {
            let mut board = self.shared.board();
            board.values.retain(|old| round.names.contains(&old.name));
            board.left_out = checked.left_out;
        }
        loop {
            let started = self.shared.time.now();
            if self.round(plc.as_mut(), &mut round, started)? == Next::Stop {
                return Ok(());
            }
            let took = self.shared.time.now().saturating_sub(started);
            {
                let mut board = self.shared.board();
                board.standing = Standing::Working;
                board.rounds += 1;
                board.took = Some(took);
            }
            self.shared.time.rest(&self.bell, self.shared.plan.timing().round.saturating_sub(took).max(SHORTEST_REST));
        }
    }

    fn round(&self, plc: &mut dyn PlcConnection, round: &mut Round, started: Duration) -> Result<Next, Trouble> {
        // With nothing to read, only the state tells that the PLC is still there.
        if round.asked.is_empty() || started.saturating_sub(round.state_at) >= self.shared.plan.timing().state {
            if self.bell.has_rung() {
                return Ok(Next::Stop);
            }
            runs(plc)?;
            round.state_at = started;
        }
        let values = round.due(&self.shared.board().given, self.shared.plan.sending());
        if self.bell.has_rung() {
            return Ok(Next::Stop);
        }
        if !values.is_empty() {
            plc.write(&values)?;
        }
        if self.bell.has_rung() {
            return Ok(Next::Stop);
        }
        if !round.asked.is_empty() {
            let asked_at = self.shared.time.now();
            let answer = plc.read(&round.asked)?;
            let values = round.named(&answer)?;
            let mut board = self.shared.board();
            board.values = values;
            board.asked_at = Some(asked_at);
        }
        Ok(Next::GoOn)
    }
}

fn runs(plc: &mut dyn PlcConnection) -> Result<(), Trouble> {
    match plc.state()? {
        PlcState::Running => Ok(()),
        state @ (PlcState::Stopped | PlcState::Config | PlcState::NoProgram | PlcState::Other(_)) => Err(Trouble::NotRunning(state)),
    }
}

/// What the rounds of one connection share. A new connection starts a new one, so everything is written again.
struct Round {
    /// The names to write, each with its place in the plan and the value last written.
    writes: Vec<(usize, Channel, Option<Value>)>,
    /// The names to read, as the PLC spells them.
    asked: Vec<Channel>,
    /// The same names, as the plan has them.
    names: Vec<String>,
    /// When the PLC last said that it runs.
    state_at: Duration,
}

impl Round {
    fn new(checked: &Checked, plan: &Plan, state_at: Duration) -> Round {
        Round {
            writes: checked.writes.iter().map(|kept| (kept.place, kept.channel.clone(), None)).collect(),
            asked: checked.reads.iter().map(|kept| kept.channel.clone()).collect(),
            names: checked.reads.iter().filter_map(|kept| plan.reads().get(kept.place)).map(|channel| channel.name.clone()).collect(),
            state_at,
        }
    }

    /// The values this round writes. They count as written: when writing them fails, the connection ends and this goes with it.
    fn due(&mut self, given: &[Option<Value>], sending: Sending) -> Vec<Assignment> {
        let mut values = Vec::new();
        for (place, channel, written) in &mut self.writes {
            let Some(value) = given.get(*place).copied().flatten() else { continue };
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
