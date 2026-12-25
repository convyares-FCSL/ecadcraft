//! The worst line of a cable on three lines of a three-phase supply, or on the two of a split-phase one: the drop along it
//! when its lines do not all carry the same.
//!
//! # Semantics
//! - Each line core carries the current of the loads past it: the loads from it to the neutral, the three-phase loads
//!   (the same in every line) and the loads between it and another line.
//! - The neutral carries the vector sum of the lines' currents 120° apart, `√(a² + b² + c² − ab − bc − ca)`; a load
//!   between two lines sends nothing back along it.
//! - A line's drop is its own current and the neutral's, added in full, over its length, against the line-to-neutral
//!   voltage. With nothing in the neutral it is `√3 × I` against the line-to-line voltage, as for any balanced load.
//! - Two lines with a load between them drop both their currents, against the line-to-line voltage.
//! - The two lines of split phase are 180° apart: the neutral carries the difference of their currents, `|a − b|`. With
//!   nothing in the neutral a line's drop is its own current, against the line-to-neutral voltage.
//! - The worst is the one with the largest share of its voltage.
//! - A current that is not split between the lines (typed on the cable, or its protective device's rating) is counted in
//!   one line with as much coming back in the neutral, when a single-phase load is fed.
//! - Of the known loads only, the neutral is left out: another load can make its current smaller.
//!
//! - A panel wire that runs with those of the other lines goes by its own line, told from all of them in the same way.
//!
//! It assumes one power factor for every load and no harmonics (third harmonics add up in the neutral).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::Document;
use ecad_model::connectivity::supply::Supply;

use super::circuit::{NoDrop, RestsOn};
use super::load::{LoadFrom, NetLoads};
use super::supply;
use crate::circuits::RatedSubject;

/// Currents this close are the same.
const SAME: f64 = 1e-9;

/// One line core: the line it is on (none: it cannot be told) and what it carries (A).
#[derive(Debug, Clone, PartialEq)]
struct Core {
    line: Option<String>,
    amps: f64,
    /// Of it, what is not between two lines.
    to_neutral: f64,
}

/// What the lines of a cable on a three-phase or a split-phase supply carry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lines {
    /// Its lines are the two of a split-phase supply.
    split: bool,
    /// The line of the panel wire they are asked for.
    own: Option<String>,
    cores: Vec<Core>,
    /// The current of the loads between two lines.
    across: BTreeMap<[String; 2], f64>,
    /// A load from a line to the neutral is among them.
    single_phase: bool,
    line_to_line: f64,
    line_to_neutral: Option<f64>,
}

/// One way through the cable and back: what the volt drop is worked out from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Way {
    /// The line, or the two (`L1–L2`); none when it is any of them.
    pub(crate) line: Option<String>,
    /// The current in the line.
    pub(crate) amps: f64,
    /// The current counted in the neutral, when there is some.
    pub(crate) neutral: Option<f64>,
    /// The current the conductor's resistance is multiplied by, out and back together.
    pub(crate) through: f64,
    /// The voltage the drop is a share of.
    pub(crate) volts: f64,
}

/// The neutral's current from each line's: the vector sum of three lines 120° apart, or with `split` of two 180° apart. More
/// than those, or a line that cannot be told, may be on any of them: their sum, which it never passes.
fn neutral(cores: &[Core], split: bool) -> f64 {
    let mut by: BTreeMap<Option<&str>, f64> = BTreeMap::new();
    for c in cores {
        *by.entry(c.line.as_deref()).or_default() += c.to_neutral;
    }
    let told = !by.contains_key(&None);
    let mut amps = by.into_values().chain(std::iter::repeat(0.0));
    let (a, b, c) = (amps.next().unwrap_or(0.0), amps.next().unwrap_or(0.0), amps.next().unwrap_or(0.0));
    let rest: f64 = cores.iter().map(|c| c.to_neutral).sum::<f64>() - (a + b + c);
    if !told || rest > SAME {
        return a + b + c + rest;
    }
    if split {
        return if c > SAME { a + b + c } else { (a - b).abs() };
    }
    let squared = a * a + b * b + c * c - a * b - b * c - c * a;
    let sum = squared.max(0.0).sqrt();
    if sum < SAME * 1e3 { 0.0 } else { sum }
}

