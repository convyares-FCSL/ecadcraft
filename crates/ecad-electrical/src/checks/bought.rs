//! The Checks rows about what the project buys and how its boxes, strips and cable cores are drawn: each kept under the
//! object it is about, read straight from the document when that object changes. No report is read or made for them.
//!
//! # Update map
//! [`Scope::note`] says which objects an effect reaches; [`super::kept::Checks`] reads those again:
//! - a device: its part, its repeated and unplaced lines, a cut longer than its stock length, a connector bought twice;
//! - a loose part, and an enclosure with the runs on it: the same, as far as it applies;
//! - a terminal strip: its positions, levels, offer and accessories (never the wires on it);
//! - a cable: its cores against its type, its length where the project requires one, its glands;
//! - a page: its location boxes;
//! - an article: one part number under two supplier part numbers, from an index by part ([`Articles`]);
//! - the required-field counts, from what each object leaves blank ([`crate::required_fields::blanks::Blanks`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::Effect;
use ecad_model::naming::numbering::Places;
use ecad_model::objects::fields::FieldId;
use ecad_model::{CableId, DefinitionId, DeviceId, Document, EnclosureId, LoosePartId, NetKey, ObjectRef, PageId, Pt, Subject, WireId};

use super::counted::Counted;
use super::{About, Check, Fill, Fix, Key, Kind, Object, Sentence};
use crate::language::{Language, Prints};
use crate::locations;
use crate::reports::kept::read::{self, DeviceRead};
use crate::reports::{Entry, EntrySort, Owner, PageCx, PartKey, cuts};
use crate::required_fields::blanks::{self, Blank, Blanks};
use crate::terminal_strips::checks::accessory_checks;
use crate::terminal_strips::strip_model::StripData;

pub(crate) use super::key::object_of;

/// A row per box of `page` drawn inside a box whose location is in another branch of the project's locations: neither
/// above nor under its own. Locations with none above or under them are a list, not branches: boxes of two of those say
/// nothing, as a panel's box round a field device's does.
fn other_branch(doc: &Document, page: PageId, boxes: &[locations::LocBox]) -> Vec<Check> {
    use crate::locations::designations::{Aspect, Tree, about_key, raw};
    let placed: Vec<(&locations::LocBox, u128)> = boxes.iter().filter_map(|b| Some((b, raw(b.location_key.as_deref()?)?))).collect();
    if placed.len() < 2 {
        return Vec::new();
    }
    let tree = Tree::of(doc.project(), Language::of(doc), Aspect::Location);
    let in_branch = |l: u128| tree.above(l).len() > 1 || tree.children(Some(l)).next().is_some();
    let around = |b: &locations::LocBox| {
        let holds = |o: &locations::LocBox| o.aid != b.aid && o.area > b.area && b.vertices.iter().all(|p| locations::contains(&o.vertices, *p));
        placed.iter().filter(|(o, _)| holds(o)).min_by(|x, y| x.0.area.total_cmp(&y.0.area).then(x.0.aid.cmp(&y.0.aid)))
    };
    let mut out = Vec::new();
    for (b, l) in &placed {
        let Some((o, m)) = around(b) else { continue };
        let (Some(inner), Some(outer)) = (b.location.as_deref(), o.location.as_deref()) else { continue };
        if tree.is_under(*l, *m) || tree.is_under(*m, *l) || !(in_branch(*l) || in_branch(*m)) {
            continue;
        }
        let named = |b: &locations::LocBox| b.location_key.as_deref().and_then(|k| about_key(Aspect::Location, k));
        out.push(Check {
            kind: Kind::BoxOtherBranch,
            page: Some(page),
            at: b.vertices.first().copied(),
            object: Object::Aid(b.aid),
            said: Sentence::new("{inner} is drawn inside {outer}, which is not above it")
                .with("inner", Fill::names(named(b), inner))
                .with("outer", Fill::names(named(o), outer)),
            fix: Some(Fix::ShowDesignations),
        });
    }
    out
}

/// A point where two outlines' segments cross, if they do.
fn crossing(a: &[Pt], b: &[Pt]) -> Option<Pt> {
    let segs = |v: &[Pt]| -> Vec<(Pt, Pt)> { (0..v.len()).filter_map(|i| Some((*v.get(i)?, *v.get((i + 1) % v.len())?))).collect() };
    for (p, q) in segs(a) {
        for (r, s) in segs(b) {
            let d = (q.x - p.x) * (s.y - r.y) - (q.y - p.y) * (s.x - r.x);
            if d.abs() < 1e-12 {
                continue;
            }
            let t = ((r.x - p.x) * (s.y - r.y) - (r.y - p.y) * (s.x - r.x)) / d;
            let u = ((r.x - p.x) * (q.y - p.y) - (r.y - p.y) * (q.x - p.x)) / d;
            if t > 1e-9 && t < 1.0 - 1e-9 && u > 1e-9 && u < 1.0 - 1e-9 {
                return Some(Pt::new(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y)));
            }
        }
    }
    None
}

/// The rows of page `page`'s location boxes.
pub(super) fn box_rows(doc: &Document, page: PageId) -> Vec<Check> {
    let boxes = locations::boxes_on(doc, page);
    let mut out = Vec::new();
    for b in &boxes {
        if locations::crosses_itself(&b.vertices) {
            out.push(Check {
                kind: Kind::BoxCrosses,
                page: Some(page),
                at: b.vertices.first().copied(),
                object: Object::Aid(b.aid),
                said: Sentence::subject(Fill::own(b.location.clone().unwrap_or_else(|| "+?".into()))),
                fix: None,
            });
        }
    }
    for (i, a) in boxes.iter().enumerate() {
        for b in boxes.iter().skip(i + 1) {
            if let Some(at) = crossing(&a.vertices, &b.vertices) {
                out.push(Check {
                    kind: Kind::BoxesOverlap,
                    page: Some(page),
                    at: Some(at),
                    object: Object::Aid(a.aid),
                    said: Sentence::new("{a} and {b}")
                        .with("a", Fill::own(a.location.as_deref().unwrap_or("+?")))
                        .with("b", Fill::name(About::Aid(b.aid), b.location.as_deref().unwrap_or("+?"))),
                    fix: None,
                });
            }
        }
    }
    out.extend(other_branch(doc, page, &boxes));
    out
}

