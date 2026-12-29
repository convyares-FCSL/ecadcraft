//! The wiring checks: nets, routes, conductors, pages, connection points and aids (boxes).

use crate::circuits::paths::Paths;
use ecad_model::naming::id::PotentialId;

use super::*;
use super::{grid::*, joined::*, places::*};

/// The net checks of net `id`, and the other nets read to tell.
pub(crate) fn net_checks(doc: &Document, id: NetKey, net: &NetData) -> (Vec<Check>, BTreeSet<NetKey>) {
    use ecad_model::connectivity::wiring::PotentialKind as P;
    let mut out = Vec::new();
    let first = net.first_conductor();
    let (page, at) = first.map_or((None, None), |c| conductor_place(doc, c, None));
    let object = first.map_or(Object::None, Object::Wire);
    // Joined on a terminal strip: the row is at the bar, the bridge or the terminal.
    let mut strips = if net.potentials.len() + net.names.len() > 1 { joined_on_strips(doc, id, net) } else { Joined::default() };
    // The net's own row is then only for wires that name two potentials without the strip.
    let told = !strips.rows.is_empty() || strips.said || strips.bonds;
    let w = &doc.settings().wiring;
    let mut joined = if told { Vec::new() } else { wiring::joined_potentials(doc, net) };
    // A potential left out of the checks is read as not named.
    joined.retain(|n| w.potential(n).is_none_or(|p| p.checked));
    joined.sort_by(|a, b| crate::locations::natural_cmp(a, b));
    if joined.len() < 2 {
        joined.clear();
    }
    // Returns and earths joined are often meant (two supplies' 0V, an earthed 0V): a note.
    let returns = !joined.is_empty()
        && joined.iter().all(|n| doc.settings().wiring.potential(n).and_then(|p| p.kind).is_some_and(|k| k.goes_back() || k == P::Earth));
    // Neutral on earth, by an arrow's name or by wires alone.
    let bonds = Bonds::of(doc);
    let bonded = |on: &BTreeSet<PotentialId>| !shorts(doc, on) && neutral_and_earth(on.iter().filter_map(|p| w.by_id(*p)));
    // Two lines an arrow's name joins are what they are at a jumper bar or a wire.
    let ids: BTreeSet<PotentialId> = joined.iter().filter_map(|n| w.potential(n)).map(|p| p.id).collect();
    let verdict = if ids.len() > 1 { lines_off_strips(doc, id, net, &ids, &mut strips.nets) } else { None };
    // Across a pole of a device: that device's row says it.
    let by_arrow = bonded(&ids);
    if by_arrow {
        out.extend(neutral_on_earth(doc, net, &ids, &bonds, true));
    } else if !joined.is_empty() && verdict != Some(Verdict::Said) {
        // Point at a continuation in it, when it has one.
        let cont = net.connection_points.iter().find(|t| doc.connection_points().get(t).is_some_and(|x| x.owner.aid().is_some()));
        let (page, at, object) = match cont {
            Some(t) => {
                let (p, a) = connection_point_place(doc, *t);
                (p, a, Object::ConnectionPoint(*t))
            }
            None => (page, at, object),
        };
        let names = potentials_fill(doc, &joined);
        let (kind, said) = match verdict {
            _ if returns => (Kind::MixedPotentials, Sentence::subject(names)),
            Some(Verdict::ToCheck) => {
                (Kind::PotentialsToCheck, Sentence::new("{potentials} are joined by an arrow: check that it is meant").with("potentials", names))
            }
            Some(Verdict::Short) => {
                (Kind::JoinsPotentials, Sentence::new("{potentials} are joined by an arrow: a short circuit").with("potentials", names))
            }
            // Neutral on earth is said above.
            Some(Verdict::Fine | Verdict::Said | Verdict::Bond) | None => (Kind::JoinsPotentials, Sentence::subject(names)),
        };
        out.push(Check { kind, page, at, object, said, fix: None });
    }
    out.extend(strips.rows);
    out.extend(super::cable_lines::rows(doc, net));
    if net.fixed.len() > 1 {
        out.push(Check {
            kind: Kind::TwoFixed,
            page,
            at,
            object,
            said: Sentence::subject(net.fixed.keys().cloned().collect::<Vec<_>>().join(", ")),
            fix: None,
        });
    }
    if let Some(number) = wiring::net_number(doc, net)
        && wiring::sharing(doc, &number).contains(&id)
    {
        out.push(Check { kind: Kind::SharedNumber, page, at, object, said: Sentence::subject(number), fix: None });
    }
    // A net with conductors, one connection point and no continuation.
    if !net.wires.is_empty() && net.connection_points.len() == 1 && net.names.is_empty() {
        let t = net.connection_points.first().copied();
        let on_aid = t.and_then(|t| doc.connection_points().get(&t)).is_some_and(|x| x.owner.aid().is_some());
        if !on_aid && let Some(t) = t {
            let (p, a) = connection_point_place(doc, t);
            out.push(Check {
                kind: Kind::SinglePoint,
                page: p,
                at: a,
                object: Object::ConnectionPoint(t),
                said: Sentence::subject(Fill::own(wires::words::point_words(doc, t))),
                fix: None,
            });
        }
    }
    let mixed = if told {
        std::mem::take(&mut strips.apart)
    } else {
        vec![net.potentials.keys().copied().filter(|p| w.by_id(*p).is_none_or(|p| p.checked)).collect()]
    };
    for potentials in mixed.into_iter().filter(|p| p.len() > 1 && !returns && !by_arrow) {
        if bonded(&potentials) {
            // On a net whose strips have the marked bond, the wires join them at another place.
            let here = if strips.at_bond { Bonds::of(doc).elsewhere() } else { Bonds::of(doc) };
            out.extend(neutral_on_earth(doc, net, &potentials, &here, false));
            continue;
        }
        // A line joined to a return or an earth, by the kinds given in the table, is a short; two lines are what they are at a
        // jumper bar; any other mix is a note.
        let short = shorts(doc, &potentials);
        let lines = if short { None } else { lines_off_strips(doc, id, net, &potentials, &mut strips.nets) };
        let (kind, sentence) = match lines {
            // Across a pole of a device: that device's row says it.
            Some(Verdict::Said) => continue,
            Some(Verdict::Short) => (Kind::JoinsPotentials, Some(Sentence::new("{potentials} are joined by a wire: a short circuit"))),
            Some(Verdict::ToCheck) => (Kind::PotentialsToCheck, Some(Sentence::new("{potentials} are joined by a wire: check that it is meant"))),
            Some(Verdict::Fine | Verdict::Bond) | None if short => (Kind::JoinsPotentials, None),
            Some(Verdict::Fine | Verdict::Bond) | None => (Kind::MixedPotentials, None),
        };
        let main = wiring::net_potential(doc, net).name;
        let odd = net
            .wires
            .iter()
            .find(|c| doc.wires().get(c).and_then(|x| x.potential).is_some_and(|p| potentials.contains(&p) && Some(w.potential_name(p)) != main));
        let (p, a) = odd.map_or((page, at), |c| conductor_place(doc, *c, None));
        let names = Fill::names(potentials.iter().map(|p| About::Potential(*p)), names_in_order(doc, &potentials).join(", "));
        // An arrow's name may have said it already.
        if !matches!(kind, Kind::JoinsPotentials | Kind::PotentialsToCheck) || joined.is_empty() {
            out.push(Check {
                kind,
                page: p,
                at: a,
                object: odd.map_or(object, |c| Object::Wire(*c)),
                said: match sentence {
                    Some(s) => s.with("potentials", names),
                    None => Sentence::subject(names),
                },
                fix: None,
            });
        }
    }
    // A continuation name that is neither in the potentials table nor the net's own number (a
    // pair placed by Merge the nets): a warning, never a refusal. Only names
    // in the table give a net its potential.
    for key in &net.names {
        let numbered = net.numbers.keys().any(|n| name_key(n) == *key);
        if doc.settings().wiring.potential(key).is_some() || numbered {
            continue;
        }
        let cont = net.connection_points.iter().find_map(|t| {
            let a = doc.connection_points().get(t)?.owner.aid()?;
            (crate::continuations::name_of(doc, a).as_ref() == Some(key)).then_some((*t, a))
        });
        let (p, a, o, which) = match cont {
            Some((t, c)) => {
                let (p, a) = connection_point_place(doc, t);
                (p, a, Object::ConnectionPoint(t), crate::continuations::display_name(doc, c))
            }
            None => (page, at, object, key.clone()),
        };
        out.push(Check { kind: Kind::UnknownName, page: p, at: a, object: o, said: Sentence::subject(which), fix: None });
    }
    let (small, passed) = under_minimum(doc, id, net);
    out.extend(small);
    strips.nets.extend(passed);
    (out, strips.nets)
}

