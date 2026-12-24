//! A subject's results as Checks rows.

use super::kept::*;
use super::*;

use crate::checks::{Check, Fix, Kind as CheckKind, Object, Sentence};

/// Whether `k` is one of the rated kinds.
pub(crate) fn is_rating_kind(k: CheckKind) -> bool {
    matches!(
        k,
        CheckKind::RatingUnder
            | CheckKind::RatingTooHot
            | CheckKind::RatingLoadOver
            | CheckKind::RatingLoadMissing
            | CheckKind::VoltdropOver
            | CheckKind::RatingBundlingUnset
            | CheckKind::RatingDeviceMissing
            | CheckKind::RatingNoDevice
            | CheckKind::RatingTwoDevices
            | CheckKind::RatingDeviceUnread
            | CheckKind::RatingNamedDevice
            | CheckKind::RatingNoData
            | CheckKind::RatingNoTable
            | CheckKind::RatingTableBadRow
            | CheckKind::RatingTableOdd
            | CheckKind::RatingAssumed
            | CheckKind::RatingNoCurrent
            | CheckKind::VoltdropMissing
            | CheckKind::RatingBadValue
            | CheckKind::RatingSupplyMixed
            | CheckKind::RatingSupplyNoVoltage
    )
}

/// Where a subject's rows point.
pub(super) fn place(doc: &Document, s: RatedSubject) -> (Option<ecad_model::PageId>, Option<ecad_model::Pt>, Object) {
    match s {
        RatedSubject::Wire(c) => {
            let (p, a) = crate::checks::places::conductor_place(doc, c, None);
            (p, a, Object::Wire(c))
        }
        RatedSubject::Cable(k) => {
            let (p, a) =
                ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Cable(k)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
            (p, a, Object::Cable(k))
        }
    }
}

