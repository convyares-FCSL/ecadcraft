//! The poles to offer for a protective device when nothing says which of its points they are: a proposal that a person answers.
//!
//! What the poles of a device are is in [`crate::devices::poles`], and nothing here is used for it.
//!
//! Excludes: the side of a point as it is read ([`Document::point_role`]) and setting it
//! ([`crate::devices::commands::point_role`]).

use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, PartRole, Polarity};

use crate::devices::poles::pair;
use crate::devices::traits::Protects;
use crate::locations::natural_key;

/// The labels of the points a protective device is fed at, and of those that feed what it protects, pole by pole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Poles {
    pub fed_at: Vec<String>,
    pub feeds: Vec<String>,
}

/// The usual pairs of the points labelled `labels`: the paired numbers of a contact (`1` with `2`, `13` with `14`, `L1` with
/// `T1`); else phase by phase (`R`, `S`, `T` with `U`, `V`, `W`); else two names numbered alike (`IN1`, `IN2` with `OUT1`, `OUT2`), a name of a load side last; else two by two in
/// order (`A` with `B`, `C` with `D`). None for an odd number of points, or two with one label.
pub fn usual<'a>(labels: impl IntoIterator<Item = &'a str>) -> Option<Poles> {
    let mut all: Vec<&str> = labels.into_iter().map(str::trim).collect();
    all.sort_by_cached_key(|l| natural_key(l));
    let n = all.len();
    all.dedup();
    if n == 0 || n % 2 == 1 || all.len() != n || all.iter().any(|l| l.is_empty()) {
        return None;
    }
    let of = |v: Vec<(&str, &str)>| {
        let (fed_at, feeds) = v.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).unzip();
        Some(Poles { fed_at, feeds })
    };
    let known: std::collections::BTreeSet<&str> = all.iter().copied().collect();
    let partner = |l: &str| pair(l).and_then(|p| known.get(p.as_str()).copied());
    if all.iter().all(|l| partner(l).is_some()) {
        return of(all.iter().filter_map(|l| Some((*l, partner(l)?))).filter(|(a, b)| natural_key(a) < natural_key(b)).collect());
    }
    if let Some(pairs) = by_phase(&all) {
        return of(pairs);
    }
    let stem = |l: &str| l.trim_end_matches(|c: char| c.is_ascii_digit()).to_ascii_uppercase();
    let (one, two): (Vec<&str>, Vec<&str>) = all.iter().partition(|l| stem(l) == stem(all[0]));
    if one.len() == two.len() && two.iter().all(|l| stem(l) == stem(two[0])) {
        let load = |v: &[&str]| v.first().is_some_and(|l| stem(l).starts_with("OUT") || stem(l).starts_with("LOAD"));
        let (a, b) = if load(&one) && !load(&two) { (two, one) } else { (one, two) };
        return of(a.into_iter().zip(b).collect());
    }
    of(all.as_chunks::<2>().0.iter().map(|[a, b]| (*a, *b)).collect())
}

/// The points labelled `all` by their phases, line side with load side: `R`, `S`, `T` or `L1`, `L2`, `L3` with `U`, `V`, `W` or `T1`, `T2`,
/// `T3`. None when one of them is no such name, or a phase is not there once on each side.
fn by_phase<'a>(all: &[&'a str]) -> Option<Vec<(&'a str, &'a str)>> {
    const LINE: [[&str; 2]; 3] = [["R", "L1"], ["S", "L2"], ["T", "L3"]];
    const LOAD: [[&str; 2]; 3] = [["U", "T1"], ["V", "T2"], ["W", "T3"]];
    let one = |names: &[&str; 2]| {
        let mut of = all.iter().copied().filter(|l| names.contains(l));
        (of.next(), of.next().is_some())
    };
    let mut out = Vec::new();
    for (line, load) in LINE.iter().zip(&LOAD) {
        match (one(line), one(load)) {
            ((Some(a), false), (Some(b), false)) => out.push((a, b)),
            ((None, _), (None, _)) => {}
            _ => return None,
        }
    }
    (out.len() * 2 == all.len()).then_some(out)
}

