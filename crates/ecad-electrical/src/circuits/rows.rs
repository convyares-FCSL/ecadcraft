//! A subject's results as Checks rows.

use super::kept::*;
use super::upstream::{Breakers, Limit, Most, ReturnOf, Share, Upstream};
use super::*;

use crate::checks::{About, Check, Fill, Fix, KNOWN_LOADS_ONLY, Kind as CheckKind, Object, Sentence};
use crate::styles::figures::Figures;

/// Whether `k` is one of the rated kinds.
pub(crate) fn is_rating_kind(k: CheckKind) -> bool {
    matches!(
        k,
        CheckKind::RatingUnder
            | CheckKind::RatingTooHot
            | CheckKind::RatingLoadOver
            | CheckKind::RatingLoadMissing
            | CheckKind::VoltdropOver
            | CheckKind::VoltdropLoad
            | CheckKind::RatingBundlingUnset
            | CheckKind::RatingDeviceMissing
            | CheckKind::RatingNoDevice
            | CheckKind::RatingFedBreakers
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
            | CheckKind::RatingCableVoltage
            | CheckKind::RatingSupplyMixed
            | CheckKind::RatingSupplyNoVoltage
    )
}

/// The line a volt drop is of (`L1`, or `L1\u{2013}L2` for a load between two), by the potentials it names.
fn line_fill(doc: &Document, line: &str) -> Fill {
    let id = |name: &str| doc.settings().wiring.potential(name).map(|p| About::Potential(p.id));
    let of = match id(line) {
        Some(p) => vec![p],
        None => line.split_once('\u{2013}').and_then(|(a, b)| Some(vec![id(a)?, id(b)?])).unwrap_or_default(),
    };
    Fill::names(of, line.to_string())
}

/// The device upstream as a row names it.
fn upstream_fill(d: &Device) -> Fill {
    match d.of {
        Upstream::Incoming => Fill::Word(super::upstream::INCOMING),
        _ if !d.together.is_empty() => Fill::names(d.together.iter().map(|p| About::Device(p.device)), d.tag.clone()),
        of => Fill::names(of.device().map(About::Device), d.tag.clone()),
    }
}

/// That a conductor carries `iz` and is the return of circuits that make more, `amps`.
fn under_as_return(limit: &Limit, back: &ReturnOf) -> Sentence {
    let circuits = Fill::names(back.first.iter().map(|(c, _)| About::Device(*c)), back.words());
    if let Some(share) = limit.share {
        let of = Sentence::new("the {whole} A of the return of {circuits}").with("whole", fmt_amps(limit.whole, None)).with("circuits", circuits);
        return share_said(share).with("of", of);
    }
    match back.most {
        Most::Enough if back.alone() => Sentence::new("{who} carries {iz} A; it is the return of {circuits}, {amps} A"),
        Most::Enough if back.one_line => Sentence::new("{who} carries {iz} A; it is the return of {circuits}, {amps} A together on one line"),
        Most::Enough => Sentence::new("{who} carries {iz} A; it is the return of {circuits}, {amps} A together"),
        Most::Device(_) => Sentence::new("{who} carries {iz} A; it is the return of {circuits}, whose supply gives {amps} A at most"),
        Most::Incoming => Sentence::new("{who} carries {iz} A; it is the return of {circuits}, whose supply is protected at {amps} A"),
        Most::NotKnown => {
            Sentence::new("{who} carries {iz} A; it is the return of {circuits}, {amps} A together; what their supply can give is not known")
        }
    }
    .with("circuits", circuits)
}

/// That a conductor carries less than its share `amps` of `of`.
fn share_said(share: Share) -> Sentence {
    if share.taken_as_equal {
        Sentence::new("{who} carries {iz} A; its share of {of} is {amps} A, {n} in parallel taken as equal: a size or a length is not known")
    } else {
        Sentence::new("{who} carries {iz} A; its share of {of} is {amps} A, by the size and length of {n} in parallel")
    }
    .with("n", share.among)
}

