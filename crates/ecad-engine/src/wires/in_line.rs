//! What a click would wire in line, shown before it, and what an edit did wire in, said after it.
//!
//! The rules are [`ecad_electrical::wires::in_line`]'s and the edit [`ecad_electrical::wires::dropped`]'s.

use ecad_canvas::doc::Entity;
use ecad_canvas::{Says, Session};
use ecad_electrical::devices::commands::place::CutWire;
use ecad_electrical::wires::commands::through::{Through, ThroughSymbol};
use ecad_electrical::wires::dropped::Joined;
use ecad_electrical::wires::in_line::{Body, Line, Why, find, is_earth, will_be_earth};
use ecad_electrical::wires::placing::landing_point;
use ecad_electrical::wires::words::route_wire_words;
use ecad_model::{Document, PageId, Pt, RouteId, Subject};

use crate::pointer::pick::pixel;
use crate::pointer::preview::{ATTACHED_ACI, REFUSE_ACI, RING_PX, line_kind, preview_entity, ring_kind};

/// What a click would wire in line.
#[derive(Debug, Clone, Default)]
pub(crate) struct Meets {
    /// The lines that would be cut, and where.
    lines: Vec<Vec<Pt>>,
    points: Vec<Pt>,
    /// Whether the lines are on the page already, not the click's own.
    there: bool,
    /// The first place that can't be wired in, with the reason.
    refused: Option<(Pt, Why)>,
}

impl Meets {
    /// What `bodies`, put on `page`, do to its lines; `skip` names the lines that go along with them.
    pub(crate) fn on_page(doc: &Document, page: PageId, bodies: &[Body], skip: impl Fn(RouteId) -> bool) -> Meets {
        let (routes, lines): (Vec<RouteId>, Vec<Line>) =
            doc.routes_on(page).filter(|r| !skip(*r)).filter_map(|r| Some((r, Line::of(doc, r)?))).unzip();
        let found = find(bodies, &lines, |l| routes.get(l).is_some_and(|r| is_earth(doc, *r)), |_, _| false);
        Self { there: true, ..Self::of(bodies, &lines, &found) }
    }

    /// What a terminal or a connector pin put at `at` does: it takes the line it is on wherever that is.
    pub(crate) fn landing(doc: &Document, page: PageId, at: Pt) -> Meets {
        let on = landing_point(doc, page, at);
        let line = on.and_then(|on| doc.routes().get(&on.route)).map(|r| r.points.clone());
        Meets { lines: line.into_iter().collect(), points: on.map(|on| on.at).into_iter().collect(), there: true, refused: None }
    }

    /// What lines drawn along `paths` on `page`, each given a potential, do at the symbols there.
    pub(crate) fn drawn(doc: &Document, page: PageId, paths: Vec<(Vec<Pt>, Option<String>)>) -> Meets {
        let bodies: Vec<Body> = doc
            .representations_on(page)
            .filter(|(_, r)| matches!(r.subject, Subject::Device(_)))
            .filter_map(|(_, r)| Body::of(doc, r).map(|(b, _)| b))
            .collect();
        let (lines, potentials): (Vec<Line>, Vec<Option<String>>) =
            paths.into_iter().map(|(points, potential)| (Line { points, tees: Vec::new() }, potential)).unzip();
        let earth = |l: usize| lines.get(l).is_some_and(|line| will_be_earth(doc, page, &line.points, potentials.get(l).and_then(Option::as_deref)));
        let found = find(&bodies, &lines, earth, |_, _| false);
        Self::of(&bodies, &lines, &found)
    }

    fn of(bodies: &[Body], lines: &[Line], found: &ecad_electrical::wires::in_line::Found) -> Meets {
        let mut cut: Vec<usize> = found.cuts.keys().map(|(l, _)| *l).collect();
        cut.dedup();
        let at = |b: usize, i: usize| bodies.get(b).and_then(|x| x.points().get(i)).copied();
        Meets {
            lines: cut.into_iter().filter_map(|l| lines.get(l)).map(|l| l.points.clone()).collect(),
            points: found.cuts.iter().flat_map(|((_, b), cuts)| cuts.iter().flat_map(|c| c.points()).filter_map(|i| at(*b, i))).collect(),
            there: false,
            refused: found.refused.iter().find_map(|(b, (i, _, why))| Some((at(*b, *i)?, *why))),
        }
    }