/// A terminal strip's rows.
pub(super) fn strip_rows(s: &StripData) -> Vec<Check> {
    let mut out = Vec::new();
    // A strip of one terminal: often each terminal given its own tag (-X1, -X2 …) where one strip was meant.
    if s.drawn + s.drawn_pe == 1 {
        let go = s.highest().and_then(|r| r.go);
        out.push(Check {
            kind: Kind::StripOnePosition,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::Device(s.component),
            said: Sentence::new("{strip} has one terminal; a terminal placed with the same tag is the strip's next position")
                .with("strip", Fill::own(s.tag.clone())),
            fix: None,
        });
    }
    // Per type; with no type codes, the row for the whole strip.
    for (tc, offered) in s.over_offer() {
        let together = s.offer.as_ref().is_some_and(|o| o.counts_together(s.types.iter().map(|t| t.ty)));
        let hi = if together { s.highest() } else { s.highest_of(tc.ty) };
        let said = if together {
            Sentence::new("{strip}: {n} terminals drawn, strip offers {offered}").with("n", s.drawn)
        } else {
            Sentence::new("{strip}: {n} {type} terminals drawn, strip offers {offered}").with("n", tc.drawn).with("type", tc.ty.word)
        }
        .with("strip", Fill::own(s.tag.clone()))
        .with("offered", offered);
        out.push(Check {
            kind: Kind::TooManyTerminalBlocks,
            page: hi.and_then(|r| r.go).map(|(p, _)| p),
            at: hi.and_then(|r| r.go).map(|(_, a)| a),
            object: hi.and_then(|r| r.connection_point).map_or(Object::Device(s.component), Object::ConnectionPoint),
            said,
            fix: Some(Fix::OfferDrawn(s.component)),
        });
    }
    for (label, t) in &s.twice {
        let row = s.row_of(*t);
        let go = row.and_then(|r| r.go);
        // A level of a multi-level position drawn twice goes to the next free one.
        let multi = row.is_some_and(|r| r.ty.multi() || r.ty.breaks);
        out.push(Check {
            kind: if multi { Kind::LevelTwice } else { Kind::TerminalBlockTwice },
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::ConnectionPoint(*t),
            said: Sentence::new("{position} is drawn twice").with("position", Fill::own(format!("{}:{label}", s.tag))),
            fix: Some(if multi { Fix::MoveToNextFree(*t) } else { Fix::RenumberStrip(s.component) }),
        });
    }
    for (label, t) in &s.one_clamp {
        let go = s.row_of(*t).and_then(|r| r.go);
        out.push(Check {
            kind: Kind::LevelOneClamp,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::ConnectionPoint(*t),
            said: Sentence::new("{position} is drawn with one clamp; draw it with a symbol that has two")
                .with("position", Fill::own(format!("{}:{label}", s.tag))),
            fix: None,
        });
    }
    for (pos, t) in &s.mixed {
        let row = s.row_of(*t);
        let go = row.and_then(|r| r.go);
        let first = s.rows.iter().find(|r| r.label == *pos).map_or("?", |r| r.ty.word);
        let other = s.other_type_word(*t);
        out.push(Check {
            kind: Kind::PositionMixed,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::ConnectionPoint(*t),
            said: Sentence::new("{position} mixes {first} and {other} symbols")
                .with("position", Fill::own(format!("{}:{pos}", s.tag)))
                .with("first", first)
                .with("other", other),
            fix: Some(Fix::MoveToNewPosition(*t)),
        });
    }
    for (n, items) in &s.level_missing {
        let go = s.rows.iter().find(|r| r.go.is_some()).and_then(|r| r.go);
        let first = items.first().cloned().unwrap_or_default();
        let pos = ecad_model::connectivity::jumper_bars::split_level(&first).map(|(p, _)| p.to_string()).unwrap_or_default();
        let levels = s.rows.iter().filter(|r| r.label == pos).count();
        out.push(Check {
            kind: Kind::LevelMissing,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::Device(s.component),
            said: if levels == 1 {
                Sentence::new("{strip}: jumper bar {n} names {items}, but {strip}:{pos} has 1 level")
            } else {
                Sentence::new("{strip}: jumper bar {n} names {items}, but {strip}:{pos} has {levels} levels").with("levels", levels)
            }
            .with("strip", Fill::own(s.tag.clone()))
            .with("n", *n)
            .with("items", items.join(", "))
            .with("pos", pos),
            fix: Some(Fix::LevelMissing(s.component, u16::try_from(*n).unwrap_or(u16::MAX))),
        });
    }
    if s.unknown_types > 0 {
        let go = s.rows.iter().find(|r| r.go.is_some()).and_then(|r| r.go);
        let n = s.unknown_types;
        out.push(Check {
            kind: Kind::TerminalTypeUnknown,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::Device(s.component),
            said: if n == 1 {
                Sentence::new("{strip}: 1 offer or part entry names a terminal type no library has; write the offer again with `strip`")
            } else {
                Sentence::new("{strip}: {n} offer or part entries name a terminal type no library has; write the offer again with `strip`")
                    .with("n", n)
            }
            .with("strip", Fill::own(s.tag.clone())),
            fix: None,
        });
    }
    out.extend(accessory_checks(s));
    out
}

