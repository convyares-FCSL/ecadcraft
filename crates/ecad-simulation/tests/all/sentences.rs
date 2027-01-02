//! What a trial says: each sentence with its English text, and with every figure under a name that its text has.

use std::collections::BTreeSet;

use ecad_electrical::checks::{Fill, Sentence, Tongue, placeholders};
use ecad_model::{PotentialId, Word};
use ecad_simulation::model::{Part, Unknown};
use ecad_simulation::names::PositionNames;
use ecad_simulation::pulses::{PulseAt, PulseName, WrongPulse};
use ecad_simulation::read::{Supposed, TakenFor};
use ecad_simulation::run::{Fault, Refused, State, Trip, What};
use ecad_simulation::script::{Action, Check, Expect, Is, MOST_REPEATS, Measure, Outcome, Refusal, Runner, Script, Step, Wrong, WrongStep};
use ecad_simulation::setup::kinds::FunctionKind;
use ecad_simulation::setup::{Setup, WrongSetup};
use ecad_simulation::signals::{Side, Span};

use super::script::motor;

const NAME: &str = "-K1";

fn trips() -> [Trip; 4] {
    let (amps, rated) = (12.34, 6.0);
    [Trip::AfterItsTime { amps, rated }, Trip::AtOnce { amps, rated }, Trip::Short { amps, rated }, Trip::ByRelease]
}

fn whats() -> Vec<What> {
    let (volts, rated, channel) = (12.34, 24.0, 7);
    let mut out: Vec<What> = trips().map(What::Tripped).to_vec();
    out.extend([
        What::Overloaded { amps: 1.5, rated: 1.0 },
        What::Shorted { amps: 1e4 },
        What::TooHigh { volts, rated },
        What::TooLow { volts, rated },
        What::Broken { volts, rated },
        What::WrongSort { needs_dc: true },
        What::WrongSort { needs_dc: false },
        What::Reversed,
        What::PhaseMissing,
        What::WindingsWrong,
        What::Chatters,
        What::BothCoils,
        What::Mixed { ac: 230.0, dc: 24.0 },
        What::InputUnclear { channel, volts, rated },
        What::ChannelsJoined,
        What::ChannelStayed { channel },
        What::FeedbackOpen,
        What::OutputSwapped,
        What::InFault { resets: true },
        What::InFault { resets: false },
        What::LoopBroken { channel, milliamps: Some(0.0) },
        What::LoopBroken { channel, milliamps: None },
        What::NoSignal { channel },
        What::Beyond { channel, side: Side::Over, reads: 12.5, low: 0.0, high: 10.0, unit: "V" },
        What::Beyond { channel, side: Side::Under, reads: 3.5, low: 4.0, high: 20.0, unit: "mA" },
        What::InputReversed { channel },
        What::OtherSignal { channel, gives: "4..20 mA", reads: "0..10 V" },
        What::TwoSensors { channel },
        What::OtherPoint { channel, reads: "0..10 V" },
        What::WaitsForEnable,
        What::SpeedLost,
    ]);
    for channel in [None, Some(channel)] {
        out.extend([What::GoesNowhere { channel }, What::SignalShorted { channel }, What::NotDriven { channel, milliamps: 8.0, wanted: 12.0 }]);
    }
    let [own, other] = [PulseName::new("T1", None), PulseName::new("T1", Some("-K5"))];
    let wrong = [WrongPulse::Other(other.clone()), WrongPulse::OtherToo(other), WrongPulse::Supply, WrongPulse::WayBack, WrongPulse::NotGiven];
    let at = [PulseAt::Input(3), PulseAt::Feedback, PulseAt::Reset, PulseAt::SafeStop, PulseAt::Enable, PulseAt::Direction];
    let all = at.into_iter().flat_map(|at| wrong.iter().map(move |is| (at, is.clone())));
    out.extend(all.chain([(PulseAt::Channel(2), WrongPulse::Supply)]).map(|(at, is)| What::WrongPulse { at, expects: own.clone(), is }));
    out
}

fn steps() -> Vec<Step> {
    let faults = [Fault::Welded, Fault::CoilStuck, Fault::Jammed, Fault::BurntOut, Fault::Under, Fault::Over].map(|fault| Action::Fail { fault });
    let actions = [
        Action::On,
        Action::Off,
        Action::Press,
        Action::LetGo,
        Action::Trip,
        Action::Reset,
        Action::Turn { to: 2 },
        Action::Cut,
        Action::Mend,
        Action::Lose,
        Action::GiveBack,
        Action::Force { to: Some(1.0) },
        Action::Force { to: None },
        Action::Set { to: 5.25 },
        Action::Ramp { to: 10.0, over_ms: 3000 },
    ];
    let mut out: Vec<Step> = actions.into_iter().chain(faults).map(|action| Step::Do { action, what: NAME.into() }).collect();
    out.push(Step::Wait { ms: 500 });
    let mut expects: Vec<Expect> = Is::ALL.iter().map(|is| Expect::Is(*is)).collect();
    expects.extend(Measure::ALL.iter().flat_map(|of| [Expect::Above { of: *of, than: 3.5 }, Expect::Below { of: *of, than: 3.5 }]));
    let times = [(None, None), (Some(200), None), (None, Some(50)), (Some(200), Some(50))];
    let checks = expects.into_iter().flat_map(|expect| times.map(|time| (expect, time)));
    out.extend(checks.map(|(expect, (within_ms, for_ms))| Step::Check(Check { what: NAME.into(), expect, within_ms, for_ms })));
    out
}