/// A subject's own rows; the count kinds are left to [`summary_rows`].
pub fn rows(doc: &Document, r: &Rating) -> Vec<Check> {
    let s = r.subject;
    let (page, at, object) = place(doc, s);
    let who = s.fill(doc);
    let show = Some(Fix::ShowRating(s));
    let dev = r.device.as_ref();
    let i_n = dev.and_then(|d| d.amps);
    let mut out = Vec::new();
    let mut row = |kind: CheckKind, said: Sentence, fix: Option<Fix>| out.push(Check { kind, page, at, object, said, fix });
    for i in &r.issues {
        match i {
            Issue::Under { larger } => {
                let (Some(iz), Some(d), Some(a)) = (r.iz, dev, i_n) else { continue };
                let fix = match (larger, s) {
                    (Some(sz), RatedSubject::Wire(c)) => Some(Fix::UseSize(c, *sz)),
                    (Some(sz), RatedSubject::Cable(k)) => Some(Fix::PickCableType(k, *sz)),
                    _ => show,
                };
                row(
                    CheckKind::RatingUnder,
                    Sentence::new("{who} carries {iz} A; {device} is {amps} A")
                        .with("who", who.clone())
                        .with("iz", fmt_amps(iz, Some(a)))
                        .with("device", d.tag.clone())
                        .with("amps", crate::devices::ratings::dataset::fmt_num(a)),
                    fix,
                );
            }
            Issue::TooHot { place, temp, max } => row(
                CheckKind::RatingTooHot,
                Sentence::new("{place} at {temp} \u{b0}C is not below {who}'s {max} \u{b0}C")
                    .with("place", place.clone())
                    .with("temp", crate::devices::ratings::dataset::fmt_num(*temp))
                    .with("who", who.clone())
                    .with("max", crate::devices::ratings::dataset::fmt_num(*max)),
                show,
            ),
            Issue::LoadOver => {
                let (Some(l), Some(d), Some(a)) = (r.load.as_ref(), dev, i_n) else { continue };
                row(
                    CheckKind::RatingLoadOver,
                    if l.whole {
                        Sentence::new("{who} load {load} A is above {device}'s {amps} A")
                    } else {
                        Sentence::new("{who} load is at least {load} A, the loads whose current is known; above {device}'s {amps} A")
                    }
                    .with("who", who.clone())
                    .with("load", crate::devices::ratings::dataset::fmt_num(l.amps))
                    .with("device", d.tag.clone())
                    .with("amps", crate::devices::ratings::dataset::fmt_num(a)),
                    show,
                );
            }
            Issue::VoltDropOver => {
                let Ok(v) = &r.voltdrop else { continue };
                use super::circuit::RestsOn;
                let said = match (&v.rests_on, v.larger) {
                    (RestsOn::KnownLoads, _) => Sentence::new(
                        "{who} drops at least {percent} % at {amps} A, the loads whose current is known; limit {limit} %",
                    ),
                    (RestsOn::Device(d), None) => {
                        Sentence::new("{who} would drop {percent} % at {amps} A, the rating of {device} (load current not known); limit {limit} %")
                            .with("device", d.clone())
                    }
                    (RestsOn::Device(d), Some((sz, p))) => Sentence::new(
                        "{who} would drop {percent} % at {amps} A, the rating of {device} (load current not known); limit {limit} % ({size} mm\u{b2} would drop {then} %)",
                    )
                    .with("device", d.clone())
                    .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                    .with("then", fmt_percent(p)),
                    (RestsOn::Load(_), Some((sz, p))) if v.line.is_some() => {
                        Sentence::new("{who} drops {percent} % at {amps} A in {line}; limit {limit} % ({size} mm\u{b2} would drop {then} %)")
                            .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                            .with("then", fmt_percent(p))
                    }
                    (RestsOn::Load(_), None) if v.line.is_some() => Sentence::new("{who} drops {percent} % at {amps} A in {line}; limit {limit} %"),
                    (RestsOn::Load(_), Some((sz, p))) => {
                        Sentence::new("{who} drops {percent} % at {amps} A; limit {limit} % ({size} mm\u{b2} would drop {then} %)")
                            .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                            .with("then", fmt_percent(p))
                    }
                    (RestsOn::Load(_), None) => Sentence::new("{who} drops {percent} % at {amps} A; limit {limit} %"),
                }
                .with("who", who.clone())
                .with("percent", fmt_percent(v.percent))
                .with("amps", crate::devices::ratings::dataset::fmt_num(v.amps))
                .with("limit", crate::devices::ratings::dataset::fmt_num(v.limit));
                let said = match &v.line {
                    Some(l) => said.with("line", l.clone()),
                    None => said,
                };
                row(CheckKind::VoltdropOver, said, show);
            }
            Issue::DeviceMissing(hex) => row(
                CheckKind::RatingDeviceMissing,
                Sentence::new("{who} names device {id} as its protection; it is not in the project").with("who", who.clone()).with("id", hex.clone()),
                Some(Fix::ClearProtectedBy(s)),
            ),
            Issue::TwoDevices(a, b) => {
                let said = match i_n {
                    Some(x) => {
                        Sentence::new("{who} is fed by {a} and {b}; {amps} A ({a}) used").with("amps", crate::devices::ratings::dataset::fmt_num(x))
                    }
                    None => Sentence::new("{who} is fed by {a} and {b}"),
                }
                .with("who", who.clone())
                .with("a", a.clone())
                .with("b", b.clone());
                row(CheckKind::RatingTwoDevices, said, None);
            }
            // The bound, said in words.
            Issue::NoDevice(true) => row(
                CheckKind::RatingNoDevice,
                Sentence::new("{who}: trace stopped after {nets} nets; set Protected by")
                    .with("who", who.clone())
                    .with("nets", trace::MAX_TRACE_NETS),
                show,
            ),
            Issue::NamedDevice(t) => row(
                CheckKind::RatingNamedDevice,
                Sentence::new("{who} is protected by {device} by hand; {device} is not a protective device")
                    .with("who", who.clone())
                    .with("device", t.clone()),
                None,
            ),
            Issue::NoTableChosen => {
                row(CheckKind::RatingNoTable, Sentence::new("{who}: No rating table chosen").with("who", who.clone()), Some(Fix::ChooseRatingTable))
            }
            Issue::NoResistance(said) => row(CheckKind::RatingNoTable, said.clone().with("who", who.clone()), show),
            Issue::NoTable(said) => {
                let fix = if r.basis == Basis::Table && has_datasheet(doc, s) { Some(Fix::SetBasis(s, Basis::Datasheet)) } else { None };
                row(CheckKind::RatingNoTable, said.clone().with("who", who.clone()), fix);
            }
            Issue::LoadedUnknown(why) => {
                use super::circuit::NoDrop;
                let (said, fix) = match why {
                    NoDrop::Supply => (
                        Sentence::new("{who}: how many conductors are loaded is not known, no supply typed for the potential"),
                        Some(Fix::OpenPotentials),
                    ),
                    NoDrop::Potential => (Sentence::new("{who}: how many conductors are loaded is not known, no potential"), show),
                    _ => (Sentence::new("{who}: how many conductors are loaded is not known, single- or three-phase not known"), show),
                };
                row(CheckKind::RatingNoTable, said.with("who", who.clone()), fix);
            }
            Issue::SupplyMixed(what) => row(
                CheckKind::RatingSupplyMixed,
                Sentence::new("{who}'s cores carry {what}").with("who", who.clone()).with("what", what.clone()),
                None,
            ),
            Issue::SupplyNoVoltage(names, supply) => row(
                CheckKind::RatingSupplyNoVoltage,
                match supply {
                    Some(s) => Sentence::new("{who} is on {names} of {supply} with a neutral; type its line-to-neutral voltage for a volt drop")
                        .with("supply", s.clone()),
                    None => Sentence::new("{who} is on {names} with a neutral; type its line-to-neutral voltage for a volt drop"),
                }
                .with("who", who.clone())
                .with("names", names.clone()),
                Some(Fix::OpenPotentials),
            ),
            _ => {}
        }
    }
    out
}