/// A row that says the same of the whole project, with no place.
pub(super) fn project_row(kind: Kind, said: Sentence, fix: Fix) -> Check {
    Check { kind, page: None, at: None, object: Object::None, said, fix: Some(fix) }
}

/// Cable `k`'s rows: a length the project requires (`length`), cores its type does not have, a core given to two wires,
/// a gland with no part.
pub(super) fn cable_rows(places: &mut Places<'_>, k: CableId, length: bool, cx: &PageCx) -> Vec<Check> {
    let doc = places.doc();
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    let mut out = Vec::new();
    let go = read::cable_go(places, k);
    let tag = cab.get("tag").map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "?".into());
    let at_cable = |kind, said, fix| Check { kind, page: go.map(|(p, _)| p), at: go.map(|(_, a)| a), object: Object::Cable(k), said, fix };
    if length && cab.length.is_none() {
        out.push(at_cable(Kind::CableNoLength, Sentence::subject(Fill::own(tag.clone())), None));
    }
    let (cores, count) = read::cable_cores(doc, k, cab);
    let wire = |i: usize| cores.get(i).and_then(ecad_model::Core::wire);
    // No core count: a required-blank row (`cable.cores`); a cable not drawn is `cable-not-drawn`'s.
    if let Some((offer, first)) = count.offer.as_ref().zip(count.over.first().and_then(|i| wire(*i))) {
        let go = read::wire_go(doc, first, cx);
        let named = read::cable_kind(doc, k, cab).or_else(|| count.offer_text.clone()).unwrap_or_default();
        out.push(Check {
            kind: Kind::TooManyCores,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: Object::Wire(first),
            said: Sentence::new("{tag}: {used} cores used, cable offers {offered} ({named})")
                .with("tag", Fill::own(tag.clone()))
                .with("used", cores.len())
                .with("offered", offer.len())
                .with("named", named),
            fix: Some(Fix::SetCores(k)),
        });
    }
    for i in &count.twice {
        let w = wire(*i);
        let go = w.and_then(|w| read::wire_go(doc, w, cx));
        let core = w.and_then(|w| crate::reports::cores_of_wire(doc, w).pop()).map_or_else(|| "?".into(), |(_, _, core)| core);
        out.push(Check {
            kind: Kind::CoreTwice,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: w.map_or(Object::None, Object::Wire),
            said: Sentence::new("{tag}: core {core} is used by two wires")
                .with("tag", Fill::own(tag.clone()))
                .with("core", core)
                .also(Fill::name(About::Cable(k), "")),
            fix: w.map(Fix::NextFreeCore),
        });
    }
    // A gland whose type has no part: the part is given to the gland type.
    for g in read::glands(doc, k) {
        let Some(size) = &g.unbought else { continue };
        let said = Sentence::new("{name}'s gland {gland}, {end}")
            .with("name", Fill::own(tag.clone()))
            .with("gland", size.clone())
            .with("end", Fill::Word(g.side.words()));
        out.push(at_cable(Kind::NoPart, said, Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Gland))));
    }
    out
}

/// The rows of device `c`'s parts.
pub(super) fn device_rows(doc: &Document, c: DeviceId, d: &DeviceRead) -> Vec<Check> {
    let at = d.row.goto;
    let row = |kind, said, fix| Check { kind, page: at.map(|(_, p, _)| p), at: at.and_then(|(_, _, a)| a), object: Object::Device(c), said, fix };
    let mut out = Vec::new();
    let strip = crate::terminal_strips::strip_of(doc, c).is_some();
    for e in d.entries.iter().filter(|e| !e.missing.is_empty()) {
        let said = match (strip, e.missing.len() == 1) {
            (true, true) => Sentence::new("{tag} line {n} names position {names}, which {tag} does not have"),
            (true, false) => Sentence::new("{tag} line {n} names positions {names}, which {tag} does not have"),
            (false, true) => Sentence::new("{tag} line {n} names fuse {names}, which {tag} does not have"),
            (false, false) => Sentence::new("{tag} line {n} names fuses {names}, which {tag} does not have"),
        }
        .with("tag", Fill::own(e.device_words()))
        .with("n", e.line)
        .with("names", e.missing.join(", "));
        out.push(row(Kind::PartForMissing, said, Some(Fix::DropMissingFor(c, e.line))));
    }
    for t in &d.twice {
        let Some((line, e)) = t.lines.first().and_then(|l| Some((*l, d.entries.iter().find(|e| e.line == *l)?))) else { continue };
        let said = t.said(&e.device_words(), e.manufacturer_part_no.as_deref().unwrap_or_default());
        out.push(row(Kind::PartTwice, said, t.kept.is_ok().then_some(Fix::PartTwice(c, line, t.sum))));
    }
    if let Some(whole) = d.entries.iter().find(|e| e.line == 0).filter(|_| d.whole_and_halves) {
        let part = |number: &Option<String>, manufacturer: &Option<String>| number.clone().or_else(|| manufacturer.clone());
        let halves: Vec<String> = d.halves.iter().flatten().filter_map(|r| part(&r.manufacturer_part_no, &r.manufacturer)).collect();
        let bought =
            part(&whole.manufacturer_part_no, &whole.manufacturer).or_else(|| whole.supplier.clone()).or_else(|| whole.supplier_part_no.clone());
        let said = Sentence::new("{tag} has a part for the whole connector ({whole}) and for its halves ({halves}): it may be bought twice")
            .with("tag", Fill::own(whole.device_words()))
            .with("whole", bought.unwrap_or_default())
            .with("halves", halves.join(", "));
        out.push(row(Kind::ConnectorPartTwice, said, None));
    }
    out.extend(d.entries.iter().filter_map(cut_said).map(|said| row(Kind::CutTooLong, said, None)));
    // Nothing bought: the BOM leaves it out, so it shows here.
    if d.unbought {
        out.push(row(Kind::NoPart, Sentence::subject(Fill::own(d.row.tag.clone())), Some(Fix::ChoosePart(Owner::Device(c)))));
    }
    out
}