fn refuseds() -> Vec<Refused> {
    let takes = Span { low: 0.0, high: 10.0, unit: None };
    vec![
        Refused::NoSuchDevice,
        Refused::NoSuchWire,
        Refused::NoSuchMains,
        Refused::UnknownKind,
        Refused::NotThisKind,
        Refused::IsOff,
        Refused::NoSuchChannel,
        Refused::NoSuchPosition,
        Refused::Outside { value: 12.0, takes },
        Refused::NothingUnder,
    ]
}

fn wrongs() -> Vec<Wrong> {
    let (name, step) = (|| NAME.to_string(), || Box::new(Step::Wait { ms: 5 }));
    let (word, needs) = ("points", "two points");
    vec![
        Wrong::NoObject("5".into()),
        Wrong::NoStep,
        Wrong::NoExpectation,
        Wrong::Missing { word, needs },
        Wrong::Unfit { word, needs, found: "5".into() },
        Wrong::Stray("colour".into()),
        Wrong::Unknown { word: "x".into(), what: "step", allowed: &["on", "off"] },
        Wrong::Outside { step: step(), takes: "0..10 V".into() },
        Wrong::Name(name()),
        Wrong::Gone(name()),
        Wrong::NoThing,
        Wrong::Twice("do".into()),
        Wrong::DoesNotFit(step()),
        Wrong::NotMade(FunctionKind::Drive.word()),
        Wrong::NotThen { step: step(), why: Refused::IsOff },
        Wrong::TakesTime(step()),
        Wrong::NoSuchSensor(name()),
        Wrong::NeverRuns(name()),
        Wrong::FollowsAlready(name()),
        Wrong::Order { low: "input_off_percent", high: "input_on_percent" },
        Wrong::Supply("no volts".into()),
        Wrong::OneOf { one: "amps", other: "watts" },
        Wrong::TwiceGiven("A1".into()),
        Wrong::MovesNot { way: "[1, 2]".into(), moves: "on_trip", is: "relay" },
        Wrong::NoSymbol("box".into()),
        Wrong::NoPoint { device: name(), point: "A9".into() },
        Wrong::IsSlot(name()),
        Wrong::OfDevice { device: name(), why: Box::new(Wrong::NoStep) },
        Wrong::InAlso { place: 0, why: Box::new(Wrong::NoStep) },
        Wrong::NoBreaker(FunctionKind::ShuntRelease.word()),
    ]
}

fn refusals() -> Vec<Refusal> {
    let step = |why: Wrong| WrongStep { step: 2, why };
    let setup = WrongSetup { at: "start 2".into(), why: Wrong::NoStep };
    let steps = Refusal::Steps(wrongs().into_iter().map(step).collect());
    vec![
        Refusal::NotATest("no JSON".into()),
        Refusal::Repeats(MOST_REPEATS + 1),
        Refusal::TooMany(200_000),
        Refusal::Twice(vec!["a".into(), "b".into()]),
        Refusal::TooManyTests(201),
        Refusal::Tests(vec![("a".into(), steps.clone())]),
        Refusal::Several(vec![steps, Refusal::Setup(vec![setup])]),
    ]
}

fn unknowns() -> [Unknown; 15] {
    use Unknown::{Amps, Channel, Contact, Delay, Enable, Kind, NotTried, OneCoil, Output, Points, Rating, Release, Signal, Time, Volts};
    [Kind, Contact, Channel(3), Rating, Volts, Amps, Output, Time, Delay, Signal, Points, Release, OneCoil, Enable, NotTried]
}

fn states() -> Vec<State> {
    let mut out: Vec<State> = [true, false].map(|forward| State::Turning { forward, speed: 0.5 }).to_vec();
    out.extend([State::Unknown, State::Joined, State::Off, State::On, State::Tripped, State::PulledIn, State::Lit, State::Working, State::Jammed]);
    out.extend([State::Broken, State::At { position: 2 }, State::WaitsForReset, State::WaitsForFeedback, State::WaitsForChannel, State::InFault]);
    out
}

fn hand_auto() -> PositionNames {
    PositionNames::said("Hand / Auto", 2)
}

