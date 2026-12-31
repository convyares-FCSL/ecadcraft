//! A step of a test as its sentence in the language shown, with the numbers in it apart, so that they can be typed over where they stand.
//!
//! # Semantics
//! - The words are those of the step's own sentence ([`Step::sentence`]), in the order that language has them: a placeholder that stands for
//!   the name, for a number or for the position of the step is a part by itself. So a step reads the same here, in a result and for an agent.

use ecad_electrical::checks::{Fill, Sentence};
use ecad_simulation::names::PositionNames;
use ecad_simulation::script::{Action, Expect, Step};

/// The placeholder that stands for the thing.
const NAME: &str = "what";

/// A part of a sentence.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Piece {
    Words(String),
    /// Of the thing it is about.
    Name(String),
    /// What it is called in the step ([`with`]), and what it is.
    Number(&'static str, f64),
    /// The same of a position that the drawing has a name for.
    Position(&'static str, String),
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

/// The numbers of `step`, each by the placeholder its sentence has for it.
fn slots(step: &mut Step) -> Vec<(&'static str, Slot<'_>)> {
    match step {
        Step::Do { action, .. } => match action {
            Action::Turn { to } => vec![("to", Slot::Whole(to))],
            Action::Force { to: Some(to) } | Action::Set { to } => vec![("to", Slot::Real(to))],
            Action::Ramp { to, over_ms } => vec![("to", Slot::Real(to)), ("over_ms", Slot::Whole(over_ms))],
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
        Step::Wait { ms } => vec![("ms", Slot::Whole(ms))],
        Step::Check(check) => {
            let than = match &mut check.expect {
                Expect::Is(_) => None,
                Expect::Above { than, .. } | Expect::Below { than, .. } => Some(("than", Slot::Real(than))),
            };
            let within = check.within_ms.as_mut().map(|ms| ("within_ms", Slot::Whole(ms)));
            let stays = check.for_ms.as_mut().map(|ms| ("for_ms", Slot::Whole(ms)));
            than.into_iter().chain(within).chain(stays).collect()
        }
    }
}

/// `step` with its number `called` so set to `to`. `None`: it does not take that.
pub(super) fn with(step: &Step, called: &str, to: f64) -> Option<Step> {
    let mut out = step.clone();
    let took = slots(&mut out).into_iter().find(|(name, _)| *name == called)?.1.set(to);
    took.then_some(out)
}

/// The sentence of `step` in its parts. `positions`: what those of its thing are called, as [`Step::sentence_with`] takes them.
pub(super) fn pieces(step: &Step, positions: &PositionNames) -> Vec<Piece> {
    let mut own = step.clone();
    let numbers: Vec<(&'static str, f64)> = slots(&mut own).into_iter().map(|(name, slot)| (name, slot.value())).collect();
    let mut out = Vec::new();
    put(&step.sentence_with(positions), &numbers, &mut out);
    if let Step::Do { action: Action::Turn { to }, .. } = step
        && let Some(name) = positions.own(*to)
    {
        for piece in &mut out {
            if let Piece::Number(called, _) = piece {
                *piece = Piece::Position(called, name.to_string());
            }
        }
    }
    out
}

/// Adds the parts of `sentence` to `out`, and those of the sentences in it.
fn put(sentence: &Sentence, numbers: &[(&'static str, f64)], out: &mut Vec<Piece>) {
    let mut rest = crate::text::template(sentence);
    while let Some((before, tail)) = rest.split_once('{') {
        let Some((name, after)) = tail.split_once('}') else { break };
        words(before, out);
        let value = sentence.values().iter().find(|(own, _)| *own == name).map(|(_, value)| value);
        match (value, numbers.iter().find(|(own, _)| *own == name)) {
            (_, Some((name, number))) => out.push(Piece::Number(name, *number)),
            (Some(Fill::Said(inner)), None) => put(inner, numbers, out),
            (Some(value), None) if name == NAME => out.push(Piece::Name(value.as_text().unwrap_or_default().to_string())),
            (Some(value), None) => words(value.as_text().unwrap_or_default(), out),
            (None, None) => {}
        }
        rest = after;
    }
    words(rest, out);
}

/// Adds words, to those that stand before them where there are some.
fn words(of: &str, out: &mut Vec<Piece>) {
    let of = of.trim();
    if of.is_empty() {
        return;
    }
    if let Some(Piece::Words(before)) = out.last_mut() {
        before.push(' ');
        before.push_str(of);
    } else {
        out.push(Piece::Words(of.to_string()));
    }
}

/// What is done, without its thing and with a dot for each number: `turn on`, `set to …`.
pub(super) fn verb(step: &Step, positions: &PositionNames) -> String {
    if let Step::Check(_) = step {
        return ecad_text_macros::tr!("simulation.steps.check").to_string();
    }
    let words = pieces(step, positions).into_iter().filter_map(|piece| match piece {
        Piece::Words(words) => Some(words),
        Piece::Number(..) | Piece::Position(..) => Some("\u{2026}".to_string()),
        Piece::Name(_) => None,
    });
    words.collect::<Vec<_>>().join(" ")
}

/// The sentence of `step` for a button: without the name of its thing, and without the time it is given.
pub(super) fn short(step: &Step, positions: &PositionNames) -> String {
    let mut step = step.clone();
    if let Step::Check(check) = &mut step {
        check.within_ms = None;
    }
    let words = pieces(&step, positions).into_iter().filter_map(|piece| match piece {
        Piece::Words(words) => Some(words),
        Piece::Number(_, value) => Some(value.to_string()),
        Piece::Position(_, name) => Some(name),
        Piece::Name(_) => None,
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use ecad_simulation::script::{Check, Measure};

    use super::*;

    fn words(step: &Step) -> String {
        let of = pieces(step, &PositionNames::default()).into_iter().map(|p| match p {
            Piece::Words(words) => words,
            Piece::Name(name) => format!("<{name}>"),
            Piece::Number(_, value) => format!("[{value}]"),
            Piece::Position(_, name) => format!("[{name}]"),
        });
        of.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_step_reads_as_it_does_everywhere_with_its_numbers_apart() {
        let ramp = Step::Do { action: Action::Ramp { to: 12.5, over_ms: 3000 }, what: "-A1:AQ0".into() };
        assert_eq!(words(&ramp), "ramp <-A1:AQ0> to [12.5] over [3000] ms");
        assert_eq!(verb(&ramp, &PositionNames::default()), "ramp to \u{2026} over \u{2026} ms");
        assert_eq!(with(&ramp, "over_ms", 500.0), Some(Step::Do { action: Action::Ramp { to: 12.5, over_ms: 500 }, what: "-A1:AQ0".into() }));
        assert_eq!((with(&ramp, "over_ms", 0.5), with(&ramp, "to", f64::NAN), with(&ramp, "ms", 1.0)), (None, None, None));
        // A name with spaces and numbers in it is one name.
        let expect = Expect::Above { of: Measure::Speed, than: 99.0 };
        let check = Step::Check(Check { what: "-X1:4 to -K1 4".into(), expect, within_ms: Some(200), for_ms: Some(50) });
        assert_eq!(words(&check), "check <-X1:4 to -K1 4> turns at more than [99] % within [200] ms for [50] ms");
        assert_eq!(words(&Step::Wait { ms: 500 }), "wait [500] ms");
    }
}
