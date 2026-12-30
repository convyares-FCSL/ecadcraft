//! What is wrong with a test or a setup, in words.

use std::fmt;

use super::super::setup::WrongSetup;
use super::{MOST_REPEATS, MOST_STEPS, MOST_TESTS, Refusal, Wrong, WrongStep};
use ecad_electrical::checks::{Fill, Sentence};

impl Wrong {
    /// It in words.
    pub fn sentence(&self) -> Sentence {
        match self {
            Wrong::NoObject(found) => Sentence::new("a step is an object, not {found}").with("found", found.as_str()),
            Wrong::NoStep => Sentence::new("it says neither \"do\", \"wait_ms\" nor \"check\""),
            Wrong::NoExpectation => Sentence::new("a check says one of \"is\", \"above\" and \"below\""),
            Wrong::Missing { word, needs } => Sentence::new("\"{word}\" is missing: {needs}").with("word", *word).with("needs", Fill::Word(needs)),
            Wrong::Unfit { word, needs, found } => Sentence::new("\"{word}\" is to be {needs}, not {found}")
                .with("word", *word)
                .with("needs", Fill::Word(needs))
                .with("found", found.as_str()),
            Wrong::Stray(word) => Sentence::new("\"{word}\" does not belong here").with("word", word.as_str()),
            Wrong::Unknown { word, what, allowed } => Sentence::new("unknown {what} word `{word}` (allowed: {allowed})")
                .with("what", Fill::Word(what))
                .with("word", word.as_str())
                .with("allowed", allowed.join(", ")),
            Wrong::Outside { step, takes } => {
                Sentence::new("cannot {step}: it takes {takes}").with("step", step.sentence()).with("takes", takes.as_str())
            }
            Wrong::Name(name) => Sentence::new("nothing is called {name}, or more than one thing is").with("name", name.as_str()),
            Wrong::NoThing => Sentence::new("nothing is picked for this step yet"),
            Wrong::Twice(word) => Sentence::new("\"{word}\" stands there twice").with("word", word.as_str()),
            Wrong::Gone(name) => Sentence::new("{name} is not in the drawing: nothing there has its id. It was deleted, or this comes from another project. Pick it again, or take its id out to have it found by its name").with("name", name.as_str()),
            Wrong::DoesNotFit(step) => Sentence::new("cannot {step}: that does not fit what it is").with("step", step.sentence()),
            Wrong::NotMade(is) => Sentence::new("nothing can be made a {is} of what is given").with("is", *is),
            Wrong::NotThen { step, why } => Sentence::new("cannot {step}: {why}").with("step", step.sentence()).with("why", why.sentence()),
            Wrong::TakesTime(step) => {
                Sentence::new("{step} takes time, and a circuit begins at once: put it in the test").with("step", step.sentence())
            }
            Wrong::NoSuchSensor(name) => Sentence::new("{name} is no sensor that can go there").with("name", name.as_str()),
            Wrong::NeverRuns(name) => Sentence::new("{name} is never on or off, so no sensor can follow it").with("name", name.as_str()),
            Wrong::FollowsAlready(name) => Sentence::new("{name} follows one device already").with("name", name.as_str()),
            Wrong::Order { low, high } => Sentence::new("{low} is to be no more than {high}").with("low", *low).with("high", *high),
            Wrong::Supply(why) => Sentence::new("it does not read: {why}").with("why", why.as_str()),
            Wrong::OneOf { one, other } => Sentence::new("give \"{one}\" or \"{other}\", one of the two").with("one", *one).with("other", *other),
            Wrong::TwiceGiven(name) => Sentence::new("{name} is given twice").with("name", name.as_str()),
            Wrong::MovesNot { way, moves, is } => Sentence::new("{way} cannot move {moves}: a {is} has nothing like that")
                .with("way", way.as_str())
                .with("moves", *moves)
                .with("is", *is),
            Wrong::NoSymbol(name) => Sentence::new("nothing in the circuit is drawn with a symbol called {name}").with("name", name.as_str()),
            Wrong::NoPoint { device, point } => {
                Sentence::new("{device} has no point {point}, or more than one").with("device", device.as_str()).with("point", point.as_str())
            }
            Wrong::NotOnSymbol { symbol, point, is_twice: true } => {
                Sentence::new("the symbol {symbol} has several points called {point}: which is meant is not known. Give each a name of its own").with("symbol", symbol.as_str()).with("point", point.as_str())
            }
            Wrong::NotOnSymbol { symbol, point, is_twice: false } => {
                Sentence::new("the symbol {symbol} has no point called {point}").with("symbol", symbol.as_str()).with("point", point.as_str())
            }
            Wrong::IsSlot(name) => Sentence::new("{name} is a slot of a PLC: what it is is known from the slot").with("name", name.as_str()),
            Wrong::OfDevice { device, why } => Sentence::new("{device}: {why}").with("device", device.as_str()).with("why", why.sentence()),
            Wrong::InAlso { place, why } => Sentence::new("\"also\" {place}: {why}").with("place", place + 1).with("why", why.sentence()),
            Wrong::NoBreaker(is) => Sentence::new("a {is} trips the breaker it is in: give it in \"also\" of that breaker").with("is", *is),
        }
    }
}

impl WrongStep {
    /// It in words, with the number of the step.
    pub fn sentence(&self) -> Sentence {
        Sentence::new("step {step}: {why}").with("step", self.step).with("why", self.why.sentence())
    }
}

impl WrongSetup {
    /// It in words, with where in the setup it is.
    pub fn sentence(&self) -> Sentence {
        Sentence::new("setup, {at}: {why}").with("at", self.at.as_str()).with("why", self.why.sentence())
    }
}

impl Refusal {
    /// All that is wrong, each in words of its own.
    pub fn sentences(&self) -> Vec<Sentence> {
        vec![match self {
            Refusal::NotATest(why) => Sentence::new("this is not a test: {why}").with("why", why.as_str()),
            Refusal::Repeats(times) => {
                Sentence::new("a test is repeated 1 to {most} times, not {times}").with("most", MOST_REPEATS).with("times", *times)
            }
            Refusal::TooMany(steps) => Sentence::new("a test goes through at most {most} steps with all its repeats, not {steps}")
                .with("most", MOST_STEPS)
                .with("steps", *steps),
            Refusal::Twice(names) => Sentence::new("several tests are called {names}").with("names", names.join(", ")),
            Refusal::TooManyTests(tests) => {
                Sentence::new("one file has at most {most} tests, not {tests}").with("most", MOST_TESTS).with("tests", *tests)
            }
            Refusal::Steps(wrong) => return wrong.iter().map(WrongStep::sentence).collect(),
            Refusal::Setup(wrong) => return wrong.iter().map(WrongSetup::sentence).collect(),
            Refusal::Tests(wrong) => {
                let of = |(test, why): &(String, Refusal)| {
                    let all = why.sentences().into_iter();
                    all.map(|why| Sentence::new("test \"{test}\": {why}").with("test", test.as_str()).with("why", why)).collect::<Vec<_>>()
                };
                return wrong.iter().flat_map(of).collect();
            }
            Refusal::Several(wrong) => return wrong.iter().flat_map(Refusal::sentences).collect(),
        }]
    }
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

impl fmt::Display for WrongStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

impl fmt::Display for WrongSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.sentences().iter().map(Sentence::english).collect::<Vec<_>>().join("; "))
    }
}

impl std::error::Error for Wrong {}
impl std::error::Error for Refusal {}