/// What entry `e` says when its cut is longer than the length it is sold in.
fn cut_said(e: &Entry) -> Option<Sentence> {
    let stock = e.stock.filter(|s| cuts::too_long(e.qty, *s))?;
    let what = e.description.clone().or_else(|| e.manufacturer_part_no.clone()).unwrap_or_else(|| "?".into());
    // A device's part is named with its tag, anything else with where it goes.
    let of = if e.is_item() { e.location.clone() } else { Some(e.device_words()) };
    let said = match of {
        Some(of) => Sentence::new("{what} on {of}: a cut of {cut} m is longer than its stock length, {stock} m").with("of", Fill::own(of)),
        None => Sentence::new("{what}: a cut of {cut} m is longer than its stock length, {stock} m"),
    };
    Some(said.with("what", Fill::own(what)).with("cut", e.qty.to_string()).with("stock", stock.to_string()))
}

/// The rows of entries that are no device's: a loose part's, or an enclosure's and its runs', on page `page`.
pub(super) fn item_rows(entries: &[Entry], page: Option<PageId>) -> Vec<Check> {
    let row = |e: &Entry, said| Check { kind: Kind::CutTooLong, page, at: None, object: object_of(e.owner), said, fix: None };
    entries.iter().filter_map(|e| Some(row(e, cut_said(e)?))).collect()
}

/// The rows of enclosure `e` and the runs `items` on it.
pub(super) fn panel_rows(doc: &Document, e: EnclosureId, items: &[ecad_model::PanelItemId], entries: &[Entry]) -> Vec<Check> {
    let page = crate::panel::page_of(doc, e);
    let mut out = item_rows(entries, page);
    let row = |(o, said)| Check { kind: Kind::NoPart, page, at: None, object: object_of(o), said, fix: Some(Fix::ChoosePart(o)) };
    out.extend(read::panel_unbought(doc, e, items).into_iter().map(row));
    out
}

/// Every part bought, by what makes it one part, with its supplier part number: one part number bought under two of them
/// is a row, found from the parts of the object that changed alone.
#[derive(Debug, Clone, Default)]
pub(super) struct Articles {
    parts: BTreeMap<PartKey, BTreeMap<EntrySort, (Option<String>, Option<String>)>>,
    of: BTreeMap<Owner, Vec<(PartKey, EntrySort)>>,
    /// The entry each row is kept under: the part's first.
    first: BTreeMap<PartKey, (Owner, u8)>,
}

impl Articles {
    /// `owner` buys `entries` now. The parts it touches go into `touched`.
    pub(super) fn set<'e>(&mut self, owner: Owner, entries: impl IntoIterator<Item = &'e Entry>, touched: &mut BTreeSet<PartKey>) {
        for (key, sort) in self.of.remove(&owner).unwrap_or_default() {
            if let Some(m) = self.parts.get_mut(&key) {
                m.remove(&sort);
                if m.is_empty() {
                    self.parts.remove(&key);
                }
            }
            touched.insert(key);
        }
        let mut of = Vec::new();
        for e in entries {
            let (key, sort) = (e.part_key(), e.sort());
            let article = e.supplier_part_no.clone().filter(|_| e.manufacturer_part_no.is_some());
            self.parts.entry(key.clone()).or_default().insert(sort.clone(), (article, e.manufacturer_part_no.clone()));
            touched.insert(key.clone());
            of.push((key, sort));
        }
        if !of.is_empty() {
            self.of.insert(owner, of);
        }
    }

    /// The rows of part `key`, each under the key it is kept by; the row it had before, taken away.
    pub(super) fn rows(&mut self, key: &PartKey) -> Vec<(Key, Vec<Check>)> {
        let mut out: Vec<(Key, Vec<Check>)> = self.first.remove(key).map(|(o, l)| (Key::Article(o, l), Vec::new())).into_iter().collect();
        if let Some(((_, _, owner, line), row)) = self.row(key) {
            out.retain(|(k, _)| *k != Key::Article(owner, line));
            out.push((Key::Article(owner, line), vec![row]));
            self.first.insert(key.clone(), (owner, line));
        }
        out
    }

    fn row(&self, key: &PartKey) -> Option<(EntrySort, Check)> {
        let entries = self.parts.get(key)?;
        let mut articles: BTreeMap<&str, usize> = BTreeMap::new();
        for a in entries.values().filter_map(|(a, _)| a.as_deref()) {
            *articles.entry(a).or_default() += 1;
        }
        if articles.len() < 2 {
            return None;
        }
        let (first, (_, pn)) = entries.first_key_value()?;
        let mut values: Vec<(&str, usize)> = articles.into_iter().collect();
        values.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let words: Vec<String> = values.iter().map(|(a, n)| format!("{a} ({n})")).collect();
        let said = if values.len() == 2 {
            Sentence::new("{pn} has two supplier part numbers: {articles}")
        } else {
            Sentence::new("{pn} has {n} supplier part numbers: {articles}").with("n", values.len())
        };
        let row = Check {
            kind: Kind::ArticleConflict,
            page: None,
            at: None,
            object: first.2.device().map_or(Object::None, Object::Device),
            said: said
                .with("pn", pn.clone().unwrap_or_default())
                .with("articles", words.join(", "))
                .counting(entries.keys().filter_map(|e| object_of(e.2).about()).collect()),
            fix: Some(Fix::UseArticle(first.2, first.3)),
        };
        Some((first.clone(), row))
    }
}

