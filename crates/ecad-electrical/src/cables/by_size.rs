//! Cores of more than one size, as typed and as shown: `4G2.5+2x1.5`, `2x2x0.5+3x1.5`.
//!
//! # Semantics
//! - A part is a count with one size: `4G2.5` (one of the four is green/yellow), `2x1.5`, `2X1.5`, or pairs and triples (`2x2x0.5`).
//! - The cores are named as an offer of one size names them: `1`, `2`… over all the parts, the green/yellow one `GNYE`; pairs `1a`, `1b`,
//!   `2a`….
//! - Typed for a cable that has cores, a core that has one of the sizes keeps it, up to the count typed; the rest take theirs in core order.
//! - One size typed (`6G4`) is every core's ([`Typed::Whole`]).
//! - Stored are the cores' names, as the cable's offer, and on each core the size that is not the offer's.

use std::collections::BTreeMap;

use ecad_model::objects::styles::cable::{CoreOffer, EARTH_LABEL, Earth};
use ecad_model::objects::wire::{Colours, Wire, WireSize};
use ecad_model::{Cable, Core, CoreLabel, Document, Op};

use crate::cables::cores::{MAX_CORES, OfferSource, too_many};
use crate::error::CmdError;
use crate::styles::cable::{core_size, has_own_sizes, offer_value};

/// So many cores, pairs or triples of one size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Part {
    n: u16,
    /// How many cores are together: 1, or 2 in pairs and 3 in triples.
    per: u8,
    earth: Earth,
    size: WireSize,
}

impl Part {
    /// The part `text` writes; `None` for anything else, a count without a size too.
    pub(crate) fn read(text: &str) -> Option<Part> {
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
            return Some(Part { n, per: u8::try_from(per).ok()?, earth: Earth::Unsaid, size: WireSize::parse(size)? });
        }
        (!bracket).then(|| WireSize::parse(rest)).flatten().map(|size| Part { n, per: 1, earth, size })
    }

    /// The offer of these cores alone.
    pub(crate) fn offer(self) -> CoreOffer {
        let (n, size) = (self.n, Some(self.size));
        if self.per > 1 { CoreOffer::Grouped { groups: n, per_group: self.per, size } } else { CoreOffer::Counted { n, earth: self.earth, size } }
    }
}

/// The number `text` starts with, and what follows it without the spaces between.
fn count(text: &str) -> Option<(u16, &str)> {
    let t = text.trim_start();
    let end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let (digits, rest) = t.split_at_checked(end)?;
    Some((digits.parse().ok()?, rest.trim_start()))
}

/// Cores that go together: a core alone, a pair or a triple.
struct Unit {
    per: u8,
    /// Its number, for a pair or a triple.
    group: Option<u16>,
    earth: bool,
    labels: Vec<String>,
}

/// The cores of a cable said by size, in two parts or more.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BySize(Vec<Part>);

impl BySize {
    /// The parts `text` joins with `+`; `None` when it has none or one of them does not read.
    pub(crate) fn read(text: &str) -> Option<BySize> {
        let parts: Vec<Part> = text.split('+').map(Part::read).collect::<Option<_>>()?;
        (parts.len() > 1).then_some(BySize(parts))
    }

    /// The parts a name says, as `Servo 4G2.5+2x1.5` does.
    pub(crate) fn of_name(name: &str) -> Option<BySize> {
        BySize::read(name).or_else(|| name.split_whitespace().find_map(BySize::read))
    }

    /// Refuses what no cable has.
    ///
    /// # Errors
    /// A part of no cores, more than [`MAX_CORES`] in all, or two green/yellow cores.
    pub(crate) fn check(&self) -> Result<(), CmdError> {
        let cores: usize = self.0.iter().map(|p| usize::from(p.n) * usize::from(p.per)).sum();
        if self.0.iter().any(|p| p.n == 0) {
            return Err(CmdError::refused("Each part has at least 1 core: 4G2.5+2x1.5."));
        }
        if cores > MAX_CORES {
            return Err(too_many());
        }
        if self.0.iter().filter(|p| p.earth == Earth::With).count() > 1 {
            return Err(CmdError::refused("A cable has one green/yellow core: write G for one size only, as in 4G2.5+2x1.5."));
        }
        Ok(())
    }

    /// Whether every core has the same size.
    pub(crate) fn one_size(&self) -> bool {
        self.0.windows(2).all(|w| matches!(w, [a, b] if a.size == b.size))
    }

