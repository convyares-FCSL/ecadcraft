//! Cores of more than one size, as typed and as shown: `4G2.5+2x1.5`, `2x2x0.5+3x1.5`.
//!
//! # Semantics
//! - A part is a count with one size: `4G2.5` (one of the four is green/yellow), `2x1.5`, `2X1.5`, or pairs and triples (`2x2x0.5`).
//! - The cores are named as an offer of one size names them: `1`, `2`… over all the parts, the green/yellow one `GNYE`; pairs `1a`, `1b`,
//!   `2a`….
//! - Typed for a cable that has cores, a core that has one of the sizes keeps it, up to the count typed; the rest take theirs in core order.
//! - One size typed (`6G4`) is every core's ([`Typed::Whole`]).
//! - A cable type stores the parts as written ([`CoreOffer::BySize`]), and each core of a cable of it has the size its part gives.
//! - Typed for a cable, stored are the cores' names, as the cable's offer, and on each core the size that is not the offer's.

use std::collections::BTreeMap;

use ecad_model::objects::styles::cable::{BySizeRefused, CoreOffer, CoresBySize, EARTH_LABEL, Earth, OfferedCore, SizedCores};
use ecad_model::objects::wire::{Colours, Wire, WireSize};
use ecad_model::{Cable, Core, CoreLabel, Document, Op};

use crate::cables::cores::{OfferSource, too_many};
use crate::checks::Sentence;
use crate::styles::cable::{core_size, has_own_sizes, offer_value};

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
pub(crate) struct BySize(CoresBySize);

impl BySize {
    /// The parts `text` joins with `+`; `None` when it has none or one of them does not read.
    ///
    /// # Errors
    /// What no cable has: a part of no cores, more than [`MAX_CORES`] in all, or two green/yellow cores.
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

    /// Which part each of `units` is of. `now`: the size a core has.
    fn shared_out(&self, units: &[Vec<OfferedCore>], now: impl Fn(&str) -> Option<WireSize>) -> Vec<Option<WireSize>> {
        let mut given: Vec<Option<WireSize>> = vec![None; units.len()];
        let mut left: Vec<u16> = self.0.parts().iter().map(|p| p.n).collect();
        let has = |u: &[OfferedCore], size: WireSize| u.iter().all(|c| now(&c.label) == Some(size));
        let is_earth = |u: &[OfferedCore]| u.iter().any(|c| c.earth);
        // The green/yellow core first, then the cores that have the size already, then the others in order.
        for turn in 0..3 {
            for (p, left) in self.0.parts().iter().zip(&mut left) {
                for (u, size) in units.iter().zip(&mut given) {
                    let alike = !is_earth(u) && u.len() == usize::from(p.per_group);
                    let fits = match turn {
                        0 => is_earth(u) && p.earth == Earth::With,
                        1 => alike && has(u, p.size),
                        _ => alike,
                    };
                    if *left > 0 && size.is_none() && fits {
                        *size = Some(p.size);
                        *left -= 1;
                    }
                }
            }
        }
        given
    }

