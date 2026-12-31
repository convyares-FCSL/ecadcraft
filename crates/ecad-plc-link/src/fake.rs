//! A PLC in memory and a time that stands still, for tests.
//!
//! # Semantics
//! - [`FakePlc`] is the PLC and the driver to it: a clone is the same PLC, so a test hands one to a session and works the other. It can lose
//!   a name, change a type, restart, stop, go away and answer slowly.
//! - It is as strict as a driver must be: a name that was not listed on that connection, or a value of another type, is a [`Trouble`].
//! - [`FakeTime`] moves only when a test says so. A session rests until [`FakeTime::step`] lets it go on, so a test sees each round by itself
//!   and nothing really waits.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::address::{Address, Approved};
use crate::plan::key;
use crate::plc::{Assignment, Channel, CycleNames, PlcConnection, PlcDriver, PlcReader, PlcState, Trouble, Variable, VariableKind};
use crate::time::{Bell, Time};
use crate::value::Value;

/// How long a test waits for a thread before it is told that nothing came. A test that passes never waits for it.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long the fake driver waits for an answer, in the fake time.
pub const TIMEOUT: Duration = Duration::from_secs(1);

/// A time that a test moves.
#[derive(Clone, Default)]
pub struct FakeTime(Arc<(Mutex<Clock>, Condvar)>);

#[derive(Default)]
struct Clock {
    now: Duration,
    /// How many rests were begun, and how many of them may end.
    begun: u64,
    let_go: u64,
    /// The bell of the session that rests.
    bell: Option<Bell>,
}

impl FakeTime {
    /// A time that stands at zero.
    pub fn new() -> FakeTime {
        FakeTime::default()
    }

    /// Moves it on.
    pub fn advance(&self, by: Duration) {
        self.clock().now += by;
    }

    /// Waits until the session rests. `false`: it did not.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        self.wait_for(|clock| clock.begun > clock.let_go)
    }

    /// Lets the session rest to the end, go on, and come to its next rest. `false`: it did not get there.
    #[must_use]
    pub fn step(&self) -> bool {
        self.let_go() && self.at_rest()
    }

    /// Lets the session go on without waiting for its next rest.
    #[must_use]
    pub fn let_go(&self) -> bool {
        if !self.at_rest() {
            return false;
        }
        let bell = {
            let mut clock = self.clock();
            clock.let_go = clock.begun;
            clock.bell.take()
        };
        if let Some(bell) = bell {
            bell.look_again();
        }
        true
    }

    fn wait_for(&self, there: impl Fn(&Clock) -> bool) -> bool {
        let waited = self.0.1.wait_timeout_while(self.clock(), PATIENCE, |clock| !there(clock));
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    fn clock(&self) -> MutexGuard<'_, Clock> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Time for FakeTime {
    fn now(&self) -> Duration {
        self.clock().now
    }

    fn rest(&self, bell: &Bell, at_most: Duration) {
        let this = {
            let mut clock = self.clock();
            clock.begun += 1;
            clock.bell = Some(bell.clone());
            clock.begun
        };
        self.0.1.notify_all();
        bell.wait_until(|| self.clock().let_go >= this);
        self.clock().now += at_most;
    }
}

/// A PLC in memory.
#[derive(Clone)]
pub struct FakePlc {
    world: Arc<(Mutex<World>, Condvar)>,
    time: FakeTime,
}

struct World {
    /// By the name in small letters.
    variables: BTreeMap<String, FakeVariable>,
    state: PlcState,
    /// Goes up with each restart, which makes the handles of older connections void.
    program: u64,
    /// How many more calls are answered before it goes away. `None`: it stays.
    calls_left: Option<u32>,
    connecting_fails: Option<Trouble>,
    cycles: Option<CycleNames>,
    slow: Duration,
    held: bool,
    /// Whether a call waits for the hold to end.
    waiting: bool,
    written: Vec<Assignment>,
    /// How many values were read.
    read: usize,
    connected_to: Vec<Address>,
    looked_at: Vec<Address>,
}

struct FakeVariable {
    name: String,
    holds: Holds,
    constant: bool,
    read_only: bool,
}

enum Holds {
    Value(Value),
    Other { type_name: String, size: u32 },
}

