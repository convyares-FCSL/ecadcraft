//! The one step of an update from 3D: the plan and its answers as ops, the part views to keep with them, and the closing line.
//!
//! # Semantics
//! - Each thing is worked out as it will be and compared with what it is: a thing that stays the same is in no op, so an update that
//!   moves one device records that device and the enclosure.
//! - `in_3d` becomes what this drawing says, whatever was answered: so an answer is not asked for again.
//! - A run that takes the place of ECAD's own takes its note, its part where 3D has none, and what refers to it: the
//!   footprints and busbars on it, dimensions measured from it and the detail pages of it.
//! - What 3D has of a fitted plate stays on it by the rule of a move by hand ([`stays_on`]), with the plate where the update leaves it: while
//!   its middle is over it.
//! - What 3D does not have goes with its rail or its fitted plate when 3D moved that, to another face too.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::book::Book;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::{DeviceIn3d, EnclosureIn3d, ItemIn3d, LinkTo3d, Picture, ShapeIn3d, SheetIn3d, WhyLeftOut};
use ecad_model::objects::panel::{Anchor, Crop, DeviceSize, Face, FacePt, PanelItemKind, PanelPlacement, QuarterTurn, Shows, Size2, TrunkingType};
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{
    DeviceId, Document, EnclosureId, Form, IdAllocator, Op, PageId, PageKind, PanelItem, PanelItemId, ProjectId, Representation, RepresentationId,
    Role, Subject,
};

use super::words::{self, Deed, Kind, Tally};
use super::{Answer, Decision, Plan, QuestionId, Thing, What};
use super::{
    Placed as _, device_place, ecad_run, new_picture, part_text, plan, plate_said, run_kind, run_said, same_size, shape_to_take, strip, type_of,
};
use crate::checks::Sentence;
use crate::devices::tags::tag_words;
use crate::error::CmdError;
use crate::pages::laid_out::ReportPages;
use crate::panel::checks::code;
use crate::panel::commands::{PanelPage, middle, plan_panel_page, shift, stamp_panel_page, stays_on};
use crate::panel::depth::goes_through;
use crate::panel::drawing_file::{DevicePlace, DrawingFile, DrawnCutOut, DrawnDevice, DrawnPart, DrawnRun, DrawnRunKind, DrawnShape, Stands};
use crate::panel::{Footprint, drilling_page_of, footprint_of, footprint_size, footprints, page_of};

/// The answers given; a question with none takes its preset.
pub type Answers = BTreeMap<QuestionId, Answer>;

/// An update from 3D, ready to be one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The step's name in the history.
    pub label: String,
    /// None when nothing changes.
    pub ops: Vec<Op>,
    /// Every part view the panel shows after it, by name: kept in the file before the step is committed. One that is there already is named
    /// too, so a lost one is put back.
    pub views: BTreeMap<AssetHash, String>,
    /// The closing line: `12 devices moved, 2 rails added`.
    pub said: Sentence,
}