/// The objects whose rows here a change could change: named by each effect on the state before it and the state after.
#[derive(Debug, Clone, Default)]
pub(super) struct Scope {
    pub(super) devices: BTreeSet<DeviceId>,
    pub(super) loose: BTreeSet<LoosePartId>,
    pub(super) enclosures: BTreeSet<EnclosureId>,
    pub(super) cables: BTreeSet<CableId>,
    pub(super) wires: BTreeSet<WireId>,
    /// Pages whose location boxes changed.
    pub(super) boxes: BTreeSet<PageId>,
    /// Pages made, removed or given other fields.
    pub(super) pages: BTreeSet<PageId>,
    /// What every device, strip or wire inherits changed.
    pub(super) all_devices: bool,
    pub(super) all_strips: bool,
    pub(super) all_wires: bool,
    /// The project's details, and its lists of locations and functions.
    pub(super) designations: bool,
    /// The cable types' own values.
    pub(super) cable_types: bool,
    /// The symbol definitions embedded, or used by one object more or fewer: a built-in one that is older than the library's
    /// counts while something uses it.
    pub(super) definitions: BTreeSet<DefinitionId>,
    /// Which fields are required, and what they are called.
    pub(super) rules: bool,
    /// The nodes and slots ([`crate::plc::kept::touched`]).
    pub(super) plc: bool,
}

impl Scope {
    fn subject(&mut self, doc: &Document, s: Subject, page: PageId) {
        match s {
            Subject::Aid(a) if doc.aids().get(&a).is_some_and(|x| x.as_box().is_some()) => {
                self.boxes.insert(page);
            }
            Subject::Device(c) => {
                self.devices.insert(c);
            }
            Subject::Cable(k) => {
                self.cables.insert(k);
            }
            Subject::Aid(_) | Subject::Wire(_) | Subject::Route(_) => {}
        }
    }

    /// Add what `effect` reaches, looked up in `doc` (the state before it, then the state after).
    pub(super) fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        use crate::locations::designations::{Aspect, changed_entries, default_key, device_keys};
        match effect {
            Effect::Device { id, before, after } => {
                self.devices.insert(*id);
                let uses = [before, after].map(|d| d.and_then(|d| d.definition));
                if uses[0] != uses[1] {
                    self.definitions.extend(uses.into_iter().flatten());
                }
                // A sub-part and a slot in a node print their device's tag, and a sub-part with no function or location of
                // its own has its device's.
                if before.map(crate::locations::sub_parts_read) != after.map(crate::locations::sub_parts_read) {
                    self.devices.extend(doc.all_sub_parts_of(*id));
                    if crate::plc::edit::node_of(doc, *id).is_some() {
                        self.all_devices = true;
                    }
                }
            }
            Effect::DeviceDefinition { id, before, after } => {
                self.devices.insert(*id);
                self.definitions.extend(before.iter().chain(after.iter()));
            }
            Effect::Prop { object: ObjectRef::Device(id), .. } => {
                self.devices.insert(*id);
            }
            Effect::ConnectionPoint { before, after, .. } => {
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|t| t.device()));
            }
            Effect::Rep { before, after, .. } => {
                for r in before.iter().chain(after.iter()) {
                    self.subject(doc, r.subject, r.page);
                }
            }
            Effect::Item { id, before, after } => {
                let uses = [before, after].map(|i| match i.map(|i| &i.kind) {
                    Some(ecad_model::ItemKind::Symbol(s)) => Some(s.definition),
                    _ => None,
                });
                if uses[0] != uses[1] {
                    self.definitions.extend(uses.into_iter().flatten());
                }
                if let Some((_, r)) = doc.representation_of_item(*id) {
                    self.subject(doc, r.subject, r.page);
                }
            }
            Effect::Wire { id, before, after } => {
                self.wires.insert(*id);
                self.cables.extend(doc.cables_of(*id));
                // The runs of a busbar say how long it is.
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|w| w.busbar));
            }
            Effect::Prop { object: ObjectRef::Wire(id), .. } => {
                self.wires.insert(*id);
                self.cables.extend(doc.cables_of(*id));
            }
            Effect::Route { id, .. } => self.cables.extend(doc.cables_on_route(*id)),
            Effect::Cable { id, before, after } => {
                self.cables.insert(*id);
                self.wires.extend(before.iter().chain(after.iter()).flat_map(|c| c.cores.iter()).filter_map(|m| m.wire()));
            }
            Effect::LoosePart { id, .. } => {
                self.loose.insert(*id);
            }
            Effect::Enclosure { id, .. } => {
                self.enclosures.insert(*id);
            }
            Effect::PanelItem { before, after, .. } => {
                for it in before.iter().chain(after.iter()) {
                    self.enclosures.insert(it.enclosure);
                    self.devices.extend(it.busbar());
                }
            }
            Effect::Aid { id, before, after } => {
                if before.iter().chain(after.iter()).any(|a| a.as_box().is_some()) {
                    self.boxes.extend(doc.representations_of(Subject::Aid(*id)).map(|(_, r)| r.page));
                }
            }
            Effect::Page { id, before, after, index_before, index_after } => {
                self.pages.insert(*id);
                self.boxes.insert(*id);
                // The rows of an enclosure and its runs are on its layout page.
                self.enclosures.extend(before.iter().chain(after.iter()).filter_map(|p| p.kind.enclosure()));
                // Another place in the book: which of a device's symbols, a wire's lines and a strip's terminals comes first.
                if index_before.is_some() || index_after.is_some() {
                    for (_, r) in doc.representations_on(*id) {
                        self.subject(doc, r.subject, r.page);
                        if let Subject::Route(route) = r.subject {
                            self.cables.extend(doc.cables_on_route(route));
                        }
                    }
                }
            }
            Effect::Project { before, after } => {
                self.designations |= before.info != after.info;
                if default_key(before, Aspect::Location) != default_key(after, Aspect::Location) {
                    self.loose.extend(doc.loose_parts().keys().copied());
                }
            }
            // The boxes' rows read the branches of the locations; an entry's new tag reaches what stores it.
            Effect::Designation { .. } => {
                self.designations = true;
                self.boxes.extend(crate::reports::box_pages(doc));
                let changed: BTreeSet<String> = Aspect::ALL.into_iter().flat_map(|a| changed_entries(doc, effect, a)).collect();
                if !changed.is_empty() {
                    let named = doc.devices().iter().filter(|(_, d)| device_keys(d).iter().any(|(_, v)| changed.contains(v)));
                    self.devices.extend(named.map(|(c, _)| *c));
                    self.loose.extend(doc.loose_parts().keys().copied());
                    self.enclosures.extend(doc.enclosures().keys().copied());
                }
            }
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } => {
                use ecad_model::connectivity::wiring::NUMBER_CORES_KEY;
                use ecad_model::naming::keys::Area;
                self.all_wires |= key.raw == NUMBER_CORES_KEY;
                self.all_strips |= key.area == Area::TerminalBlock;
                // How a connector's halves, a sub-part and a slot in a node are named.
                self.all_devices |= key.area == Area::Connector || crate::devices::tags::names_by_device(key.raw);
            }
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Wire, .. } => self.all_wires = true,
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Cable, id, .. } => {
                self.cable_types = true;
                let users = crate::styles::cable::users(doc, id);
                // A core has its size and colour from it.
                self.wires.extend(users.iter().filter_map(|k| doc.cables().get(k)).flat_map(|c| c.cores.iter()).filter_map(|m| m.wire()));
                self.cables.extend(users);
            }
            // A gland type may be chosen for any cable.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Gland, .. } => self.cables.extend(doc.cables().keys().copied()),
            // A standard brings its own choice of all of these.
            Effect::Standard { .. } => {
                (self.rules, self.all_wires, self.all_strips, self.all_devices) = (true, true, true, true);
            }
            Effect::FieldRule { .. } => self.rules = true,
            Effect::Settings { before, after } => {
                self.rules |= before.fields != after.fields;
                self.all_strips |= before.strips != after.strips;
                self.all_wires |= before.wiring != after.wiring && before.rewired(after).is_none();
            }
            Effect::Definition { id, .. } => {
                self.definitions.insert(*id);
                self.devices.extend(doc.components_using(*id));
            }
            Effect::Prop { .. }
            | Effect::Layer { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Style { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::OutputSet
            | Effect::Report
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::Attachment { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => {}
        }
    }

    /// Add what `other`, a later change, reaches.
    pub(super) fn extend(&mut self, other: Scope) {
        self.devices.extend(other.devices);
        self.loose.extend(other.loose);
        self.enclosures.extend(other.enclosures);
        self.cables.extend(other.cables);
        self.wires.extend(other.wires);
        self.boxes.extend(other.boxes);
        self.pages.extend(other.pages);
        self.definitions.extend(other.definitions);
        for (mine, theirs) in [
            (&mut self.all_devices, other.all_devices),
            (&mut self.all_strips, other.all_strips),
            (&mut self.all_wires, other.all_wires),
            (&mut self.designations, other.designations),
            (&mut self.cable_types, other.cable_types),
            (&mut self.rules, other.rules),
            (&mut self.plc, other.plc),
        ] {
            *mine |= theirs;
        }
    }
}

