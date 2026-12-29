//! A step of a test as its sentence, with the numbers in it apart, so that they can be typed over where they stand.
//!
//! # Semantics
//! - The words are the step's own ([`Step`] reads as a sentence): each number and the name are put in as a mark, and the sentence is
//!   taken apart at the marks. So a step reads the same here, in a result and for an agent.

use ecad_electrical::circuits::simulation::script::{Action, Expect, Step};

/// What stands for the name, and the first of the marks that stand for the numbers in their order.
const NAME: &str = "\u{1}";
const FIRST: u32 = 4_000_000_001;

/// A part of a sentence.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Piece {
    Words(String),
    /// Of the thing it is about.
    Name(String),
    /// Its place among the numbers of the step, and what it is.
    Number(usize, f64),
}

/// A number in a step.
enum Slot<'a> {
    Whole(&'a mut u32),
    Real(&'a mut f64),
}

impl Slot<'_> {
    fn value(&self) -> f64 {
        match self {
            Slot::Whole(n) => f64::from(**n),
            Slot::Real(x) => **x,
        }
    }

    /// Whether it took `to`.
    fn set(&mut self, to: f64) -> bool {
        match self {
            Slot::Whole(n) => {
                let fits = to.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&to);
                if fits {
                    // Whole, and within its range.
                    **n = to as u32;
                }
                fits
            }
            Slot::Real(x) => {
                if to.is_finite() {
                    **x = to;
                }
                to.is_finite()
            }
        }
    }
}

/// The numbers of `step`, in the order its sentence has them.
fn slots(step: &mut Step) -> Vec<Slot<'_>> {
    match step {
        Step::Do { action, .. } => match action {
            Action::Turn { to } => vec![Slot::Whole(to)],
            Action::Force { to: Some(to) } | Action::Set { to } => vec![Slot::Real(to)],
            Action::Ramp { to, over_ms } => vec![Slot::Real(to), Slot::Whole(over_ms)],
            Action::On
            | Action::Off
            | Action::Press
            | Action::LetGo
            | Action::Trip
            | Action::Reset
            | Action::Cut
            | Action::Mend
            | Action::Lose
            | Action::GiveBack
            | Action::Fail { .. }
            | Action::Force { to: None } => Vec::new(),
        },
        Step::Wait { ms } => vec![Slot::Whole(ms)],
        Step::Check(check) => {
            let than = match &mut check.expect {
                Expect::Is(_) => None,
                Expect::Above { than, .. } | Expect::Below { than, .. } => Some(Slot::Real(than)),
            };
            let times = [check.within_ms.as_mut(), check.for_ms.as_mut()];
            than.into_iter().chain(times.into_iter().flatten().map(Slot::Whole)).collect()
        }
    }
}

/// `step` with its number at place `nth` set to `to`. `None`: it does not take that.
pub(super) fn with(step: &Step, nth: usize, to: f64) -> Option<Step> {
    let mut out = step.clone();
    let took = slots(&mut out).get_mut(nth)?.set(to);
    took.then_some(out)
}

/// The sentence of `step` in its parts.
pub(super) fn pieces(step: &Step) -> Vec<Piece> {
    let mut marked = step.clone();
    let name = match &mut marked {
        Step::Do { what, .. } => std::mem::replace(what, NAME.to_string()),
        Step::Check(check) => std::mem::replace(&mut check.what, NAME.to_string()),
        Step::Wait { .. } => String::new(),
    };
    let mut values = Vec::new();
    for (mark, mut slot) in (FIRST..).zip(slots(&mut marked)) {
        values.push(slot.value());
        slot.set(f64::from(mark));
    }
    let mut out: Vec<Piece> = Vec::new();
    for word in marked.to_string().split(' ') {
        let nth = word.parse::<u32>().ok().and_then(|n| n.checked_sub(FIRST)).map(|n| n as usize);
        let number = nth.and_then(|n| values.get(n).map(|value| Piece::Number(n, *value)));
        match (number, out.last_mut()) {
            (Some(number), _) => out.push(number),
            (None, _) if word == NAME => out.push(Piece::Name(name.clone())),
            (None, Some(Piece::Words(words))) => {
                words.push(' ');
                words.push_str(word);
            }
            (None, _) => out.push(Piece::Words(word.to_string())),
        }
    }
    out
}

/// The sentence of `step` for a button: without the name of its thing, and without the time it is given.
pub(super) fn short(step: &Step) -> String {
    let mut step = step.clone();
    if let Step::Check(check) = &mut step {
        check.within_ms = None;
    }
    let words = pieces(&step).into_iter().filter_map(|piece| match piece {
        Piece::Words(words) => Some(words),
        Piece::Number(_, value) => Some(value.to_string()),
        Piece::Name(_) => None,
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use ecad_electrical::circuits::simulation::script::{Check, Measure};

    use super::*;

    fn words(step: &Step) -> String {
        let of = pieces(step).into_iter().map(|p| match p {
            Piece::Words(words) => words,
            Piece::Name(name) => format!("<{name}>"),
            Piece::Number(_, value) => format!("[{value}]"),
        });
        of.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_step_reads_as_it_does_everywhere_with_its_numbers_apart() {
        let ramp = Step::Do { action: Action::Ramp { to: 12.5, over_ms: 3000 }, what: "-A1:AQ0".into() };
        assert_eq!(words(&ramp), "ramp <-A1:AQ0> to [12.5] over [3000] ms");
        assert_eq!(with(&ramp, 1, 500.0), Some(Step::Do { action: Action::Ramp { to: 12.5, over_ms: 500 }, what: "-A1:AQ0".into() }));
        assert_eq!((with(&ramp, 1, 0.5), with(&ramp, 0, f64::NAN), with(&ramp, 2, 1.0)), (None, None, None));
        // A name with spaces and numbers in it is one name.
        let expect = Expect::Above { of: Measure::Speed, than: 99.0 };
        let check = Step::Check(Check { what: "-X1:4 to -K1 4000000001".into(), expect, within_ms: Some(200), for_ms: Some(50) });
        assert_eq!(words(&check), "check <-X1:4 to -K1 4000000001> turns at more than [99] % within [200] ms for [50] ms");
        assert_eq!(words(&Step::Wait { ms: 500 }), "wait [500] ms");
    }
}
