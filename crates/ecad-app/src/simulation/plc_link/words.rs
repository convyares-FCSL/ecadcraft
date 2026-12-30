//! What the PLC link says in words, in the language shown.

use ecad_engine::simulation::plc::NotJoined;
use ecad_engine::simulation::plc::channels::Stands;
use ecad_plc_link::plc::{PlcState, Trouble};
use ecad_plc_link::value::Value;
use ecad_simulation::held::Kept;
use ecad_text_macros::tr;

use crate::simulation::words::number;

/// What went wrong on the way to a PLC, and what a person can do about it. `is_elsewhere`: the PLC is on another computer, which takes a
/// route.
pub(super) fn trouble(why: &Trouble, is_elsewhere: bool) -> String {
    match why {
        Trouble::NotInstalled { .. } => tr!("simulation.plc.trouble.not_installed").into(),
        Trouble::NotStarted => tr!("simulation.plc.trouble.not_started").into(),
        Trouble::NoRoute(address) if is_elsewhere => tr!("simulation.plc.trouble.no_route", address = address.to_string()),
        Trouble::NoRoute(address) => tr!("simulation.plc.trouble.no_runtime", address = address.to_string()),
        Trouble::NotRunning(state) => state_words(*state),
        Trouble::NoSuchName(name) => tr!("simulation.plc.trouble.no_name", name = name.clone()),
        Trouble::WrongType { name, wanted, found } => {
            tr!("simulation.plc.trouble.wrong_type", name = name.clone(), found = found.clone(), wanted = wanted.to_string())
        }
        Trouble::ProgramChanged => tr!("simulation.plc.trouble.changed").into(),
        Trouble::GoneAway => tr!("simulation.plc.trouble.gone").into(),
        Trouble::NotUnderstood(answer) => tr!("simulation.plc.trouble.not_understood", answer = answer.clone()),
    }
}

/// How the program of a PLC stands, and what to do where it does not run.
pub(super) fn state_words(state: PlcState) -> String {
    match state {
        PlcState::Running => tr!("simulation.plc.state.running").into(),
        PlcState::Stopped => tr!("simulation.plc.state.stopped").into(),
        PlcState::Config => tr!("simulation.plc.state.config").into(),
        PlcState::NoProgram => tr!("simulation.plc.state.no_program").into(),
        PlcState::Other(state) => tr!("simulation.plc.state.other", state = state),
    }
}

/// Why a trial was not joined.
pub(super) fn not_joined(why: &NotJoined) -> String {
    match why {
        NotJoined::NoTrial => tr!("simulation.press_run_first").into(),
        NotJoined::Plan(ecad_plc_link::plan::PlanFault::Twice(name)) => tr!("simulation.plc.twice", name = name.clone()),
        NotJoined::NoThread(_) => tr!("simulation.plc.no_thread").into(),
    }
}

/// Why the program does not get an input. `name`: that of another channel.
pub(super) fn not_got(stands: &Stands, name: impl Fn(&Kept) -> Option<String>) -> String {
    match stands {
        Stands::NoName => tr!("simulation.plc.not_got.no_name").into(),
        Stands::Safety
        | Stands::NotTried
        | Stands::Off
        | Stands::SameName(_)
        | Stands::NotChecked
        | Stands::Missing
        | Stands::DoesNotFit { .. }
        | Stands::Constant => {
            tr!("simulation.plc.not_got.because", why = self::stands(stands, true, name))
        }
        Stands::Matched(_) => String::new(),
    }
}

/// How a channel stands with the PLC. `is_input`: the PLC reads it.
pub(super) fn stands(stands: &Stands, is_input: bool, name: impl Fn(&Kept) -> Option<String>) -> String {
    match stands {
        Stands::Safety => tr!("simulation.plc.stands.safety").into(),
        Stands::NotTried => tr!("simulation.plc.stands.not_tried").into(),
        Stands::Off if is_input => tr!("simulation.plc.stands.off_in").into(),
        Stands::Off => tr!("simulation.plc.stands.off_out").into(),
        Stands::NoName if is_input => tr!("simulation.plc.stands.no_name_in").into(),
        Stands::NoName => tr!("simulation.plc.stands.no_name_out").into(),
        Stands::SameName(others) => {
            let others: Vec<String> = others.iter().filter_map(name).collect();
            tr!("simulation.plc.stands.same_name", others = others.join(", "))
        }
        Stands::NotChecked => tr!("simulation.plc.stands.not_checked").into(),
        Stands::Missing => tr!("simulation.plc.stands.missing").into(),
        Stands::DoesNotFit { found } => tr!("simulation.plc.stands.does_not_fit", found = found.clone()),
        Stands::Constant => tr!("simulation.plc.stands.constant").into(),
        Stands::Matched(_) => tr!("simulation.plc.stands.matched").into(),
    }
}

/// A value as the PLC has it: `1`, `16384`, `50.5`.
pub(super) fn value(of: Value) -> String {
    match of.number() {
        Some(is) => number(is),
        None => if of == Value::Bool(true) || of == Value::Bit(true) { "1" } else { "0" }.to_owned(),
    }
}

/// The part of a variable's name after its last dot.
pub(super) fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// `10.0.0.1`, and of an AMS NetId `10.0.0.1.1.1`.
pub(super) fn dotted<const N: usize>(of: [u8; N]) -> String {
    of.map(|part| part.to_string()).join(".")
}