impl Scope {
    /// A first build: every object, with the rules read.
    pub(super) fn build() -> Scope {
        Scope { rules: true, ..Scope::default() }
    }

    /// Every object of `doc`.
    pub(super) fn all(doc: &Document) -> Scope {
        Scope {
            devices: doc.devices().keys().copied().collect(),
            loose: doc.loose_parts().keys().copied().collect(),
            enclosures: doc.enclosures().keys().copied().collect(),
            cables: doc.cables().keys().copied().collect(),
            wires: BTreeSet::new(),
            boxes: doc.pages().keys().copied().collect(),
            pages: doc.pages().keys().copied().collect(),
            all_wires: true,
            designations: true,
            cable_types: true,
            definitions: doc.definitions().keys().copied().collect(),
            plc: true,
            ..Scope::default()
        }
    }
}

/// What the rows here that are about more than one object are worked out from, kept beside them.
#[derive(Debug, Clone, Default)]
pub(super) struct State {
    articles: Articles,
    blanks: Blanks,
    /// Each device's fuses with no insert, and its lines that are fuse inserts.
    fuses: BTreeMap<DeviceId, (usize, usize)>,
    /// The fuse terminals that are devices of their own.
    fuse_devices: BTreeSet<DeviceId>,
    /// Each strip's fuse positions with no rating.
    unrated: BTreeMap<DeviceId, usize>,
    /// The built-in symbols older than the library's.
    stale: BTreeSet<DefinitionId>,
    /// The potential of its net each wire's type was read at: its type, size and colours are read again when the wire
    /// changes or this does.
    read_at: BTreeMap<WireId, Option<ecad_model::PotentialId>>,
}

/// Keep `v` under `k`, or nothing where it says nothing.
fn keep<K: Ord, V: Default + PartialEq>(map: &mut BTreeMap<K, V>, k: K, v: V) {
    if v == V::default() {
        map.remove(&k);
    } else {
        map.insert(k, v);
    }
}