impl FakePlc {
    /// A PLC that runs and has no variables. Slow answers pass on this time.
    pub fn new(time: &FakeTime) -> FakePlc {
        let world = World {
            variables: BTreeMap::new(),
            state: PlcState::Running,
            program: 0,
            calls_left: None,
            connecting_fails: None,
            cycles: None,
            slow: Duration::ZERO,
            held: false,
            waiting: false,
            written: Vec::new(),
            read: 0,
            connected_to: Vec::new(),
            looked_at: Vec::new(),
        };
        FakePlc { world: Arc::new((Mutex::new(world), Condvar::new())), time: time.clone() }
    }

    /// Gives it a variable, or gives the variable of that name another type and value.
    pub fn add(&self, name: &str, value: Value) {
        self.put(name, Holds::Value(value), false);
    }

    /// Gives it a constant.
    pub fn add_constant(&self, name: &str, value: Value) {
        self.put(name, Holds::Value(value), true);
    }

    /// Gives it a variable of a type that can't be used.
    pub fn add_not_usable(&self, name: &str, type_name: &str, size: u32) {
        self.put(name, Holds::Other { type_name: type_name.to_owned(), size }, false);
    }

    fn put(&self, name: &str, holds: Holds, constant: bool) {
        self.world().variables.insert(key(name), FakeVariable { name: name.to_owned(), holds, constant, read_only: false });
    }

    /// Lets a variable be read and not written.
    pub fn lock(&self, name: &str) {
        if let Some(variable) = self.world().variables.get_mut(&key(name)) {
            variable.read_only = true;
        }
    }

    /// Takes a variable away.
    pub fn remove(&self, name: &str) {
        self.world().variables.remove(&key(name));
    }

    /// The value a variable has. `None`: there is none of that name, or its type can't be used.
    pub fn value(&self, name: &str) -> Option<Value> {
        match self.world().variables.get(&key(name))?.holds {
            Holds::Value(value) => Some(value),
            Holds::Other { .. } => None,
        }
    }

    /// Every value written to it so far, in order.
    pub fn written(&self) -> Vec<Assignment> {
        self.world().written.clone()
    }

    /// How many values were read from it so far.
    pub fn read_count(&self) -> usize {
        self.world().read
    }

    /// The addresses it was connected to, in order.
    pub fn connected_to(&self) -> Vec<Address> {
        self.world().connected_to.clone()
    }

    /// The addresses that were only looked at, in order.
    pub fn looked_at(&self) -> Vec<Address> {
        self.world().looked_at.clone()
    }

    /// Restarts it: what older connections know of its names is void.
    pub fn restart(&self) {
        self.world().program += 1;
    }

    /// Puts it in a state. It still answers, as a stopped PLC does.
    pub fn set_state(&self, state: PlcState) {
        self.world().state = state;
    }

    /// It answers this many more calls, and none after that until [`Self::come_back`].
    pub fn go_away_after(&self, calls: u32) {
        self.world().calls_left = Some(calls);
    }

    /// It answers again.
    pub fn come_back(&self) {
        self.world().calls_left = None;
    }

    /// What connecting to it fails with. `None`: it does not fail.
    pub fn fail_connecting(&self, trouble: Option<Trouble>) {
        self.world().connecting_fails = trouble;
    }

    /// The names it tells its cycles by, from the next connection on. A test gives it the variables too.
    pub fn tell_cycles(&self, names: CycleNames) {
        self.world().cycles = Some(names);
    }

    /// Takes this long for each answer. From [`TIMEOUT`] on, the driver gives up.
    pub fn answer_slowly(&self, each: Duration) {
        self.world().slow = each;
    }

    /// Keeps every call waiting until [`Self::release`].
    pub fn hold(&self) {
        self.world().held = true;
    }

    /// Waits until a call is kept waiting. `false`: none came.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        let waited = self.world.1.wait_timeout_while(self.world(), PATIENCE, |world| !world.waiting);
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    /// Lets the calls go on.
    pub fn release(&self) {
        self.world().held = false;
        self.world.1.notify_all();
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.world.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One call to the PLC: it may be held, take its time, or get no answer.
    fn call(&self) -> Result<MutexGuard<'_, World>, Trouble> {
        let mut world = self.world();
        while world.held {
            world.waiting = true;
            self.world.1.notify_all();
            world = self.world.1.wait(world).unwrap_or_else(PoisonError::into_inner);
        }
        world.waiting = false;
        self.time.advance(world.slow.min(TIMEOUT));
        if world.slow >= TIMEOUT {
            return Err(Trouble::GoneAway);
        }
        match &mut world.calls_left {
            Some(0) => return Err(Trouble::GoneAway),
            Some(left) => *left -= 1,
            None => {}
        }
        Ok(world)
    }
}

