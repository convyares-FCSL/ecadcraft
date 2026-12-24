// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Words typed where a point is asked for, that help to give it.
//!
//! # Semantics
//! - `from`: a base point, then how far from it (`@5,0`).
//! - `m2p` or `mtp`: the middle of two points.
//! - `.x` and `.y`: that number from one point and the other one from the next.
//! - A snap by its name (`end`, `mid`, `cen`, at least three letters): the next point snaps so and no other way; `non`: not
//!   at all.
//! - They work in every command, and inside each other. The command's own options come first; an underscore before a snap's
//!   name (`_cen`) means the snap.
//! - Enter gives them up, and the command asks again.

#[cfg(test)]
#[path = "point_words_tests.rs"]
mod tests;

use super::prompt::{Accept, Input, Prompt};
use super::{Result, Session};
use crate::own::geom::Vec2;
use crate::own::snap::{self, Look, mode};

/// The most words waiting at once.
const MAX_WAITING: usize = 32;

/// A word that waits for its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::own) enum PointWord {
    From {
        base: Option<Vec2>,
    },
    Middle {
        first: Option<Vec2>,
    },
    X {
        first: Option<Vec2>,
    },
    Y {
        first: Option<Vec2>,
    },
    /// One bit of [`mode`]; 0 is no snap.
    Snap {
        mode: u32,
    },
}

/// The snaps by the words they are typed as; any start of three letters or more will do.
const SNAPS: [(u32, &[&str]); 15] = [
    (mode::END, &["endpoint"]),
    (mode::MID, &["midpoint"]),
    (mode::CEN, &["center", "centre"]),
    (mode::GCEN, &["gcenter", "gcentre"]),
    (mode::NOD, &["node"]),
    (mode::QUA, &["quadrant"]),
    (mode::INT, &["intersection"]),
    (mode::APP, &["apparent", "appint"]),
    (mode::EXT, &["extension"]),
    (mode::INS, &["insertion"]),
    (mode::PER, &["perpendicular"]),
    (mode::TAN, &["tangent"]),
    (mode::NEA, &["nearest"]),
    (mode::PAR, &["parallel"]),
    (0, &["none"]),
];

impl PointWord {
    fn parse(word: &str) -> Option<PointWord> {
        let word = word.trim_start_matches('_').to_ascii_lowercase();
        match word.as_str() {
            "from" | "fro" => return Some(PointWord::From { base: None }),
            "m2p" | "mtp" => return Some(PointWord::Middle { first: None }),
            ".x" => return Some(PointWord::X { first: None }),
            ".y" => return Some(PointWord::Y { first: None }),
            _ => {}
        }
        let named = |(_, names): &&(u32, &[&str])| word.len() >= 3 && names.iter().any(|n| n.starts_with(&word));
        SNAPS.iter().find(named).map(|(mode, _)| PointWord::Snap { mode: *mode })
    }

    /// What is asked for it, over `under`, what is asked without it.
    fn prompt(self, under: Prompt) -> Prompt {
        let ask = |message: &str| Prompt::new(message, Accept::POINT);
        match self {
            PointWord::From { base: None } => ask("Base point"),
            PointWord::From { base: Some(p) } => ask("<Offset>").base(p),
            PointWord::Middle { first: None } => ask("First point of mid"),
            PointWord::Middle { first: Some(p) } => ask("Second point of mid").base(p),
            PointWord::X { first: None } => ask(".X of").base_opt(under.base),
            PointWord::X { first: Some(_) } => ask("(need Y)").base_opt(under.base),
            PointWord::Y { first: None } => ask(".Y of").base_opt(under.base),
            PointWord::Y { first: Some(_) } => ask("(need X)").base_opt(under.base),
            PointWord::Snap { mode: 0 } => under,
            PointWord::Snap { mode } => Prompt { message: format!("{} of", snap_name(mode)), keywords: Vec::new(), default: None, ..under },
        }
    }
}