/// The panel wires of `net` typed smaller than the minimum size of the potential that feeds it, and the nets read to
/// find that.
fn under_minimum(doc: &Document, id: NetKey, net: &NetData) -> (Vec<Check>, BTreeSet<NetKey>) {
    use crate::wires::minimum;
    let typed = |w: &WireId| Some((*w, minimum::typed(doc, *w)?.mm2()?));
    let typed: Vec<(WireId, f64)> = net.wires.iter().filter_map(typed).filter(|(w, _)| minimum::applies(doc, *w)).collect();
    if typed.is_empty() {
        return Default::default();
    }
    let minimums = minimum::Minimums::new(doc);
    if !minimums.any() {
        return Default::default();
    }
    let (potentials, passed) = crate::circuits::supply::feeding(&Paths::new(doc), id);
    let Some(least) = minimums.largest(potentials) else { return (Vec::new(), passed) };
    let row = |(w, size): (WireId, f64)| {
        let (page, at) = conductor_place(doc, w, None);
        let potential = Fill::names([About::Potential(least.potential)], doc.settings().wiring.potential_name(least.potential));
        Check {
            kind: Kind::WireUnderMinimum,
            page,
            at,
            object: Object::Wire(w),
            said: Sentence::new("{who} is {size} mm\u{b2}; {potential} takes {least} mm\u{b2} or more")
                .with("who", crate::circuits::RatedSubject::Wire(w).fill(doc))
                .with("size", size.to_string())
                .with("potential", potential)
                .with("least", least.size.0.to_string()),
            fix: Some(Fix::UseSize(w, least.size.0)),
        }
    };
    (typed.into_iter().filter(|(_, size)| *size < least.size.0).map(row).collect(), passed)
}