impl Lines {
    /// The lines of cable `s`, on supply `on`: a three-phase one, or a split-phase one of which it has both lines, or feeds
    /// loads both to the neutral and between the lines. None for any other, which is one way out and back.
    pub(crate) fn of(doc: &Document, s: RatedSubject, loads: &NetLoads, on: Supply) -> Option<Lines> {
        let (split, line_to_line, line_to_neutral) = match on {
            Supply::Ac3 { line_to_line, line_to_neutral, .. } => (false, line_to_line, line_to_neutral),
            Supply::Ac1 { line_to_line: Some(line_to_line), line_to_neutral, .. } => (true, line_to_line, Some(line_to_neutral)),
            Supply::Ac1 { .. } | Supply::Dc { .. } => return None,
        };
        let mut on: BTreeSet<String> = BTreeSet::new();
        let mut across: BTreeMap<[String; 2], f64> = BTreeMap::new();
        let mut cores = Vec::new();
        let mut single_phase = false;
        let (through, own) = match loads.together(s) {
            Some(run) => {
                let line = supply::nets_of(doc, s).first().and_then(|n| supply::line_of(doc, *n));
                (run.iter().flat_map(|w| loads.through(doc, RatedSubject::Wire(*w))).collect(), line)
            }
            None => (loads.through(doc, s), None),
        };
        for (n, past, _) in through {
            let (amps, line) = (past.amps, supply::line_of(doc, n));
            on.extend(line.clone());
            if amps <= 0.0 {
                continue;
            }
            single_phase |= past.supplies.iter().flatten().any(|g| g.system == "ac1" && g.between.is_none());
            let between: f64 = past.across.values().sum();
            for (pair, a) in past.across {
                let e = across.entry(pair).or_default();
                *e = e.max(a);
            }
            cores.push(Core { line, amps, to_neutral: (amps - between).max(0.0) });
        }
        if split && on.len() < 2 && (across.is_empty() || !single_phase) {
            return None;
        }
        Some(Lines { split, own, cores, across, single_phase, line_to_line: line_to_line.0, line_to_neutral: line_to_neutral.map(|v| v.0) })
    }

    /// The way whose drop is the largest share of its voltage, for a current of `amps` that rests on `on`.
    ///
    /// # Errors
    /// The supply's line-to-neutral voltage is needed and not typed.
    pub(crate) fn worst(&self, amps: f64, on: &RestsOn) -> Result<Way, NoDrop> {
        let root3 = 3f64.sqrt();
        let to_neutral = || self.line_to_neutral.ok_or(NoDrop::NeutralVoltage);
        let balanced = |line: Option<&String>, amps: f64| {
            let (through, volts) = match self.line_to_neutral.filter(|_| self.split) {
                Some(volts) => (amps, volts),
                None => (root3 * amps, self.line_to_line),
            };
            Way { line: line.cloned(), amps, neutral: None, through, volts }
        };
        let mut ways: Vec<Way> = Vec::new();
        let asked = |line: Option<&String>| self.own.is_none() || line == self.own.as_ref();
        match on {
            RestsOn::Load(LoadFrom::Power) => {
                let back = neutral(&self.cores, self.split);
                let first = self.cores.first().map_or(0.0, |c| c.amps);
                let same = self.cores.iter().all(|c| (c.amps - first).abs() < SAME);
                for c in self.cores.iter().filter(|c| c.to_neutral > 0.0 && asked(c.line.as_ref())) {
                    ways.push(if back > 0.0 {
                        Way { line: c.line.clone(), amps: c.amps, neutral: Some(back), through: c.amps + back, volts: to_neutral()? }
                    } else {
                        balanced(c.line.as_ref().filter(|_| !same), c.amps)
                    });
                }
                for ([a, b], amps) in self.across.iter().filter(|([a, b], _)| asked(Some(a)) || asked(Some(b))) {
                    let of = |l: &String| self.cores.iter().filter(|c| c.line.as_ref() == Some(l)).map(|c| c.amps).fold(*amps, f64::max);
                    let (a_amps, b_amps) = (of(a), of(b));
                    ways.push(self.pair([a, b], a_amps.max(b_amps), a_amps + b_amps));
                }
            }
            RestsOn::KnownLoads => {
                ways.extend(self.cores.iter().filter(|c| c.to_neutral > 0.0).map(|c| balanced(c.line.as_ref(), c.to_neutral)));
                ways.extend(self.across.iter().map(|([a, b], amps)| self.pair([a, b], *amps, 2.0 * amps)));
            }
            RestsOn::Load(LoadFrom::Typed) | RestsOn::Device(_) => {
                if self.single_phase {
                    ways.push(Way { line: None, amps, neutral: Some(amps), through: 2.0 * amps, volts: to_neutral()? });
                } else if !self.across.is_empty() {
                    ways.push(Way { line: None, amps, neutral: None, through: 2.0 * amps, volts: self.line_to_line });
                }
            }
        }
        let share = |w: &Way| w.through / w.volts;
        // The first of equals, so the lines' order decides.
        Ok(ways.into_iter().reduce(|a, b| if share(&b) > share(&a) + SAME { b } else { a }).unwrap_or_else(|| balanced(None, amps)))
    }