/// Whether a subject's category or cable type has a rated current (the **Use Datasheet** fix).
pub(super) fn has_datasheet(doc: &Document, s: RatedSubject) -> bool {
    match s {
        RatedSubject::Wire(c) => sheet(doc, &crate::styles::wire::CATALOGUE, wire::WireDraws::new(doc).category(doc, c).0.as_ref()).rated.is_some(),
        RatedSubject::Cable(k) => sheet(doc, &crate::styles::cable::CATALOGUE, cable::of(doc, k).as_ref()).rated.is_some(),
    }
}

/// What Checks says of the wires with no volt drop for want of `why`, and where to put it right; none when nothing
/// is missing.
fn no_drop_said(why: super::circuit::NoDrop) -> Option<(Sentence, Fix)> {
    use super::circuit::NoDrop;
    Some(match why {
        NoDrop::Length => (Sentence::new("Wires with no volt drop, no length: {n}"), Fix::ShowRatedWires),
        NoDrop::Current => (Sentence::new("Wires with no volt drop, current not known: {n}"), Fix::ShowRatedWires),
        NoDrop::Size => (Sentence::new("Wires with no volt drop, no wire size: {n}"), Fix::ShowRatedWires),
        NoDrop::Table => (Sentence::new("Wires with no volt drop, no rating table chosen: {n}"), Fix::ChooseRatingTable),
        NoDrop::Resistance => (
            Sentence::new("Wires with no volt drop, the rating table has no resistance for the size: {n}"),
            Fix::OpenStandards(ecad_model::StyleCatalogue::RatingTable),
        ),
        NoDrop::Reactance => (Sentence::new("Wires with no volt drop, above 16 mm\u{b2}: {n}"), Fix::ShowRatedWires),
        NoDrop::Potential => (Sentence::new("Wires with no volt drop, no potential: {n}"), Fix::ShowRatedWires),
        NoDrop::Supply => (Sentence::new("Wires with no volt drop, no supply typed for the potential: {n}"), Fix::OpenPotentials),
        NoDrop::NeutralVoltage => (Sentence::new("Wires with no volt drop, no line-to-neutral voltage typed: {n}"), Fix::OpenPotentials),
        NoDrop::LineVoltage => (Sentence::new("Wires with no volt drop, no voltage between two lines typed: {n}"), Fix::OpenPotentials),
        NoDrop::Phases => (Sentence::new("Wires with no volt drop, single- or three-phase not known: {n}"), Fix::ShowRatedWires),
        // Of cables only.
        NoDrop::Voltage | NoDrop::Mixed | NoDrop::Return | NoDrop::Earth => return None,
    })
}

