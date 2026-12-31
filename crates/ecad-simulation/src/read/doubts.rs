//! What a drawing leaves open of the way back to a supply, and what it says and a person would not notice: what is joined by the name of an arrow
//! that is no potential, a name behind two breakers, and lines of one phase each with something between them.

use ecad_model::{ConnectionPointId, PotentialId};

use super::Is;
use ecad_electrical::checks::Sentence;

/// Something the drawing leaves open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doubt {
    /// Several supplies come in, and nothing says which of these ways back belongs to `line`: all are taken for one.
    SeveralReturns { line: PotentialId, returns: Vec<PotentialId> },
    /// No way back of its own is drawn for `line`, and it is taken to go back by those of another supply.
    AnothersReturn { line: PotentialId, returns: Vec<PotentialId> },
    /// `line` meets earth, and nothing leads back to its supply from there. A line with no potential is named by the point it comes out at.
    OnEarth { line: Is, at: ConnectionPointId, is_dc: bool },
    /// Arrows of one name, that is no potential, join the two sides of something that opens. With the name of a potential it is
    /// [`TakenFor::PastIt`](super::TakenFor::PastIt).
    Joined { at: [ConnectionPointId; 2] },
    /// Each of these lines is typed as one phase, and something draws its current between two of them, from the one of these points to the other.
    OnePhase { lines: Vec<PotentialId>, at: [ConnectionPointId; 2] },
    /// One name stands behind two breakers of one supply, at these places, with no line between them. `line` is its potential, when it is one.
    BehindTwo { line: Option<PotentialId>, at: [ConnectionPointId; 2] },
}

impl Doubt {
    /// The line it is about, or the first of the two points that are joined.
    pub fn line(&self) -> Is {
        match self {
            Doubt::SeveralReturns { line, .. } | Doubt::AnothersReturn { line, .. } => Is::Potential(*line),
            Doubt::OnEarth { line, .. } => *line,
            Doubt::OnePhase { lines, at } => lines.first().map_or(Is::Point(at[0]), |line| Is::Potential(*line)),
            Doubt::BehindTwo { line: Some(line), .. } => Is::Potential(*line),
            Doubt::BehindTwo { line: None, at } | Doubt::Joined { at } => Is::Point(at[0]),
        }
    }

    /// It in words, and what settles it. `name` gives the name of a potential or a point.
    pub fn sentence(&self, name: impl Fn(Is) -> String) -> Sentence {
        let names = |of: &[PotentialId]| of.iter().map(|p| name(Is::Potential(*p))).collect::<Vec<_>>().join(", ");
        let line = name(self.line());
        let both = |at: &[ConnectionPointId; 2]| at.map(|at| name(Is::Point(at))).join(", ");
        let sentence = match self {
            Doubt::SeveralReturns { returns, .. } => Sentence::new(
                "It is not known which of {returns} brings the current of {line} back, so all of them are taken for one, as if they were joined. Type for each line and its way back what it is fed by in the potentials table: the power supply, the terminals or the plug they come in at",
            )
            .with("returns", names(returns)),
            Doubt::AnothersReturn { returns, .. } => Sentence::new(
                "{line} is taken to go back by {returns}, which belongs to another supply, because no way back of its own is drawn. That works only where the two supplies are joined. If they are not, draw the way back of {line}",
            )
            .with("returns", names(returns)),
            Doubt::OnEarth { at, is_dc: false, .. } => Sentence::new(
                "{line} meets earth at {at}, and nothing says that its current comes back to its supply from there, so no breaker trips. Mark the place where neutral and earth are joined as the neutral and earth bond, or take {line} off the earth",
            )
            .with("at", name(Is::Point(*at))),
            Doubt::OnEarth { at, is_dc: true, .. } => Sentence::new(
                "{line} meets earth at {at}, and nothing drawn brings its current back to its supply from there, so no breaker trips. If the 0 V of its supply is on earth, draw that too, or take {line} off the earth",
            )
            .with("at", name(Is::Point(*at))),
            Doubt::Joined { at } => {
                return Sentence::new(
                    "The arrows at {at} have one name, so these are joined and opening what is between them takes nothing away. Give the arrow at one of these places a name of its own",
                )
                .with("at", both(at));
            }
            Doubt::OnePhase { lines, at } => {
                return Sentence::new(
                    "{lines} each have one phase typed as their supply, so they are taken for the same phase: there is no voltage between them, and what lies between {at} does not work. If they are the phases of one supply, type that for each of them: 400/230 V 3~ 50 Hz, with the volts there are",
                )
                .with("lines", names(lines))
                .with("at", both(at));
            }
            Doubt::BehindTwo { at, .. } => {
                return Sentence::new(
                    "One name stands behind two breakers, at {at}, so each of them feeds what is behind the other, and switching only one of them off takes nothing away. If the name was typed twice by mistake, give one of these places a name of its own. If both are to feed it, draw a line between the two places",
                )
                .with("at", both(at));
            }
        };
        sentence.with("line", line)
    }
}
