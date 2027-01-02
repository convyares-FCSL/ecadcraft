//! What changed between two states of a project, as a person says it: `-K03 moved`, `Wire 24V-05 now goes to -K03:A1`.
//!
//! # Semantics
//! - [`rows`] takes the objects that differ from the two states' own difference ([`ecad_model::document::diff`]) and their
//!   fields from [`ecad_model::merge::compare`]: nothing is stored and no history is read.
//! - One thing a person did is one row. A symbol that moved is one row, and the lines redrawn because it moved are not
//!   listed; an added or removed device is one row on each page it is drawn on, its symbols and connection points not
//!   listed again; a wire taken off one point and put on another is one changed wire, not one removed and one added.
//! - A row is on the page where the thing is drawn: as it is now, or as it was for one that was removed. Something drawn
//!   nowhere (a project setting, a part with no symbol) has no page.
//! - [`Mark`] says where on a page a row is drawn, for the marks on the drawing.
//! - Revision rows, version names and ignored checks are not changes to the design and are not listed.
//!
//! Work grows with what differs and with the size of the two states, never with their product.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::diff::ops_between;
use ecad_model::document::project::REVISIONS_KEY;
use ecad_model::merge::compare::fields_between;
use ecad_model::merge::state::{Obj, holds, name_of, objects_of};
use ecad_model::objects::aid::Aid;
use ecad_model::objects::panel::{PanelItem, PanelItemKind};
use ecad_model::objects::panel_labels::Labelled;
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_model::{
    CableId, Core, CorePosition, DeviceId, Document, Form, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation, RepresentationId,
    RouteId, Subject, Wire, WireId, Word,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::checks::Sentence;
use crate::devices::tags::{rep_definition, tag_words};
use crate::locations::designations::{self, Aspect};
use crate::locations::natural_key;
use crate::references::cables::page_number_words;
use crate::wires::routes::{LineWires, routes_of_wire};
use crate::wires::words::{point_words, wire_words};

/// What happened to a thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Added,
    Removed,
    Moved,
    Changed,
}

impl Kind {
    /// Every kind, in the order a list shows them.
    pub const ALL: [Kind; 4] = [Kind::Added, Kind::Removed, Kind::Moved, Kind::Changed];

    /// Its name (an English key).
    pub fn words(self) -> &'static str {
        match self {
            Kind::Added => "Added",
            Kind::Removed => "Removed",
            Kind::Moved => "Moved",
            Kind::Changed => "Changed",
        }
    }
}

/// The outline of something on a page, in page millimetres.
#[derive(Debug, Clone, PartialEq)]
pub enum Outline {
    /// The box around it, by its lowest and highest corners.
    Box(Pt, Pt),
    /// A line, by its points.
    Line(Vec<Pt>),
}

impl Outline {
    /// The box around it.
    pub fn bounds(&self) -> (Pt, Pt) {
        match self {
            Outline::Box(lo, hi) => (*lo, *hi),
            Outline::Line(points) => crate::locations::bounds(points),
        }
    }
}

/// Where a changed thing is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub page: PageId,
    pub outline: Outline,
    /// The line whose label says what changed (a wire's number, type, size or colours); none where the line itself did.
    pub label: Option<RouteId>,
}

/// One change.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub kind: Kind,
    /// The page it is on, when the thing is drawn; one that is gone is a page of the earlier state.
    pub page: Option<PageId>,
    /// That page's number.
    pub page_shown: String,
    /// What changed: `-K03`, `Wire 24V-05`.
    pub thing: Sentence,
    /// Which of its fields, in English words; blank when the whole thing was added, removed or moved.
    pub field: String,
    pub was: String,
    pub now: String,
    pub marks: Vec<Mark>,
}

/// The changes from `from` to `to`, in book order, then by name.
pub fn rows(from: &Document, to: &Document) -> Vec<Row> {
    let ops = ops_between(from, to, &|k| !k.starts_with(REVISIONS_KEY));
    let objects = objects_of(&ops);
    let mut c = Compare::new(from, to, &objects);
    c.pages(&ops);
    c.symbols();
    c.wires();
    c.cables();
    c.drawing();
    c.panels();
    c.aids();
    c.loose_parts();
    c.fields();
    c.sorted()
}

/// Both states, and the rows found.
struct Compare<'a> {
    from: &'a Document,
    to: &'a Document,
    objects: &'a BTreeSet<Obj>,
    was: LineWires<'a>,
    now: LineWires<'a>,
    /// The devices whose symbol moved, with the page: the lines on them were redrawn with it.
    moved: BTreeSet<(PageId, DeviceId)>,
    /// The wires listed already, whose lines are not listed again.
    listed: BTreeSet<WireId>,
    rows: Vec<Row>,
}

/// A change without its page: `Row` finds it from the marks.
fn row(kind: Kind, thing: Sentence, field: &str, was: String, now: String, marks: Vec<Mark>) -> Row {
    Row { kind, page: None, page_shown: String::new(), thing, field: heading(field), was, now, marks }
}

/// Text a person typed, or a tag: the same in every language.
fn named(text: impl Into<String>) -> Sentence {
    Sentence::subject(text.into())
}

/// `words` with the name a person gave it, or without one.
fn with_name(words: &'static str, name: Option<&ecad_model::objects::single_line::SingleLineName>) -> Sentence {
    Sentence::new(words).with("name", name.map(ToString::to_string).unwrap_or_default())
}