fn snap_name(kind: u32) -> &'static str {
    mode::ALL.iter().find(|(bit, _)| *bit == kind).map_or("None", |(_, name)| *name)
}

impl Session {
    /// What is asked while words wait: the last one asks.
    pub(super) fn words_prompt(&self, command: Prompt) -> Prompt {
        self.point_words.iter().fold(command, |under, word| word.prompt(under))
    }

    /// The one snap a typed word wants for the next point.
    pub(super) fn typed_snap(&self) -> Option<u32> {
        match self.point_words.last() {
            Some(PointWord::Snap { mode }) => Some(*mode),
            _ => None,
        }
    }

    /// Takes `word` when it helps to give the point `prompt` asks for.
    pub(super) fn take_word(&mut self, prompt: &Prompt, word: &str) -> bool {
        let Some(word) = PointWord::parse(word).filter(|_| prompt.asks_place()) else { return false };
        // A second snap takes the place of the first.
        if matches!(word, PointWord::Snap { .. }) && self.typed_snap().is_some() {
            self.point_words.pop();
        }
        if self.point_words.len() < MAX_WAITING {
            self.point_words.push(word);
        } else {
            self.echo("Too many point modifiers.");
        }
        true
    }

    /// An answer while words wait.
    pub(super) fn answer_words(&mut self, input: Input) -> Result<()> {
        match input {
            Input::Point(p) => self.give_point(p),
            Input::Deferred(d) if matches!(self.point_words.as_slice(), [PointWord::Snap { .. }]) => {
                self.point_words.clear();
                self.answer(Input::Deferred(d))
            }
            Input::Deferred(d) => self.give_point(d.at),
            Input::Enter => {
                self.point_words.clear();
                Ok(())
            }
            Input::Cancel => self.answer(Input::Cancel),
            Input::Keyword(_) | Input::Text(_) | Input::Pick(_) => {
                self.echo("Invalid point.");
                Ok(())
            }
        }
    }

    /// Gives `p` to the last word. One that has all it needs makes its point, and gives that to the word before it, and the
    /// first word gives its to the command.
    fn give_point(&mut self, mut p: Vec2) -> Result<()> {
        if !p.is_finite() {
            self.echo("Invalid point.");
            return Ok(());
        }
        while let Some(word) = self.point_words.pop() {
            let waits = match word {
                PointWord::From { base: None } => Some(PointWord::From { base: Some(p) }),
                PointWord::Middle { first: None } => Some(PointWord::Middle { first: Some(p) }),
                PointWord::X { first: None } => Some(PointWord::X { first: Some(p) }),
                PointWord::Y { first: None } => Some(PointWord::Y { first: Some(p) }),
                _ => None,
            };
            if let Some(waits) = waits {
                // `@` at the next point goes from this one.
                if matches!(waits, PointWord::From { .. } | PointWord::Middle { .. }) {
                    self.last_point = p;
                }
                self.point_words.push(waits);
                return Ok(());
            }
            match word {
                PointWord::Middle { first: Some(first) } => p = first.mid(p),
                PointWord::X { first: Some(first) } => p.x = first.x,
                PointWord::Y { first: Some(first) } => p.y = first.y,
                PointWord::Snap { mode } if mode != 0 && !self.on_path_of(mode, p) => {
                    let prompt = self.current_prompt().unwrap_or_default();
                    let aperture = self.pixel_size() * self.settings.aperture.max(1.0);
                    let look = Look { cursor: p, aperture, osmode: mode, base: prompt.base, deferred: prompt.deferred };
                    let Some(hit) = snap::osnap(self.doc()?, &look) else {
                        self.echo(format!("No {} found for specified point.", snap_name(mode)));
                        return Ok(());
                    };
                    if let Some(d) = hit.deferred.filter(|_| self.point_words.is_empty()) {
                        return self.answer(Input::Deferred(d));
                    }
                    p = hit.point;
                }
                _ => {}
            }
        }
        self.answer(Input::Point(p))
    }
}
