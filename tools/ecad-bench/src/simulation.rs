//! What a circuit costs that is tried: its start, its steps and the frames of the window, on a copy of a project with circuits that work
//! ([`crate::tried`]).
//!
//! # Semantics
//! - **start**: the drawing read into a circuit and its first volts and amps, in place of the trial before. The first of a session is one of
//!   the runs.
//! - **step**: 5 ms of the circuit, all of it, however long that takes, with what follows a step in the trial.
//! - **frame**: 16 ms handed to the trial as the window does at each frame. It stops after its slice of real time, so what passed for the
//!   circuit is told beside it: under 16 ms the circuit goes slower than real time.
//! - **at rest**: the relays that chatter are switched off, and nothing moves.
//! - **pressed**: a start button held down, on up to [`PRESSES`] relays one after the other: the act itself, the step after it, and the step
//!   in which its relay moves its contacts.
//! - **chattering**: one relay, then all of them, each one moving at other times than the next as far as steps of 5 ms allow.
//! - The project's pages are not drawn, and nothing is painted.

use std::fmt;
use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_electrical::devices::tags::device_named;
use ecad_engine::ProjectHandle;
use ecad_engine::project::Project;
use ecad_engine::simulation::Trial;
use ecad_model::Document;
use ecad_simulation::model::Part;
use ecad_simulation::run::{Act, State, What};

use crate::measure::{copied, median, ms, path_text, release_lock_file, remove};
use crate::tried::{CHATTERING, RELAYS, chattering_breaker, relay, start_button};

const OPEN_SEED: u64 = 0x0033_0001;
/// The buttons that are pressed.
pub const PRESSES: usize = 20;
/// The steps and the frames that are timed of each case.
const STEPS: usize = 200;
const FRAMES: usize = 100;
/// One frame of a screen that shows 60 in a second, in ms.
const FRAME_MS: f64 = 16.0;
/// The steps in which everything comes to rest, and those a relay has to pull in: more than its 20 ms.
const TO_REST: usize = 100;
const TO_PULL_IN: usize = 10;

/// The median and the worst of several times, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Times {
    pub median_ms: f64,
    pub worst_ms: f64,
}

impl Times {
    fn of(samples: &mut [f64]) -> Times {
        Times { median_ms: median(samples), worst_ms: samples.iter().copied().fold(0.0, f64::max) }
    }
}

/// The steps and the frames of a circuit that goes on as it is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GoesOn {
    pub step: Times,
    pub frame: Times,
    /// What passed for the circuit in all the frames, in parts of the time they were handed.
    pub kept_up: f64,
    /// How often its volts and amps were worked out, for each frame.
    pub solved: f64,
}

/// What the timings measured, and how much there is in the circuit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredTrial {
    /// Those of the circuit: a device can be several.
    pub devices: usize,
    /// Of them the ones that the drawing says the kind of.
    pub known: usize,
    pub wires: usize,
    /// The nets of the drawing.
    pub nets: usize,
    pub start: Times,
    pub at_rest: GoesOn,
    pub press: Times,
    pub after_press: Times,
    pub pulls_in: Times,
    pub one_chatters: GoesOn,
    pub all_chatter: GoesOn,
}

impl fmt::Display for MeasuredTrial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} devices ({} of a known kind), {} wires, {} nets", self.devices, self.known, self.wires, self.nets)?;
        writeln!(f, "{:<34} {:>10} {:>10}", "", "median ms", "worst ms")?;
        let mut row = |what: &str, t: Times| writeln!(f, "{what:<34} {:>10.2} {:>10.2}", t.median_ms, t.worst_ms);
        row("start", self.start)?;
        row("at rest: step of 5 ms", self.at_rest.step)?;
        row("at rest: frame of 16 ms", self.at_rest.frame)?;
        row("button pressed: the act", self.press)?;
        row("button pressed: step after it", self.after_press)?;
        row("button pressed: relay pulls in", self.pulls_in)?;
        let all = format!("{CHATTERING} chatter");
        for (what, of) in [("1 chatters", &self.one_chatters), (all.as_str(), &self.all_chatter)] {
            row(&format!("{what}: step of 5 ms"), of.step)?;
            row(&format!("{what}: frame of 16 ms"), of.frame)?;
        }
        for (what, of) in [("at rest", &self.at_rest), ("1 chatters", &self.one_chatters), (all.as_str(), &self.all_chatter)] {
            writeln!(f, "{what}: {:.0} % of real time, solved {:.2} times a frame", of.kept_up * 100.0, of.solved)?;
        }
        Ok(())
    }
}

/// Measure on a copy of `path`, which [`crate::tried`] made, with `runs` starts.
///
/// # Errors
/// The copy cannot be made or opened, the project has not the circuits of [`crate::tried`], or these do not do what they are drawn for.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredTrial, String> {
    let copy = copied(path, scratch, "simulation.ecadproj")?;
    let measured = measure_on(&copy, runs.max(1));
    release_lock_file(&copy);
    remove(&copy);
    measured
}

fn measure_on(copy: &Path, runs: usize) -> Result<MeasuredTrial, String> {
    let _ = ecad_engine::install();
    let mut s = Session::empty();
    let settings = ecad_engine::cables::views::Settings::none();
    let (project, _) = ProjectHandle::open_file_in(&mut s, path_text(copy)?, OPEN_SEED, settings).map_err(|e| e.to_string())?;
    project.configure(&mut s, |p| measure_in(p, runs)).map_err(|e| e.to_string())?
}