    /// Gives the cores of `after` their sizes, pairs and green/yellow (a write rule, run once they are named by [`BySize::offer`]). `before`: the
    /// cable as it was. The ops that take a size off a core's wire, which would stand over the core's own.
    fn give(&self, doc: &Document, before: &Cable, after: &mut Cable) -> Vec<Op> {
        let key = |l: &str| l.trim().to_ascii_uppercase();
        let had = |m: &Core| Some((key(m.label_str()?), core_size(doc, before, m)?));
        let had: BTreeMap<String, WireSize> = before.cores.iter().filter_map(had).collect();
        let units = self.0.units();
        let given = self.shared_out(&units, |l| had.get(&key(l)).copied());
        let of: BTreeMap<String, (&OfferedCore, WireSize)> =
            units.iter().zip(given).filter_map(|(u, s)| Some((u, s?))).flat_map(|(u, s)| u.iter().map(move |c| (key(&c.label), (c, s)))).collect();
        let offered = after.offer.as_ref().and_then(CoreOffer::size);
        let mut ops = Vec::new();
        for core in &mut after.cores {
            let Some((offered_core, size)) = core.label_str().and_then(|l| of.get(&key(l))) else { continue };
            core.size = Some(*size).filter(|s| offered != Some(*s));
            core.group = offered_core.group.or(core.group);
            if offered_core.earth && core.colours.is_none() {
                core.colours = Colours::parse(EARTH_LABEL);
            }
            ops.extend(size_off_wire(doc, core));
        }
        ops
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

impl Typed {
    /// Gives the cores of `after`, named as typed, their sizes (a write rule). `before`: the cable as it was. The ops that take a size off a
    /// core's wire, which would stand over the one typed.
    pub(crate) fn give(&self, doc: &Document, before: &Cable, after: &mut Cable) -> Vec<Op> {
        match self {
            Typed::Parts(by) => by.give(doc, before, after),
            Typed::Whole => {
                let cores = after.cores.iter_mut().filter(|m| !m.is_drain());
                let whole = |core: &mut Core| {
                    core.size = None;
                    size_off_wire(doc, core)
                };
                cores.filter_map(whole).collect()
            }
        }
    }

    /// Whether cable `cab` has its cores as typed, so that nothing is to be written. One size for the whole cable is always written: it may
    /// be its cable type's.
    pub(crate) fn stands(&self, doc: &Document, cab: &Cable) -> bool {
        match self {
            Typed::Whole => false,
            Typed::Parts(by) => shown(doc, cab).and_then(|(now, _)| BySize::read(&now)?.ok()).is_some_and(|now| now == *by),
        }
    }
}

/// The op that takes the size off the wire of `core`, when it has one.
fn size_off_wire(doc: &Document, core: &Core) -> Option<Op> {
    let id = core.wire()?;
    let wire = doc.wires().get(&id).filter(|w| w.size.is_some())?;
    Some(Op::ModifyWire { id, before: wire.clone(), after: Wire { size: None, ..wire.clone() } })
}

/// The cores of cable `cab` by size, `4G2.5+2x1.5`, in core order, with `G` where one of them is the earth, and pairs as pairs
/// (`2x2x0.5+3x1.5`). `None` when each has the size the cable gives it, or the size of one is not known. The drain is not counted.
pub(crate) fn words(doc: &Document, cab: &Cable) -> Option<String> {
    if !has_own_sizes(doc, cab) {
        return None;
    }
    let given = crate::styles::cable::given_size(doc, cab);
    let earth = Colours::parse(EARTH_LABEL);
    let cores: Vec<(&Core, WireSize)> =
        cab.cores.iter().filter(|m| !m.is_drain()).map(|m| Some((m, core_size(doc, cab, m)?))).collect::<Option<_>>()?;
    if cores.iter().all(|(_, s)| Some(*s) == given) {
        return None;
    }
    let pairs = pairs(&cores);
    let mut by: Vec<(WireSize, u8, usize, bool)> = Vec::new();
    for (i, (m, size)) in cores.iter().enumerate() {
        let per = pairs.get(i).copied().unwrap_or(1);
        let is_earth = m.colours.is_some() && m.colours == earth;
        match by.iter_mut().find(|(s, p, ..)| s == size && *p == per) {
            Some((_, _, n, e)) => (*n, *e) = (*n + 1, *e || is_earth),
            None => by.push((*size, per, 1, is_earth)),
        }
    }
    let one = |(size, per, n, earth): &(WireSize, u8, usize, bool)| match (*per, *earth) {
        (1, true) => format!("{n}G{size}"),
        (1, false) => format!("{n}x{size}"),
        (per, _) => format!("{}x{per}x{size}", n / usize::from(per)),
    };
    Some(by.iter().map(one).collect::<Vec<_>>().join("+"))
}

/// How many cores each of `cores` is together with, itself counted: 2 or 3 in the pairs and triples an offer names (`1a`, `1b`), else 1. All
/// are 1 where one pair is not whole or not of one size, as no words say that one.
fn pairs(cores: &[(&Core, WireSize)]) -> Vec<u8> {
    let named = |m: &Core| {
        let (label, group) = (m.label_str()?.trim(), m.group?);
        ['a', 'b', 'c'].iter().any(|l| label.eq_ignore_ascii_case(&format!("{group}{l}"))).then_some(group)
    };
    let mut of: BTreeMap<u16, (u8, WireSize, bool)> = BTreeMap::new();
    for (m, size) in cores {
        let Some(g) = named(m) else { continue };
        let (n, first, same) = of.entry(g).or_insert((0, *size, true));
        (*n, *same) = (n.saturating_add(1), *same && first == size);
    }
    if of.values().any(|(n, _, same)| !same || !matches!(n, 2 | 3)) {
        return vec![1; cores.len()];
    }
    cores.iter().map(|(m, _)| named(m).and_then(|g| of.get(&g)).map_or(1, |(n, ..)| *n)).collect()
}

/// The cores of cable `cab` as its box **Cores** says them and reads them back, and where they come from: by size where they have more than
/// one, else its offer. Cores with names of their own (`BN, BK, GY`) keep them, as no size says a name.
pub(crate) fn shown(doc: &Document, cab: &Cable) -> Option<(String, OfferSource)> {
    let (offer, from) = offer_value(doc, cab)?;
    let named = |by: &str| {
        let CoreOffer::Listed(_) = &offer else { return true };
        let (mut own, mut said) = (offer.labels(), BySize::read(by).and_then(Result::ok).map(|b| b.offer().labels()).unwrap_or_default());
        own.sort();
        said.sort();
        own == said
    };
    match words(doc, cab).filter(|by| named(by)) {
        Some(by) => Some((by, OfferSource::Cores)),
        None => Some((offer.to_string(), from)),
    }
}
