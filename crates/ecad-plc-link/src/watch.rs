//! Keeping in touch with a PLC without working it: whether it is there, whether its program runs, and the names it has.
//!
//! # Semantics
//! - A watch has a thread of its own, and [`Watch::latest`] never waits for the PLC.
//! - It only looks ([`PlcDriver::look`]), so nobody has to have approved the address, and nothing can be written through it. It asks for no
//!   value either.
//! - The names are read as it connects, and again when the program is another. They are the same `Arc` until then.
//! - **Any trouble ends the connection,** a program that does not run too. The watch says what it was, waits, and connects again by itself. The
//!   names it knew stay. It does not try again after what only a person can put right ([`Trouble::needs_a_person`]).
//! - A watch that rests ([`Watch::rest`]) asks nothing, while somebody else is in touch with the PLC.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::address::Address;
use crate::plan::{SHORTEST_REST, Timing};
use crate::plc::{PlcDriver, PlcState, Trouble, Variable};
use crate::session::{NoThread, Standing, runs};
use crate::time::{Bell, Time};

/// A PLC that is looked at. Dropping it ends that, without waiting.
pub struct Watch {
    shared: Arc<Shared>,
    bell: Bell,
    at: Address,
}

/// The latest a watch knows.
#[derive(Debug, Clone)]
pub struct Seen {
    /// [`Standing::Working`]: the PLC answers and its program runs.
    pub standing: Standing,
    /// The names of the program, as of the last time they were read. `None`: they were not yet.
    pub names: Option<Arc<[Variable]>>,
    /// How long the PLC took to answer last.
    pub took: Option<Duration>,
    /// How long ago the trouble began. `None`: there is none.
    pub broken_for: Option<Duration>,
}

struct Shared {
    timing: Timing,
    time: Box<dyn Time>,
    board: Mutex<Board>,
}

struct Board {
    is_resting: bool,
    standing: Standing,
    names: Option<Arc<[Variable]>>,
    took: Option<Duration>,
    broken_at: Option<Duration>,
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stands(&self, standing: Standing) {
        let now = self.time.now();
        let mut board = self.board();
        if matches!(standing, Standing::Broken(_)) {
            board.broken_at.get_or_insert(now);
        } else {
            board.broken_at = None;
        }
        board.standing = standing;
    }

    /// Does `ask`, and notes how long it took.
    fn timed<T>(&self, ask: impl FnOnce() -> Result<T, Trouble>) -> Result<T, Trouble> {
        let since = self.time.now();
        let answer = ask()?;
        self.board().took = Some(self.time.now().saturating_sub(since));
        Ok(answer)
    }

    /// Keeps `names`, where they are others.
    fn know(&self, names: Vec<Variable>) {
        let mut board = self.board();
        if board.names.as_ref().is_none_or(|was| **was != *names) {
            board.names = Some(names.into());
        }
    }
}

impl Watch {
    /// Begins to look at the PLC at `at`, and asks it as often as `timing` has it for the state.
    ///
    /// # Errors
    /// [`NoThread`] when the computer gives no thread. A PLC that can't be reached is no error here: [`Watch::latest`] tells it.
    pub fn start(driver: Box<dyn PlcDriver>, at: Address, timing: Timing, time: Box<dyn Time>) -> Result<Watch, NoThread> {
        let board = Board { is_resting: false, standing: Standing::Connecting, names: None, took: None, broken_at: None };
        let shared = Arc::new(Shared { timing, time, board: Mutex::new(board) });
        let bell = Bell::default();
        let worker = Worker { shared: Arc::clone(&shared), bell: bell.clone(), driver, at: at.clone() };
        std::thread::Builder::new().name("plc-watch".to_owned()).spawn(move || worker.work()).map_err(|_| NoThread)?;
        Ok(Watch { shared, bell, at })
    }

    /// The address it looks at.
    pub fn at(&self) -> Address {
        self.at.clone()
    }

    /// The latest it knows.
    pub fn latest(&self) -> Seen {
        let now = self.shared.time.now();
        let board = self.shared.board();
        Seen {
            standing: board.standing.clone(),
            names: board.names.clone(),
            took: board.took,
            broken_for: board.broken_at.map(|since| now.saturating_sub(since)),
        }
    }

    /// Asks nothing from now on, or goes on. Meanwhile it stands as it did.
    pub fn rest(&self, is_resting: bool) {
        let was = std::mem::replace(&mut self.shared.board().is_resting, is_resting);
        if was && !is_resting {
            self.bell.look_again();
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.bell.ring();
    }
}

struct Worker {
    shared: Arc<Shared>,
    bell: Bell,
    driver: Box<dyn PlcDriver>,
    at: Address,
}

impl Worker {
    fn work(mut self) {
        while !self.bell.has_rung() {
            if let Err(trouble) = self.connected() {
                let is_over = trouble.needs_a_person();
                self.shared.stands(Standing::Broken(trouble));
                if is_over {
                    self.bell.wait_until(|| false);
                }
                self.pause(self.shared.timing.again);
            }
        }
        self.shared.stands(Standing::Ended);
    }

    /// Waits this long, and then as long as it is to rest.
    fn pause(&self, at_least: Duration) {
        self.shared.time.rest(&self.bell, at_least.max(SHORTEST_REST));
        self.bell.wait_until(|| !self.shared.board().is_resting);
    }

    /// Looks through one connection until the watch ends or something goes wrong.
    fn connected(&mut self) -> Result<(), Trouble> {
        let shared = Arc::clone(&self.shared);
        let mut plc = self.driver.look(self.at.clone())?;
        let state = shared.timed(|| plc.state())?;
        match state {
            PlcState::Running => {}
            PlcState::Stopped | PlcState::Other(_) => {
                // It may list them all the same.
                if let Ok(names) = plc.names() {
                    shared.know(names);
                }
                return Err(Trouble::NotRunning(state));
            }
            PlcState::Config | PlcState::NoProgram => return Err(Trouble::NotRunning(state)),
        }
        let mut program = None;
        loop {
            let now = plc.program()?;
            if program.replace(now) != Some(now) {
                shared.know(plc.names()?);
            }
            shared.stands(Standing::Working);
            self.pause(shared.timing.state);
            if self.bell.has_rung() {
                return Ok(());
            }
            shared.timed(|| runs(plc.as_mut()))?;
        }
    }
}