/// The one part of the circuit that the device tagged `tag` is.
fn part(doc: &Document, trial: &Trial, tag: &str) -> Result<Part, String> {
    let device = device_named(doc, tag).map_err(|e| format!("{tag}: {e}; write the project with --write <tier> tried <file>"))?;
    let [one] = trial.read().devices_of(device) else { return Err(format!("{tag} is not one device of the circuit")) };
    Ok(Part(*one))
}

fn measure_in(p: &mut Project, runs: usize) -> Result<MeasuredTrial, String> {
    let mut starts = Vec::new();
    for _ in 0..runs {
        let t = Instant::now();
        p.start_trial().map_err(|e| e.to_string())?;
        starts.push(ms(t));
    }
    let doc = p.ledger.document();
    let trial = p.trial().ok_or("no trial runs")?;
    let circuit = trial.run().circuit();
    let mut out = MeasuredTrial {
        devices: circuit.devices.len(),
        known: circuit.devices.iter().filter(|d| d.kind.is_some()).count(),
        wires: circuit.wires.len(),
        nets: doc.connectivity().nets().count(),
        start: Times::of(&mut starts),
        ..MeasuredTrial::default()
    };
    let breakers = (0..CHATTERING).map(|n| part(doc, trial, &chattering_breaker(n))).collect::<Result<Vec<Part>, String>>()?;
    // Spread over the pages.
    let relays = doc.page_order().len() * RELAYS;
    let presses = relays.min(PRESSES);
    let pressed = (0..presses).map(|i| i * relays / presses.max(1));
    let pressed = pressed.map(|n| Ok([part(doc, trial, &start_button(n))?, part(doc, trial, &relay(n))?])).collect::<Result<Vec<_>, String>>()?;

    let trial = p.trial_mut().ok_or("no trial runs")?;
    trial.step_ms = 5;
    for breaker in &breakers {
        act(trial, Act::Switch { device: *breaker, on: false })?;
    }
    pass(trial, TO_REST);
    out.at_rest = goes_on(trial);

    let (mut acts, mut after, mut pulls) = (Vec::new(), Vec::new(), Vec::new());
    for [button, relay] in pressed {
        let t = Instant::now();
        act(trial, Act::Press(button))?;
        acts.push(ms(t));
        after.push(step(trial));
        let is_in = |trial: &Trial| trial.run().state(relay) == Some(State::PulledIn);
        let last = (0..TO_PULL_IN).find_map(|_| {
            let took = step(trial);
            is_in(trial).then_some(took)
        });
        pulls.push(last.ok_or("a relay does not pull in when its button is pressed")?);
        act(trial, Act::LetGo(button))?;
        pass(trial, TO_PULL_IN);
        if !is_in(trial) {
            return Err("a relay does not hold itself when its button is let go".into());
        }
    }
    (out.press, out.after_press, out.pulls_in) = (Times::of(&mut acts), Times::of(&mut after), Times::of(&mut pulls));
    pass(trial, TO_REST);

    let (first, others) = breakers.split_first().ok_or("no relay chatters")?;
    act(trial, Act::Switch { device: *first, on: true })?;
    out.one_chatters = chattering(trial, 1)?;
    for breaker in others {
        act(trial, Act::Switch { device: *breaker, on: true })?;
        pass(trial, 1);
    }
    out.all_chatter = chattering(trial, breakers.len())?;
    p.stop_trial();
    Ok(out)
}

fn act(trial: &mut Trial, act: Act) -> Result<(), String> {
    trial.act(act).map_err(|e| format!("{act:?}: {e}"))
}

/// One step, and the ms it took.
fn step(trial: &mut Trial) -> f64 {
    let t = Instant::now();
    trial.step();
    ms(t)
}

fn pass(trial: &mut Trial, steps: usize) {
    (0..steps).for_each(|_| trial.step());
}

/// The times once `count` relays are said to chatter, and no other.
fn chattering(trial: &mut Trial, count: usize) -> Result<GoesOn, String> {
    pass(trial, 2 * TO_REST);
    let said = trial.run().notices().iter().filter(|n| n.what == What::Chatters).count();
    if said != count {
        return Err(format!("{said} relays chatter in place of {count}"));
    }
    Ok(goes_on(trial))
}

fn goes_on(trial: &mut Trial) -> GoesOn {
    let mut steps: Vec<f64> = (0..STEPS).map(|_| step(trial)).collect();
    let (from_ms, solved) = (trial.run().now_ms(), trial.run().solved());
    trial.is_running = true;
    let mut frame = || {
        let t = Instant::now();
        trial.advance(FRAME_MS);
        ms(t)
    };
    let mut frames: Vec<f64> = (0..FRAMES).map(|_| frame()).collect();
    let passed = trial.run().now_ms().saturating_sub(from_ms);
    GoesOn {
        step: Times::of(&mut steps),
        frame: Times::of(&mut frames),
        kept_up: passed as f64 / (FRAME_MS * FRAMES as f64),
        solved: trial.run().solved().saturating_sub(solved) as f64 / FRAMES as f64,
    }
}
