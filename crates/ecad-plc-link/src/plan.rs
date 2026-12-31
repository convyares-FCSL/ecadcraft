//! What a session writes and reads, how often, and what of it the PLC has.
//!
//! # Semantics
//! - A [`Plan`] names every variable the session may write and every one it reads. There is no adding to it: a session takes another in its
//!   place ([`crate::session::Session::replan`]).
//! - A name can be given several types it may have ([`Plan::of_any_type`]). At each connection it takes the one it has in the PLC then.
//! - Capitals make no difference in a name, as in a PLC program.
//! - At each connection the plan is compared with what the PLC has. A name that is missing, of another type, not usable, a constant, or to be written and read-only is
//!   [`LeftOut`] with the reason, and the session goes on with the others.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::plc::{Channel, Variable, VariableKind, Wanted};
use crate::value::ValueType;

/// The least time between two rounds, so that a session never keeps a PLC busy without a break.
pub const SHORTEST_REST: Duration = Duration::from_millis(10);

/// How often things are done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// From the start of one round to the start of the next. A round that takes longer is followed by [`SHORTEST_REST`].
    pub round: Duration,
    /// How often the PLC is asked whether its program runs. That long can pass before a stop is noticed.
    pub state: Duration,
    /// The pause after a failure, before connecting again.
    pub again: Duration,
}

impl Default for Timing {
    fn default() -> Timing {
        Timing { round: Duration::from_millis(100), state: Duration::from_secs(1), again: Duration::from_secs(2) }
    }
}

/// Which values a round writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sending {
    /// Those that changed since they were last written on this connection. A value the program itself overwrites stays overwritten.
    Changes,
    /// All of them, every round.
    Everything,
}

/// What a session writes and reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    writes: Vec<Wanted>,
    reads: Vec<Wanted>,
    timing: Timing,
    sending: Sending,
}

/// Why a plan can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanFault {
    /// The name is in the same list twice.
    #[error("{0} is listed twice: keep one of them")]
    Twice(String),
}

impl Plan {
    /// A plan that writes and reads these names. A name may be in both lists.
    ///
    /// # Errors
    /// [`PlanFault`] when a list has a name twice.
    pub fn new(writes: Vec<Channel>, reads: Vec<Channel>, timing: Timing, sending: Sending) -> Result<Plan, PlanFault> {
        let wanted = |list: Vec<Channel>| list.into_iter().map(Wanted::from).collect();
        Plan::of_any_type(wanted(writes), wanted(reads), timing, sending)
    }

    /// [`Plan::new`] for names that may have one of several types.
    ///
    /// # Errors
    /// [`PlanFault`] when a list has a name twice.
    pub fn of_any_type(writes: Vec<Wanted>, reads: Vec<Wanted>, timing: Timing, sending: Sending) -> Result<Plan, PlanFault> {
        for list in [&writes, &reads] {
            let mut seen = HashSet::new();
            if let Some(twice) = list.iter().find(|channel| !seen.insert(key(&channel.name))) {
                return Err(PlanFault::Twice(twice.name.clone()));
            }
        }
        Ok(Plan { writes, reads, timing, sending })
    }

    /// The names it may write.
    pub fn writes(&self) -> &[Wanted] {
        &self.writes
    }

    /// The names it reads.
    pub fn reads(&self) -> &[Wanted] {
        &self.reads
    }

    pub(crate) fn timing(&self) -> Timing {
        self.timing
    }

    pub(crate) fn sending(&self) -> Sending {
        self.sending
    }

    pub(crate) fn check(&self, names: &[Variable]) -> Checked {
        let has: HashMap<String, &Variable> = names.iter().map(|variable| (key(&variable.name), variable)).collect();
        let mut left_out = Vec::new();
        let mut keep = |list: &[Wanted], direction: Direction| {
            let mut kept = Vec::new();
            for (place, wanted) in list.iter().enumerate() {
                match find(&has, wanted, direction) {
                    Ok(channel) => kept.push(Kept { place, channel }),
                    Err(why) => left_out.push(LeftOut { name: wanted.name.clone(), direction, why }),
                }
            }
            kept
        };
        let writes = keep(&self.writes, Direction::Write);
        let reads = keep(&self.reads, Direction::Read);
        Checked { writes, reads, left_out }
    }
}

/// Names that differ only in capitals are the same name.
pub(crate) fn key(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// The name as the PLC spells it with the type it has there, or why it can't be used.
fn find(has: &HashMap<String, &Variable>, wanted: &Wanted, direction: Direction) -> Result<Channel, Why> {
    let variable = has.get(&key(&wanted.name)).ok_or(Why::Missing)?;
    match &variable.kind {
        VariableKind::NotUsable(found) => Err(Why::NotUsable { found: found.clone() }),
        VariableKind::Usable(found) if !wanted.kinds.contains(found) => Err(match wanted.kinds[..] {
            [wanted] => Why::OtherType { wanted, found: *found },
            _ => Why::NoneOf { wanted: wanted.kinds.clone(), found: *found },
        }),
        VariableKind::Usable(_) if variable.constant => Err(Why::Constant),
        VariableKind::Usable(_) if variable.read_only && direction == Direction::Write => Err(Why::ReadOnly),
        VariableKind::Usable(found) => Ok(Channel::new(variable.name.clone(), *found)),
    }
}

/// A plan as the connected PLC can do it.
pub(crate) struct Checked {
    pub(crate) writes: Vec<Kept>,
    pub(crate) reads: Vec<Kept>,
    pub(crate) left_out: Vec<LeftOut>,
}

/// A channel the PLC has, spelled as it spells it, with its place in the list of the plan.
pub(crate) struct Kept {
    pub(crate) place: usize,
    pub(crate) channel: Channel,
}

/// A name of the plan that is not used on this connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// The name, as the plan has it.
    pub name: String,
    /// The list it is in.
    pub direction: Direction,
    /// Why it is left out.
    pub why: Why,
}

/// Which way a value goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// To the PLC.
    Write,
    /// From the PLC.
    Read,
}

/// Why a name is left out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Why {
    /// The PLC has no such name.
    #[error("the PLC has no such name")]
    Missing,
    /// It has another type.
    #[error("it is {found} in the PLC, not {wanted}")]
    OtherType {
        /// The type in the plan.
        wanted: ValueType,
        /// The type in the PLC.
        found: ValueType,
    },
    /// It has a type that is none of those it may have.
    #[error("it is {found} in the PLC, which does not fit")]
    NoneOf {
        /// The types in the plan.
        wanted: Vec<ValueType>,
        /// The type in the PLC.
        found: ValueType,
    },
    /// Its type is not one that can be used.
    #[error("its type can't be used here: {found}")]
    NotUsable {
        /// The type in the PLC.
        found: String,
    },
    /// It is a constant.
    #[error("it is a constant")]
    Constant,
    /// The PLC does not let it be written.
    #[error("the PLC lets it be read, not written")]
    ReadOnly,
}
