//! What a trial says in words, in the language shown.

use ecad_electrical::circuits::simulation::page::Offer;
use ecad_electrical::circuits::simulation::run::{Act, State};
use ecad_engine::simulation::things::{Happened, Reading};
use ecad_text_macros::tr;

/// What an offer does, for a menu and for the words under the pointer.
pub(crate) fn offer(o: &Offer) -> String {
    if let Act::Turn { position, .. } = o.act {
        return tr!("simulation.offer.turn", position = position.to_string());
    }
    // The rest are whole phrases, found by their English.
    crate::text::label(&o.to_string()).to_string()
}

/// How a device stands.
pub(crate) fn state(state: State) -> String {
    match state {
        State::Unknown => tr!("simulation.state.unknown").into(),
        State::Joined => tr!("simulation.state.joined").into(),
        State::Off => tr!("simulation.state.off").into(),
        State::On => tr!("simulation.state.on").into(),
        State::Tripped => tr!("simulation.state.tripped").into(),
        State::PulledIn => tr!("simulation.state.in").into(),
        State::Lit => tr!("simulation.state.lit").into(),
        State::Working => tr!("simulation.state.working").into(),
        State::Turning { forward, speed } => turning(forward, speed),
        State::Jammed => tr!("simulation.state.jammed").into(),
        State::Broken => tr!("simulation.state.broken").into(),
        State::At { position } => tr!("simulation.state.position", position = position.to_string()),
        State::WaitsForReset => tr!("simulation.state.waits_reset").into(),
        State::WaitsForFeedback => tr!("simulation.state.waits_feedback").into(),
        State::WaitsForChannel => tr!("simulation.state.waits_channel").into(),
    }
}

/// `100 %`, `backward 40 %`.
fn turning(forward: bool, speed: f64) -> String {
    let percent = format!("{:.0} %", speed * 100.0);
    if forward { percent } else { tr!("simulation.state.backward", speed = percent) }
}

/// Whether a state is one that works.
pub(crate) fn is_on(state: State) -> bool {
    matches!(state, State::On | State::PulledIn | State::Lit | State::Working | State::Turning { .. })
}

/// `1.25 A`, `≥ 20 mA`.
pub(crate) fn amps(amps: f64, complete: bool) -> String {
    let least = if complete { "" } else { "\u{2265} " };
    match amps {
        a if a < 0.000_5 => format!("{least}0 A"),
        a if a < 0.099_5 => format!("{least}{:.0} mA", a * 1000.0),
        a if a < 9.995 => format!("{least}{a:.2} A"),
        a => format!("{least}{a:.1} A"),
    }
}

/// Amps up to this that are not complete are only what an unknown load is reckoned with: they say nothing.
const SAYS_NOTHING: f64 = 0.01;

/// Whether amps say something.
pub(crate) fn is_known(amps: f64, complete: bool) -> bool {
    complete || amps > SAYS_NOTHING
}

/// `230 V  1.25 A`; the volts alone where the amps are not known.
pub(crate) fn figure(v: f64, a: f64, complete: bool) -> String {
    if is_known(a, complete) { format!("{}  {}", volts(v), amps(a, complete)) } else { volts(v) }
}

/// `230 V`, `24.0 V`.
pub(crate) fn volts(v: f64) -> String {
    if v < 99.95 { format!("{v:.1} V") } else { format!("{v:.0} V") }
}

/// What a thing shows, in one line.
pub(crate) fn reading(r: &Reading) -> String {
    match r {
        Reading::Device { state: State::Off, coil: true, time: None, .. } => tr!("simulation.state.out").into(),
        Reading::Device { state: s, time: Some(time), .. } => {
            let left = format!("{:.1}", f64::from(time.of_ms.saturating_sub(time.ran_ms)) / 1000.0);
            tr!("simulation.state.time_left", state = state(*s), seconds = left)
        }
        Reading::Device { state: s, drawn: Some(drawn), .. } if is_on(*s) && drawn.amps > 0.0 && is_known(drawn.amps, drawn.complete) => {
            format!("{}, {}", state(*s), amps(drawn.amps, drawn.complete))
        }
        Reading::Device { state: s, .. } => state(*s),
        Reading::Channel { on, forced } => {
            let bit = if *on { "1" } else { "0" };
            if *forced { tr!("simulation.state.forced", value = bit.to_string()) } else { bit.to_string() }
        }
        Reading::Wire { cut: true, .. } => tr!("simulation.state.cut").into(),
        Reading::Wire { volts: v, amps: a, complete, .. } => figure(*v, *a, *complete),
        Reading::Mains { there } => state(if *there { State::On } else { State::Off }),
    }
}

/// What went wrong. What the circuit found by itself says so in its own words.
pub(crate) fn happened(what: &Happened) -> String {
    match what {
        Happened::ByItself(what) => what.to_string(),
        Happened::Tripped => tr!("simulation.trouble.by_hand").into(),
        Happened::BurntOut => tr!("simulation.trouble.burnt_out").into(),
    }
}