impl State {
    /// The rows that count over the project: one each, on the devices it counts. A built-in symbol has no row in a list.
    fn counts(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let mut count = |kind, n: usize, of: Counted, one: &'static str, many: &'static str, fix| {
            if n > 0 {
                let said = if n == 1 { Sentence::new(one) } else { Sentence::new(many).with("n", n) };
                out.push(project_row(kind, said.counting(of), fix));
            }
        };
        // Uncovered fuses count only once the project lists any fuse insert.
        let inserts = self.fuses.values().any(|(_, inserts)| *inserts > 0);
        let gaps = if inserts { self.fuses.values().map(|(gaps, _)| gaps).sum() } else { 0 };
        let open = self.fuses.iter().filter(|(_, (gaps, _))| *gaps > 0).map(|(d, _)| About::Device(*d)).collect();
        count(Kind::FuseNoInsert, gaps, open, "1 fuse has no insert", "{n} fuses have no insert", Fix::ShowReports);
        let devices = self.fuse_devices.len();
        let of = self.fuse_devices.iter().map(|d| About::Device(*d)).collect();
        count(
            Kind::FuseDevice,
            devices,
            of,
            "1 fuse terminal is a device of its own",
            "{n} fuse terminals are devices of their own",
            Fix::FuseDevices,
        );
        count(
            Kind::StarterOutOfDate,
            self.stale.len(),
            Counted::default(),
            "1 built-in symbol is older than the library's",
            "{n} built-in symbols are older than the library's",
            Fix::UpdateStarters,
        );
        let unrated = self.unrated.values().sum();
        let of = self.unrated.keys().map(|d| About::Device(*d)).collect();
        count(Kind::NoFuseRating, unrated, of, "1 fuse position has no rating", "{n} fuse positions have no rating", Fix::ShowReports);
        out
    }

    /// One row per required field some object leaves blank.
    fn required(&self) -> Vec<Check> {
        use ecad_model::objects::fields::Object as O;
        let row = |(f, said): (FieldId, Sentence)| {
            // Where the objects are listed: cables, the cable types, the project's details and lists, else the reports.
            let fix = match f.object() {
                O::Cable => Fix::ShowCables,
                O::CableType => Fix::OpenStandards(ecad_model::StyleCatalogue::Cable),
                O::Designation | O::Project => Fix::ShowDesignations,
                _ => Fix::ShowReports,
            };
            // The words name the field as the project calls it, so its own word tells the rows apart.
            project_row(Kind::RequiredBlank, said.also(f.word()), fix)
        };
        self.blanks.rows().into_iter().map(row).collect()
    }
}