/// The names of `potentials` in the order a person reads them: `L1, L3`, `24V-2, 24V-10`.
pub(super) fn names_in_order(doc: &Document, potentials: &BTreeSet<PotentialId>) -> Vec<String> {
    let mut names: Vec<String> = potentials.iter().map(|p| doc.settings().wiring.potential_name(*p)).collect();
    names.sort_by(|a, b| crate::locations::natural_cmp(a, b));
    names.dedup();
    names
}

/// Potential `names` as one value: the potentials of the table by id, any other name as it is written.
pub(crate) fn potentials_fill(doc: &Document, names: &[String]) -> Fill {
    let ids: Vec<_> = names.iter().filter_map(|n| doc.settings().wiring.potential(n)).map(|p| About::Potential(p.id)).collect();
    let text = names.join(", ");
    if ids.len() == names.len() { Fill::names(ids, text) } else { Fill::Text(text) }
}

/// Whether `potentials` have one that feeds and a return or an earth.
fn shorts(doc: &Document, potentials: &BTreeSet<PotentialId>) -> bool {
    use ecad_model::connectivity::wiring::PotentialKind as P;
    let w = &doc.settings().wiring;
    let kinds: BTreeSet<P> = potentials.iter().filter_map(|p| w.potential(&w.potential_name(*p))?.kind).collect();
    kinds.iter().any(|k| k.feeds()) && kinds.iter().any(|k| k.goes_back() || *k == P::Earth)
}

