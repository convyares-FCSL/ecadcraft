//! What a click would wire in line, shown before it.
//!
//! The rules are [`ecad_electrical::wires::in_line`]'s and [`ecad_electrical::wires::facing`]'s; the edits are
//! [`ecad_electrical::wires::dropped`]'s and [`join_across`].

use std::sync::{Arc, Mutex, PoisonError};

use ecad_canvas::doc::Entity;
use ecad_canvas::{Says, Session};
use ecad_electrical::CmdError;
use ecad_electrical::wires::facing::{self, Around, Facing};
use ecad_electrical::wires::in_line::{Body, Line, Why, find, is_earth, will_be_earth};
use ecad_electrical::wires::placing::landing_point;
use ecad_electrical::wires::router::Obstacles;
use ecad_model::{ConnectionPointId, Document, Op, PageId, Pt, RouteId, Subject};

use crate::commands::plain_style;
use crate::pointer::pick::pixel;
use crate::pointer::preview::{ATTACHED_ACI, REFUSE_ACI, RING_PX, line_kind, preview_entity, ring_kind};
use crate::project::Project;

/// A dash of a wire a click would draw, and the gap after it, in screen pixels.
const DASH_PX: [f64; 2] = [8.0, 5.0];
/// The most dashes one wire is shown with.
const MOST_DASHES: f64 = 400.0;

/// What is read of the page last asked for, kept until the project changes: so a move of the pointer reads nothing again.
#[derive(Debug)]
pub(crate) struct KeptPage<T>(Mutex<Option<(PageId, u64, Arc<T>)>>);

impl<T> Default for KeptPage<T> {
    fn default() -> Self {
        KeptPage(Mutex::new(None))
    }
}

impl<T> KeptPage<T> {
    fn of(&self, page: PageId, now: u64, read: impl FnOnce() -> T) -> Arc<T> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((p, n, was)) = kept.as_ref()
            && (*p, *n) == (page, now)
        {
            return Arc::clone(was);
        }
        let is = Arc::new(read());
        *kept = Some((page, now, Arc::clone(&is)));
        is
    }
}

impl Project {
    /// What is on `page`, filed by where it is, so that a symbol being placed looks only at what it faces.
    pub fn around(&self, page: PageId) -> Arc<Around> {
        self.indexes.facing.of(page, self.change_count(), || Around::of(self.ledger.document(), page))
    }

    /// The symbols and wires on `page` that a new wire keeps clear of.
    pub(crate) fn obstacles(&self, page: PageId) -> Arc<Obstacles> {
        self.indexes.obstacles.of(page, self.change_count(), || Obstacles::of_page(self.ledger.document(), page))
    }
}

