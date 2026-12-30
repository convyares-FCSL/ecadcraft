//! A pump that is stopped when no flow comes.

use ecad_model::objects::behaviour::TimerFunction;
use ecad_simulation::model::Timer;

use super::*;

/// The start button, the contactor that holds itself, the pump, the flow switch, and the timer that stops the pump when it has run for 3 s
/// and the flow switch has not moved.
pub(in super::super) fn pump() -> (Bench, [Part; 5]) {
    let mut d = Drawing::default();
    d.one_phase();
    let start = d.hand(Hand::SpringsBack, "a", "b", NO);
    let contactor = d.coil("b", "N", rated(230.0, Some(0.05)), &[("L", "m", POLE), ("a", "b", NO), ("L", "c", NO)]);
    let motor = d.load(Shows::Turns, &["m", "N"], rated(230.0, Some(2.0)));
    let flow = d.device(Some(Kind::Sensor), &[("c", "d", NC)]);
    let coil = Coil { ends: [d.point("d"), d.point("N")], rated: rated(230.0, None) };
    let timer = Timer { coil, function: TimerFunction::OnDelay, time_ms: Some(3_000) };
    let timer = d.device(Some(Kind::Timer(timer)), &[("L", "a", (true, Moves::AfterItsTime, false))]);
    (d.tried(), [start, contactor, motor, flow, timer])
}