/// The row of net `net`, whose wires or arrows (`by_arrow`) put neutral and earth on one conductor among `potentials`, at the
/// point where they meet; none when the project's bond is on it.
fn neutral_on_earth(doc: &Document, net: &NetData, potentials: &BTreeSet<PotentialId>, bonds: &Bonds<'_>, by_arrow: bool) -> Option<Check> {
    let points: Vec<ConnectionPointId> = net.connection_points.iter().copied().collect();
    if bonds.at(&points) {
        return None;
    }
    let w = &doc.settings().wiring;
    let arrow = |t: &ConnectionPointId| doc.connection_points().get(t).is_some_and(|x| x.owner.aid().is_some());
    let on = |t: &ConnectionPointId| one_point(doc, *t).into_iter().flat_map(|t| doc.ends_at(t)).map(|(c, _)| c).collect::<Vec<_>>();
    let meets = |t: &ConnectionPointId| neutral_and_earth(on(t).iter().filter_map(|c| doc.wires().get(c)?.potential).filter_map(|p| w.by_id(p)));
    let place = points.iter().find(|t| if by_arrow { arrow(t) } else { meets(t) }).or(points.first()).copied()?;
    let names = Fill::names(potentials.iter().map(|p| About::Potential(*p)), names_in_order(doc, potentials).join(", "));
    let said = if by_arrow {
        bonds.said(
            Sentence::new("{potentials} are joined by an arrow: neutral joined to earth"),
            Sentence::new("{potentials} are joined by an arrow: neutral joined to earth, a second time (the bond is at {bond})"),
        )
    } else {
        bonds.said(
            Sentence::new("{potentials} are joined by a wire: neutral joined to earth"),
            Sentence::new("{potentials} are joined by a wire: neutral joined to earth, a second time (the bond is at {bond})"),
        )
    };
    let (page, at) = connection_point_place(doc, place);
    let fix = Some(Fix::MarkBond(place));
    Some(Check { kind: Kind::NeutralEarth, page, at, object: Object::ConnectionPoint(place), said: said.with("potentials", names), fix })
}

// Looks connected: free route ends that meet are joined (`joinwires`): merged, or landed on the route (a T).
pub(super) fn looks_connected_fix(at: Pt) -> Fix {
    Fix::Join(at)
}

/// Whether a wire on connection point `t` carries a potential: a line that runs on from there with a free end is a
/// supply's feed, not an open end.
pub(crate) fn feeds(doc: &Document, t: ConnectionPointId) -> bool {
    doc.ends_at(t).iter().any(|(w, _)| doc.wires().get(w).is_some_and(|x| x.potential.is_some()))
}

/// Which end of a line a row is about.
fn end_word(end: End) -> Fill {
    Fill::Word(if end == End::A { "start" } else { "end" })
}

/// The ends of `route` that are on nothing.
pub(super) fn loose_ends(route: &ecad_model::Route) -> Vec<End> {
    End::BOTH.into_iter().zip(route.ends).filter(|(_, e)| *e == RouteEnd::Free).map(|(end, _)| end).collect()
}

/// Whether `route`, whose ends `loose` are on nothing, is a supply's feed: one end free, the other on a connection point
/// whose wires carry a potential (a terminal's sides are one point: a wire on any side counts). Its open end is where the
/// supply goes on, not a mistake.
pub(super) fn is_feed(doc: &Document, route: &ecad_model::Route, loose: &[End]) -> bool {
    loose.len() == 1 && route.ends.iter().filter_map(|e| e.point()).flat_map(|t| one_point(doc, t)).any(|t| feeds(doc, t))
}

/// Whether route `r`, whose ends `loose` are on nothing, is a line others hang from: both its ends free and two lines or more
/// ending on it, so it joins them. It stops where it was drawn to, not by mistake.
pub(super) fn is_rail(doc: &Document, r: RouteId, loose: &[End]) -> bool {
    loose.len() == 2 && doc.tees_of(r).nth(1).is_some()
}