/// The points of a protective device that may be its poles, when nothing says which are: overcurrent device `c` has none on
/// its load side. The points of its auxiliary contacts, a minus and an earth are none of them; empty when no point is drawn
/// that could be, or for a device that is not one.
pub(crate) fn not_marked(doc: &Document, c: DeviceId) -> Vec<ConnectionPointId> {
    let Some(DeviceType::Protection(p)) = doc.devices().get(&c).map(|d| &d.device_type) else { return Vec::new() };
    if !p.overcurrent() || doc.connection_points_of(c).any(|(t, _)| doc.load_side(t)) {
        return Vec::new();
    }
    let may_be = |t: ConnectionPointId, x: &ecad_model::ConnectionPoint| match doc.symbol_point(t) {
        // A pole drawn with the symbol of a contact is marked as a pole.
        Some((d, _)) if d.part_role == PartRole::Contact => x.label.as_deref().is_some_and(|l| p.marked_side(l, x.polarity).is_some()),
        // The feed of a protector, drawn before its channels.
        Some((d, _)) => !(p.kind().by_output() && super::catalogue::of_definition(d).is_some()),
        None => true,
    };
    let points = doc.connection_points_of(c).filter(|(_, x)| !x.protective_earth && x.polarity != Some(Polarity::Minus));
    points.filter(|(t, x)| may_be(*t, x)).map(|(t, _)| t).collect()
}

/// The poles to offer for device `c`, whose own poles are not marked; none when no usual pair fits its points, or when its
/// outputs are told by their numbers.
pub(crate) fn offered(doc: &Document, c: DeviceId) -> Option<Poles> {
    let by_output = doc.devices().get(&c).is_some_and(|d| matches!(&d.device_type, DeviceType::Protection(p) if p.kind().by_output()));
    let labels: std::collections::BTreeSet<String> = not_marked(doc, c).into_iter().map(|t| crate::devices::merge::label_of(doc, t)).collect();
    if by_output { None } else { usual(labels.iter().map(String::as_str)) }
}

/// The poles the symbol builder offers for a symbol of a device of type `ty` with points `points`, when neither the points'
/// sides nor their markings say which they are.
pub fn asked(ty: &DeviceType, points: &[ecad_model::ConnectionPointDef]) -> Option<Poles> {
    let DeviceType::Protection(p) = ty else { return None };
    let label = |x: &ecad_model::ConnectionPointDef| x.label.as_ref().map_or_else(|| x.key.to_string(), ToString::to_string);
    let output = |x: &ecad_model::ConnectionPointDef| x.role.or_else(|| p.marked_side(&label(x), x.polarity)) == Some(ecad_model::PointRole::Output);
    if !p.overcurrent() || p.kind().by_output() || points.iter().any(output) {
        return None;
    }
    let poles = points.iter().filter(|x| x.key.as_def() != Some(super::PE_POINT) && x.polarity != Some(Polarity::Minus));
    usual(poles.map(label).collect::<Vec<_>>().iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_usual_pairs() {
        let of = |l: &str| super::usual(l.split(' ')).map(|p| format!("{} > {}", p.fed_at.join(" "), p.feeds.join(" ")));
        for (labels, poles) in [
            ("1 2", Some("1 > 2")),
            ("T1 L2 T2 L1", Some("L1 L2 > T1 T2")),
            ("13 14 23 24", Some("13 23 > 14 24")),
            ("B A", Some("A > B")),
            ("A B C D", Some("A C > B D")),
            ("R S T U V W", Some("R S T > U V W")),
            ("L1 L2 L3 U V W", Some("L1 L2 L3 > U V W")),
            ("R U", Some("R > U")),
            ("OUT1 IN1 OUT2 IN2", Some("IN1 IN2 > OUT1 OUT2")),
            ("LOAD SUPPLY", Some("SUPPLY > LOAD")),
            ("A B C", None),
            ("A A", None),
        ] {
            assert_eq!(of(labels).as_deref(), poles, "{labels}");
        }
    }

    #[test]
    fn every_built_in_protective_device_marks_its_load_side() {
        use crate::devices::traits::Protects;
        use crate::symbols::StarterKey;
        for s in crate::symbols::catalogue::STARTERS.iter() {
            let d = s.iso_definition().unwrap();
            let ecad_model::DeviceType::Protection(p) = &d.device_type else { continue };
            // A protector's feed and reset input are drawn apart from its channels. A single-line symbol's points take no wire, so
            // they have no sides.
            if !p.overcurrent() || !d.drawn_for.is_schematic() || matches!(s.key, StarterKey::Ecpfeed | StarterKey::Ecpreset) {
                continue;
            }
            let label = |x: &ecad_model::ConnectionPointDef| x.label.as_ref().map_or_else(|| x.key.to_string(), ToString::to_string);
            let load = d.connection_points.iter().any(|x| p.marked_side(&label(x), x.polarity) == Some(ecad_model::PointRole::Output));
            assert!(load, "{}", s.key);
            assert_eq!(super::asked(&d.device_type, &d.connection_points), None, "{}", s.key);
        }
    }
}