/// Every sentence there is, but for those that only a running test says.
fn all() -> Vec<Sentence> {
    let supposed = |taken: TakenFor| Supposed { line: PotentialId(1), taken, by: Part(0), at: None }.sentence("24V_B", NAME, "-X1:1");
    let mut out: Vec<Sentence> = whats().iter().map(What::sentence).collect();
    out.extend(steps().iter().map(Step::sentence));
    out.extend(refuseds().iter().map(Refused::sentence));
    out.extend(wrongs().iter().map(Wrong::sentence));
    out.extend(refusals().iter().flat_map(Refusal::sentences));
    out.extend(unknowns().map(Unknown::sentence));
    out.extend(states().into_iter().map(State::sentence));
    out.push(Step::Do { action: Action::Turn { to: 1 }, what: NAME.into() }.sentence_with(&hand_auto()));
    out.push(State::At { position: 1 }.sentence_at(Some(&hand_auto())));
    out.extend(TakenFor::ALL.iter().map(|taken| supposed(*taken)));
    out
}

/// Holds a sentence, and each one inside it, against its template.
fn holds(sentence: &Sentence) {
    let named: BTreeSet<&str> = placeholders(sentence.template()).into_iter().collect();
    let filled: BTreeSet<&str> = sentence.values().iter().map(|(name, _)| *name).collect();
    assert_eq!(named, filled, "{:?}", sentence.template());
    let english = sentence.english();
    assert!(!english.is_empty() && !english.contains(['{', '}']), "{english}");
    for (_, fill) in sentence.values() {
        if let Fill::Said(inside) = fill {
            holds(inside);
        }
    }
}

#[test]
fn every_sentence_has_its_english_and_names_its_fills() {
    let all = all();
    all.iter().for_each(holds);
    assert!(all.len() > 150, "{}", all.len());
}

#[test]
fn a_sentence_reads_as_it_always_did() {
    let trip = What::Tripped(Trip::AfterItsTime { amps: 7.25, rated: 6.0 });
    assert_eq!(trip.to_string(), "tripped: 7.2 A for too long, rated 6.0 A");
    assert_eq!(trip.sentence().english(), trip.to_string());
    let lost = What::NotDriven { channel: Some(2), milliamps: 8.0, wanted: 12.0 };
    assert_eq!(lost.to_string(), "the signal of channel 2 is 8.0 mA where it should be 12.0 mA: there is too much in its loop");
    let check =
        Step::Check(Check { what: NAME.into(), expect: Expect::Above { of: Measure::Amps, than: 3.5 }, within_ms: Some(200), for_ms: Some(50) });
    assert_eq!(check.to_string(), "check -K1 has more than 3.5 A within 200 ms for 50 ms");
}

/// A language that turns each sentence round, and has a word of its own for each English one.
struct Backward;

impl Tongue for Backward {
    fn word(&self, english: &str) -> String {
        format!("<{english}>")
    }
    fn said(&self, sentence: &Sentence) -> String {
        format!("[{}]", sentence.render(sentence.template(), self))
    }
}

#[test]
fn a_result_has_its_sentences_beside_its_texts_and_its_file_has_the_texts() {
    let (circuit, names) = motor();
    let script = Script::from_json(
        r#"{ "format": "ecad-test/1", "test": "it stays off", "steps": [
            { "do": "press", "what": "-S2" }, { "wait_ms": 100 }, { "check": "-K1", "is": "off" }, { "wait_ms": 5 } ] }"#,
    );
    let mut runner = Runner::new(&circuit, &Setup::default(), script.unwrap(), &names).unwrap();
    runner.advance(50);
    let first = runner.results_since(0).len();
    assert_eq!(first, 1);
    let outcome = runner.run_to_end();
    // Only what is new since: the wait and the check that failed.
    assert_eq!(runner.results_since(first), &outcome.steps[1..3]);
    assert!(runner.results_since(99).is_empty());

    let failed = &outcome.steps[2];
    let found = failed.found_said.sentence().unwrap();
    assert_eq!(
        (failed.found.as_deref(), found.english().as_str()),
        (Some("expected that it is off, found pulled in"), failed.found.as_deref().unwrap())
    );
    assert_eq!(found.render("trouvé {found}, attendu {expect}", &Backward), "trouvé [pulled in], attendu [is off]");
    outcome.steps.iter().filter_map(|s| s.step_said.sentence().into_iter().chain(s.found_said.sentence()).next()).for_each(holds);

    let file = serde_json::to_string(&outcome).unwrap();
    assert!(!file.contains("said"), "{file}");
    let read: Outcome = serde_json::from_str(&file).unwrap();
    assert_eq!(read, outcome);
    assert!(read.steps[2].found_said.sentence().is_none(), "from a file there is only the text");
}