/// [`no_drop_said`] of the cables; what a cable has a row of its own for is not counted here.
fn cables_no_drop_said(why: super::circuit::NoDrop) -> Option<(Sentence, Fix)> {
    use super::circuit::NoDrop;
    Some(match why {
        NoDrop::Length => (Sentence::new("Cables with no volt drop, no length: {n}"), Fix::ShowCables),
        NoDrop::Current => (Sentence::new("Cables with no volt drop, load current not known: {n}"), Fix::ShowCables),
        NoDrop::Size => (Sentence::new("Cables with no volt drop, no core size: {n}"), Fix::ShowCables),
        NoDrop::Table => (Sentence::new("Cables with no volt drop, no rating table chosen: {n}"), Fix::ChooseRatingTable),
        NoDrop::Resistance => (
            Sentence::new("Cables with no volt drop, the rating table has no resistance for the size: {n}"),
            Fix::OpenStandards(ecad_model::StyleCatalogue::RatingTable),
        ),
        NoDrop::Reactance => (Sentence::new("Cables with no volt drop, above 16 mm\u{b2}: {n}"), Fix::ShowCables),
        NoDrop::Potential => (Sentence::new("Cables with no volt drop, no potential: {n}"), Fix::ShowCables),
        NoDrop::Supply => (Sentence::new("Cables with no volt drop, no supply typed for the potential: {n}"), Fix::OpenPotentials),
        NoDrop::NeutralVoltage => (Sentence::new("Cables with no volt drop, no line-to-neutral voltage typed: {n}"), Fix::OpenPotentials),
        NoDrop::LineVoltage => (Sentence::new("Cables with no volt drop, no voltage between two lines typed: {n}"), Fix::OpenPotentials),
        NoDrop::Phases => (Sentence::new("Cables with no volt drop, single- or three-phase not known: {n}"), Fix::ShowCables),
        NoDrop::Voltage => (Sentence::new("Cables with no volt drop, no supply voltage: {n}"), Fix::ShowCables),
        NoDrop::Mixed | NoDrop::Return | NoDrop::Earth => return None,
    })
}