impl super::kept::Checks {
    /// Read the objects in `scope` again, and the wires on `nets`; the PLC rows made from `plc`, with
    /// text measured in `m`.
    pub(super) fn read_bought(
        &mut self, doc: &Document, scope: Scope, nets: &BTreeSet<NetKey>, plc: &crate::plc::kept::Plc, m: &dyn ecad_model::look::Look,
    ) {
        use ecad_model::objects::fields::Object as O;
        let mut s = scope;
        let mut state = std::mem::take(&mut self.bought);
        if s.rules {
            s = Scope::all(doc);
            state.blanks = Blanks::new(doc);
        }
        if s.all_devices {
            s.devices.extend(doc.devices().keys().copied());
        }
        // A busbar bought in metres is as long as the devices it lies across, and the rail they are on, say.
        if !s.devices.is_empty() || !s.enclosures.is_empty() {
            s.devices.extend(crate::panel::laid_busbars(doc));
        }
        let mut parts = BTreeSet::new();
        let mut strips: BTreeSet<DeviceId> = BTreeSet::new();
        let mut cache = crate::locations::BoxCache::default();
        let wants_devices = state.blanks.wants(&[O::Device, O::Part, O::Connector]);
        for c in &s.devices {
            let d = read::device(doc, *c, &mut cache);
            state.articles.set(Owner::Device(*c), d.iter().flat_map(|d| &d.entries), &mut parts);
            keep(&mut state.fuses, *c, d.as_ref().map_or((0, 0), |d| (d.fuse_gaps, d.inserts)));
            if crate::terminal_strips::fuse_terminal_block_of(doc, *c).is_some() {
                state.fuse_devices.insert(*c);
            } else {
                state.fuse_devices.remove(c);
            }
            if wants_devices {
                state.blanks.set(Key::Bought(*c), d.as_ref().map(|d| blanks::of_device(doc, &d.row)).unwrap_or_default());
            }
            self.set(Key::Bought(*c), d.map(|d| device_rows(doc, *c, &d)).unwrap_or_default());
            if crate::terminal_strips::strip_of(doc, *c).is_some() {
                strips.insert(*c);
            } else {
                self.set(Key::Strip(*c), Vec::new());
                state.unrated.remove(c);
                state.blanks.set(Key::Strip(*c), Blank::new());
            }
        }
        let wants = state.blanks.wants(&[O::Item]);
        for id in &s.loose {
            let entries = read::loose(doc, *id);
            state.articles.set(Owner::Loose(*id), &entries, &mut parts);
            if wants {
                state.blanks.set(Key::Item(*id), doc.loose_parts().get(id).map(blanks::of_item).unwrap_or_default());
            }
            self.set(Key::Item(*id), item_rows(&entries, None));
        }
        if !s.enclosures.is_empty() {
            let runs = read::runs_by_enclosure(doc);
            let wants = state.blanks.wants(&[O::PanelPart]);
            for e in &s.enclosures {
                let items = runs.get(e).map(Vec::as_slice).unwrap_or_default();
                let own = read::enclosure(doc, *e).entry;
                let entries: Vec<Entry> = own.into_iter().chain(items.iter().filter_map(|i| read::panel_item(doc, *i).entry)).collect();
                state.articles.set(Owner::Enclosure(*e), &entries, &mut parts);
                if wants {
                    state.blanks.set(Key::Enclosure(*e), blanks::of_panel(doc, *e, items));
                }
                self.set(Key::Enclosure(*e), panel_rows(doc, *e, items, &entries));
            }
        }
        if s.all_strips {
            strips.extend(doc.devices().keys().filter(|c| crate::terminal_strips::strip_of(doc, **c).is_some()));
        }
        if !s.cables.is_empty() || !strips.is_empty() {
            let cx = PageCx::of(doc);
            let wants = state.blanks.wants(&[O::Cable]);
            let length = state.blanks.requires(FieldId::CableLength);
            let mut places = Places::new(doc);
            for k in &s.cables {
                let tag = doc.cables().get(k).and_then(|c| c.get("tag"));
                for g in read::glands(doc, *k) {
                    state.articles.set(Owner::Gland(*k, g.side), g.entry(doc, *k, tag, None).as_ref(), &mut parts);
                }
                for side in crate::cables::Side::BOTH.into_iter().filter(|side| !read::glands(doc, *k).any(|g| g.side == *side)) {
                    state.articles.set(Owner::Gland(*k, side), None, &mut parts);
                }
                if wants {
                    state.blanks.set(Key::Cores(*k), blanks::of_cable(doc, *k));
                }
                self.set(Key::Cores(*k), cable_rows(&mut places, *k, length, &cx));
            }
            let wants = state.blanks.wants(&[O::Strip]);
            let none = crate::reports::kept::ReportModels::default();
            for c in &strips {
                let d = crate::terminal_strips::strip_model::strip_data(doc, *c, &none, &cx);
                keep(&mut state.unrated, *c, d.no_rating);
                if wants {
                    state.blanks.set(Key::Strip(*c), blanks::of_strip(&d));
                }
                self.set(Key::Strip(*c), strip_rows(&d));
            }
        }
        if (!s.cables.is_empty() || s.cable_types) && state.blanks.wants(&[O::CableType]) {
            state.blanks.set(Key::Styles, blanks::of_cable_types(doc));
        }
        if state.blanks.wants(&[O::Wire]) {
            self.wires_read += read_wires(doc, &mut state, &s, nets);
        }
        for p in &s.boxes {
            self.set(Key::Boxes(*p), if doc.pages().contains_key(p) { box_rows(doc, *p) } else { Vec::new() });
        }
        if state.blanks.wants(&[O::Page]) {
            for p in &s.pages {
                state.blanks.set(Key::Page(*p), doc.pages().get(p).map(blanks::of_page).unwrap_or_default());
            }
        }
        if s.designations && state.blanks.wants(&[O::Designation, O::Project]) {
            state.blanks.set_together(Key::Project, blanks::of_project(doc));
        }
        for id in &s.definitions {
            if crate::symbols::out_of_date::stale_one(doc, *id).is_some() {
                state.stale.insert(*id);
            } else {
                state.stale.remove(id);
            }
        }
        if s.plc {
            state.blanks.set_together(Key::PlcProject, blanks::of_plc(plc));
            let rows = plc.group_rows(doc, m);
            let had: Vec<Key> = self.keys_in(Key::Plc(DeviceId(0))..=Key::Plc(DeviceId(u128::MAX))).collect();
            for k in had.into_iter().filter(|k| !matches!(k, Key::Plc(g) if rows.contains_key(g))) {
                self.set(k, Vec::new());
            }
            for (g, rows) in rows {
                self.set(Key::Plc(g), rows);
            }
            self.set(Key::PlcProject, plc.project_rows());
        }
        for part in &parts {
            for (key, rows) in state.articles.rows(part) {
                self.set(key, rows);
            }
        }
        self.set(Key::BoughtCounts, state.counts());
        self.set(Key::Required, state.required());
        self.bought = state;
    }
}

/// The blank fields of the wires in `s` and of every wire on `nets`: a wire's number and potential are its net's, worked
/// out once for all its wires. What a wire says itself is read for those in `s` and, on `nets`, where the net carries
/// another potential than when it was last read: a wire of no type of its own takes the potential's. How many were read.
fn read_wires(doc: &Document, state: &mut State, s: &Scope, nets: &BTreeSet<NetKey>) -> u64 {
    let State { blanks: out, read_at, .. } = state;
    let conn = doc.connectivity();
    for w in s.wires.iter().filter(|w| !doc.wires().contains_key(w)) {
        out.set(Key::Wire(*w), Blank::new());
        read_at.remove(w);
    }
    let nets: BTreeSet<NetKey> = if s.all_wires {
        conn.nets().map(|(id, _)| id).collect()
    } else {
        nets.iter().copied().chain(s.wires.iter().filter_map(|w| conn.net_of_conductor(*w))).collect()
    };
    if nets.is_empty() {
        return 0;
    }
    let draws = crate::styles::wire::WireDraws::new(doc);
    let mut read = 0;
    for (id, net) in nets.iter().filter_map(|id| Some((*id, conn.net(*id)?))) {
        let sides = ecad_model::connectivity::earthing::Sides::on(doc, id);
        let numbers: BTreeMap<WireId, String> = ecad_model::connectivity::wiring::shown_on(doc, net).into_iter().collect();
        let of = blanks::OfNet::of(doc, net);
        for w in &net.wires {
            let potential = sides.as_ref().and_then(|sides| sides.of_wire(*w)).or(of.potential);
            let same = !s.all_wires && !s.wires.contains(w) && read_at.get(w) == Some(&potential);
            let own = same.then(|| out.kept(Key::Wire(*w)));
            if own.is_none() {
                read += 1;
                read_at.insert(*w, potential);
            }
            out.set(Key::Wire(*w), blanks::of_wire(doc, &draws, *w, numbers.get(w).map(String::as_str), of, own.as_ref()));
        }
    }
    read
}
