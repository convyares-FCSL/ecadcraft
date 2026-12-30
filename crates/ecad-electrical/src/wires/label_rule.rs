//! The label rule.

use super::*;

/// Which routes on a page get a label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LabelRule {
    /// One label per net (and label text) per page.
    Net,
    /// Every wire whose longest segment is at least this long, millimetres.
    Each(f64),
}

/// Where a line is on its page: its end further left (the higher of two as far left), then its other one.
pub(crate) type Place = (Pt, Pt);

/// The place of the line through `points`.
pub(crate) fn place_of(points: &[Pt]) -> Place {
    let origin = Pt::new(0.0, 0.0);
    let (a, b) = (points.first().copied().unwrap_or(origin), points.last().copied().unwrap_or(origin));
    if left_then_up(a, b).is_le() { (a, b) } else { (b, a) }
}

/// Which of two points comes first on a page, read from its left and then from its top.
pub(crate) fn left_then_up(a: Pt, b: Pt) -> std::cmp::Ordering {
    a.x.total_cmp(&b.x).then(b.y.total_cmp(&a.y))
}

/// Which of two lines comes first on a page. What stands on it is worked out in this order, so that the same drawing gives the
/// same places whatever ids its lines have.
pub(crate) fn first_on_page(a: Place, b: Place) -> std::cmp::Ordering {
    left_then_up(a.0, b.0).then(left_then_up(a.1, b.1))
}

/// One route as the label rule sees it.
#[derive(Debug, Clone)]
pub(crate) struct LabelCandidate {
    pub rep: RepresentationId,
    pub conductor: WireId,
    /// The route's net, if it has one.
    pub net: Option<ecad_model::NetKey>,
    pub text: String,
    /// Length of its longest segment.
    pub longest: f64,
    /// Where it is on the page ([`first_on_page`]).
    pub place: Place,
    /// It stands on a PLC slot with room for the label in the slot's row.
    pub in_row: bool,
}

/// The candidates (by index) that get a label under `rule`: with
/// [`LabelRule::Net`] one per (net, label text), on a route with room in the row of a PLC slot before the others, then on
/// the route whose longest segment is longest (ties: the one further left, then higher, on the page); with [`LabelRule::Each`] every route
/// long enough. In both, every net drawn on the page is labelled at least once. The result keeps
/// the candidates' order.
pub(crate) fn labelled(candidates: &[LabelCandidate], rule: LabelRule) -> Vec<usize> {
    // The better of two candidates for one label.
    let better = |a: &LabelCandidate, b: &LabelCandidate| match a.in_row.cmp(&b.in_row).then(a.longest.total_cmp(&b.longest)) {
        std::cmp::Ordering::Equal => (first_on_page(a.place, b.place)).then((a.conductor, a.rep).cmp(&(b.conductor, b.rep))).is_lt(),
        o => o.is_gt(),
    };
    let mut chosen = vec![false; candidates.len()];
    match rule {
        LabelRule::Net => {
            let mut best: BTreeMap<(Option<ecad_model::NetKey>, Option<WireId>, &str), usize> = BTreeMap::new();
            for (i, c) in candidates.iter().enumerate() {
                // A wire without a net is its own group.
                let key = (c.net, if c.net.is_none() { Some(c.conductor) } else { None }, c.text.as_str());
                match best.get(&key).and_then(|j| candidates.get(*j)) {
                    Some(b) if !better(c, b) => {}
                    _ => {
                        best.insert(key, i);
                    }
                }
            }
            for i in best.into_values() {
                if let Some(x) = chosen.get_mut(i) {
                    *x = true;
                }
            }
        }
        LabelRule::Each(min) => {
            for (i, c) in candidates.iter().enumerate() {
                if c.longest >= min
                    && let Some(x) = chosen.get_mut(i)
                {
                    *x = true;
                }
            }
        }
    }
    // Every net drawn on the page is labelled at least once: on its best route.
    let mut nets: BTreeMap<(Option<ecad_model::NetKey>, Option<WireId>), (bool, usize)> = BTreeMap::new();
    for (i, c) in candidates.iter().enumerate() {
        let key = (c.net, if c.net.is_none() { Some(c.conductor) } else { None });
        let on = chosen.get(i).copied().unwrap_or(false);
        let e = nets.entry(key).or_insert((on, i));
        e.0 |= on;
        if candidates.get(e.1).is_some_and(|b| better(c, b)) {
            e.1 = i;
        }
    }
    for (labelled, best) in nets.into_values() {
        if !labelled && let Some(x) = chosen.get_mut(best) {
            *x = true;
        }
    }
    chosen.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()
}