/// The project-wide rows: the count kinds, each unread device once, and the
/// rating table's own rows. Built from [`Kept`]'s tallies; nothing is rescanned.
pub(crate) fn summary_rows(doc: &Document, k: &Kept) -> Vec<Check> {
    let t = k.tally_now();
    let mut out = Vec::new();
    let mut row = |kind: CheckKind, said: Sentence, fix: Option<Fix>| out.push(Check { kind, page: None, at: None, object: Object::None, said, fix });
    if t.bundling_unset > 0 {
        let said = if t.bundling_unset == 1 {
            Sentence::new("1 panel wire has no bundling factor (\u{d7} 1.00 used)")
        } else {
            Sentence::new("{n} panel wires have no bundling factor (\u{d7} 1.00 used)").with("n", t.bundling_unset)
        };
        row(CheckKind::RatingBundlingUnset, said, Some(Fix::ChooseRatingTable));
    }
    if t.no_device > 0 {
        let said = if t.no_device == 1 {
            Sentence::new("1 rated wire or cable has no protective device upstream")
        } else {
            Sentence::new("{n} rated wires and cables have no protective device upstream").with("n", t.no_device)
        };
        row(CheckKind::RatingNoDevice, said, Some(Fix::ShowRatedWires));
    }
    // Rated subjects lacking a value, and protected wires with no rating data.
    let no_data = t.no_data + k.unrated();
    if no_data > 0 {
        let said = if no_data == 1 {
            Sentence::new("1 protected wire or cable has no rating data")
        } else {
            Sentence::new("{n} protected wires and cables have no rating data").with("n", no_data)
        };
        row(CheckKind::RatingNoData, said, Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Wire)));
    }
    if t.assumed > 0 {
        let said = if t.assumed == 1 {
            Sentence::new("1 cable has no cable type; Cu, 70 \u{b0}C, class 5 assumed")
        } else {
            Sentence::new("{n} cables have no cable type; Cu, 70 \u{b0}C, class 5 assumed").with("n", t.assumed)
        };
        row(CheckKind::RatingAssumed, said, Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Cable)));
    }
    if t.no_current > 0 {
        let said = if t.no_current == 1 {
            Sentence::new("1 cable has no load and no device; no volt drop")
        } else {
            Sentence::new("{n} cables have no load and no device; no volt drop").with("n", t.no_current)
        };
        row(CheckKind::RatingNoCurrent, said, None);
    }
    let wires = t.no_drop.iter().map(|(why, n)| (no_drop_said(*why), *n));
    let cables = t.cables_no_drop.iter().map(|(why, n)| (cables_no_drop_said(*why), *n));
    for (said, n) in wires.chain(cables).filter(|(_, n)| *n > 0) {
        if let Some((said, fix)) = said {
            row(CheckKind::VoltdropMissing, said.with("n", n), Some(fix));
        }
    }
    for (c, tag, n) in k.load_unchecked(doc) {
        let (page, at) =
            ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Device(c)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        let said = if n == 1 {
            Sentence::new("{device}: the load of 1 wire or cable is not checked against its rating, load current not known")
        } else {
            Sentence::new("{device}: the load of {n} wires and cables is not checked against its rating, load current not known").with("n", n)
        };
        let said = said.with("device", tag.to_string());
        out.push(Check { kind: CheckKind::RatingLoadMissing, page, at, object: Object::Device(c), said, fix: Some(Fix::ShowPower(c)) });
    }
    for (c, text) in k.unread() {
        let tag = crate::devices::tags::tag_words(doc, c);
        let (page, at) =
            ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Device(c)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        out.push(Check {
            kind: CheckKind::RatingDeviceUnread,
            page,
            at,
            object: Object::Device(c),
            said: if text.is_empty() {
                Sentence::new("{tag} has no rated current")
            } else {
                Sentence::new("{tag}'s rating '{text}' has no rated current").with("text", text)
            }
            .with("tag", tag),
            fix: None,
        });
    }
    for (c, loc, v) in k.bad_boxes() {
        // The box stores an entry key; the row names the entry's code.
        let loc = if loc.is_empty() { String::new() } else { location_code(doc, loc) };
        let (page, at) =
            ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Aid(c)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        out.push(Check {
            kind: CheckKind::RatingBadValue,
            page,
            at,
            object: Object::Aid(c),
            said: if loc.is_empty() {
                Sentence::new("A location box has panel temperature '{value}', which ECAD does not read (\u{2212}40 to 90 \u{b0}C)")
            } else {
                Sentence::new("{box} has panel temperature '{value}', which ECAD does not read (\u{2212}40 to 90 \u{b0}C)").with("box", loc)
            }
            .with("value", v),
            fix: None,
        });
    }
    for i in k.table_rows() {
        let (kind, said) = match i {
            Issue::TableBad(w) => (CheckKind::RatingTableBadRow, w.clone()),
            Issue::TableOdd(w) => (CheckKind::RatingTableOdd, w.clone()),
            _ => continue,
        };
        out.push(Check {
            kind,
            page: None,
            at: None,
            object: Object::None,
            said,
            fix: Some(Fix::OpenStandards(ecad_model::StyleCatalogue::RatingTable)),
        });
    }
    out
}