    /// The lines that would be cut, drawn over themselves, a ring at each place and a red one where it can't be done.
    pub(crate) fn shown(&self, s: &Session) -> Vec<Entity> {
        let Some(px) = pixel(s) else { return Vec::new() };
        let mut out = Vec::new();
        for l in &self.lines {
            out.extend(l.windows(2).filter_map(|w| if let [a, b] = w { Some(preview_entity(s, line_kind(*a, *b), ATTACHED_ACI)) } else { None }));
        }
        out.extend(self.points.iter().map(|p| preview_entity(s, ring_kind(*p, RING_PX, px), ATTACHED_ACI)));
        out.extend(self.refused.iter().map(|(p, _)| preview_entity(s, ring_kind(*p, RING_PX, px), REFUSE_ACI)));
        out
    }

    /// Why it can't be wired in, else how many wires the click cuts, or that it wires the lines drawn to both sides.
    pub(crate) fn says(&self) -> Option<Says> {
        if let Some((_, why)) = self.refused {
            return Some(Says { text: why.words().into(), refused: true });
        }
        let text = match (self.lines.len(), self.there) {
            (0, _) => return None,
            (1, true) => "cuts 1 wire".to_string(),
            (n, true) => format!("cuts {n} wires"),
            (_, false) => "wired to the symbol it runs through".to_string(),
        };
        Some(Says { text, refused: false })
    }
}

/// The wires `joined` cut, by their names in `doc`, the document before the edit.
pub(crate) fn cut_wires(doc: &Document, joined: &Joined) -> Vec<CutWire> {
    joined.cut.iter().map(|(r, _)| CutWire { route: *r, wire: route_wire_words(doc, *r) }).collect()
}

/// Why a symbol that stands on a wire is not wired in.
pub(crate) fn not_cut(joined: &Joined) -> Option<String> {
    joined.not_cut.first().map(|(_, _, why)| format!("{}.", why.words()))
}

/// What `joined` did, in lines for the person; `doc` is the document before the edit.
pub(crate) fn said(doc: &Document, joined: &Joined) -> Vec<String> {
    let mut names: Vec<String> = cut_wires(doc, joined).into_iter().map(|c| c.wire).collect();
    names.dedup();
    let cut = match names.as_slice() {
        [] => None,
        [one] => Some(format!("Wire {one} is cut at the symbol.")),
        many => Some(format!("Wires {} are cut at the symbol.", many.join(", "))),
    };
    cut.into_iter().chain(not_cut(joined)).collect()
}

/// What lines just drawn did at the symbols they run through; `doc` is the document after the edit.
pub(crate) fn through(doc: &Document, joined: &Joined) -> Through {
    let tag = |rep| match doc.representations().get(&rep).map(|r| r.subject) {
        Some(Subject::Device(c)) => ecad_electrical::devices::tags::tag_words(doc, c),
        _ => String::new(),
    };
    Through {
        through: joined.cut.iter().map(|(route, rep)| ThroughSymbol { route: *route, representation: *rep, tag: tag(*rep) }).collect(),
        not_through: joined.not_cut.iter().map(|(rep, _, why)| format!("{} ({}).", why.words(), tag(*rep))).collect(),
    }
}

/// `through` in lines for the person.
pub(crate) fn through_said(t: &Through) -> Vec<String> {
    let mut tags: Vec<&str> = t.through.iter().map(|x| x.tag.as_str()).collect();
    tags.sort_unstable();
    tags.dedup();
    let wired = (!tags.is_empty()).then(|| format!("Wired to both sides of {}.", tags.join(", ")));
    wired.into_iter().chain(t.not_through.iter().cloned()).collect()
}