    fn pair(&self, [a, b]: [&String; 2], amps: f64, through: f64) -> Way {
        Way { line: Some(format!("{a}\u{2013}{b}")), amps, neutral: None, through, volts: self.line_to_line }
    }

    /// The supply in words, with both its voltages: `400/230 V 3~`, `120/240 V 1~`.
    pub(crate) fn supply_words(&self) -> String {
        let n = crate::devices::ratings::dataset::fmt_num;
        match self.line_to_neutral {
            Some(v) if self.split => format!("{}/{} V 1~", n(v), n(self.line_to_line)),
            Some(v) => format!("{}/{} V 3~", n(self.line_to_line), n(v)),
            None => supply::supply_words(self.line_to_line, "ac3"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(cores: &[(&str, f64, f64)], across: &[([&str; 2], f64)]) -> Lines {
        Lines {
            split: false,
            own: None,
            cores: cores.iter().map(|(l, amps, to_neutral)| Core { line: Some((*l).into()), amps: *amps, to_neutral: *to_neutral }).collect(),
            across: across.iter().map(|([a, b], amps)| ([(*a).into(), (*b).into()], *amps)).collect(),
            single_phase: true,
            line_to_line: 400.0,
            line_to_neutral: Some(230.0),
        }
    }

    const POWER: RestsOn = RestsOn::Load(LoadFrom::Power);

    fn close(got: f64, want: f64) {
        assert!((got - want).abs() < 1e-6, "{got}, by hand {want}");
    }

    /// 10, 4 and 1 A: the neutral carries √(100 + 16 + 1 − 40 − 4 − 10) = √63 = 7.937254 A. L1: 17.937254 A of 230 V.
    /// One line alone is a single-phase circuit, out and back: 10 + 10. Two of 10 A: √(100 + 100 − 100) = 10 A.
    #[test]
    fn the_neutral_carries_the_vector_sum_of_the_lines() {
        let w = lines(&[("L1", 10.0, 10.0), ("L2", 4.0, 4.0), ("L3", 1.0, 1.0)], &[]).worst(10.0, &POWER).unwrap();
        assert_eq!(w.line.as_deref(), Some("L1"));
        close(w.neutral.unwrap(), 7.937_254);
        close(w.through, 17.937_254);
        close(lines(&[("L2", 10.0, 10.0)], &[]).worst(10.0, &POWER).unwrap().through, 20.0);
        close(lines(&[("L1", 10.0, 10.0), ("L3", 10.0, 10.0)], &[]).worst(10.0, &POWER).unwrap().through, 20.0);
    }

    /// Equal currents leave nothing in the neutral: √3 × 10 A of 400 V, whatever the loads are.
    #[test]
    fn a_balanced_load_is_worked_out_line_to_line() {
        let w = lines(&[("L1", 10.0, 10.0), ("L2", 10.0, 10.0), ("L3", 10.0, 10.0)], &[]).worst(10.0, &POWER).unwrap();
        assert_eq!((w.line, w.neutral, w.volts), (None, None, 400.0));
        close(w.through, 17.320_508);
    }

    /// 6 A between L1 and L2 and 1 A in every line: L1 and L2 carry 7 A each, 14 A of 400 V (3.5 %), over the
    /// √3 × 7 A of 400 V a balanced load would give.
    #[test]
    fn a_load_between_two_lines_drops_along_both() {
        let w = lines(&[("L1", 7.0, 1.0), ("L2", 7.0, 1.0), ("L3", 1.0, 1.0)], &[(["L1", "L2"], 6.0)]).worst(7.0, &POWER).unwrap();
        assert_eq!((w.line.as_deref(), w.neutral, w.volts), (Some("L1\u{2013}L2"), None, 400.0));
        close(w.through, 14.0);
    }

    /// Another load may take the neutral's current away, so `at least` leaves it out: L1's 10 A alone.
    #[test]
    fn the_known_loads_alone_leave_the_neutral_out() {
        let some = lines(&[("L1", 10.0, 10.0), ("L2", 4.0, 4.0)], &[]);
        let least = some.worst(10.0, &RestsOn::KnownLoads).unwrap();
        let all = lines(&[("L1", 10.0, 10.0), ("L2", 10.0, 10.0), ("L3", 10.0, 10.0)], &[]).worst(10.0, &POWER).unwrap();
        assert!(least.through / least.volts <= all.through / all.volts + 1e-12, "{least:?} {all:?}");
    }

    /// Split phase, 120/240 V: 10 A from L1 and 4 A from L2 to N, 6 A between them. The neutral carries 10 − 4 = 6 A. L1:
    /// 16 + 6 = 22 A of 120 V (18.3 %); L2: 10 + 6 = 16 A of 120 V; between the lines 16 + 10 = 26 A of 240 V (10.8 %). With
    /// 10 A from each the neutral carries nothing: 10 A of 120 V, the same as 20 A of 240 V.
    #[test]
    fn the_neutral_of_split_phase_carries_the_difference() {
        let split = |cores: &[(&str, f64, f64)], across: &[([&str; 2], f64)]| Lines {
            split: true,
            line_to_line: 240.0,
            line_to_neutral: Some(120.0),
            ..lines(cores, across)
        };
        let w = split(&[("L1", 16.0, 10.0), ("L2", 10.0, 4.0)], &[(["L1", "L2"], 6.0)]).worst(16.0, &POWER).unwrap();
        assert_eq!((w.line.as_deref(), w.neutral, w.through, w.volts), (Some("L1"), Some(6.0), 22.0, 120.0));
        let w = split(&[("L1", 10.0, 10.0), ("L2", 10.0, 10.0)], &[]).worst(10.0, &POWER).unwrap();
        assert_eq!((w.neutral, w.through / w.volts), (None, 20.0 / 240.0));
    }

    /// 16 A typed, on whichever line: at the most the same comes back in the neutral. Without the line-to-neutral
    /// voltage there is no figure.
    #[test]
    fn a_current_that_is_not_split_counts_the_neutral_in_full() {
        let mut l = lines(&[("L1", 10.0, 10.0), ("L2", 4.0, 4.0)], &[]);
        let w = l.worst(16.0, &RestsOn::Load(LoadFrom::Typed)).unwrap();
        assert_eq!((w.line, w.through, w.volts), (None, 32.0, 230.0));
        l.line_to_neutral = None;
        assert_eq!(l.worst(10.0, &POWER), Err(NoDrop::NeutralVoltage));
    }
}