impl PlcDriver for FakePlc {
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble> {
        let made = self.reached(|world| world.connected_to.push(to.address()))?;
        Ok(Box::new(made))
    }

    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble> {
        let made = self.reached(|world| world.looked_at.push(at))?;
        Ok(Box::new(made))
    }
}

impl FakePlc {
    fn reached(&self, note: impl FnOnce(&mut World)) -> Result<FakeConnection, Trouble> {
        let mut world = self.call()?;
        if let Some(trouble) = &world.connecting_fails {
            return Err(trouble.clone());
        }
        note(&mut world);
        Ok(FakeConnection { plc: self.clone(), program: world.program, listed: BTreeSet::new() })
    }
}

struct FakeConnection {
    plc: FakePlc,
    program: u64,
    /// The names it listed, as they are spelled.
    listed: BTreeSet<String>,
}

impl FakeConnection {
    fn call(&self) -> Result<MutexGuard<'_, World>, Trouble> {
        let world = self.plc.call()?;
        if world.program == self.program { Ok(world) } else { Err(Trouble::ProgramChanged) }
    }
}

impl World {
    /// The value of a name that was listed, if it is of the type wanted.
    fn held_by<'a>(&'a mut self, listed: &BTreeSet<String>, wanted: &Channel) -> Result<&'a mut Value, Trouble> {
        let missing = || Trouble::NoSuchName(wanted.name.clone());
        if !listed.contains(&wanted.name) {
            return Err(missing());
        }
        let found = match &mut self.variables.get_mut(&key(&wanted.name)).ok_or_else(missing)?.holds {
            Holds::Value(value) => {
                let kind = value.kind();
                if kind == wanted.kind {
                    return Ok(value);
                }
                kind.to_string()
            }
            Holds::Other { type_name, .. } => type_name.clone(),
        };
        Err(Trouble::WrongType { name: wanted.name.clone(), wanted: wanted.kind, found })
    }
}

impl PlcReader for FakeConnection {
    fn state(&mut self) -> Result<PlcState, Trouble> {
        Ok(self.plc.call()?.state)
    }

    fn names(&mut self) -> Result<Vec<Variable>, Trouble> {
        let list: Vec<Variable> = self.call()?.variables.values().map(FakeVariable::listed).collect();
        self.listed = list.iter().map(|variable| variable.name.clone()).collect();
        Ok(list)
    }

    fn program(&mut self) -> Result<u64, Trouble> {
        let world = self.call()?;
        let mut hasher = DefaultHasher::new();
        for variable in world.variables.values().map(FakeVariable::listed) {
            (variable.name, variable.size, variable.constant, variable.read_only, format!("{:?}", variable.kind)).hash(&mut hasher);
        }
        Ok(hasher.finish())
    }

    fn read(&mut self, wanted: &[Channel]) -> Result<Vec<Value>, Trouble> {
        let mut world = self.call()?;
        let mut values = Vec::with_capacity(wanted.len());
        for channel in wanted {
            values.push(*world.held_by(&self.listed, channel)?);
        }
        world.read += values.len();
        Ok(values)
    }

    fn cycles(&self) -> Option<CycleNames> {
        self.plc.world().cycles.clone()
    }
}

impl PlcConnection for FakeConnection {
    fn write(&mut self, values: &[Assignment]) -> Result<(), Trouble> {
        let mut world = self.call()?;
        for given in values {
            *world.held_by(&self.listed, &Channel::new(given.name.clone(), given.value.kind()))? = given.value;
            world.written.push(given.clone());
        }
        Ok(())
    }
}

impl FakeVariable {
    fn listed(&self) -> Variable {
        let (kind, size) = match &self.holds {
            Holds::Value(value) => (VariableKind::Usable(value.kind()), u32::try_from(value.kind().size()).unwrap_or(u32::MAX)),
            Holds::Other { type_name, size } => (VariableKind::NotUsable(type_name.clone()), *size),
        };
        Variable { name: self.name.clone(), kind, size, constant: self.constant, read_only: self.read_only }
    }
}