/// The checks of route `r`: an open end (one free end), a loose route (no end
/// on a connection point or another route), a free end
/// that looks connected, an end drawn away from its connection point. A supply's feed (one free end, the other on a
/// connection point whose wires carry a potential) has no open end.
pub(crate) fn route_checks(doc: &Document, names: &NetNames, r: RouteId, grid: &Grid, tol: f64) -> Vec<Check> {
    let mut out = Vec::new();
    let Some(route) = doc.routes().get(&r) else { return out };
    let which = route_sentence(doc, names, r);
    let page = route.page;
    let v = &route.points;
    let loose = loose_ends(route);
    let feed = is_feed(doc, route, &loose) || is_rail(doc, r, &loose);
    match loose.len() {
        2 if feed => {}
        2 => {
            let (page, at) = route_place(doc, r, None);
            out.push(Check { kind: Kind::LooseWire, page, at, object: Object::Route(r), said: which.clone(), fix: None });
        }
        1 if feed => {}
        1 => {
            let (page, at) = route_place(doc, r, loose.first().copied());
            out.push(Check { kind: Kind::OpenEnd, page, at, object: Object::Route(r), said: which.clone(), fix: None });
        }
        _ => {}
    }
    // Looks connected: a free end on another route's interior, or on another free end (reported
    // by the lower route ID only, so the pair is one row).
    for end in &loose {
        let at = if *end == End::A { v.first() } else { v.last() };
        let Some(at) = at.copied() else { continue };
        if let Some((other, is_end)) = grid.under(page, at, r) {
            if is_end && other < r {
                continue;
            }
            out.push(Check {
                kind: Kind::LooksConnected,
                page: Some(page),
                at: Some(at),
                object: Object::Route(r),
                said: which.clone().also(end_word(*end)),
                fix: Some(looks_connected_fix(at)),
            });
        }
    }
    // Drawn away: an end on a connection point that is not where the point is on this page.
    for ((at, e), end) in [v.first(), v.last()].into_iter().zip(route.ends).zip(End::BOTH) {
        let (Some(t), Some(at)) = (e.point(), at) else { continue };
        if let Some(tp) = ecad_model::connectivity::derive::connection_point_position(doc, page, t)
            && !tp.near(*at, tol.max(1e-6))
        {
            out.push(Check {
                kind: Kind::DrawnAway,
                page: Some(page),
                at: Some(*at),
                object: Object::Route(r),
                said: which.clone().also(end_word(end)),
                fix: None,
            });
        }
    }
    out
}

/// The checks of conductor `c`: a colour of more than two colours, which no line is drawn in. `draws`: the project's wire
/// wire types, read once by the caller's loop over conductors.
pub(crate) fn conductor_checks(
    doc: &Document, draws: &crate::styles::wire::WireDraws, enclosures: &super::between_enclosures::Enclosures, names: &NetNames, c: WireId,
) -> Vec<Check> {
    let mut out = Vec::new();
    if !doc.wires().contains_key(&c) {
        return out;
    }
    // Such a line is drawn in ink and listed as information.
    if let Some(code) = crate::cables::words::conductor_colour_in(doc, draws, c).filter(|code| code.list().len() > 2) {
        let (page, at) = conductor_place(doc, c, None);
        out.push(Check {
            kind: Kind::UnknownColour,
            page,
            at,
            object: Object::Wire(c),
            said: Sentence::new("{which} {code}").with("which", conductor_sentence(doc, names, c)).with("code", code.to_string()),
            fix: None,
        });
    }
    out.extend(super::between_enclosures::wire_check(doc, enclosures, names, c));
    out
}