    /// The cores by name, as a cable stores them: a count or a count of pairs where that says them, with the first part's size, else a list.
    pub(crate) fn offer(&self) -> CoreOffer {
        let first = self.0.first();
        let (per, size) = (first.map_or(1, |p| p.per), first.map(|p| p.size));
        let n = self.0.iter().fold(0u16, |n, p| n.saturating_add(p.n));
        if self.0.iter().any(|p| p.per != per) {
            let labels = self.units().into_iter().flat_map(|u| u.labels);
            return CoreOffer::Listed(labels.filter_map(|l| CoreLabel::new(&l).ok()).collect());
        }
        if per > 1 {
            return CoreOffer::Grouped { groups: n, per_group: per, size };
        }
        let has = |e: Earth| self.0.iter().any(|p| p.earth == e);
        let earth = [Earth::With, Earth::Without].into_iter().find(|e| has(*e)).unwrap_or_default();
        CoreOffer::Counted { n, earth, size }
    }

    /// Its cores by name, pair by pair, with no size: what a name says of the cores of a cable type.
    pub(crate) fn offer_without_size(&self) -> CoreOffer {
        match self.offer() {
            CoreOffer::Counted { n, earth, .. } => CoreOffer::Counted { n, earth, size: None },
            CoreOffer::Grouped { groups, per_group, .. } => CoreOffer::Grouped { groups, per_group, size: None },
            listed @ CoreOffer::Listed(_) => listed,
        }
    }

    /// The cores, pairs and triples in the order they are named: the green/yellow core last.
    fn units(&self) -> Vec<Unit> {
        let (mut groups, mut plain) = (0u16, 0u16);
        let mut out = Vec::new();
        for p in &self.0 {
            let singles = p.n.saturating_sub(u16::from(p.earth == Earth::With));
            for _ in 0..if p.per > 1 { p.n } else { singles } {
                let (group, labels) = if p.per > 1 {
                    groups = groups.saturating_add(1);
                    (Some(groups), ['a', 'b', 'c'].iter().take(usize::from(p.per)).map(|l| format!("{groups}{l}")).collect())
                } else {
                    plain = plain.saturating_add(1);
                    (None, vec![plain.to_string()])
                };
                out.push(Unit { per: p.per, group, earth: false, labels });
            }
        }
        if self.0.iter().any(|p| p.earth == Earth::With) {
            out.push(Unit { per: 1, group: None, earth: true, labels: vec![EARTH_LABEL.to_string()] });
        }
        out
    }

    /// Which part each of `units` is of. `now`: the size a core has.
    fn shared_out(&self, units: &[Unit], now: impl Fn(&str) -> Option<WireSize>) -> Vec<Option<WireSize>> {
        let mut given: Vec<Option<WireSize>> = vec![None; units.len()];
        let mut left: Vec<u16> = self.0.iter().map(|p| p.n).collect();
        let has = |u: &Unit, size: WireSize| u.labels.iter().all(|l| now(l) == Some(size));
        // The green/yellow core first, then the cores that have the size already, then the others in order.
        for turn in 0..3 {
            for (p, left) in self.0.iter().zip(&mut left) {
                for (u, size) in units.iter().zip(&mut given) {
                    let fits = match turn {
                        0 => u.earth && p.earth == Earth::With,
                        1 => !u.earth && u.per == p.per && has(u, p.size),
                        _ => !u.earth && u.per == p.per,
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
        let units = self.units();
        let given = self.shared_out(&units, |l| had.get(&key(l)).copied());
        let of: BTreeMap<String, (&Unit, WireSize)> =
            units.iter().zip(given).filter_map(|(u, s)| Some((u, s?))).flat_map(|(u, s)| u.labels.iter().map(move |l| (key(l), (u, s)))).collect();
        let offered = after.offer.as_ref().and_then(CoreOffer::size);
        let mut ops = Vec::new();
        for core in &mut after.cores {
            let Some((unit, size)) = core.label_str().and_then(|l| of.get(&key(l))) else { continue };
            core.size = Some(*size).filter(|s| offered != Some(*s));
            core.group = unit.group.or(core.group);
            if unit.earth && core.colours.is_none() {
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
            Typed::Parts(by) => shown(doc, cab).and_then(|(now, _)| BySize::read(&now)).is_some_and(|now| now == *by),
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
        let (mut own, mut said) = (offer.labels(), BySize::read(by).map(|b| b.offer().labels()).unwrap_or_default());
        own.sort();
        said.sort();
        own == said
    };
    match words(doc, cab).filter(|by| named(by)) {
        Some(by) => Some((by, OfferSource::Cores)),
        None => Some((offer.to_string(), from)),
    }
}