/// The step that updates enclosure `enclosure` of project `project` from `file`, its questions settled by `answers`. `reports` gives the number
/// of the page it adds when the enclosure has none.
///
/// # Errors
/// As [`plan`]; an answer to a question this update does not ask.
pub fn step(
    doc: &Document, ids: &mut IdAllocator, project: ProjectId, enclosure: EnclosureId, file: &DrawingFile, answers: &Answers,
    reports: Option<&ReportPages>,
) -> Result<Step, CmdError> {
    let plan = plan(doc, project, enclosure, file)?;
    let enc = doc.enclosures().get(&enclosure).ok_or(CmdError::refused("No such enclosure."))?;
    if answers.keys().any(|a| !plan.questions.iter().any(|q| q.id == *a)) {
        return Err(CmdError::refused("An answer is to a question this update does not ask. Look at the update again."));
    }
    let mut settled: BTreeMap<QuestionId, bool> =
        plan.decided.iter().map(|(id, d)| (*id, matches!(d, Decision::Take | Decision::Ask(Answer::In3d)))).collect();
    for q in &plan.questions {
        let in_3d = answers.get(&q.id).copied().unwrap_or(q.preset) == Answer::In3d;
        settled.extend(q.of.iter().map(|of| (QuestionId { of: *of, what: q.id.what }, in_3d)));
    }
    let (page, add_page) = page(doc, ids, enclosure, reports)?;
    let mut d = Draft {
        doc,
        file,
        plan: &plan,
        settled,
        page,
        items: BTreeMap::new(),
        renamed: BTreeMap::new(),
        reps: Vec::new(),
        devices: Vec::new(),
        views: BTreeSet::new(),
        tally: Tally::default(),
    };
    // The plates first: what stands on one goes by where it is then.
    d.fitted_plates();
    d.removals();
    d.runs();
    d.cut_outs();
    d.carried();
    d.follow_replaced();
    d.placed(ids);
    d.other_footprints();
    let enclosure_op = d.enclosure(enclosure, enc);
    let mut ops: Vec<Op> = enclosure_op.into_iter().chain(add_page).collect();
    let (mut deleted, mut drillings) = (Vec::new(), Vec::new());
    for (id, after) in &d.items {
        match (doc.panel_items().get(id), after) {
            (None, Some(item)) => ops.push(Op::CreatePanelItem { id: *id, item: item.clone() }),
            (Some(before), Some(after)) if before != after => {
                ops.push(Op::ModifyPanelItem { id: *id, before: before.clone(), after: after.clone() });
            }
            (Some(item), None) => {
                deleted.push(Op::DeletePanelItem { id: *id, item: item.clone() });
                drillings.extend(drilling_page_of(doc, *id));
            }
            _ => {}
        }
    }
    ops.append(&mut d.reps);
    ops.extend(d.crops());
    ops.append(&mut d.devices);
    ops.append(&mut deleted);
    // The drilling drawing of a plate goes with it, as when it is deleted by hand; the project's only page stays.
    if let Some(first) = drillings.first() {
        let gone = crate::pages::commands::page_types::plan_deletepage(doc, &drillings, *first, &crate::pages::erase::erase_pages);
        ops.extend(gone.map(|g| g.ops).unwrap_or_default());
    }
    let not_placed = plan.left_out.iter().filter(|l| l.why != WhyLeftOut::TooHeavy).count();
    let said = match d.tally.said(not_placed) {
        _ if ops.is_empty() => Sentence::new("Nothing new from 3D"),
        Some(said) => said,
        None => Sentence::new("Nothing on the panel changed"),
    };
    let views = d.views.iter().filter_map(|h| Some((*h, file.views.get(h)?.canonical()))).collect();
    Ok(Step { label: format!("Update {} from 3D", code(doc, enc)), ops, views, said })
}

/// An id that is always the same for what `of` names, so that two branches taking one drawing make one record.
fn id_of(of: &str) -> u128 {
    let hash = ecad_file::schema::asset_hash(of.as_bytes());
    hash.iter().take(16).fold(0, |n, b| (n << 8) | u128::from(*b))
}

/// The enclosure's overview page, and the ops that add it when it has none, as New page does.
fn page(doc: &Document, ids: &mut IdAllocator, e: EnclosureId, reports: Option<&ReportPages>) -> Result<(PageId, Vec<Op>), CmdError> {
    use crate::pages::commands::sheets;
    if let Some(page) = page_of(doc, e) {
        return Ok((page, Vec::new()));
    }
    let location = doc.enclosures().get(&e).map(|enc| code(doc, enc)).unwrap_or_default();
    match plan_panel_page(doc, ids, &location, None, None)? {
        PanelPage::Open(page) => Ok((page, Vec::new())),
        PanelPage::New { mut ops, kind, page_type, title, .. } => {
            let book = Book::of(doc);
            let (folder, index, place) = sheets::new_page_at(doc, book, None, None)?;
            let number = sheets::next_number(doc, book, folder, place, reports);
            let mut page = ecad_model::Page::new(sheets::page_title(&title)?);
            page.number = Some(ecad_model::PageNo::parse(&number).ok_or(CmdError::refused(sheets::NUMBER_WORDS))?);
            page.folder = folder;
            let id = PageId(id_of(&format!("panel layout page of {}", e.hex())));
            let id = if doc.pages().contains_key(&id) { ids.fresh() } else { id };
            let mut add = vec![Op::AddPage { id, page, index }];
            stamp_panel_page(&mut add, kind, &page_type);
            ops.append(&mut add);
            Ok((id, ops))
        }
    }
}

/// `part` becomes the part 3D gives. What was said of the old number to order and look it up goes with it.
fn take_part(part: &mut PartLine, now: &DrawnPart) {
    let Some(number) = part_text(&now.manufacturer_part_no) else { return };
    if part.manufacturer_part_no.is_some() {
        (part.supplier_part_no, part.datasheet, part.link) = (None, None, None);
        part.pack_size = Default::default();
    }
    part.manufacturer_part_no = Some(number);
    if let Some(m) = part_text(&now.manufacturer) {
        part.manufacturer = Some(m);
    }
}

struct Draft<'a> {
    doc: &'a Document,
    file: &'a DrawingFile,
    plan: &'a Plan,
    /// Whether each difference becomes as in 3D.
    settled: BTreeMap<QuestionId, bool>,
    page: PageId,
    /// Each panel item touched, as it will be; `None` for one that goes.
    items: BTreeMap<PanelItemId, Option<PanelItem>>,
    /// The run that takes the place of ECAD's, by ECAD's.
    renamed: BTreeMap<PanelItemId, PanelItemId>,
    reps: Vec<Op>,
    devices: Vec<Op>,
    views: BTreeSet<AssetHash>,
    tally: Tally,
}