/// Adds to `ops`, which place a symbol on `page`, the wires to the points it faces up to `within` millimetres away, and gives
/// each line with the points it joins. Nothing without a distance.
///
/// # Errors
/// As a commit of `ops`.
pub(crate) fn join_across(
    p: &mut Project, page: PageId, within: Option<f64>, ops: &mut Vec<Op>,
) -> Result<Vec<(RouteId, [ConnectionPointId; 2])>, CmdError> {
    let rep = ops.iter().find_map(|op| match op {
        Op::LinkRepresentation { id, rep } if rep.page == page => Some(*id),
        _ => None,
    });
    let (Some(within), Some(rep)) = (within, rep) else { return Ok(Vec::new()) };
    let Some((symbol, points)) = p.ledger.with_applied(ops, |doc| facing::placed(doc, rep))? else { return Ok(Vec::new()) };
    let around = p.around(page);
    let found = facing::find(p.ledger.document(), &around, &symbol, within);
    let style = plain_style(p);
    let (add, lines) = facing::draw(&mut p.ids, page, &style, &points, &found.wires);
    ops.extend(add);
    Ok(lines)
}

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
    /// The wires that would be drawn to the points the symbol faces.
    across: Vec<[Pt; 2]>,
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
        Meets { lines: line.into_iter().collect(), points: on.map(|on| on.at).into_iter().collect(), there: true, ..Meets::default() }
    }

    /// What lines drawn along `paths` on `page`, each given a potential, do at the symbols there.
    pub(crate) fn drawn(doc: &Document, page: PageId, paths: Vec<(Vec<Pt>, Option<String>)>) -> Meets {
        let bodies: Vec<Body> = doc
            .representations_on(page)
            .filter(|(_, r)| matches!(r.subject, Subject::Device(_)))
            .filter_map(|(_, r)| Body::of(doc, r).map(|(b, _)| b))
            .collect();
        let (lines, potentials): (Vec<Line>, Vec<Option<String>>) = paths
            .into_iter()
            .map(|(points, potential)| (Line { points, tees: Vec::new(), landed: [true; 2], near: ecad_electrical::wires::on_wire(doc) }, potential))
            .unzip();
        let earth = |l: usize| lines.get(l).is_some_and(|line| will_be_earth(doc, page, &line.points, potentials.get(l).and_then(Option::as_deref)));
        let found = find(&bodies, &lines, earth, |_, _| false);
        Self::of(&bodies, &lines, &found)
    }

    /// With the wires `symbol`, put on `page`, would be given to the points it faces.
    pub(crate) fn and_across(mut self, p: &Project, page: PageId, symbol: &Facing) -> Meets {
        if let Some(within) = p.display.join_in_line {
            self.across = facing::find(p.ledger.document(), &p.around(page), symbol, within).wires.iter().map(|w| w.ends).collect();
        }
        self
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
            across: Vec::new(),
        }
    }

    /// The lines that would be cut, drawn over themselves, a ring at each place and a red one where it can't be done; the
    /// wires that would be drawn, dashed, with a ring at the point each goes to.
    pub(crate) fn shown(&self, s: &Session) -> Vec<Entity> {
        let Some(px) = pixel(s) else { return Vec::new() };
        let mut out = Vec::new();
        for l in &self.lines {
            out.extend(l.windows(2).filter_map(|w| if let [a, b] = w { Some(preview_entity(s, line_kind(*a, *b), ATTACHED_ACI)) } else { None }));
        }
        out.extend(self.points.iter().map(|p| preview_entity(s, ring_kind(*p, RING_PX, px), ATTACHED_ACI)));
        for [a, b] in &self.across {
            let long = a.dist(*b);
            let [dash, gap] = DASH_PX.map(|d| d * px);
            let step = (dash + gap).max(long / MOST_DASHES);
            let at = |d: f64| Pt::new(a.x + (b.x - a.x) * d / long, a.y + (b.y - a.y) * d / long);
            let starts = (0..).map(|i| f64::from(i) * step).take_while(|d| *d < long);
            out.extend(starts.map(|d| preview_entity(s, line_kind(at(d), at((d + dash).min(long))), ATTACHED_ACI)));
            out.push(preview_entity(s, ring_kind(*b, RING_PX, px), ATTACHED_ACI));
        }
        out.extend(self.refused.iter().map(|(p, _)| preview_entity(s, ring_kind(*p, RING_PX, px), REFUSE_ACI)));
        out
    }

    /// Why it can't be wired in, else how many wires the click cuts and draws, or that it wires the lines drawn to both sides.
    pub(crate) fn says(&self) -> Option<Says> {
        if let Some((_, why)) = self.refused {
            return Some(Says { text: why.words().into(), refused: true });
        }
        let cuts = match (self.lines.len(), self.there) {
            (0, _) => None,
            (1, true) => Some("cuts 1 wire".to_string()),
            (n, true) => Some(format!("cuts {n} wires")),
            (_, false) => Some("wired to the symbol it runs through".to_string()),
        };
        let draws = match self.across.len() {
            0 => None,
            1 => Some("joins 1 wire in line".to_string()),
            n => Some(format!("joins {n} wires in line")),
        };
        let said: Vec<String> = cuts.into_iter().chain(draws).collect();
        (!said.is_empty()).then(|| Says { text: said.join(", "), refused: false })
    }
}
