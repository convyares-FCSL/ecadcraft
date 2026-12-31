//! Cores of more than one size as typed: `4G2.5+2x1.5`, `2x2x0.5+3x1.5`. How the cores of a cable take their sizes, and how they are
//! shown, is in [`super::by_size`].
//!
//! # Semantics
//! - A part is a count with one size: `4G2.5` (one of the four is green/yellow), `2x1.5`, `2X1.5`, or pairs and triples (`2x2x0.5`).
//! - The cores are named as an offer of one size names them: `1`, `2`… over all the parts, the green/yellow one `GNYE`; pairs `1a`, `1b`,
//!   `2a`….
//! - One size typed (`6G4`) is every core's ([`Typed::Whole`]).
//! - A cable type stores the parts as written ([`CoreOffer::BySize`]), and each core of a cable of it has the size its part gives.

use ecad_model::CoreLabel;
use ecad_model::objects::styles::cable::{BySizeRefused, CoreOffer, CoresBySize, Earth, SizedCores};
use ecad_model::objects::wire::WireSize;

use crate::cables::cores::too_many;
use crate::checks::Sentence;

/// The cores of one size `text` writes; `None` for anything else, a count without a size too.
pub(crate) fn read_part(text: &str) -> Option<SizedCores> {
    let (n, rest) = count(text)?;
    // An upper-case X straight after the count says that none is the earth.
    let straight = text.trim_start().trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('X');
    let earth = match rest.chars().next()? {
        'G' | 'g' => Earth::With,
        'X' if straight => Earth::Without,
        'X' | 'x' | '\u{d7}' | '(' => Earth::Unsaid,
        _ => return None,
    };
    let bracket = rest.starts_with('(');
    let rest = rest.get(rest.chars().next()?.len_utf8()..)?.trim_start();
    let inner = rest.strip_prefix('(').filter(|_| !bracket).unwrap_or(rest);
    let grouped = count(inner).filter(|(g, _)| matches!(g, 2 | 3)).and_then(|(g, r)| Some((g, r.strip_prefix(['x', 'X', '\u{d7}'])?)));
    if let Some((per, size)) = grouped.filter(|_| earth != Earth::With) {
        let closed = bracket || inner.len() < rest.len();
        let size = if closed { size.trim_end().strip_suffix(')')? } else { size };
        return Some(SizedCores { n, per_group: u8::try_from(per).ok()?, earth: Earth::Unsaid, size: WireSize::parse(size)? });
    }
    (!bracket).then(|| WireSize::parse(rest)).flatten().map(|size| SizedCores { n, per_group: 1, earth, size })
}

/// The offer of the cores of `part` alone.
pub(crate) fn offer_of_part(part: SizedCores) -> CoreOffer {
    let SizedCores { n, per_group, earth, size } = part;
    if per_group > 1 { CoreOffer::Grouped { groups: n, per_group, size: Some(size) } } else { CoreOffer::Counted { n, earth, size: Some(size) } }
}

/// The number `text` starts with, and what follows it without the spaces between.
fn count(text: &str) -> Option<(u16, &str)> {
    let t = text.trim_start();
    let end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let (digits, rest) = t.split_at_checked(end)?;
    Some((digits.parse().ok()?, rest.trim_start()))
}

/// Why no cable has the cores typed.
fn refused(why: BySizeRefused) -> Sentence {
    match why {
        BySizeRefused::OnePart | BySizeRefused::Part => Sentence::new("Each part has at least 1 core: 4G2.5+2x1.5."),
        BySizeRefused::TooMany => too_many(),
        BySizeRefused::Earth => Sentence::new("A cable has one green/yellow core: write G for one size only, as in 4G2.5+2x1.5."),
    }
}

/// The cores of a cable said by size, in two parts or more.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BySize(pub(super) CoresBySize);

impl BySize {
    /// The parts `text` joins with `+`; `None` when it has none or one of them does not read.
    ///
    /// # Errors
    /// What no cable has: a part of no cores, more than [`MAX_CORES`](crate::cables::cores::MAX_CORES) in all, or two green/yellow cores.
    pub(crate) fn read(text: &str) -> Option<Result<BySize, Sentence>> {
        let parts: Vec<SizedCores> = text.split('+').map(read_part).collect::<Option<_>>()?;
        (parts.len() > 1).then(|| CoresBySize::try_from(parts).map(BySize).map_err(refused))
    }

    /// The parts a name says, as `Servo 4G2.5+2x1.5` does.
    pub(crate) fn of_name(name: &str) -> Option<BySize> {
        let read = |t: &str| BySize::read(t)?.ok();
        read(name).or_else(|| name.split_whitespace().find_map(read))
    }

    /// The parts a record of cores by size holds.
    pub(crate) fn of_record(by: CoresBySize) -> BySize {
        BySize(by)
    }

    /// The cores as a cable type stores them: one count where all are of one size and stand alone, or all in pairs; else by size.
    pub(crate) fn of_type(&self) -> CoreOffer {
        match self.offer() {
            CoreOffer::Listed(_) => CoreOffer::BySize(self.0.clone()),
            one if self.one_size() => one,
            _ => CoreOffer::BySize(self.0.clone()),
        }
    }

    /// Whether every core has the same size.
    pub(crate) fn one_size(&self) -> bool {
        self.0.parts().windows(2).all(|w| matches!(w, [a, b] if a.size == b.size))
    }

    /// The cores by name, as a cable stores them: a count or a count of pairs where that says them, with the first part's size, else a list.
    pub(crate) fn offer(&self) -> CoreOffer {
        let first = self.0.parts().first();
        let (per, size) = (first.map_or(1, |p| p.per_group), first.map(|p| p.size));
        let n = self.0.parts().iter().fold(0u16, |n, p| n.saturating_add(p.n));
        if self.0.parts().iter().any(|p| p.per_group != per) {
            let labels = self.0.units().into_iter().flatten();
            return CoreOffer::Listed(labels.filter_map(|c| CoreLabel::new(&c.label).ok()).collect());
        }
        if per > 1 {
            return CoreOffer::Grouped { groups: n, per_group: per, size };
        }
        let has = |e: Earth| self.0.parts().iter().any(|p| p.earth == e);
        let earth = [Earth::With, Earth::Without].into_iter().find(|e| has(*e)).unwrap_or_default();
        CoreOffer::Counted { n, earth, size }
    }
}

/// The sizes typed with a cable's cores.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Typed {
    /// One for the whole cable, `6G4`: its offer says it, and no core has another.
    Whole,
    /// By part, `4G2.5+2x1.5`.
    Parts(BySize),
}