/// That a conductor carries `iz` and is sized for more, `amps`: by `limit`, with `d` upstream.
fn under(d: &Device, limit: &Limit) -> Sentence {
    let whole = || fmt_amps(limit.whole, None);
    let breakers = |b: &Breakers| Fill::names(b.first.iter().map(|(c, _)| About::Device(*c)), b.words());
    let Some(share) = limit.share else {
        return match &limit.breakers {
            Some(b) => Sentence::new("{who} carries {iz} A; the breakers it feeds from {device} are {amps} A together: {breakers}")
                .with("breakers", breakers(b)),
            None if d.of.device().is_none() => Sentence::new("{who} carries {iz} A; {device} is protected at {amps} A"),
            None if !d.together.is_empty() => Sentence::new("{who} carries {iz} A; {device} feed it at once, {amps} A together"),
            None => Sentence::new("{who} carries {iz} A; {device} is {amps} A"),
        }
        .with("device", upstream_fill(d));
    };
    let of = match &limit.breakers {
        Some(b) => Sentence::new("the {whole} A of the breakers it feeds ({breakers})").with("breakers", breakers(b)),
        None if !d.together.is_empty() => Sentence::new("the {whole} A of {device} together").with("device", upstream_fill(d)),
        None => Sentence::new("{device}'s {whole} A").with("device", upstream_fill(d)),
    };
    share_said(share).with("of", of.with("whole", whole()))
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
                let (Some(iz), Some(limit)) = (r.iz, &r.limit) else { continue };
                let said = match (&limit.back, dev) {
                    (Some(back), _) => under_as_return(limit, back),
                    (None, Some(d)) => under(d, limit),
                    (None, None) => continue,
                };
                let fix = match (larger, s) {
                    (Some(sz), RatedSubject::Wire(c)) => Some(Fix::UseSize(c, *sz)),
                    (Some(sz), RatedSubject::Cable(k)) => sz.mm2().map(|mm2| Fix::PickCableType(k, mm2)),
                    _ => show,
                };
                row(
                    CheckKind::RatingUnder,
                    said.with("who", who.clone()).with("iz", fmt_amps(iz, Some(limit.amps))).with(
                        "amps",
                        // In is shown as typed, a share of it rounded.
                        limit.share.map_or_else(|| crate::devices::ratings::dataset::fmt_num(limit.amps), |_| fmt_amps(limit.amps, Some(iz))),
                    ),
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
                    match (l.whole, d.together.is_empty()) {
                        (true, true) => Sentence::new("{who}: current drawn {drawn} A, above {device}'s {amps} A"),
                        (true, false) => Sentence::new("{who}: current drawn {drawn} A, above the {amps} A of {device} together"),
                        (false, true) => {
                            Sentence::new("{who}: current drawn at least {drawn} A, by the loads whose current is known; above {device}'s {amps} A")
                        }
                        (false, false) => Sentence::new(
                            "{who}: current drawn at least {drawn} A, by the loads whose current is known; above the {amps} A of {device} together",
                        ),
                    }
                    .also(if l.whole { "" } else { KNOWN_LOADS_ONLY })
                    .with("who", who.clone())
                    .with("drawn", crate::devices::ratings::dataset::fmt_num(l.amps))
                    .with("device", upstream_fill(d))
                    .with("amps", crate::devices::ratings::dataset::fmt_num(a)),
                    show,
                );
            }
            Issue::VoltDropOver => {
                let Ok(v) = &r.voltdrop else { continue };
                use super::circuit::{Larger, RestsOn};
                // The device whose rating it rests on is the one that protects it.
                let protects = |tag: &String| dev.map_or_else(|| Fill::own(tag.clone()), upstream_fill);
                let said = match (&v.rests_on, v.larger) {
                    (RestsOn::KnownLoads, _) => Sentence::new(
                        "{who} drops at least {percent} % at {amps} A, the loads whose current is known; limit {limit} %",
                    ),
                    (RestsOn::Device(d), None) => {
                        Sentence::new("{who} would drop {percent} % at {amps} A, the rating of {device} (current drawn not known); limit {limit} %")
                            .with("device", protects(d))
                    }
                    (RestsOn::Device(d), Some(Larger::NotWorkedOut)) => Sentence::new(
                        "{who} would drop {percent} % at {amps} A, the rating of {device} (current drawn not known); limit {limit} % (no size up to 16 mm\u{b2} is within it; larger ones are not worked out)",
                    )
                    .with("device", protects(d)),
                    (RestsOn::Device(d), Some(Larger::Within { size: sz, percent: p })) => Sentence::new(
                        "{who} would drop {percent} % at {amps} A, the rating of {device} (current drawn not known); limit {limit} % ({size} mm\u{b2} would drop {then} %)",
                    )
                    .with("device", protects(d))
                    .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                    .with("then", fmt_percent(p)),
                    (RestsOn::Load(_), Some(Larger::NotWorkedOut)) if v.line.is_some() => Sentence::new(
                        "{who} drops {percent} % at {amps} A in {line}; limit {limit} % (no size up to 16 mm\u{b2} is within it; larger ones are not worked out)",
                    ),
                    (RestsOn::Load(_), Some(Larger::NotWorkedOut)) => Sentence::new(
                        "{who} drops {percent} % at {amps} A; limit {limit} % (no size up to 16 mm\u{b2} is within it; larger ones are not worked out)",
                    ),
                    (RestsOn::Load(_), Some(Larger::Within { size: sz, percent: p })) if v.line.is_some() => {
                        Sentence::new("{who} drops {percent} % at {amps} A in {line}; limit {limit} % ({size} mm\u{b2} would drop {then} %)")
                            .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                            .with("then", fmt_percent(p))
                    }
                    (RestsOn::Load(_), None) if v.line.is_some() => Sentence::new("{who} drops {percent} % at {amps} A in {line}; limit {limit} %"),
                    (RestsOn::Load(_), Some(Larger::Within { size: sz, percent: p })) => {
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
                let said = said.also(if v.rests_on == RestsOn::KnownLoads { KNOWN_LOADS_ONLY } else { "" });
                let said = match &v.line {
                    Some(l) => said.with("line", line_fill(doc, l)),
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
                .with("a", Fill::name(About::Device(a.0), a.1.clone()))
                .with("b", Fill::name(About::Device(b.0), b.1.clone()));
                row(CheckKind::RatingTwoDevices, said, None);
            }
            Issue::AtOnce => {
                let Some(d) = dev else { continue };
                let said = match d.amps {
                    Some(x) if d.together.iter().all(|p| p.amps.is_some()) => {
                        Sentence::new("{who} is fed by {devices} at once; sized for {amps} A, all of them together")
                            .with("amps", crate::devices::ratings::dataset::fmt_num(x))
                    }
                    Some(x) => Sentence::new("{who} is fed by {devices} at once; sized for {amps} A, the ratings that are known together")
                        .with("amps", crate::devices::ratings::dataset::fmt_num(x)),
                    None => Sentence::new("{who} is fed by {devices} at once"),
                };
                row(CheckKind::RatingTwoDevices, said.with("who", who.clone()).with("devices", upstream_fill(d)), None);
            }
            // The bound, said in words.
            Issue::NoDevice(true) => row(
                CheckKind::RatingNoDevice,
                Sentence::new("{who}: trace stopped after {nets} nets; set Protected by")
                    .with("who", who.clone())
                    .with("nets", trace::MAX_TRACE_NETS),
                show,
            ),
            Issue::NamedDevice(c, t) => row(
                CheckKind::RatingNamedDevice,
                Sentence::new("{who} is protected by {device} by hand; {device} is not a protective device")
                    .with("who", who.clone())
                    .with("device", Fill::name(About::Device(*c), t.clone())),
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
            Issue::VoltageLow { rated, over } => {
                let said = match over {
                    super::supply::Fed::SetHere(volts) => Sentence::new("{who} is rated {rated}, below its supply of {volts} V")
                        .with("volts", crate::devices::ratings::dataset::fmt_num(*volts)),
                    super::supply::Fed::Potentials(names, supply) => Sentence::new("{who} is rated {rated}, below the supply of {names} ({supply})")
                        .with("names", crate::checks::nets::potentials_fill(doc, names))
                        .with("supply", supply.to_string()),
                };
                row(CheckKind::RatingCableVoltage, said.with("who", who.clone()).with("rated", rated.to_string()), show);
            }
            Issue::SupplyMixed(what) => row(
                CheckKind::RatingSupplyMixed,
                Sentence::new("{who}'s cores carry {what}")
                    .with("who", who.clone())
                    .with(
                        "what",
                        crate::checks::nets::potentials_fill(doc, &what.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>())
                            .shown(super::supply::mixed_words(what)),
                    )
                    .also(what.iter().map(|(_, s)| s.to_string()).collect::<Vec<_>>().join(", ")),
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
                .with("names", crate::checks::nets::potentials_fill(doc, &names.split(", ").map(str::to_string).collect::<Vec<_>>())),
                Some(Fix::OpenPotentials),
            ),
            _ => {}
        }
    }
    out
}

/// Whether a subject's wire type or cable type has a rated current (the **Use Datasheet** fix).
pub(super) fn has_datasheet(doc: &Document, s: RatedSubject) -> bool {
    match s {
        RatedSubject::Wire(c) => Figures::of_draw(doc, &wire::wire_draw(doc, c)).continuous_amps().is_some(),
        RatedSubject::Cable(k) => super::circuit::cable_sheet(doc, cable::of(doc, k).as_ref()).rated.is_some(),
    }
}

/// What Checks says of the wires with no volt drop for want of `why`, and where to put it right; none when nothing
/// is missing.
fn no_drop_said(why: super::circuit::NoDrop) -> Option<(Sentence, Fix)> {
    use super::circuit::NoDrop;
    Some(match why {
        NoDrop::Length => (Sentence::new("Wires with no volt drop, no length: {n}"), Fix::ShowRatedWires),
        NoDrop::Current => (Sentence::new("Wires with no volt drop, current drawn not known: {n}"), Fix::ShowRatedWires),
        NoDrop::Size => (Sentence::new("Wires with no volt drop, no wire size: {n}"), Fix::ShowRatedWires),
        NoDrop::Resistance => (
            Sentence::new("Wires with no volt drop, their wire type gives no resistance for the size: {n}"),
            Fix::OpenStandards(ecad_model::StyleCatalogue::Wire),
        ),
        NoDrop::Temperature => (
            Sentence::new("Wires with no volt drop, their wire type does not say its highest conductor temperature: {n}"),
            Fix::OpenStandards(ecad_model::StyleCatalogue::Wire),
        ),
        NoDrop::Reactance => (Sentence::new("Wires with no volt drop, above 16 mm\u{b2}: {n}"), Fix::ShowRatedWires),
        NoDrop::Potential => (Sentence::new("Wires with no volt drop, no potential: {n}"), Fix::ShowRatedWires),
        NoDrop::Supply => (Sentence::new("Wires with no volt drop, no supply typed for the potential: {n}"), Fix::OpenPotentials),
        NoDrop::NeutralVoltage => (Sentence::new("Wires with no volt drop, no line-to-neutral voltage typed: {n}"), Fix::OpenPotentials),
        NoDrop::LineVoltage => (Sentence::new("Wires with no volt drop, no voltage between two lines typed: {n}"), Fix::OpenPotentials),
        NoDrop::Phases => (Sentence::new("Wires with no volt drop, single- or three-phase not known: {n}"), Fix::ShowRatedWires),
        // Of cables only.
        NoDrop::Table | NoDrop::Voltage | NoDrop::Mixed | NoDrop::Return | NoDrop::Earth => return None,
    })
}

/// [`no_drop_said`] of the cables; what a cable has a row of its own for is not counted here.
fn cables_no_drop_said(why: super::circuit::NoDrop) -> Option<(Sentence, Fix)> {
    use super::circuit::NoDrop;
    Some(match why {
        NoDrop::Length => (Sentence::new("Cables with no volt drop, no length: {n}"), Fix::ShowCables),
        NoDrop::Current => (Sentence::new("Cables with no volt drop, current drawn not known: {n}"), Fix::ShowCables),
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
        NoDrop::Temperature | NoDrop::Mixed | NoDrop::Return | NoDrop::Earth => return None,
    })
}

/// The project-wide rows: the count kinds, each unread device once, and the
/// rating table's own rows. Built from [`Kept`]'s tallies; nothing is rescanned.
pub(crate) fn summary_rows(doc: &Document, k: &Kept) -> Vec<Check> {
    let t = k.tally_now();
    let mut out = Vec::new();
    let mut row = |kind: CheckKind, said: Sentence, fix: Option<Fix>| out.push(Check { kind, page: None, at: None, object: Object::None, said, fix });
    if t.bundling_unset.len() > 0 {
        let said = if t.bundling_unset.len() == 1 {
            Sentence::new("1 panel wire has no bundling factor (\u{d7} 1.00 used)")
        } else {
            Sentence::new("{n} panel wires have no bundling factor (\u{d7} 1.00 used)").with("n", t.bundling_unset.len())
        };
        row(CheckKind::RatingBundlingUnset, said.counting(t.bundling_unset.clone()), Some(Fix::ChooseRatingTable));
    }
    if t.no_device.len() > 0 {
        let said = if t.no_device.len() == 1 {
            Sentence::new("1 rated wire or cable has no protective device upstream")
        } else {
            Sentence::new("{n} rated wires and cables have no protective device upstream").with("n", t.no_device.len())
        };
        row(CheckKind::RatingNoDevice, said.counting(t.no_device.clone()), Some(Fix::ShowRatedWires));
    }
    let no_data = t.no_data.len();
    if no_data > 0 {
        let said = if no_data == 1 {
            Sentence::new("1 wire or cable has no rating data")
        } else {
            Sentence::new("{n} wires and cables have no rating data").with("n", no_data)
        };
        row(CheckKind::RatingNoData, said.counting(t.no_data.clone()), Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Wire)));
    }
    for ((what, id, size), of) in t.unsaid.iter().filter(|(_, of)| of.len() > 0) {
        use super::circuit::Unsaid;
        let said = match what {
            Unsaid::Amps => Sentence::new("{type} gives no amps for {size}: wires with no rated current {n}"),
            Unsaid::Continuous => Sentence::new("{type} gives peak amps for {size}, no continuous amps: wires with no rated current {n}"),
            Unsaid::AmpsAre => Sentence::new("{type} does not say whether its amps are continuous: wires of {size} with no rated current {n}"),
            Unsaid::RatedAt => Sentence::new("{type} does not say the temperature its amps are for: wires of {size} with no rated current {n}"),
            Unsaid::MaxTemperature => {
                Sentence::new("{type} does not say its highest conductor temperature: wires of {size} with no rated current {n}")
            }
        };
        let shown = ecad_model::objects::wire::WireSize::parse(size).map_or_else(|| size.clone(), |s| s.shown());
        let name = ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, id);
        let said = said.with("type", Fill::own(name)).with("size", shown).with("n", of.len()).also(id.text()).counting(of.clone());
        row(CheckKind::RatingNoData, said, Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Wire)));
    }
    if t.assumed.len() > 0 {
        let said = if t.assumed.len() == 1 {
            Sentence::new("1 cable has no cable type; Cu, 70 \u{b0}C, class 5 assumed")
        } else {
            Sentence::new("{n} cables have no cable type; Cu, 70 \u{b0}C, class 5 assumed").with("n", t.assumed.len())
        };
        row(CheckKind::RatingAssumed, said.counting(t.assumed.clone()), Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Cable)));
    }
    if t.no_current.len() > 0 {
        let said = if t.no_current.len() == 1 {
            Sentence::new("1 cable has no known current and no device; no volt drop")
        } else {
            Sentence::new("{n} cables have no known current and no device; no volt drop").with("n", t.no_current.len())
        };
        row(CheckKind::RatingNoCurrent, said.counting(t.no_current.clone()), None);
    }
    // Each reason is a row of its own, told apart by its word.
    let wires = t.no_drop.iter().map(|(why, n)| (no_drop_said(*why).map(|(s, f)| (s.also("wires").also(why.word()), f)), n));
    let cables = t.cables_no_drop.iter().map(|(why, n)| (cables_no_drop_said(*why).map(|(s, f)| (s.also("cables").also(why.word()), f)), n));
    for (said, of) in wires.chain(cables).filter(|(_, of)| of.len() > 0) {
        if let Some((said, fix)) = said {
            row(CheckKind::VoltdropMissing, said.with("n", of.len()).counting(of.clone()), Some(fix));
        }
    }
    // Never silent: a wire sized for less than what is upstream of it can give.
    for (c, together, output) in k.sized_for_breakers() {
        let (page, at) =
            ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Device(c)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        let said = Sentence::new(
            "Wires from {device} are sized for the breakers they feed, {together} A together, not for its {output} A output; keep them short.",
        )
        .with("device", Fill::own(crate::devices::tags::tag_words(doc, c)))
        .with("together", fmt_amps(together, None))
        .with("output", fmt_amps(output, None));
        out.push(Check { kind: CheckKind::RatingFedBreakers, page, at, object: Object::Device(c), said, fix: Some(Fix::ShowRatedWires) });
    }
    for (c, tag, n) in k.load_unchecked(doc) {
        let (page, at) =
            ecad_model::naming::numbering::rep_anchor(doc, ecad_model::Subject::Device(c)).map_or((None, None), |(p, a)| (Some(p), Some(a)));
        let said = if n == 1 {
            Sentence::new("{device}: the current drawn through 1 wire or cable is not checked against its rating, as not all of it is known")
        } else {
            Sentence::new("{device}: the current drawn through {n} wires and cables is not checked against its rating, as not all of it is known")
                .with("n", n)
        };
        // One fuse or output is told from another of the same device by its name.
        let part = tag.strip_prefix(super::trace::device_words(doc, c, None).as_str()).unwrap_or_default().to_string();
        let said = said.with("device", Fill::own(tag.to_string())).also(part);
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
            said: if super::trace::is_power_supply(doc, c) {
                Sentence::new("{tag} has no output current")
            } else if matches!(Upstream::of(doc, c), Upstream::Transformer(_)) {
                Sentence::new("{tag}'s secondary current is not known: type its power, secondary voltage and phases, or its output current")
            } else if text.is_empty() {
                Sentence::new("{tag} has no rated current")
            } else {
                Sentence::new("{tag}'s rating '{text}' has no rated current").with("text", text)
            }
            .with("tag", Fill::own(tag)),
            fix: None,
        });
    }
    for (c, loc, v) in k.bad_boxes() {
        // The box stores an entry key; the row names the entry's tag.
        let loc = if loc.is_empty() { String::new() } else { location_tag(doc, loc) };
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
                Sentence::new("{box} has panel temperature '{value}', which ECAD does not read (\u{2212}40 to 90 \u{b0}C)")
                    .with("box", Fill::own(loc))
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