/// The checks of `page` as a whole: the dash budget ([`crate::cables::words::dash_budget`]), and the wires on a PLC slot
/// whose number has no room in the slot's row.
pub fn page_checks(doc: &Document, page: PageId, m: &dyn ecad_model::look::Look) -> Vec<Check> {
    let draws = crate::styles::wire::WireDraws::new(doc);
    let names = NetNames::default();
    let mut out = Vec::new();
    let left = crate::cables::words::dash_budget(doc, &crate::wires::routes::LineWires::new(doc), page, &draws).left_out;
    if !left.is_empty() {
        let n = left.len();
        let said = if n == 1 { Sentence::new("1 wire") } else { Sentence::new("{n} wires").with("n", n) };
        out.push(Check { kind: Kind::DashesLeftOut, page: Some(page), at: None, object: Object::None, said, fix: None });
    }
    out.extend(crate::wires::labels::no_room_in_row(doc, page, m, &draws).into_iter().map(|(w, at)| Check {
        kind: Kind::NoLabelRoom,
        page: Some(page),
        at: Some(at),
        object: Object::Wire(w),
        said: conductor_sentence(doc, &names, w),
        fix: None,
    }));
    out.extend(super::passes_point::on_page(doc, page));
    out
}

/// Whether connection point `t` is one its symbol marks quiet: a
/// spare connector pin, fuse output or slot supply point may stay unwired without an
/// `Unconnected` check. Every other check on it still runs.
pub(super) fn is_quiet_point(doc: &Document, t: ConnectionPointId) -> bool {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return false };
    doc.representations_of(Subject::Device(c)).any(|(_, r)| {
        let Some(s) = crate::devices::tags::rep_starter(doc, r) else { return false };
        let Some((def, _)) = crate::devices::tags::rep_definition(doc, r) else { return false };
        crate::devices::merge::shown_connection_points(doc, c, r)
            .iter()
            .filter(|(x, _)| *x == t)
            .filter_map(|(_, at)| def.connection_points.iter().find(|td| td.at.near(*at, 1e-9)))
            .any(|td| crate::symbols::rules::is_quiet(s, &td.key.to_string()))
    })
}

/// Whether nothing is on device point `t` and something should be: not one bridged inside its device to a wired point, one
/// its symbol leaves quiet, or one marked not used. A terminal's point is open once, at the side that stands for it.
pub(super) fn point_is_open(doc: &Document, t: ConnectionPointId) -> bool {
    let Some(term) = doc.connection_points().get(&t) else { return false };
    if term.owner.aid().is_some() || term.not_used || doc.has_ends(t) || doc.routes_at(t).next().is_some() {
        return false;
    }
    let conn = doc.connectivity();
    let bridged = conn.net_of_connection_point(t).and_then(|id| conn.net(id)).is_some_and(|n| !n.wires.is_empty());
    !bridged && !is_quiet_point(doc, t) && crate::devices::commands::point_not_used::stands_open(doc, t)
}

/// The checks of connection point `t`: more wires than it accepts (`-X1:3 takes
/// 2 conductors; 3 are connected: 24V → -K1:A1, …`); a device point with nothing attached.
pub fn connection_point_checks(doc: &Document, t: ConnectionPointId) -> Vec<Check> {
    let mut out = Vec::new();
    let (wired, takes) = (doc.ends_at(t).len(), ecad_model::connectivity::wire_order::accepts(doc, t));
    if wired > takes {
        let (page, at) = connection_point_place(doc, t);
        let said = Sentence::new("{point} takes {takes} conductors; {wired} are connected: {wires}")
            .with("point", Fill::own(wires::words::point_words(doc, t)))
            .with("takes", takes)
            .with("wired", wired)
            .with("wires", Fill::own(wires::words::wires_at(doc, t)));
        out.push(Check { kind: Kind::OverCount, page, at, object: Object::ConnectionPoint(t), said, fix: None });
    }
    if !point_is_open(doc, t) {
        return out;
    }
    let (page, at) = connection_point_place(doc, t);
    if let Some(other) = super::miswired::coil_wired_at(doc, t) {
        let said = Sentence::new("{point} has no wire and the other side of the coil, {other}, has: it can never pull in")
            .with("point", Fill::own(wires::words::point_words(doc, t)))
            .with("other", Fill::name(About::ConnectionPoint(other), crate::devices::merge::label_of(doc, other)));
        out.push(Check { kind: Kind::CoilOpen, page, at, object: Object::ConnectionPoint(t), said, fix: None });
        return out;
    }
    out.push(Check {
        kind: Kind::Unconnected,
        page,
        at,
        object: Object::ConnectionPoint(t),
        said: Sentence::subject(Fill::own(wires::words::point_words(doc, t))),
        fix: None,
    });
    out
}

