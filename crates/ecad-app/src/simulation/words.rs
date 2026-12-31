//! What a trial says in words, in the language shown.

use ecad_engine::simulation::graph::clock;
use ecad_engine::simulation::things::{Positions, Reading};
use ecad_engine::simulation::{NotBegun, NotDone};
use ecad_simulation::names::PositionNames;
use ecad_simulation::page::Offer;
use ecad_simulation::record::{Change, Row, Shown};
use ecad_simulation::run::{Act, State, Timing};
use ecad_simulation::said::Said;
use ecad_simulation::script::{Measure, NotRun, Refusal};
use ecad_simulation::signals::{Beyond, Side, Span, Value};
use ecad_text_macros::tr;

use crate::text::said;

/// All that is wrong with a test or a setup.
pub(crate) fn refusal(why: &Refusal) -> String {
    why.sentences().iter().map(said).collect::<Vec<_>>().join("; ")
}

/// Why nothing was done to the circuit.
pub(crate) fn not_done(why: &NotDone) -> String {
    match why {
        NotDone::TestRuns => tr!("simulation.test_runs").to_string(),
        NotDone::PlcWorks => tr!("simulation.plc_works").to_string(),
        NotDone::Refused(why) => said(&why.sentence()),
    }
}

/// Why the circuit is not tried.
pub(crate) fn not_begun(why: &NotBegun) -> String {
    match why {
        NotBegun::Past => tr!("simulation.past").to_string(),
        NotBegun::Refused(why) => refusal(why),
    }
}

/// A text of a result: what it says, where that is known, and else as its file has it.
pub(crate) fn told(what: &Said, text: &str) -> String {
    what.sentence().map_or_else(|| text.to_string(), said)
}

/// What an offer does to a thing that takes `takes`, for a menu and for the words under the pointer.
pub(crate) fn offer(o: &Offer, takes: Option<&Span>) -> String {
    let with_unit = |to: f64| value(&Value { is: Some(to), unit: takes.and_then(|t| t.unit.clone()) });
    if let Act::Set { to, .. } = o.act {
        return tr!("simulation.offer.set_to", value = with_unit(to));
    }
    if let Act::ForceValue { to, .. } = o.act {
        return tr!("simulation.offer.force_to", value = with_unit(to));
    }
    // The rest are whole phrases, found by their English.
    crate::text::label(&o.to_string()).to_string()
}

/// A position within a sentence: the drawing's name of it, else `position 2`.
fn position(of: &Positions, at: u32) -> String {
    let called = of.called(at);
    if of.names.is_empty() { tr!("simulation.tip.position", n = called) } else { called }
}

/// Where a selector stands, and where it goes when it is let go.
pub(crate) fn at_position(of: &Positions) -> String {
    let at = position(of, of.at);
    match of.springs.back_from(of.at) {
        Some(back) => tr!("simulation.tip.at_sprung", position = at, back = position(of, back)),
        None => tr!("simulation.tip.at_position", position = at),
    }
}

/// That a selector goes back from `at` by itself, and where to. Empty: it stays there.
pub(crate) fn goes_back(of: &Positions, at: u32) -> String {
    of.springs.back_from(at).map(|back| tr!("simulation.springs.goes_back", back = position(of, back))).unwrap_or_default()
}

/// Where an offer turns a selector to. `None`: it does something else.
pub(crate) fn turned_by(o: &Offer, of: &Positions) -> Option<String> {
    let to = match o.act {
        Act::Turn { position, .. } => position,
        // One of two positions is at the other after each press.
        Act::Press(_) => 1 - of.at.min(1),
        Act::LetGo(_) => return of.springs.back_from(of.at).map(|back| tr!("simulation.tip.let_go_to", back = position(of, back))),
        _ => return None,
    };
    let turned = position(of, to);
    Some(match (of.springs.back_from(to), o.let_go) {
        (Some(back), Some(_)) => tr!("simulation.tip.turn_and_back", position = turned, back = position(of, back)),
        (Some(_), None) => tr!("simulation.tip.turn_and_hold", position = turned),
        (None, _) => tr!("simulation.tip.turn_to", position = turned),
    })
}

/// `5.2 bar`, or that there is none.
pub(crate) fn value(v: &Value) -> String {
    if v.is.is_some() { v.to_string() } else { tr!("simulation.state.no_value").to_string() }
}

/// `3.5 mA, under`; of a thermometer, which has no signal then, `under range`.
pub(crate) fn beyond(of: &Beyond) -> String {
    match (of.side, of.is.is) {
        (Side::Under, Some(_)) => tr!("simulation.state.under", value = value(&of.is)),
        (Side::Over, Some(_)) => tr!("simulation.state.over", value = value(&of.is)),
        (Side::Under, None) => tr!("simulation.block.under").to_string(),
        (Side::Over, None) => tr!("simulation.block.over").to_string(),
    }
}

/// `12.5`: more than three decimals are only rounding.
pub(crate) fn number(x: f64) -> String {
    // Zero is `0`, never `-0`.
    ((x * 1000.0).round() / 1000.0 + 0.0).to_string()
}

/// `×0.5`.
pub(crate) fn speed(times: f64) -> String {
    format!("\u{d7}{times}")
}