impl Draft<'_> {
    fn takes(&self, of: Thing, what: What) -> bool {
        self.settled.get(&QuestionId { of, what }).copied().unwrap_or(false)
    }

    /// Item `id` as it will be.
    fn item(&self, id: PanelItemId) -> Option<&PanelItem> {
        self.items.get(&id).map_or_else(|| self.doc.panel_items().get(&id), Option::as_ref)
    }

    fn count(&mut self, of: Thing, kind: &Kind) {
        let deeds: BTreeSet<Deed> = self.settled.iter().filter(|(q, yes)| q.of == of && **yes).map(|(q, _)| words::deed(q.what)).collect();
        for deed in deeds {
            self.tally.add(deed, kind.clone());
        }
        if self.plan.stays.iter().any(|l| l.of == of) {
            self.tally.add(Deed::Stays, kind.clone());
        }
    }

    fn fitted_plates(&mut self) {
        for id in &self.plan.found.fitted_plates {
            let Some(p) = self.file.fitted_plates.get(id) else { continue };
            let (of, said) = (Thing::Item(*id), plate_said(p));
            let Some(before) = self.doc.panel_items().get(id) else {
                if self.takes(of, What::Place) {
                    let part = PartLine {
                        manufacturer: part_text(&p.part.manufacturer),
                        manufacturer_part_no: part_text(&p.part.manufacturer_part_no),
                        ..PartLine::default()
                    };
                    let kind = PanelItemKind::FittedPlate { usage: p.usage, at: p.place.at, size: p.size, part };
                    self.new_item(*id, p.place.face, Some(kind), said);
                    self.tally.add(Deed::Placed, Kind::FittedPlate);
                }
                continue;
            };
            let mut after = PanelItem { in_3d: Some(said), ..before.clone() };
            if let PanelItemKind::FittedPlate { at, size, part, .. } = &mut after.kind {
                if self.takes(of, What::Place) {
                    (after.face, *at) = (p.place.face, p.place.at);
                }
                if self.takes(of, What::Size) {
                    *size = p.size;
                }
                if self.takes(of, What::Part) {
                    take_part(part, &p.part);
                }
            }
            self.count(of, &Kind::FittedPlate);
            self.items.insert(*id, Some(after));
        }
    }

    fn runs(&mut self) {
        for id in &self.plan.found.runs {
            let Some(r) = self.file.runs.get(id) else { continue };
            let kind = match r.kind {
                DrawnRunKind::Rail(_) => Kind::Rail,
                DrawnRunKind::Trunking(_) => Kind::Trunking,
            };
            let own = self.plan.found.twins.get(id).copied().unwrap_or(*id);
            let before = self.doc.panel_items().get(&own);
            let Some(said) = run_said(r, &type_of(before)) else { continue };
            let face = r.place.face;
            let Some(before) = before else {
                if self.takes(Thing::Item(*id), What::Place) {
                    self.new_item(*id, face, run_kind(r, &TrunkingType::Slotted), said);
                    self.tally.add(Deed::Placed, kind);
                }
                continue;
            };
            let mut after = PanelItem { in_3d: Some(said), ..before.clone() };
            if own == *id {
                self.count(Thing::Item(*id), &kind);
                run_becomes(&mut after, r, |what| self.takes(Thing::Item(*id), what));
                after.plate = self.plate_of(before, &after);
                self.items.insert(*id, Some(after));
            } else if self.takes(Thing::Item(own), What::Replacement) {
                self.count(Thing::Item(own), &kind);
                let part = crate::panel::run_part(&before.kind).is_none_or(|p| p.manufacturer_part_no.is_none());
                run_becomes(&mut after, r, |what| what != What::Part || part);
                after.plate = self.plate_of(before, &after);
                self.items.insert(*id, Some(after));
                self.items.insert(own, None);
                self.renamed.insert(own, *id);
            } else {
                after.plate = self.plate_of(before, &after);
                self.items.insert(own, Some(after));
            }
        }
    }

    /// The fitted plate that item `before` is on once it is `after`.
    fn plate_of(&self, before: &PanelItem, after: &PanelItem) -> Option<PanelItemId> {
        self.plate_after(before.plate, (before.face, middle(&before.kind)), (after.face, middle(&after.kind)))
    }

    /// The plate a thing on `plate` is on once its middle went from `was` to `now` and the plate to where it will be.
    fn plate_after(&self, plate: Option<PanelItemId>, was: (Face, FacePt), now: (Face, FacePt)) -> Option<PanelItemId> {
        plate.filter(|p| self.doc.panel_items().get(p).zip(self.item(*p)).is_some_and(|(before, after)| stays_on(before, after, was, now)))
    }

    /// Where fitted plate `plate` will be: its face, and how far it went on it. `None` for one that goes.
    fn plate_move(&self, plate: PanelItemId) -> Option<(Face, [f64; 2])> {
        let (before, after) = (self.doc.panel_items().get(&plate)?, self.item(plate)?);
        let (a, b) = (middle(&before.kind), middle(&after.kind));
        Some((after.face, [b.x.0 - a.x.0, b.y.0 - a.y.0]))
    }

    /// The rails, trunking runs and cut-outs that 3D does not have go with the fitted plate they are on.
    fn carried(&mut self) {
        let found = &self.plan.found;
        let in_3d = |id: &PanelItemId| found.runs.contains(id) || found.cut_outs.contains(id) || found.twins.values().any(|t| t == id);
        let mut moved = Vec::new();
        for (id, it) in self.doc.panel_items().iter().filter(|(id, _)| !in_3d(id)) {
            let (Some(plate), Some(mut after)) = (it.plate, self.item(*id).cloned()) else { continue };
            match self.plate_move(plate) {
                Some((face, by)) => {
                    after.face = face;
                    shift(&mut after.kind, by);
                }
                None => after.plate = None,
            }
            if after != *it {
                moved.push((*id, Some(after)));
            }
        }
        self.items.extend(moved);
    }

    fn new_item(&mut self, id: PanelItemId, face: Face, kind: Option<PanelItemKind>, said: ItemIn3d) {
        if let Some(kind) = kind {
            self.items.insert(id, Some(PanelItem { enclosure: self.plan.enclosure, face, kind, note: None, plate: None, in_3d: Some(said) }));
        }
    }

    fn cut_outs(&mut self) {
        for id in &self.plan.found.cut_outs {
            let Some(DrawnCutOut { place, shape, .. }) = self.file.cut_outs.get(id) else { continue };
            let said = ItemIn3d::CutOut { face: place.face, at: place.at, shape: *shape };
            let of = Thing::Item(*id);
            let Some(before) = self.doc.panel_items().get(id) else {
                if self.takes(of, What::Place) {
                    self.new_item(*id, place.face, Some(PanelItemKind::CutOut { at: place.at, shape: *shape }), said);
                    self.tally.add(Deed::Placed, Kind::CutOut);
                }
                continue;
            };
            let mut after = PanelItem { in_3d: Some(said), ..before.clone() };
            if let PanelItemKind::CutOut { at, shape: own } = &mut after.kind {
                if self.takes(of, What::Place) {
                    (after.face, *at) = (place.face, place.at);
                }
                if self.takes(of, What::Shape) {
                    *own = *shape;
                }
            }
            after.plate = self.plate_of(before, &after);
            self.count(of, &Kind::CutOut);
            self.items.insert(*id, Some(after));
        }
    }

    /// The panel items 3D does not have: taken off, or kept as ECAD's alone.
    fn removals(&mut self) {
        let gone: Vec<PanelItemId> = (self.settled.keys())
            .filter_map(|q| match (q.what, q.of) {
                (What::Removal, Thing::Item(id)) => Some(id),
                _ => None,
            })
            .collect();
        for id in gone {
            let Some(before) = self.doc.panel_items().get(&id) else { continue };
            let kind = match before.kind {
                PanelItemKind::Rail { .. } => Kind::Rail,
                PanelItemKind::Trunking { .. } => Kind::Trunking,
                PanelItemKind::FittedPlate { .. } => Kind::FittedPlate,
                _ => Kind::CutOut,
            };
            self.count(Thing::Item(id), &kind);
            let after = (!self.takes(Thing::Item(id), What::Removal)).then(|| PanelItem { in_3d: None, ..before.clone() });
            self.items.insert(id, after);
        }
    }

    /// Busbars and dimensions name the run that takes another's place; a busbar goes with its rail, to its face too.
    fn follow_replaced(&mut self) {
        let new = |i: &mut PanelItemId| self.renamed.get(i).map(|n| *i = *n);
        let mut changed = Vec::new();
        for (id, it) in self.doc.panel_items().iter().filter(|(_, it)| it.enclosure == self.plan.enclosure) {
            let mut after = it.clone();
            match &mut after.kind {
                PanelItemKind::Busbar { rail, .. } => {
                    new(rail);
                    let Some(rail) = self.item(*rail) else {
                        changed.push((*id, None));
                        continue;
                    };
                    after.face = rail.face;
                }
                PanelItemKind::Dimension { a, b, .. } => {
                    for anchor in [a, b] {
                        if let Anchor::Item { item, .. } = anchor {
                            new(item);
                        }
                    }
                }
                PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } => {
                    continue;
                }
            }
            if after != *it {
                changed.push((*id, Some(after)));
            }
        }
        self.items.extend(changed);
    }

    /// The detail pages of a rail whose place another takes.
    fn crops(&self) -> Vec<Op> {
        let new = |i: PanelItemId| self.renamed.get(&i).copied().unwrap_or(i);
        let mut ops = Vec::new();
        for id in crate::panel::pages_of(self.doc, self.plan.enclosure) {
            let Some(before) = self.doc.pages().get(&id) else { continue };
            let PageKind::PanelLayout { enclosure, scale, mut view } = before.kind else { continue };
            let Shows::Part { crop, .. } = &mut view.shows else { continue };
            *crop = match *crop {
                Crop::Rail(r) => Crop::Rail(new(r)),
                Crop::Rails { first, last } => Crop::Rails { first: new(first), last: new(last) },
                Crop::Rect { .. } => continue,
            };
            let after = ecad_model::Page { kind: PageKind::PanelLayout { enclosure, scale, view }, ..before.clone() };
            if after != *before {
                ops.push(Op::ModifyPage { id, before: before.clone(), after });
            }
        }
        ops
    }

    /// `rail` as a footprint on `face` can name it once the step is done.
    fn rail(&self, rail: Option<PanelItemId>, face: Face) -> Option<PanelItemId> {
        self.rail_now(rail?).filter(|(_, it)| it.face == face).map(|(r, _)| r)
    }

    /// Rail `r` as it will be, or the one that takes its place.
    fn rail_now(&self, r: PanelItemId) -> Option<(PanelItemId, &PanelItem)> {
        // One that ECAD keeps its own run for is that run.
        let r = self.plan.found.twins.get(&r).filter(|own| !self.renamed.contains_key(own)).copied().unwrap_or(r);
        let r = self.renamed.get(&r).copied().unwrap_or(r);
        self.item(r).filter(|it| it.is_rail() && it.enclosure == self.plan.enclosure).map(|it| (r, it))
    }

    /// Counts a new picture, of what nothing else is said of.
    fn count_picture(&mut self, of: Thing, kind: Kind, new: Deed) {
        if self.plan.pictures.iter().any(|l| l.of == of) && !self.settled.iter().any(|(q, yes)| q.of == of && *yes) {
            self.tally.add(new, kind);
        }
    }

    /// The devices 3D has on the panel.
    fn placed(&mut self, ids: &mut IdAllocator) {
        for id in &self.plan.found.devices {
            let Some((d, s)) = self.file.devices.get(id).and_then(|d| Some((d, d.stands.as_ref()?))) else { continue };
            let of = Thing::Device(*id);
            let kind = Kind::Device(tag_words(self.doc, *id));
            let had = footprint_of(self.doc, *id);
            let here = had.as_ref().filter(|f| self.doc.representations().get(&f.rep).is_some_and(|r| r.page == self.page));
            let taken = self.takes(of, What::Place);
            let (size, behind) = self.device(*id, d, s, here.filter(|_| !taken).map(|f| &f.place));
            if here.is_none() && !taken {
                continue;
            }
            let last = here.and_then(|f| f.place.in_3d.as_deref());
            let mut place = match here {
                Some(f) if !taken => {
                    let there = device_place(self.doc, *id, &f.place).same(&s.place);
                    let own = self.rail(f.place.rail, f.place.face);
                    PanelPlacement { rail: own.or_else(|| self.rail(s.rail, f.place.face).filter(|_| there)), ..f.place.clone() }
                }
                _ => {
                    let DevicePlace { face, at, turn } = s.place;
                    let place = PanelPlacement { face, at, turn, rail: self.rail(s.rail, face), plate: None, in_3d: None };
                    self.take_rail_at(*id, &place, size);
                    place
                }
            };
            // One on a rail names the rail alone.
            let was = here.map(|f| &f.place).filter(|_| place.rail.is_none());
            place.plate = was.and_then(|p| self.plate_after(p.plate, (p.face, p.at), (place.face, place.at)));
            let new = s.shape.and_then(|m| new_picture(&m, last));
            let in_3d = DeviceIn3d {
                face: s.place.face,
                at: s.place.at,
                turn: s.place.turn,
                part_no: part_text(&d.part.manufacturer_part_no),
                shape: s.shape.map(|m| {
                    let fits = self.fits(*id, d, &m, size, last);
                    let from_left = self.outline_from_left(*id, &m, (s.place.turn, fits), self.whole_depth(*id, size, behind, &place), last);
                    ShapeIn3d { size: m.size.into(), front: m.front, picture: Picture { view: m.view, fits }, from_left }
                }),
            };
            self.views.extend(in_3d.views());
            place.in_3d = Some(Box::new(in_3d));
            if here.is_none() {
                self.tally.add(Deed::Placed, kind);
            } else {
                self.count(of, &kind);
                if let Some(new) = new {
                    self.count_picture(of, kind, new);
                }
            }
            self.put(ids, *id, had.as_ref(), place);
        }
    }

    /// Where 3D has device `id` otherwise on its rail than ECAD says, what 3D has becomes the device's own: of a place taken from 3D
    /// nothing is then left that ECAD shows elsewhere. While nobody said where the rail is, `place` alone has it.
    fn take_rail_at(&mut self, id: DeviceId, place: &PanelPlacement, size: Option<DeviceSize>) {
        let (Some(said), Some(size)) = (self.doc.sheet_of(id).and_then(|s| s.rail_at), size) else { return };
        let Some(PanelItemKind::Rail { from, axis, .. }) = place.rail.and_then(|r| self.item(r)).map(|it| it.kind.clone()) else { return };
        if (axis == ecad_model::objects::panel::Axis::Vertical) != place.turn.is_sideways() {
            return;
        }
        let [x, y] = place.turn.up();
        let up = x * (place.at.x.0 - from.x.0) + y * (place.at.y.0 - from.y.0);
        let there = Mm(((size.height.0 / 2.0 - up) * 100.0).round() / 100.0);
        if !super::same(said, there) && there.0 > 0.0 && there.0 < size.height.0 {
            crate::devices::edit_planned(self.doc, &mut self.devices, id, |x| x.datasheet.rail_at = Some(there));
        }
    }

    /// Device `id`'s footprint at `place` on the panel's page.
    fn put(&mut self, ids: &mut IdAllocator, id: DeviceId, had: Option<&Footprint>, place: PanelPlacement) {
        let form = Form::Footprint(place);
        if let Some((rep, before)) = had.and_then(|f| Some((f.rep, self.doc.representations().get(&f.rep)?))) {
            let after = Representation { form, page: self.page, ..before.clone() };
            if after != *before {
                self.reps.push(Op::ModifyRepresentation { id: rep, before: before.clone(), after });
            }
            return;
        }
        let own = RepresentationId(id_of(&format!("footprint of {}", id.hex())));
        let rep_id = if self.doc.representations().contains_key(&own) { ids.fresh() } else { own };
        let rep = Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(id),
            page: self.page,
            form,
            role: Role::Footprint,
            items: Vec::new(),
            connection_points: Default::default(),
            locked: false,
            draws: Default::default(),
        };
        self.reps.push(Op::LinkRepresentation { id: rep_id, rep });
    }

    /// Device `id`'s size and part as settled; its size and its depth behind then. `kept` is its place when that stays as ECAD has it.
    fn device(&mut self, id: DeviceId, d: &DrawnDevice, s: &Stands, kept: Option<&PanelPlacement>) -> (Option<DeviceSize>, Option<Mm>) {
        let of = Thing::Device(id);
        let sheet = self.doc.sheet_of(id);
        let (own, own_behind) = (sheet.as_ref().and_then(|x| x.size), sheet.as_ref().and_then(|x| x.behind));
        let on = (s.place.face, s.rail.is_some());
        let taken = s.shape.filter(|_| self.takes(of, What::Size)).map(|m| shape_to_take(self.doc, id, m.size.into(), m.front, on, own));
        let size = taken.map(|t| t.0).or(own);
        // Where it does not go through, 3D's depth is all of it, and nothing is left to be behind.
        let behind = taken.map_or(own_behind, |t| t.1);
        let (size, behind) = match (s.shape, kept) {
            (Some(m), Some(p)) if self.takes(of, What::Size) => self.where_kept(id, m.size.into(), p, (size, behind)),
            _ => (size, behind),
        };
        let part = self.takes(of, What::Part);
        crate::devices::edit_planned(self.doc, &mut self.devices, id, |x| {
            // What stays as its symbol says it is not written on the device.
            if size != own {
                x.datasheet.size = size;
            }
            if behind != own_behind {
                x.datasheet.behind = behind;
            }
            if part {
                take_part(x.main.get_or_insert_with(|| Box::new(PartLine::one(None, None))), &d.part);
            }
        });
        (size, behind)
    }

    /// `taken`, the size and the depth behind of 3D for device `id`, as they are at `kept`, where ECAD keeps it. When it goes through its face in
    /// one program alone, 3D's parts are not those of this place: ECAD's stay when they add up to the depth in 3D, `in_3d`; else it is not split.
    fn where_kept(
        &self, id: DeviceId, in_3d: DeviceSize, kept: &PanelPlacement, taken: (Option<DeviceSize>, Option<Mm>),
    ) -> (Option<DeviceSize>, Option<Mm>) {
        let sheet = self.doc.sheet_of(id);
        let is_through = |face, on_rail| goes_through(sheet.as_ref().and_then(|x| x.mounting), face, on_rail);
        let here = is_through(kept.face, kept.rail.is_some());
        let there = self.file.devices.get(&id).and_then(|d| d.stands.as_ref()).is_some_and(|s| is_through(s.place.face, s.rail.is_some()));
        if here == there {
            return taken;
        }
        let own = sheet.as_ref().and_then(|x| Some((x.size?.depth?, x.behind?)));
        let split = own.filter(|(front, behind)| here && in_3d.depth.is_some_and(|d| super::same(Mm(front.0 + behind.0), d)));
        let depth = split.map(|(front, _)| front).or(in_3d.depth);
        (taken.0.map(|z| DeviceSize { depth, ..z }), split.map(|(_, behind)| behind))
    }

    /// ECAD's front of device `id` that its picture belongs to: a strip's is that of the export its part was made from, since positions may
    /// have been added since. Any other's is its size after the step; a picture that is the same as before belongs to what it did.
    fn fits(&self, id: DeviceId, d: &DrawnDevice, s: &DrawnShape, size: Option<DeviceSize>, last: Option<&DeviceIn3d>) -> Size2 {
        if let Some((n, pitch)) = strip(self.doc, id) {
            let now = size.map(|z| Size2 { width: Mm(n as f64 * pitch.0), height: z.height });
            return d.exported_size.map(|z| z.front()).or(now).unwrap_or(footprint_size(self.doc, id).size);
        }
        let same_picture =
            |l: &ShapeIn3d| l.picture.view == s.view && same_size(&l.size, &s.size.into()) && !self.takes(Thing::Device(id), What::Size);
        if let Some(l) = last.and_then(|l| l.shape).filter(same_picture) {
            return l.picture.fits;
        }
        size.map_or_else(|| footprint_size(self.doc, id).size, |z| z.front())
    }

    /// How deep ECAD has device `id` at `place`, what is behind its face too; `None` while some of it is blank.
    fn whole_depth(&self, id: DeviceId, size: Option<DeviceSize>, behind: Option<Mm>, place: &PanelPlacement) -> Option<Mm> {
        let front = size?.depth?;
        let mounting = self.doc.sheet_of(id).and_then(|x| x.mounting);
        let behind = if goes_through(mounting, place.face, place.rail.is_some()) { behind? } else { Mm(0.0) };
        Some(Mm(front.0 + behind.0))
    }

    /// The outline from the left of device `id`, which stands turned by `turn` and whose picture from the front belongs to `front`. It
    /// belongs to ECAD's whole depth `deep` by the rule of [`Self::fits`]; while that is blank, to the depth in 3D.
    fn outline_from_left(
        &self, id: DeviceId, m: &DrawnShape, (turn, front): (QuarterTurn, Size2), deep: Option<Mm>, last: Option<&DeviceIn3d>,
    ) -> Option<Picture> {
        let view = m.from_left?;
        let is_settled = self.takes(Thing::Device(id), What::Size);
        let was = last.and_then(|l| l.shape).filter(|l| !is_settled && same_size(&l.size, &m.size.into())).and_then(|l| l.from_left);
        if let Some(same) = was.filter(|p| p.view == view) {
            return Some(same);
        }
        let height = if turn.is_sideways() { front.width } else { front.height };
        Some(Picture { view, fits: Size2 { width: deep.unwrap_or(m.size.depth), height } })
    }

    /// The footprints 3D does not have on the panel: taken off, or kept, with the rail or the fitted plate they are on.
    fn other_footprints(&mut self) {
        for f in footprints(self.doc, self.plan.enclosure) {
            if self.plan.found.devices.contains(&f.device) {
                continue;
            }
            let Some(before) = self.doc.representations().get(&f.rep) else { continue };
            let of = Thing::Device(f.device);
            let removal = self.settled.get(&QuestionId { of, what: What::Removal }).copied();
            if removal == Some(true) {
                self.tally.add(Deed::TakenOff, Kind::Device(tag_words(self.doc, f.device)));
                self.reps.push(Op::UnlinkRepresentation { id: f.rep, rep: before.clone() });
                continue;
            }
            let mut place = self.with_its_carrier(f.device, &f.place);
            if removal.is_some() {
                place.in_3d = None;
            }
            let after = Representation { form: Form::Footprint(place), ..before.clone() };
            if after != *before {
                self.reps.push(Op::ModifyRepresentation { id: f.rep, before: before.clone(), after });
            }
        }
    }

    /// A footprint as it will be when what it is on moves or goes.
    fn with_its_carrier(&self, d: DeviceId, place: &PanelPlacement) -> PanelPlacement {
        let mut out = place.clone();
        if let Some(rail) = place.rail {
            let now = self.rail_now(rail);
            out.rail = now.map(|(r, _)| r);
            match now {
                Some((_, it)) => (out.face, out.at) = (it.face, self.with_its_rail(place, rail, it)),
                // With no rail it stays where it is seen.
                None => out.at = self.doc.middle_of(d, place),
            }
        } else if let Some(plate) = place.plate {
            match self.plate_move(plate) {
                Some((face, by)) => (out.face, out.at) = (face, FacePt::new(place.at.x.0 + by[0], place.at.y.0 + by[1])),
                None => out.plate = None,
            }
        }
        out
    }

    /// Where a footprint on rail `rail`, which will be as `now`, goes. A rail cut to another length slid under its devices: they follow it
    /// across only.
    fn with_its_rail(&self, place: &PanelPlacement, rail: PanelItemId, now: &PanelItem) -> FacePt {
        let run = |it: &PanelItem| ecad_run(it).map(|r| (r.place, r.length));
        let old = self.doc.panel_items().get(&rail).and_then(run);
        let (Some((a, before)), Some((b, after))) = (old, run(now)) else { return place.at };
        if a.axis != b.axis {
            return place.at;
        }
        let (dx, dy) = (b.from.x.0 - a.from.x.0, b.from.y.0 - a.from.y.0);
        let whole = super::same(before, after);
        let (dx, dy) = match a.axis {
            ecad_model::objects::panel::Axis::Horizontal => (if whole { dx } else { 0.0 }, dy),
            ecad_model::objects::panel::Axis::Vertical => (dx, if whole { dy } else { 0.0 }),
        };
        FacePt::new(place.at.x.0 + dx, place.at.y.0 + dy)
    }

    fn enclosure(&mut self, id: EnclosureId, before: &ecad_model::Enclosure) -> Option<Op> {
        let now = &self.file.enclosure;
        let of = Thing::Enclosure;
        let mut after = before.clone();
        if self.takes(of, What::Size) {
            after.size = now.size;
        }
        if self.takes(of, What::Plate) {
            after.plate = now.plate.size;
        }
        if self.takes(of, What::Door) {
            after.door = now.door.map(|d| d.size);
        }
        if self.takes(of, What::Room) {
            after.room = now.room;
        }
        self.count(of, &Kind::Enclosure);
        // Of the plate or the door it is said only when nothing else is.
        if self.tally.said(0).is_none() {
            self.count_picture(of, Kind::Enclosure, Deed::Pictured);
        }
        let sheet = |f: &crate::panel::drawing_file::DrawnFace| SheetIn3d { size: f.size, view: f.view };
        let said = EnclosureIn3d {
            link: LinkTo3d::Follows,
            taken: self.plan.drawing,
            size: now.size,
            room: now.room,
            plate: sheet(&now.plate),
            door: now.door.as_ref().map(sheet),
            left_out: self.plan.left_out.clone(),
        };
        self.views.extend(said.views());
        after.in_3d = Some(Box::new(said));
        (after != *before).then(|| Op::ModifyEnclosure { id, before: before.clone(), after })
    }
}