/// The checks of drawing aid `a`: a continuation with no partner (the row
/// points at its connection point); a location box whose function or location is no longer in
/// the list.
pub(crate) fn aid_checks(doc: &Document, a: ecad_model::AidId) -> Vec<Check> {
    if let Some(b) = crate::locations::box_values(doc, a) {
        return box_checks(doc, a, b);
    }
    if let Some(o) = crate::locations::outlines::outline_values(doc, a) {
        return outline_checks(doc, a, o);
    }
    let Some(_) = crate::continuations::continuation(doc, a) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(t) = doc
        .connection_points_of(a)
        .map(|(t, _)| t)
        .find(|t| doc.routes_at(*t).next().is_some() && crate::continuations::other_place_wired(doc, *t).is_some())
    {
        let (page, at) = connection_point_place(doc, t);
        let said = Sentence::new("{arrow} has a wire on its tail and another on its tip")
            .with("arrow", Fill::own(crate::continuations::display_name(doc, a)));
        out.push(Check { kind: Kind::ArrowLandedTwice, page, at, object: Object::ConnectionPoint(t), said, fix: None });
    }
    let partners = crate::continuations::name_of(doc, a).map_or(0, |k| doc.continuations_named(&k).len());
    if partners >= 2 {
        return out;
    }
    let t = doc.connection_points_of(a).next().map(|(t, _)| t);
    let (page, at) = t.map_or((None, None), |t| connection_point_place(doc, t));
    let object = t.map_or(Object::None, Object::ConnectionPoint);
    out.push(Check {
        kind: Kind::LonelyContinuation,
        page,
        at,
        object,
        said: Sentence::subject(Fill::own(crate::continuations::display_name(doc, a))),
        fix: None,
    });
    out
}

/// Box `a`'s rows: a stored function or location naming no entry. The row points at its outline.
pub(super) fn box_checks(doc: &Document, a: ecad_model::AidId, b: &ecad_model::LocationBox) -> Vec<Check> {
    use crate::locations::designations::{self as d, Aspect};
    let (page, at) = doc.representations_of(Subject::Aid(a)).next().map_or((None, None), |(_, r)| (Some(r.page), crate::locations::anchor(doc, r)));
    Aspect::ALL
        .into_iter()
        .filter(|x| d::box_key(b, *x).is_some_and(|k| d::designation_of(doc, *x, &k).is_none()))
        .map(|x| Check {
            kind: Kind::DesignationMissing,
            page,
            at,
            object: Object::Aid(a),
            said: Sentence::new("A box's {aspect} is no longer in the list").with("aspect", Fill::Word(x.word())),
            fix: Some(Fix::ShowDesignations),
        })
        .collect()
}

/// Outline `a`'s row: the device it goes round is gone. The row points at its frame.
fn outline_checks(doc: &Document, a: ecad_model::AidId, o: &ecad_model::objects::aid::DeviceOutline) -> Vec<Check> {
    if doc.devices().contains_key(&o.device) {
        return Vec::new();
    }
    let (page, at) = doc.representations_of(Subject::Aid(a)).next().map_or((None, None), |(_, r)| (Some(r.page), crate::locations::anchor(doc, r)));
    vec![Check { kind: Kind::OutlineAlone, page, at, object: Object::Aid(a), said: Sentence::none(), fix: None }]
}

/// Connection point `t` and, for a terminal's side, its other sides: one point electrically.
pub(crate) fn one_point(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(term) = doc.connection_points().get(&t) else { return vec![t] };
    if !term.key.as_ref().is_some_and(|k| k.edge().is_some()) {
        return vec![t];
    }
    let mut out = vec![t];
    out.extend(
        doc.connection_points_of(term.owner)
            .filter(|(id, x)| *id != t && x.label == term.label && x.key.as_ref().is_some_and(|k| k.edge().is_some()))
            .map(|(id, _)| id),
    );
    out
}