/// How a device stands. What turns by its figure alone, which is what a small box has room for: `100 %`, `backward 40 %`.
/// `positions`: what those of a selector are called.
pub(crate) fn state(state: State, positions: &PositionNames) -> String {
    let State::Turning { forward, speed } = state else { return said(&state.sentence_at(Some(positions))) };
    let percent = format!("{:.0} %", speed * 100.0);
    if forward { percent } else { tr!("simulation.state.backward", speed = percent) }
}

/// How long the time of a timer has left, in seconds.
pub(crate) fn left(time: &Timing) -> String {
    format!("{:.1}", f64::from(time.of_ms.saturating_sub(time.ran_ms)) / 1000.0)
}

/// Whether a state is one that works.
pub(crate) fn is_on(state: State) -> bool {
    matches!(state, State::On | State::PulledIn | State::Lit | State::Working | State::Turning { .. })
}

/// `1.25 A`, `≥ 20 mA`.
pub(crate) fn amps(amps: f64, complete: bool) -> String {
    let least = if complete { "" } else { "\u{2265} " };
    match amps {
        a if a < NO_AMPS => format!("{least}0 A"),
        a if a < 0.099_5 => format!("{least}{:.0} mA", a * 1000.0),
        a if a < 9.995 => format!("{least}{a:.2} A"),
        a => format!("{least}{a:.1} A"),
    }
}

/// Amps up to this that are not complete are only what an unknown load is reckoned with: they say nothing.
const SAYS_NOTHING: f64 = 0.01;

/// Under this a line carries nothing.
const NO_AMPS: f64 = 0.000_5;

/// Whether amps say something.
pub(crate) fn is_known(amps: f64, complete: bool) -> bool {
    complete || amps > SAYS_NOTHING
}

/// `230 V  1.25 A`; the volts alone where the amps are not known, or there are none.
pub(crate) fn figure(v: f64, a: f64, complete: bool) -> String {
    if is_known(a, complete) && a >= NO_AMPS { format!("{}  {}", volts(v), amps(a, complete)) } else { volts(v) }
}

/// `230 V`, `24.0 V`.
pub(crate) fn volts(v: f64) -> String {
    if v < 99.95 { format!("{v:.1} V") } else { format!("{v:.0} V") }
}

/// What a thing shows, in one line.
pub(crate) fn reading(r: &Reading) -> String {
    match r {
        Reading::Device { state: State::Off, coil: true, time: None, .. } => tr!("simulation.state.out").into(),
        Reading::Device { state: s, time: Some(time), positions, .. } => {
            tr!("simulation.state.time_left", state = state(*s, positions), seconds = left(time))
        }
        Reading::Device { state: s, drawn: Some(drawn), positions, .. } if is_on(*s) && drawn.amps > 0.0 && is_known(drawn.amps, drawn.complete) => {
            format!("{}, {}", state(*s, positions), amps(drawn.amps, drawn.complete))
        }
        Reading::Device { state: s, positions, .. } => state(*s, positions),
        Reading::Channel { on, forced } => {
            let bit = if *on { "1" } else { "0" };
            if *forced { tr!("simulation.state.forced", value = bit.to_string()) } else { bit.to_string() }
        }
        Reading::Value { beyond: Some(of), .. } => beyond(of),
        Reading::Value { value: v, forced, .. } => {
            if *forced {
                tr!("simulation.state.forced", value = value(v))
            } else {
                value(v)
            }
        }
        Reading::Wire { cut: true, .. } => tr!("simulation.state.cut").into(),
        Reading::Wire { volts: v, amps: a, complete, .. } => figure(*v, *a, *complete),
        Reading::Mains { there } => state(if *there { State::On } else { State::Off }, &PositionNames::NONE),
    }
}

/// What a row of the graph shows of its thing.
pub(crate) fn shown(shown: Shown) -> &'static str {
    match shown {
        Shown::OnOff => tr!("simulation.graph.on_off"),
        Shown::Figure(Measure::Amps) => tr!("simulation.graph.amps"),
        Shown::Figure(Measure::Volts) => tr!("simulation.graph.volts"),
        Shown::Figure(Measure::Speed) => tr!("simulation.graph.speed"),
        Shown::Figure(Measure::Value) => tr!("simulation.graph.value"),
    }
}

/// What a row of the graph was at some time. Blank where it had not begun.
pub(crate) fn change(of: Option<Change>, row: &Row) -> String {
    let Some(change) = of else { return String::new() };
    let Some(is) = change.is else { return tr!("wires.rating.not_known").into() };
    match row.shown {
        Shown::OnOff => state(if is > 0.0 { State::On } else { State::Off }, &PositionNames::NONE),
        Shown::Figure(Measure::Amps) => amps(is, !change.at_least),
        Shown::Figure(Measure::Volts) => volts(is),
        Shown::Figure(Measure::Speed | Measure::Value) => format!("{} {}", number(is), row.unit).trim_end().to_string(),
    }
}

/// Why a test did not run with the others.
pub(crate) fn not_run(of: &NotRun) -> String {
    let why = |(i, why): (usize, &String)| of.said.get(i).map_or_else(|| why.clone(), |said| told(said, why));
    of.why.iter().enumerate().map(why).collect::<Vec<_>>().join("; ")
}

/// `20 ms`, `1.250 s`, `1:02:30.500`.
pub(crate) fn time(ms: u64) -> String {
    if ms < 1000 { format!("{ms} ms") } else { clock(ms, 1) }
}