impl<'a> Compare<'a> {
    fn new(from: &'a Document, to: &'a Document, objects: &'a BTreeSet<Obj>) -> Self {
        Compare {
            from,
            to,
            objects,
            was: LineWires::new(from),
            now: LineWires::new(to),
            moved: BTreeSet::new(),
            listed: BTreeSet::new(),
            rows: Vec::new(),
        }
    }

    /// The objects of one kind that differ, as `of` picks them out.
    fn each<T>(&self, of: impl Fn(Obj) -> Option<T>) -> Vec<T> {
        self.objects.iter().filter_map(|o| of(*o)).collect()
    }

    /// Whether `obj` is new, gone or in both.
    fn fate(&self, obj: Obj) -> Option<Kind> {
        match (holds(self.from, obj), holds(self.to, obj)) {
            (false, true) => Some(Kind::Added),
            (true, false) => Some(Kind::Removed),
            (true, true) => Some(Kind::Changed),
            (false, false) => None,
        }
    }

    /// The state a thing of this fate is read from.
    fn state(&self, kind: Kind) -> &'a Document {
        if kind == Kind::Removed { self.from } else { self.to }
    }

    fn push(&mut self, r: Row) {
        self.rows.push(r);
    }

    /// Two values that differ as shown.
    fn differ(&mut self, thing: &Sentence, field: &str, was: Option<String>, now: Option<String>, marks: &[Mark]) {
        if was != now {
            let r = row(Kind::Changed, thing.clone(), field, was.unwrap_or_default(), now.unwrap_or_default(), marks.to_vec());
            self.push(r);
        }
    }

    // ------------------------------------------------------------ pages

    /// Pages added, removed and moved in the book.
    fn pages(&mut self, ops: &[Op]) {
        for p in self.each(|o| if let Obj::Page(p) = o { Some(p) } else { None }) {
            if let Some(kind @ (Kind::Added | Kind::Removed)) = self.fate(Obj::Page(p)) {
                let mut r = row(kind, self.page_name(self.state(kind), p), "", String::new(), String::new(), Vec::new());
                r.page = Some(p);
                self.push(r);
            }
        }
        let place = |d: &Document, p: PageId| d.page_order().iter().position(|x| *x == p).map(|i| (i + 1).to_string());
        for op in ops {
            if let Op::RemovePage { id, .. } = op
                && holds(self.to, Obj::Page(*id))
            {
                let (was, now) = (place(self.from, *id), place(self.to, *id));
                let mut r =
                    row(Kind::Moved, self.page_name(self.to, *id), "place in the book", was.unwrap_or_default(), now.unwrap_or_default(), Vec::new());
                r.page = Some(*id);
                self.push(r);
            }
        }
    }

    fn page_name(&self, d: &Document, p: PageId) -> Sentence {
        let title = d.pages().get(&p).map(|x| x.title.to_string()).unwrap_or_default();
        Sentence::new("Page {page}").with("page", title)
    }

    /// Whether page `p` is in one of the two states only.
    fn page_is_new_or_gone(&self, p: PageId) -> bool {
        holds(self.from, Obj::Page(p)) != holds(self.to, Obj::Page(p))
    }

    // ------------------------------------------------------------ symbols

    /// What `subject` is called, when it is something with symbols a person knows.
    fn subject(&self, d: &Document, subject: Subject) -> Option<Sentence> {
        match subject {
            Subject::Device(x) => Some(named(tag_words(d, x))),
            Subject::Cable(x) => Some(cable_name(d, x)),
            Subject::Aid(x) => Some(match d.aids().get(&x)? {
                // A cloud marks a change; it is none.
                Aid::Cloud(_) => return None,
                Aid::Continuation { .. } => Sentence::new("Reference {name}").with("name", crate::continuations::display_name(d, x)),
                Aid::Outline(o) => Sentence::new("Outline of {device}").with("device", crate::locations::outlines::device_words(d, o.device)),
                Aid::Overview(o) => Sentence::new("Overview of {device}").with("device", crate::locations::outlines::device_words(d, o.node)),
                Aid::SingleLine(ecad_model::SingleLine::Symbol(s)) => {
                    Sentence::new("Single-line symbol of {device}").with("device", crate::locations::outlines::device_words(d, s.device))
                }
                Aid::SingleLine(ecad_model::SingleLine::Line(l)) => match l.cable {
                    Some(k) => Sentence::new("Single-line feed of {cable}").with("cable", crate::cables::cable_title(d, k)),
                    None => Sentence::new("Single-line feed"),
                },
                Aid::SingleLine(ecad_model::SingleLine::Supply(s)) => with_name("Single-line supply {name}", s.name.as_ref()),
                Aid::SingleLine(ecad_model::SingleLine::Way(w)) => with_name("Single-line way {name}", w.name.as_ref()),
                Aid::SingleLine(ecad_model::SingleLine::Busbar(b)) => with_name("Single-line busbar {name}", b.name.as_ref()),
                Aid::Box(b) => {
                    let of = |a, k: Option<String>| designations::shown(d, a, k.as_deref());
                    let name = [
                        of(Aspect::Function, designations::box_key(b, Aspect::Function)),
                        of(Aspect::Location, designations::box_key(b, Aspect::Location)),
                    ];
                    Sentence::new("Location box {name}").with("name", name.into_iter().flatten().collect::<Vec<_>>().join(""))
                }
            }),
            Subject::Wire(_) | Subject::Route(_) => None,
        }
    }

    /// Devices, cables, continuations and location boxes: what was added, removed or moved, one row on a page.
    fn symbols(&mut self) {
        // The symbols added and removed, by their subject and page; and where a changed one was and is.
        let mut whole: BTreeMap<(Kind, Subject, Option<PageId>), Vec<Mark>> = BTreeMap::new();
        for s in self.each(|o| match o {
            Obj::Device(x) => Some(Subject::Device(x)),
            Obj::Cable(x) => Some(Subject::Cable(x)),
            Obj::Aid(x) => Some(Subject::Aid(x)),
            _ => None,
        }) {
            let Some(kind @ (Kind::Added | Kind::Removed)) = self.fate(subject_obj(s)) else { continue };
            let d = self.state(kind);
            let mut drawn = false;
            for (id, r) in d.representations_of(s) {
                drawn = true;
                whole.entry((kind, s, Some(r.page))).or_default().extend(symbol_mark(d, id, r));
            }
            if !drawn {
                whole.insert((kind, s, None), Vec::new());
            }
        }
        for ((kind, s, page), marks) in whole {
            let d = self.state(kind);
            let Some(thing) = self.subject(d, s) else { continue };
            let mut r = row(kind, thing, "", String::new(), String::new(), marks);
            r.page = page;
            self.push(r);
        }
        for id in self.each(|o| if let Obj::Representation(x) = o { Some(x) } else { None }) {
            self.symbol(id);
        }
        // A symbol whose own record is the same moves with its item.
        let changed: BTreeSet<ItemId> = self.each(|o| if let Obj::Item(x) = o { Some(x) } else { None }).into_iter().collect();
        if !changed.is_empty() {
            let of_changed: Vec<RepresentationId> = self
                .to
                .representations()
                .iter()
                .filter(|(id, r)| r.items.iter().any(|i| changed.contains(i)) && !self.objects.contains(&Obj::Representation(**id)))
                .map(|(id, _)| *id)
                .collect();
            of_changed.into_iter().for_each(|id| self.symbol(id));
        }
    }

    /// One symbol that is not part of a thing added or removed whole.
    fn symbol(&mut self, id: RepresentationId) {
        let (a, b) = (self.from.representations().get(&id), self.to.representations().get(&id));
        let Some(subject) = b.or(a).map(|r| r.subject) else { return };
        if !matches!(self.fate(subject_obj(subject)), Some(Kind::Changed)) {
            return;
        }
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            (gone, new) => {
                let (kind, r) = if new.is_some() { (Kind::Added, new) } else { (Kind::Removed, gone) };
                let (d, Some(r)) = (self.state(kind), r) else { return };
                let Some(thing) = self.subject(d, subject) else { return };
                let mut x = row(kind, thing, "symbol", String::new(), String::new(), symbol_mark(d, id, r).into_iter().collect());
                x.page = Some(r.page);
                self.push(x);
                return;
            }
        };
        let Some(thing) = self.subject(self.to, subject) else { return };
        let marks: Vec<Mark> = symbol_mark(self.to, id, b).into_iter().collect();
        if a.page != b.page || place_of(self.from, a) != place_of(self.to, b) {
            if let Subject::Device(d) = subject {
                self.moved.extend([(a.page, d), (b.page, d)]);
            }
            let (field, was, now) = if a.page == b.page {
                ("", String::new(), String::new())
            } else {
                ("page", page_number_words(self.from, a.page), page_number_words(self.to, b.page))
            };
            self.push(row(Kind::Moved, thing.clone(), field, was, now, marks.clone()));
        }
        let drawn = |d: &Document, r: &Representation| match &d.items().get(r.items.first()?)?.kind {
            ItemKind::Symbol(s) => Some(s.definition),
            ItemKind::Primitive(_) => None,
        };
        if drawn(self.from, a) != drawn(self.to, b) {
            let name = |d, r| rep_definition(d, r).map(|(x, _)| x.name.to_string());
            let (was, now) = (name(self.from, a), name(self.to, b));
            // Another version of the same symbol: there are no two names to show.
            let (was, now) = if was == now { (None, None) } else { (was, now) };
            self.push(row(Kind::Changed, thing.clone(), "symbol", was.unwrap_or_default(), now.unwrap_or_default(), marks.clone()));
        }
        self.differ(&thing, "description", a.description.as_ref().map(ToString::to_string), b.description.as_ref().map(ToString::to_string), &marks);
        if a.texts != b.texts {
            self.push(row(Kind::Moved, thing, "texts", String::new(), String::new(), marks));
        }
    }

    // ------------------------------------------------------------ wires

    /// Wires added, removed and put on another point, and the lines redrawn for no other reason.
    fn wires(&mut self) {
        let (mut gone, mut new, mut both) = (Vec::new(), Vec::new(), Vec::new());
        for w in self.each(|o| if let Obj::Wire(x) = o { Some(x) } else { None }) {
            match self.fate(Obj::Wire(w)) {
                Some(Kind::Added) => new.push(w),
                Some(Kind::Removed) => gone.push(w),
                Some(_) => both.push((w, w)),
                None => {}
            }
        }
        for pair in self.paired(&mut gone, &mut new) {
            self.rewired(pair);
        }
        for pair in both {
            self.rewired(pair);
        }
        for (kind, wires) in [(Kind::Removed, gone), (Kind::Added, new)] {
            let d = self.state(kind);
            for w in wires {
                self.listed.insert(w);
                let marks = self.wire_marks(d, w, false);
                let (was, now) = if kind == Kind::Removed { (wire_run(d, w), String::new()) } else { (String::new(), wire_run(d, w)) };
                self.push(row(kind, wire_name(d, w), "", was, now, marks));
            }
        }
        self.lines();
    }

    /// The removed and added wires that are one wire to a person, taken out of both lists: drawn by the same line; the same
    /// number, or the same potential, with one end where it was; else a number only one of each has.
    fn paired(&self, gone: &mut Vec<WireId>, new: &mut Vec<WireId>) -> Vec<(WireId, WireId)> {
        let number = |lines: &LineWires<'_>, w: WireId| lines.number(w).unwrap_or_default();
        let mut out = Vec::new();
        for pass in 0..4 {
            let keys = |d: &Document, lines: &LineWires<'_>, w: WireId| -> Vec<String> {
                let Some(x) = d.wires().get(&w) else { return Vec::new() };
                let n = number(lines, w);
                match pass {
                    0 => routes_of_wire(d, w).into_iter().filter(|r| lines.wire(*r) == Some(w)).map(|r| r.hex()).collect(),
                    1 if !n.is_empty() => x.ends.iter().map(|e| format!("{n} {}", e.hex())).collect(),
                    2 => x.ends.iter().map(|e| format!("{} {}", x.net, e.hex())).collect(),
                    3 if !n.is_empty() => vec![n],
                    _ => Vec::new(),
                }
            };
            let mut by: BTreeMap<String, Vec<WireId>> = BTreeMap::new();
            for w in gone.iter() {
                for k in keys(self.from, &self.was, *w) {
                    by.entry(k).or_default().push(*w);
                }
            }
            let mut count: BTreeMap<String, usize> = BTreeMap::new();
            for k in new.iter().flat_map(|w| keys(self.to, &self.now, *w)) {
                *count.entry(k).or_default() += 1;
            }
            let mut taken = BTreeSet::new();
            new.retain(|w| {
                // One of each: with more, which became which is a guess, so they stay removed and added.
                let one =
                    keys(self.to, &self.now, *w).into_iter().filter(|k| count.get(k) == Some(&1)).find_map(|k| match by.get(&k).map(Vec::as_slice) {
                        Some([g]) if !taken.contains(g) => Some(*g),
                        _ => None,
                    });
                if let Some(g) = one {
                    taken.insert(g);
                    out.push((g, *w));
                }
                one.is_none()
            });
            gone.retain(|w| !taken.contains(w));
        }
        out
    }

    /// Wire `was` that is wire `now`: where it goes, when that changed, and the fields of one that is another record.
    fn rewired(&mut self, (was, now): (WireId, WireId)) {
        let (Some(a), Some(b)) = (self.from.wires().get(&was), self.to.wires().get(&now)) else { return };
        let thing = wire_name(self.to, now);
        let left: Vec<_> = a.ends.iter().filter(|e| !b.ends.contains(e)).collect();
        let came: Vec<_> = b.ends.iter().filter(|e| !a.ends.contains(e)).collect();
        if !came.is_empty() || was != now {
            self.listed.extend([was, now]);
        }
        let marks = self.wire_marks(self.to, now, false);
        match (left.as_slice(), came.as_slice()) {
            ([], []) => {}
            ([l], [c]) => {
                let r = row(Kind::Changed, thing.clone(), "goes to", point_words(self.from, **l), point_words(self.to, **c), marks.clone());
                self.push(r);
            }
            _ => {
                let r = row(Kind::Changed, thing.clone(), "runs", wire_run(self.from, was), wire_run(self.to, now), marks.clone());
                self.push(r);
            }
        }
        if was != now {
            let marks = self.wire_marks(self.to, now, true);
            let of = |x: &Wire| {
                [x.wire_type.as_ref().map(|t| t.text()), x.size.as_ref().map(ToString::to_string), x.colours.as_ref().map(ToString::to_string)]
            };
            for ((field, a), b) in ["wire type", "size", "colours"].into_iter().zip(of(a)).zip(of(b)) {
                self.differ(&thing, field, a, b, &marks);
            }
        }
    }

    /// The lines of wire `w`; `label`: what changed is what their labels say.
    fn wire_marks(&self, d: &Document, w: WireId, label: bool) -> Vec<Mark> {
        let lines = if std::ptr::eq(d, self.from) { &self.was } else { &self.now };
        let all = routes_of_wire(d, w);
        let own: Vec<RouteId> = all.iter().copied().filter(|r| lines.wire(*r) == Some(w)).collect();
        let shown = if own.is_empty() { all } else { own };
        let line =
            |r: RouteId| d.routes().get(&r).map(|x| Mark { page: x.page, outline: Outline::Line(x.points.clone()), label: label.then_some(r) });
        shown.into_iter().filter_map(line).collect()
    }

    /// The lines redrawn, one row for a wire on a page: not those of a wire listed already, nor those on a symbol that
    /// moved.
    fn lines(&mut self) {
        let mut redrawn: BTreeMap<(PageId, Option<WireId>), Vec<Mark>> = BTreeMap::new();
        for id in self.each(|o| if let Obj::Route(x) = o { Some(x) } else { None }) {
            let (a, b) = (self.from.routes().get(&id), self.to.routes().get(&id));
            if a.zip(b).is_some_and(|(a, b)| a.points == b.points) {
                continue;
            }
            let (d, lines, Some(r)) = (if b.is_some() { self.to } else { self.from }, if b.is_some() { &self.now } else { &self.was }, b.or(a))
            else {
                continue;
            };
            let w = lines.wire(id);
            let on = |d: &Document, r: &ecad_model::Route| {
                let ends = r.ends.iter().filter_map(|e| e.point());
                let wire = w.and_then(|w| d.wires().get(&w)).map(|w| w.ends).into_iter().flatten();
                ends.chain(wire).filter_map(|p| d.connection_points().get(&p)?.device()).collect::<Vec<_>>()
            };
            if self.page_is_new_or_gone(r.page)
                || w.is_some_and(|w| self.listed.contains(&w))
                || on(d, r).into_iter().any(|x| self.moved.contains(&(r.page, x)))
            {
                continue;
            }
            redrawn.entry((r.page, w)).or_default().push(Mark { page: r.page, outline: Outline::Line(r.points.clone()), label: None });
        }
        for ((_, w), marks) in redrawn {
            let thing = match w {
                Some(w) if holds(self.to, Obj::Wire(w)) => wire_name(self.to, w),
                Some(w) => wire_name(self.from, w),
                None => Sentence::new("Line"),
            };
            self.push(row(Kind::Moved, thing, "line", String::new(), String::new(), marks));
        }
    }

    // ------------------------------------------------------------ cables

    /// The cores of cables in both states.
    fn cables(&mut self) {
        for id in self.each(|o| if let Obj::Cable(x) = o { Some(x) } else { None }) {
            let (Some(a), Some(b)) = (self.from.cables().get(&id), self.to.cables().get(&id)) else { continue };
            let thing = cable_name(self.to, id);
            let marks = self.subject_marks(Subject::Cable(id));
            let was: BTreeMap<_, &Core> = a.cores.iter().map(|c| (c.id, c)).collect();
            let now: BTreeMap<_, &Core> = b.cores.iter().map(|c| (c.id, c)).collect();
            for k in was.keys().chain(now.keys()).copied().collect::<BTreeSet<_>>() {
                let (x, y) = (was.get(&k), now.get(&k));
                let label = y.or(x).and_then(|c| c.label.as_ref()).map(ToString::to_string).unwrap_or_default();
                let field = format!("core {label}");
                let of = |d: &Document, lines: &LineWires<'_>, c: Option<&&Core>| c.map(|c| core_text(d, lines, c));
                let (x, y) = (of(self.from, &self.was, x), of(self.to, &self.now, y));
                self.differ(&thing, field.trim_end(), x, y, &marks);
            }
        }
    }

    // ------------------------------------------------------------ drawing

    /// Drawn items that are no symbol's, and pictures. What is on a page that was added or removed goes with the page.
    fn drawing(&mut self) {
        let items = self.each(|o| if let Obj::Item(x) = o { Some(x) } else { None });
        if !items.is_empty() {
            let owned = |d: &Document| -> BTreeSet<ItemId> { d.representations().values().flat_map(|r| r.items.iter().copied()).collect() };
            let (owned_from, owned_to) = (owned(self.from), owned(self.to));
            let mut drawn: BTreeMap<(PageId, Kind), Vec<Mark>> = BTreeMap::new();
            for id in items {
                let (a, b) = (self.from.items().get(&id), self.to.items().get(&id));
                let Some(kind) = self.fate(Obj::Item(id)) else { continue };
                let Some(item) = b.or(a) else { continue };
                if owned_from.contains(&id) || owned_to.contains(&id) || self.page_is_new_or_gone(item.page) {
                    continue;
                }
                let mark = item_mark(item);
                let text = |i: Option<&Item>| match i.map(|i| &i.kind) {
                    Some(ItemKind::Primitive(Primitive::Text { value, .. })) => Some(value.clone()),
                    _ => None,
                };
                match (text(a), text(b)) {
                    (None, None) => drawn.entry((item.page, kind)).or_default().extend(mark),
                    (was, now) => {
                        let thing = Sentence::new("Text {text}").with("text", now.clone().or(was.clone()).unwrap_or_default());
                        let marks: Vec<Mark> = mark.into_iter().collect();
                        if kind == Kind::Changed && was != now {
                            self.differ(&thing, "text", was, now, &marks);
                        } else {
                            let moved = kind == Kind::Changed && a.map(corner) != b.map(corner);
                            self.push(row(if moved { Kind::Moved } else { kind }, thing, "", String::new(), String::new(), marks));
                        }
                    }
                }
            }
            for ((_, kind), marks) in drawn {
                let thing = Sentence::new("Drawing ({count} items)").with("count", marks.len().to_string());
                self.push(row(kind, thing, "", String::new(), String::new(), marks));
            }
        }
        for id in self.each(|o| if let Obj::PlacedImage(x) = o { Some(x) } else { None }) {
            let (a, b) = (self.from.placed_images().get(&id), self.to.placed_images().get(&id));
            let Some(kind) = self.fate(Obj::PlacedImage(id)) else { continue };
            let Some(x) = b.or(a) else { continue };
            if self.page_is_new_or_gone(x.page) {
                continue;
            }
            let name = self.state(kind).images().get(&x.image).map(|i| i.name.to_string()).unwrap_or_default();
            let kind = if a.zip(b).is_some_and(|(a, b)| a.at != b.at) { Kind::Moved } else { kind };
            let hi = Pt::new(x.at.x + x.size[0], x.at.y + x.size[1]);
            let marks = vec![Mark { page: x.page, outline: Outline::Box(x.at, hi), label: None }];
            self.push(row(kind, Sentence::new("Image {name}").with("name", name), "", String::new(), String::new(), marks));
        }
        for id in self.each(|o| if let Obj::Underlay(x) = o { Some(x) } else { None }) {
            let Some(kind) = self.fate(Obj::Underlay(id)) else { continue };
            let Some(page) = self.state(kind).underlays().get(&id).map(|u| u.page) else { continue };
            let mut r = row(kind, Sentence::new("Drawing from 3D"), "", String::new(), String::new(), Vec::new());
            r.page = Some(page);
            self.push(r);
        }
    }

    // ------------------------------------------------------------ panels

    /// Enclosures added and removed, and the rails, trunking, cut-outs, dimensions and busbars in them.
    fn panels(&mut self) {
        for id in self.each(|o| if let Obj::Enclosure(x) = o { Some(x) } else { None }) {
            if let Some(kind @ (Kind::Added | Kind::Removed)) = self.fate(Obj::Enclosure(id)) {
                let d = self.state(kind);
                let mut r = row(kind, Sentence::new("Enclosure"), "", String::new(), String::new(), Vec::new());
                r.page = crate::panel::page_of(d, id);
                self.push(r);
            }
        }
        for id in self.each(|o| if let Obj::PanelItem(x) = o { Some(x) } else { None }) {
            let (a, b) = (self.from.panel_items().get(&id), self.to.panel_items().get(&id));
            let Some(kind) = self.fate(Obj::PanelItem(id)) else { continue };
            let (d, Some(it)) = (self.state(kind), b.or(a)) else { continue };
            if self.fate(Obj::Enclosure(it.enclosure)) != Some(Kind::Changed) {
                continue;
            }
            let thing = Sentence::new(panel_item_name(&it.kind));
            let page = crate::panel::page_of(d, it.enclosure);
            let marks: Vec<Mark> = page.and_then(|p| boxed(p, crate::panel::commands::labelled_box(d, p, Labelled::Item(id)))).into_iter().collect();
            let (Some(a), Some(b)) = (a, b) else {
                let mut r = row(kind, thing, "", String::new(), String::new(), marks);
                r.page = page;
                self.push(r);
                continue;
            };
            let size = |it: &PanelItem| crate::panel::geometry::item_rect(&it.kind).map(|r| ((r.x1 - r.x0).round(), (r.y1 - r.y0).round()));
            let at = |it: &PanelItem| crate::panel::geometry::item_rect(&it.kind).map(|r| (it.face, r.x0, r.y0));
            let text = |s: Option<(f64, f64)>| s.map(|(w, h)| format!("{w} \u{d7} {h} mm"));
            let before = self.rows.len();
            self.differ(&thing, "size", text(size(a)), text(size(b)), &marks);
            self.differ(&thing, "note", a.note.as_ref().map(ToString::to_string), b.note.as_ref().map(ToString::to_string), &marks);
            self.part(&thing, crate::panel::run_part(&a.kind), crate::panel::run_part(&b.kind), &marks);
            if size(a) == size(b) && at(a) != at(b) {
                self.push(row(Kind::Moved, thing, "", String::new(), String::new(), marks));
            } else if self.rows.len() == before {
                self.push(row(Kind::Changed, thing, "", String::new(), String::new(), marks));
            }
        }
    }

    // ------------------------------------------------------------ aids

    /// What continuations and location boxes say.
    fn aids(&mut self) {
        for id in self.each(|o| if let Obj::Aid(x) = o { Some(x) } else { None }) {
            let (Some(a), Some(b)) = (self.from.aids().get(&id), self.to.aids().get(&id)) else { continue };
            let Some(thing) = self.subject(self.to, Subject::Aid(id)) else { continue };
            let marks = self.subject_marks(Subject::Aid(id));
            match (a, b) {
                (
                    Aid::Continuation { name: a, caption: x, direction: from, link: l },
                    Aid::Continuation { name: b, caption: y, direction: to, link: m },
                ) => {
                    let said = |d: &Option<_>| d.map(|d| crate::continuations::direction_word(d).to_string());
                    self.differ(&thing, "direction", said(from), said(to), &marks);
                    self.differ(&thing, "name", a.as_ref().map(ToString::to_string), b.as_ref().map(ToString::to_string), &marks);
                    if l != m {
                        let place = |d: &Document| {
                            let rep = d.linked_arrow(id).and_then(|_| d.representations_of(Subject::Aid(id)).next())?.0;
                            crate::continuations::other_ends(d, rep).first().map(|e| e.text.clone())
                        };
                        self.differ(&thing, "other end", place(self.from), place(self.to), &marks);
                    }
                    self.differ(&thing, "caption", x.as_ref().map(ToString::to_string), y.as_ref().map(ToString::to_string), &marks);
                }
                (Aid::Outline(a), Aid::Outline(b)) => {
                    let of = |d: &Document, o: &ecad_model::objects::aid::DeviceOutline| Some(crate::locations::outlines::device_words(d, o.device));
                    if a.device != b.device {
                        self.differ(&thing, "device", of(self.from, a), of(self.to, b), &marks);
                    }
                }
                (Aid::Box(a), Aid::Box(b)) => {
                    for (field, aspect) in [("location", Aspect::Location), ("function", Aspect::Function)] {
                        let of = |d: &Document, x| designations::shown(d, aspect, designations::box_key(x, aspect).as_deref());
                        self.differ(&thing, field, of(self.from, a), of(self.to, b), &marks);
                    }
                    let shows = |d: &Document, x: &ecad_model::LocationBox| {
                        Some(x.shows.unwrap_or_else(|| crate::defaults::print::box_shows(d)).word().to_string())
                    };
                    self.differ(&thing, "shows", shows(self.from, a), shows(self.to, b), &marks);
                    let heat = |x: &ecad_model::LocationBox| x.panel_temperature.map(|t| t.to_string());
                    self.differ(&thing, "panel temperature", heat(a), heat(b), &marks);
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ parts

    /// What is bought.
    fn part(&mut self, thing: &Sentence, a: Option<&PartLine>, b: Option<&PartLine>, marks: &[Mark]) {
        for f in <PartField as Word>::ALL {
            let of = |p: Option<&PartLine>| p.and_then(|p| p.text(f.word()));
            self.differ(thing, f.name(), of(a), of(b), marks);
        }
    }

    /// Items that are no device's.
    fn loose_parts(&mut self) {
        for id in self.each(|o| if let Obj::LoosePart(x) = o { Some(x) } else { None }) {
            let (a, b) = (self.from.loose_parts().get(&id), self.to.loose_parts().get(&id));
            let (Some(kind), Some(x)) = (self.fate(Obj::LoosePart(id)), b.or(a)) else { continue };
            let name = x.tag.as_ref().map(ToString::to_string).or_else(|| x.description().map(ToString::to_string)).unwrap_or_default();
            let thing = Sentence::new("Item {name}").with("name", name);
            let (Some(a), Some(b)) = (a, b) else {
                self.push(row(kind, thing, "", String::new(), String::new(), Vec::new()));
                continue;
            };
            self.differ(&thing, "tag", a.tag.as_ref().map(ToString::to_string), b.tag.as_ref().map(ToString::to_string), &[]);
            self.part(&thing, Some(&a.part), Some(&b.part), &[]);
            let place = |d: &Document, aspect, k: Option<String>| designations::shown(d, aspect, k.as_deref());
            let of = |x: &ecad_model::objects::loose_part::LoosePart| (x.location.map(|l| l.to_string()), x.function.map(|f| f.to_string()));
            let ((la, fa), (lb, fb)) = (of(a), of(b));
            self.differ(&thing, "location", place(self.from, Aspect::Location, la), place(self.to, Aspect::Location, lb), &[]);
            self.differ(&thing, "function", place(self.from, Aspect::Function, fa), place(self.to, Aspect::Function, fb), &[]);
            for k in a.user.keys().chain(b.user.keys()).copied().collect::<BTreeSet<_>>() {
                let of = |x: &ecad_model::objects::loose_part::LoosePart| x.user.get(&k).map(ToString::to_string);
                self.differ(&thing, k.word(), of(a), of(b), &[]);
            }
        }
    }

    // ------------------------------------------------------------ fields

    /// The fields of what both states hold.
    fn fields(&mut self) {
        let ask = |o: &Obj| {
            matches!(
                o,
                Obj::Page(_)
                    | Obj::Folder(_)
                    | Obj::Layer(_)
                    | Obj::Definition(_)
                    | Obj::Device(_)
                    | Obj::ConnectionPoint(_)
                    | Obj::Wire(_)
                    | Obj::Cable(_)
                    | Obj::Enclosure(_)
                    | Obj::Image(_)
                    | Obj::Attachment(_)
                    | Obj::Project
            ) && holds(self.from, *o)
                && holds(self.to, *o)
        };
        let both: Vec<Obj> = self.objects.iter().copied().filter(ask).collect();
        let mut marked: Option<(Obj, Vec<Mark>)> = None;
        for c in fields_between(self.from, self.to, &both) {
            // Which net a wire is in, its place there and which of its ends is written first are the app's own; where it
            // goes is said once, with the wire.
            if matches!(c.object, Obj::Wire(_)) && ["net", "net_order", "order_from", "ends"].contains(&c.key.as_str()) {
                continue;
            }
            let marks = match &marked {
                Some((o, m)) if *o == c.object => m.clone(),
                _ => self.marks_of(c.object),
            };
            marked = Some((c.object, marks.clone()));
            let page = match c.object {
                Obj::Page(p) => Some(p),
                Obj::Enclosure(e) => crate::panel::page_of(self.to, e),
                _ => None,
            };
            let (was, now) = if c.was == c.now { (None, None) } else { (c.was, c.now) };
            let mut r = row(Kind::Changed, self.object_name(c.object), &c.field, was.unwrap_or_default(), now.unwrap_or_default(), marks);
            r.page = page;
            self.push(r);
        }
    }

    /// The marks of everything `subject` is drawn as.
    fn subject_marks(&self, subject: Subject) -> Vec<Mark> {
        self.to.representations_of(subject).filter_map(|(id, r)| symbol_mark(self.to, id, r)).collect()
    }

    fn marks_of(&self, o: Obj) -> Vec<Mark> {
        match o {
            Obj::Device(d) => self.subject_marks(Subject::Device(d)),
            Obj::ConnectionPoint(p) => {
                self.to.connection_points().get(&p).and_then(|p| p.device()).map(|d| self.subject_marks(Subject::Device(d))).unwrap_or_default()
            }
            Obj::Cable(c) => self.subject_marks(Subject::Cable(c)),
            Obj::Aid(a) => self.subject_marks(Subject::Aid(a)),
            Obj::Wire(w) => self.wire_marks(self.to, w, true),
            _ => Vec::new(),
        }
    }

    fn object_name(&self, o: Obj) -> Sentence {
        match o {
            Obj::Device(d) => named(tag_words(self.to, d)),
            Obj::ConnectionPoint(p) => named(point_words(self.to, p)),
            Obj::Cable(c) => cable_name(self.to, c),
            Obj::Wire(w) => wire_name(self.to, w),
            Obj::Page(p) => self.page_name(self.to, p),
            Obj::Aid(a) => self.subject(self.to, Subject::Aid(a)).unwrap_or_else(Sentence::none),
            Obj::Enclosure(_) => Sentence::new("Enclosure"),
            Obj::Project => Sentence::new("Project"),
            _ => named(name_of(&[self.to, self.from], o)),
        }
    }

    // ------------------------------------------------------------ order

    /// The rows with their pages, in book order: those with no page last.
    fn sorted(self) -> Vec<Row> {
        let mut order: BTreeMap<PageId, usize> = self.from.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
        order.extend(self.to.page_order().iter().enumerate().map(|(i, p)| (*p, i)));
        let at = |p: &PageId| order.get(p).copied().unwrap_or(usize::MAX);
        let mut numbers: BTreeMap<PageId, String> = BTreeMap::new();
        let (from, to) = (self.from, self.to);
        let mut rows = self.rows;
        for r in &mut rows {
            r.page = r.page.or_else(|| r.marks.iter().map(|m| m.page).min_by_key(at));
            if let Some(p) = r.page {
                let d = if holds(to, Obj::Page(p)) { to } else { from };
                r.page_shown = numbers.entry(p).or_insert_with(|| crate::references::cables::page_number(d, p)).clone();
            }
        }
        rows.sort_by_cached_key(|r| (r.page.as_ref().map_or(usize::MAX, at), natural_key(&r.thing.english()), r.kind, r.field.clone()));
        rows
    }
}

/// The object a symbol stands for.
fn subject_obj(s: Subject) -> Obj {
    match s {
        Subject::Device(x) => Obj::Device(x),
        Subject::Wire(x) => Obj::Wire(x),
        Subject::Cable(x) => Obj::Cable(x),
        Subject::Route(x) => Obj::Route(x),
        Subject::Aid(x) => Obj::Aid(x),
    }
}

fn wire_name(d: &Document, w: WireId) -> Sentence {
    Sentence::new("Wire {wire}").with("wire", wire_words(d, w))
}

/// Where a wire runs: `-K1:A1 to -X1:3`.
fn wire_run(d: &Document, w: WireId) -> String {
    d.wires().get(&w).map(|x| x.ends.map(|p| point_words(d, p)).join(" \u{2013} ")).unwrap_or_default()
}

fn cable_name(d: &Document, c: CableId) -> Sentence {
    Sentence::new("Cable {cable}").with("cable", crate::cables::cable_title(d, c))
}

/// A core in words: what it is and the wire it is on.
fn core_text(d: &Document, lines: &LineWires<'_>, c: &Core) -> String {
    let on = match c.position {
        CorePosition::Wire(w) => wire_words(d, w),
        CorePosition::Route { route, .. } => lines.wire(route).map(|w| wire_words(d, w)).unwrap_or_default(),
        CorePosition::Unplaced => String::new(),
    };
    let text = [c.label.as_ref().map(ToString::to_string), c.colours.as_ref().map(ToString::to_string), c.size.as_ref().map(ToString::to_string)];
    text.into_iter().flatten().chain((!on.is_empty()).then_some(on)).collect::<Vec<_>>().join(", ")
}

/// `goes to` as a field's heading: `Goes to`.
fn heading(field: &str) -> String {
    let mut c = field.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// What a thing on a panel is called.
fn panel_item_name(k: &PanelItemKind) -> &'static str {
    match k {
        PanelItemKind::Rail { .. } => "Rail",
        PanelItemKind::Trunking { .. } => "Trunking",
        PanelItemKind::CutOut { .. } => "Cut-out",
        PanelItemKind::Dimension { .. } => "Dimension",
        PanelItemKind::Busbar { .. } => "Comb busbar",
        PanelItemKind::FittedPlate { .. } => "Fitted plate",
    }
}

/// The lowest corner of a drawn item.
fn corner(i: &Item) -> Option<Pt> {
    match &i.kind {
        ItemKind::Primitive(p) => ecad_model::geometry::geom::extents(std::slice::from_ref(p)).map(|b| b.0),
        ItemKind::Symbol(s) => Some(s.placement.origin),
    }
}

/// Where a symbol sits: its placement on the page.
fn place_of(d: &Document, r: &Representation) -> Vec<String> {
    match &r.form {
        Form::Footprint(p) => vec![format!("{p:?}")],
        Form::Symbol => r
            .items
            .iter()
            .filter_map(|i| d.items().get(i))
            .filter_map(|i| if let ItemKind::Symbol(s) = &i.kind { Some(format!("{:?}", s.placement)) } else { None })
            .collect(),
        Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => {
            r.items.iter().filter_map(|i| d.items().get(i)).map(|i| format!("{:?}", i.kind)).collect()
        }
    }
}

fn boxed(page: PageId, b: Option<(Pt, Pt)>) -> Option<Mark> {
    b.map(|(lo, hi)| Mark { page, outline: Outline::Box(lo, hi), label: None })
}

/// The box around a drawn item.
fn item_mark(i: &Item) -> Option<Mark> {
    match &i.kind {
        ItemKind::Primitive(p) => boxed(i.page, ecad_model::geometry::geom::extents(std::slice::from_ref(p))),
        ItemKind::Symbol(s) => boxed(i.page, Some((s.placement.origin, s.placement.origin))),
    }
}

/// The box around a symbol.
fn symbol_mark(d: &Document, id: RepresentationId, r: &Representation) -> Option<Mark> {
    let around = |points: Vec<Pt>| (!points.is_empty()).then(|| crate::locations::bounds(&points));
    let b = match r.form {
        Form::Footprint(_) => crate::panel::commands::labelled_box(d, r.page, Labelled::Footprint(id)),
        Form::Symbol => rep_definition(d, r).and_then(|(x, place)| {
            let (lo, hi) = crate::symbols::graphics::bounds(x);
            around([(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)].into_iter().map(|(x, y)| place.apply(Pt::new(x, y))).collect())
        }),
        Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => {
            let marks = r.items.iter().filter_map(|i| d.items().get(i)).filter_map(item_mark);
            around(marks.flat_map(|m| <[Pt; 2]>::from(m.outline.bounds())).collect())
        }
    };
    boxed(r.page, b)
}