/// What of panel item `it` becomes as run `r` is, where `takes` says so.
fn run_becomes(it: &mut PanelItem, r: &DrawnRun, takes: impl Fn(What) -> bool) {
    if takes(What::Place) {
        it.face = r.place.face;
    }
    match &mut it.kind {
        PanelItemKind::Rail { from, axis, length, profile, part } => {
            if takes(What::Place) {
                (*from, *axis) = (r.place.from, r.place.axis);
            }
            if takes(What::Length) {
                *length = r.length;
            }
            if let DrawnRunKind::Rail(Some(p)) = r.kind
                && takes(What::Profile)
            {
                *profile = p;
            }
            if takes(What::Part) {
                take_part(part, &r.part);
            }
        }
        PanelItemKind::Trunking { from, axis, length, width, depth, trunking_type, part, .. } => {
            if takes(What::Place) {
                (*from, *axis) = (r.place.from, r.place.axis);
            }
            if takes(What::Length) {
                *length = r.length;
            }
            if takes(What::Section) {
                (*width, *depth) = (r.width, r.depth);
            }
            if let DrawnRunKind::Trunking(Some(t)) = &r.kind
                && takes(What::Style)
            {
                *trunking_type = t.clone();
            }
            if takes(What::Part) {
                take_part(part, &r.part);
            }
        }
        PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
    }
}