/// The project's label rule word, `net` or `each` (the registered `wiring.label_rule`; a stored
/// value it does not know resolves as the default).
pub fn label_rule_word(doc: &Document) -> &'static str {
    ecad_model::registry::resolve(doc, &crate::defaults::wires::WIRING_LABEL_RULE, ecad_model::registry::Scope::project()).word()
}

/// The project's shortest labelled wire, millimetres (the registered `wiring.label_min_length`;
/// out of range resolves as the default).
pub fn label_min_length(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::wires::WIRING_LABEL_MIN_LENGTH, ecad_model::registry::Scope::project()).number()
}

/// The project's label rule.
pub(crate) fn label_rule(doc: &Document) -> LabelRule {
    if label_rule_word(doc) == ecad_model::Word::word(ecad_model::connectivity::wiring::LabelRule::Each) {
        LabelRule::Each(label_min_length(doc))
    } else {
        LabelRule::Net
    }
}

/// The first terminal of `shown` (as `ecad_model::connectivity::derive::connection_point_positions` lists them) within
/// `tol` of `at`.
pub fn first_near(shown: &[(ConnectionPointId, RepresentationId, Pt)], at: Pt, tol: f64) -> Option<ConnectionPointId> {
    shown.iter().find(|(_, _, p)| p.near(at, tol)).map(|(t, _, _)| *t)
}

/// The terminal at each of many points on one document (`translate::connection_point_at`): the positions are worked out on
/// first use and kept, so an edit that moves many route ends lists them once, not once per end.
pub struct ShownOnce<'a> {
    doc: &'a Document,
    page: PageId,
    shown: Option<Vec<(ConnectionPointId, RepresentationId, Pt)>>,
}

impl<'a> ShownOnce<'a> {
    pub fn new(doc: &'a Document, page: PageId) -> Self {
        Self { doc, page, shown: None }
    }

    pub fn connection_point_at(&mut self, at: Pt, tol: f64) -> Option<ConnectionPointId> {
        let (doc, page) = (self.doc, self.page);
        first_near(self.shown.get_or_insert_with(|| ecad_model::connectivity::derive::connection_point_positions(doc, page)), at, tol)
    }

    /// Where a wire end at `at`, whose line comes from `toward`, lands: the connection point there and its position.
    ///
    /// # Semantics
    /// A terminal drawn with a point on each side of its circle (keys `PointKey::Edge`) takes the end when `at` is
    /// within `tol` of its centre or of any of its points, on the point facing `toward`, so the wire stops at the circle
    /// and never runs inside it. Any other end lands on the first point within `tol` ([`first_near`]).
    pub fn landing(&mut self, at: Pt, toward: Pt, tol: f64) -> Option<(ConnectionPointId, Pt)> {
        let (doc, page) = (self.doc, self.page);
        let shown = self.shown.get_or_insert_with(|| ecad_model::connectivity::derive::connection_point_positions(doc, page));
        let is_edge = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.edge().is_some());
        let mut terminals: BTreeMap<RepresentationId, Vec<(ConnectionPointId, Pt)>> = BTreeMap::new();
        for (t, rep, p) in shown.iter().filter(|(t, _, _)| is_edge(t)) {
            terminals.entry(*rep).or_default().push((*t, *p));
        }
        for edges in terminals.values() {
            let n = edges.len() as f64;
            let centre = Pt::new(edges.iter().map(|(_, p)| p.x).sum::<f64>() / n, edges.iter().map(|(_, p)| p.y).sum::<f64>() / n);
            if !(centre.near(at, tol) || edges.iter().any(|(_, p)| p.near(at, tol))) {
                continue;
            }
            let (dx, dy) = (toward.x - centre.x, toward.y - centre.y);
            let facing = |p: &Pt| (p.x - centre.x) * dx + (p.y - centre.y) * dy;
            let near = |p: &Pt| -((p.x - at.x).powi(2) + (p.y - at.y).powi(2));
            let score = |p: &Pt| if dx == 0.0 && dy == 0.0 { near(p) } else { facing(p) };
            return edges.iter().copied().max_by(|a, b| score(&a.1).total_cmp(&score(&b.1)));
        }
        // Several points may lie within `tol` (two arrows stood tip to tail share a point): the nearest one, then one a
        // wire can still land on (an arrow whose other place has a wire cannot take another), then a tail before a
        // tip. The order of `shown` follows ids, so it must never decide.
        let landable = |t: &ConnectionPointId| crate::continuations::other_place_wired(doc, *t).is_none();
        let tip = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.key.as_ref()) == Some(&ecad_model::PointKey::def("2"));
        shown
            .iter()
            .filter(|(_, _, p)| p.near(at, tol))
            .min_by(|(a, _, pa), (b, _, pb)| pa.dist(at).total_cmp(&pb.dist(at)).then(landable(b).cmp(&landable(a))).then(tip(a).cmp(&tip(b))))
            .map(|(t, _, p)| (*t, *p))
    }
}
