//! Update from 3D: what taking a panel drawing file would do to an enclosure's panel, what a person is asked, and the one
//! step that does it.
//!
//! # Semantics
//! - [`plan`] compares and records nothing. Its [`Plan`] is what the window, an agent and the checks show: the changes
//!   taken from 3D without asking, the [`Question`]s with the answer each is preset to, the places that stay as ECAD has them, and what
//!   is left out. [`step`] makes the plan again from the document as it is and turns it and the answers into ops.
//! - **A place is compared three ways**: ECAD now, 3D now, and where the two last agreed. That is the file's `agreed` when 3D
//!   imported an export made after ECAD's last update, else the record's own `in_3d`. Changed in 3D only: 3D's is taken. In
//!   ECAD only: ECAD's stays, and is named. On both sides, or with no point of agreement: asked. Lengths within
//!   [`SAME_MM`] are the same.
//! - **A size, a part and what a run is made of** are asked about when 3D's value differs from ECAD's and is not the one
//!   `in_3d` holds, which was answered. A device's own value is preset, unless there is none or it is what 3D
//!   last said, so that only 3D changed it. A run is laid out in 3D, so 3D's is preset unless it was changed in ECAD since.
//! - **A picture is taken without a question**, whatever is answered of its device. One that is new on something that no change names is a
//!   line of its own, so that an update which only brings pictures does not look like nothing.
//! - A device ECAD holds is matched by its id. It is never made or deleted here, and its tag and location are ECAD's.
//! - A drawing taken already changes nothing by itself: the places ECAD keeps are offered again.
//! - The ids of a footprint and a page the step makes are worked out from what they are of, so the same drawing taken on two
//!   branches makes the same records.
//!
//! This module excludes reading the file ([`super::drawing_file`]), committing the step and keeping its views (the engine).

pub mod link;
pub(crate) mod rows;
mod step;
mod words;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::units::Mm;
use ecad_model::objects::devices::{DeviceType, PartText};
use ecad_model::objects::panel::in_3d::{DeviceIn3d, DrawingFingerprint, ItemIn3d, LeftOut, LinkTo3d, NameIn3d, OtherFace, WhyLeftOut};
use ecad_model::objects::panel::{CutOutShape, DeviceSize, Face, FacePt, PanelItemKind, PanelPlacement, Size2, TrunkingType};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{DeviceId, Document, Enclosure, EnclosureId, PanelItem, PanelItemId, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use rows::{picture_fits, reason, views};
pub use step::{Answers, Step, step};

use super::checks::{RunName, code, run_names};
use super::drawing_file::{
    CutOutPlace, DevicePlace, DrawingFile, DrawingText, Drawn, DrawnDevice, DrawnRun, DrawnRunKind, DrawnShape, LeftOutWhy, Origin, RunPlace, Stands,
};
use super::exchange::EnclosureFace;
use super::geometry::{SAME_MM, item_rect};
use crate::checks::{Fill, Sentence};
use crate::devices::tags::tag_words;
use crate::error::CmdError;

/// What a change or a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Thing {
    Enclosure,
    Device(DeviceId),
    /// A rail, a trunking run or a cut-out.
    Item(PanelItemId),
}

/// What of a thing differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// Where it is on the panel.
    Place,
    /// Whether it stays on the panel, though 3D does not have it there.
    Removal,
    /// Whether the run 3D has at the same place takes this one's.
    Replacement,
    /// A device's size, or the enclosure's outer size.
    Size,
    /// The maker's part number.
    Part,
    Length,
    Profile,
    /// A trunking run's width and depth.
    Section,
    Style,
    /// A cut-out's shape and size.
    Shape,
    Plate,
    Door,
}

/// Which question an answer is for: what it is about, by the first of the things it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestionId {
    pub of: Thing,
    pub what: What,
}

/// Whose word a question is settled by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// It stays as ECAD has it.
    Ecad,
    /// It becomes as 3D has it.
    In3d,
}

/// The heading a question stands under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// A value that differs.
    ToAccept,
    /// A place both sides changed.
    BothSides,
    /// On the panel in ECAD, and not in 3D.
    GoneFrom3d,
}

/// One question: a line of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: QuestionId,
    /// All it covers: the same change on the same part number is one question.
    pub of: Vec<Thing>,
    pub group: Group,
    /// What differs, ECAD's value first.
    pub said: Sentence,
    /// The answer unless another is given.
    pub preset: Answer,
}

/// A thing and what is said of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub of: Thing,
    pub said: Sentence,
}

/// What an update from 3D would do.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub enclosure: EnclosureId,
    /// The drawing it is of: an answer holds for this one only.
    pub drawing: DrawingFingerprint,
    /// The drawing was taken already: nothing in it is new.
    pub again: bool,
    /// The enclosure has no panel layout page yet: the step adds it.
    pub adds_page: bool,
    /// What becomes as in 3D without a question.
    pub changes: Vec<Line>,
    /// What is drawn otherwise and is in no change: a device on the panel, the plate or the door.
    pub pictures: Vec<Line>,
    pub questions: Vec<Question>,
    /// The places changed in ECAD only: they stay.
    pub stays: Vec<Line>,
    /// What 3D says that ECAD does not take, for information.
    pub notes: Vec<Line>,
    /// What is in 3D and not on the panel, or drawn plainer than asked.
    pub left_out: Vec<LeftOut>,
    /// What was decided of each difference; the step reads these.
    decided: BTreeMap<QuestionId, Decision>,
    /// What stands on the panel's two faces in 3D.
    found: Found,
}

impl Plan {
    /// Whether the step would change nothing, whatever the presets are answered with.
    pub fn is_nothing_new(&self) -> bool {
        self.again && self.changes.is_empty() && self.pictures.is_empty() && self.questions.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// 3D's, without a question.
    Take,
    /// Asked, and what it is preset to.
    Ask(Answer),
}

/// What of the file goes on the panel.
#[derive(Debug, Clone, Default, PartialEq)]
struct Found {
    devices: BTreeMap<DeviceId, Face>,
    runs: BTreeMap<PanelItemId, Face>,
    cut_outs: BTreeMap<PanelItemId, Face>,
    /// ECAD's run at the place of one that ECAD does not know, by the id 3D gives that one.
    twins: BTreeMap<PanelItemId, PanelItemId>,
}

/// Whether 3D's and ECAD's lengths are the same.
fn same(a: Mm, b: Mm) -> bool {
    (a.0 - b.0).abs() <= SAME_MM
}

fn same_pt(a: &FacePt, b: &FacePt) -> bool {
    same(a.x, b.x) && same(a.y, b.y)
}

/// Whether two widths and heights are the same to an update from 3D, and so to a picture that belongs to one of them.
pub fn same_front(a: &Size2, b: &Size2) -> bool {
    same(a.width, b.width) && same(a.height, b.height)
}

fn same_size(a: &DeviceSize, b: &DeviceSize) -> bool {
    same_front(&a.front(), &b.front()) && a.depth.zip(b.depth).map_or(a.depth == b.depth, |(a, b)| same(a, b))
}

fn same_shape(a: &CutOutShape, b: &CutOutShape) -> bool {
    matches!((a, b), (CutOutShape::Round { .. }, CutOutShape::Round { .. }) | (CutOutShape::Rect { .. }, CutOutShape::Rect { .. }))
        && same_front(&a.extent(), &b.extent())
}

/// A place that can be compared between the two programs.
trait Placed: Copy {
    fn same(&self, other: &Self) -> bool;
}

impl Placed for DevicePlace {
    fn same(&self, o: &Self) -> bool {
        (self.face, self.turn) == (o.face, o.turn) && same_pt(&self.at, &o.at)
    }
}

impl Placed for RunPlace {
    fn same(&self, o: &Self) -> bool {
        (self.face, self.axis) == (o.face, o.axis) && same_pt(&self.from, &o.from)
    }
}

impl Placed for CutOutPlace {
    fn same(&self, o: &Self) -> bool {
        self.face == o.face && same_pt(&self.at, &o.at)
    }
}

/// What came of comparing one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compared {
    Same,
    In3dOnly,
    EcadOnly,
    Both,
}

/// ECAD's place now, 3D's now, and where they last agreed.
fn compared<P: Placed>(ecad: P, in_3d: P, agreed: Option<P>) -> Compared {
    if ecad.same(&in_3d) {
        return Compared::Same;
    }
    match agreed {
        Some(a) if a.same(&ecad) => Compared::In3dOnly,
        Some(a) if a.same(&in_3d) => Compared::EcadOnly,
        _ => Compared::Both,
    }
}

/// `None` on a face the files have no word for ([`EnclosureFace::of`]).
fn device_place(p: &PanelPlacement) -> Option<DevicePlace> {
    Some(DevicePlace { face: EnclosureFace::of(p.face)?, at: p.at, turn: p.turn })
}

fn place_in_3d(d: &DeviceIn3d) -> Option<DevicePlace> {
    Some(DevicePlace { face: EnclosureFace::of(d.face)?, at: d.at, turn: d.turn })
}

/// A run's place, its length and what it is made of, as ECAD has it.
struct EcadRun<'a> {
    place: RunPlace,
    length: Mm,
    part_no: Option<&'a PartText>,
}

fn ecad_run(it: &PanelItem) -> Option<EcadRun<'_>> {
    match &it.kind {
        PanelItemKind::Rail { from, length, axis, part, .. } | PanelItemKind::Trunking { from, length, axis, part, .. } => Some(EcadRun {
            place: RunPlace { face: EnclosureFace::of(it.face)?, from: *from, axis: *axis },
            length: *length,
            part_no: part.manufacturer_part_no.as_ref(),
        }),
        PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    }
}

/// A run's place, length and part number as 3D last said them.
fn run_in_3d(i: &ItemIn3d) -> Option<(RunPlace, Mm, Option<&PartText>)> {
    match i {
        ItemIn3d::Rail { face, from, axis, length, part_no, .. } | ItemIn3d::Trunking { face, from, axis, length, part_no, .. } => {
            Some((RunPlace { face: EnclosureFace::of(*face)?, from: *from, axis: *axis }, *length, part_no.as_ref()))
        }
        ItemIn3d::CutOut { .. } => None,
    }
}

/// A text of the file as a record keeps a part's; `None` for one longer than a record holds.
fn part_text(t: &Option<DrawingText>) -> Option<PartText> {
    t.as_ref().and_then(|t| t.as_str().parse().ok())
}

/// The run of the file as an item's record of what 3D last said, on `face`. `trunking_type` is ECAD's own, kept while the file says no more than ECAD wrote. `None` for a
/// profile ECAD does not have.
fn run_said(r: &DrawnRun, face: Face, trunking_type: &TrunkingType) -> Option<ItemIn3d> {
    let RunPlace { from, axis, .. } = r.place;
    let (length, part_no) = (r.length, part_text(&r.part.manufacturer_part_no));
    Some(match r.kind {
        DrawnRunKind::Rail(profile) => ItemIn3d::Rail { face, from, axis, length, profile: profile?, part_no },
        DrawnRunKind::Trunking(s) => {
            ItemIn3d::Trunking { face, from, axis, length, width: r.width, depth: r.depth, trunking_type: trunking_type.said_in_file(s), part_no }
        }
    })
}

/// ECAD's own type of a trunking run, which stands for one 3D does not know; slotted for a new one.
fn type_of(it: Option<&PanelItem>) -> TrunkingType {
    match it.map(|i| &i.kind) {
        Some(PanelItemKind::Trunking { trunking_type, .. }) => trunking_type.clone(),
        _ => TrunkingType::Slotted,
    }
}

fn other_face(f: EnclosureFace) -> Option<OtherFace> {
    match f {
        EnclosureFace::Plate | EnclosureFace::Door => None,
        EnclosureFace::Left => Some(OtherFace::Left),
        EnclosureFace::Right => Some(OtherFace::Right),
        EnclosureFace::Top => Some(OtherFace::Top),
        EnclosureFace::Bottom => Some(OtherFace::Bottom),
    }
}

/// The positions and the pitch of a terminal strip whose width they give.
fn strip(doc: &Document, d: DeviceId) -> Option<(usize, Mm)> {
    let dev = doc.devices().get(&d)?;
    let pitch = dev.datasheet.pitch.filter(|_| matches!(dev.device_type, DeviceType::TerminalStrip(_)))?;
    Some((crate::terminal_strips::terminal_blocks::positions(doc, d).len().max(1), pitch))
}

/// Size `in_3d` of device `d` as ECAD would take it: a strip's width follows its positions, so that of `own` stands there.
fn size_to_take(doc: &Document, d: DeviceId, in_3d: DeviceSize, own: Option<DeviceSize>) -> DeviceSize {
    let width = own.filter(|_| strip(doc, d).is_some()).map_or(in_3d.width, |o| o.width);
    DeviceSize { width, ..in_3d }
}

/// What an update of enclosure `enclosure` of project `project` from `file` would do.
///
/// # Errors
/// No such enclosure; one detached from 3D; a file for another project or enclosure, or whose rail, trunking run or cut-out is something
/// else in ECAD.
pub fn plan(doc: &Document, project: ProjectId, enclosure: EnclosureId, file: &DrawingFile) -> Result<Plan, CmdError> {
    let enc = doc.enclosures().get(&enclosure).ok_or(CmdError::refused("No such enclosure."))?;
    if enc.in_3d.as_ref().is_some_and(|d| d.link == LinkTo3d::Detached) {
        return Err(CmdError::refused(format!("The panel of {} is detached from 3D. Choose Follow 3D again to update it.", code(doc, enc))));
    }
    file.check_for(doc, project, enclosure)?;
    let drawing = AssetHash::parse(&file.fingerprint.0).map(DrawingFingerprint);
    let drawing = drawing.ok_or_else(|| CmdError::refused("The drawing from 3D cannot be used: its fingerprint is not 64 hex digits."))?;
    let taken = enc.in_3d.as_ref().map(|d| d.taken);
    let mut c = Comparison {
        doc,
        enc,
        file,
        names: run_names(doc, enclosure),
        first: taken.is_none(),
        after_last_update: file.drawing_taken.as_ref().map(|t| &t.0) == taken.map(|t| t.0.hex()).as_ref(),
        has_door: enc.door.is_some(),
        plan: Plan {
            enclosure,
            drawing,
            again: taken == Some(drawing),
            adds_page: super::page_of(doc, enclosure).is_none(),
            changes: Vec::new(),
            pictures: Vec::new(),
            questions: Vec::new(),
            stays: Vec::new(),
            notes: Vec::new(),
            left_out: Vec::new(),
            decided: BTreeMap::new(),
            found: Found::default(),
        },
    };
    c.enclosure();
    c.file_left_out();
    c.runs();
    c.cut_outs();
    c.devices();
    c.gone_items();
    c.locations();
    c.pictures();
    Ok(c.done())
}

struct Comparison<'a> {
    doc: &'a Document,
    enc: &'a Enclosure,
    file: &'a DrawingFile,
    names: Vec<(PanelItemId, RunName)>,
    /// No drawing was ever taken.
    first: bool,
    /// The 3D design imported an export made after the last update, so its `agreed` places hold.
    after_last_update: bool,
    /// The panel has a door once the step is done.
    has_door: bool,
    plan: Plan,
}

/// Whether a difference that 3D's value makes was answered, and what it is preset to otherwise.
struct Preset {
    /// ECAD's value is the one 3D last gave.
    from_3d: bool,
    /// ECAD has no value.
    none: bool,
}

impl Comparison<'_> {
    fn decide(&mut self, of: Thing, what: What, d: Decision) {
        self.plan.decided.insert(QuestionId { of, what }, d);
    }

    fn change(&mut self, of: Thing, what: What, said: Sentence) {
        self.decide(of, what, Decision::Take);
        self.plan.changes.push(Line { of, said });
    }

    fn ask(&mut self, of: Thing, what: What, group: Group, preset: Answer, said: Sentence) {
        self.decide(of, what, Decision::Ask(preset));
        self.plan.questions.push(Question { id: QuestionId { of, what }, of: vec![of], group, said, preset });
    }

    /// Asks about a value; ECAD's own stays unless it is 3D's already or there is none.
    fn ask_value(&mut self, of: Thing, what: What, preset: &Preset, said: Sentence) {
        let answer = if preset.from_3d || preset.none { Answer::In3d } else { Answer::Ecad };
        self.ask(of, what, Group::ToAccept, answer, said);
    }

    fn leave_out(&mut self, name: &str, why: WhyLeftOut) {
        if let Ok(name) = name.parse::<NameIn3d>() {
            self.plan.left_out.push(LeftOut { name, why });
        }
    }

    /// The face of the panel that `face` is, or why nothing is placed there.
    fn on_panel(&self, face: EnclosureFace) -> Result<Face, WhyLeftOut> {
        match (face.placed_on(), other_face(face)) {
            (Some(Face::DoorOutside), _) if !self.has_door => Err(WhyLeftOut::OffFace),
            (Some(f), _) => Ok(f),
            (None, Some(o)) => Err(WhyLeftOut::OnFace(o)),
            (None, None) => Err(WhyLeftOut::OffFace),
        }
    }

    /// What comes of a place 3D gives, with ECAD's where it has one and where they last agreed.
    fn place<P: Placed>(&mut self, of: Thing, who: &Fill, ecad: Option<P>, in_3d: P, agreed: Option<P>, said: impl Fn(&Self, &P) -> Sentence) {
        let theirs = said(self, &in_3d);
        let Some(ecad) = ecad else {
            // Off the panel in ECAD since the drawing was taken: it comes back with a new drawing, not with the same one.
            if self.plan.again {
                self.ask(of, What::Place, Group::ToAccept, Answer::Ecad, words::off_the_panel(who, theirs));
            } else {
                self.change(of, What::Place, words::added(who, theirs));
            }
            return;
        };
        let ours = said(self, &ecad);
        match compared(ecad, in_3d, agreed) {
            Compared::Same => {}
            Compared::In3dOnly => self.change(of, What::Place, words::moved(who, ours, theirs)),
            Compared::EcadOnly if self.plan.again => {
                self.ask(of, What::Place, Group::BothSides, Answer::Ecad, words::two_places(who, ours, theirs));
            }
            Compared::EcadOnly => self.plan.stays.push(Line { of, said: words::stays(who, ours, theirs) }),
            Compared::Both => self.ask(of, What::Place, Group::BothSides, Answer::Ecad, words::two_places(who, ours, theirs)),
        }
    }

    /// The outer size, the plate and the door.
    fn enclosure(&mut self) {
        let (now, said) = (&self.file.enclosure, self.enc.in_3d.as_deref());
        let of = Thing::Enclosure;
        let (ours, theirs) = (self.enc.size, now.size);
        let alike = |a: &ecad_model::objects::panel::Size3, b: &ecad_model::objects::panel::Size3| {
            same_front(&a.front(), &b.front()) && same(a.depth, b.depth)
        };
        if !alike(&ours, &theirs) && !said.is_some_and(|s| alike(&s.size, &theirs)) {
            let preset = Preset { from_3d: said.is_some_and(|s| alike(&s.size, &ours)), none: false };
            let text = words::values(Fill::Word("the enclosure"), words::box_size(&ours), words::box_size(&theirs), now.size_from);
            self.ask_value(of, What::Size, &preset, text);
        }
        let (ours, theirs) = (self.enc.plate, now.plate.size);
        if !same_front(&ours, &theirs) && !said.is_some_and(|s| same_front(&s.plate.size, &theirs)) {
            let preset = Preset { from_3d: said.is_some_and(|s| same_front(&s.plate.size, &ours)), none: false };
            let text = words::values(Fill::Word("the plate"), words::front(&ours), words::front(&theirs), Origin::Measured);
            self.ask_value(of, What::Plate, &preset, text);
        }
        let Some(theirs) = now.door.map(|d| d.size) else { return };
        let was = said.and_then(|s| s.door).map(|d| d.size);
        match self.enc.door {
            // Taken off in ECAD since 3D gave it: it stays off.
            None if was.is_some() => {}
            None => {
                self.has_door = true;
                self.change(of, What::Door, words::added(&Fill::Word("the door"), words::front(&theirs)));
            }
            Some(ours) if !same_front(&ours, &theirs) && !was.is_some_and(|w| same_front(&w, &theirs)) => {
                let preset = Preset { from_3d: was.is_some_and(|w| same_front(&w, &ours)), none: false };
                let text = words::values(Fill::Word("the door"), words::front(&ours), words::front(&theirs), Origin::Measured);
                self.ask_value(of, What::Door, &preset, text);
            }
            Some(_) => {}
        }
    }

    /// What the 3D program itself left out.
    fn file_left_out(&mut self) {
        for l in &self.file.left_out {
            let why = match l.why {
                LeftOutWhy::NoDevice => WhyLeftOut::NoDevice,
                LeftOutWhy::OffFace(_) => WhyLeftOut::OffFace,
                LeftOutWhy::UsedTwice(_) => WhyLeftOut::UsedTwice,
                LeftOutWhy::BehindDoor(_) => WhyLeftOut::BehindDoor,
            };
            self.leave_out(l.name.as_str(), why);
        }
    }

    /// Whether ECAD has item `id` on a face the files have no word for: an update leaves it alone.
    fn is_elsewhere(&self, id: PanelItemId) -> bool {
        self.item(id).is_some_and(|it| EnclosureFace::of(it.face).is_none())
    }

    fn item(&self, id: PanelItemId) -> Option<&PanelItem> {
        self.doc.panel_items().get(&id)
    }

    /// Rail or trunking run `id` by its number; a run ECAD does not have by what it is.
    fn run_who(&self, id: PanelItemId, kind: DrawnRunKind) -> Fill {
        match (self.names.iter().find(|(r, _)| *r == id), kind) {
            (Some((_, n)), _) => n.lower().into(),
            (None, DrawnRunKind::Rail(_)) => Fill::Word("a rail"),
            (None, DrawnRunKind::Trunking(_)) => Fill::Word("a trunking run"),
        }
    }

    /// ECAD's run lying where 3D has run `r`, which ECAD does not know by its id: of the same kind and direction, not in the file by its
    /// own, and covering at least half of the shorter of the two.
    fn twin(&self, r: &DrawnRun, face: Face) -> Option<PanelItemId> {
        let known = |id: &PanelItemId| self.file.runs.contains_key(id) || self.plan.found.twins.values().any(|t| t == id);
        let there = item_rect(&step::run_kind(r, &TrunkingType::Slotted)?)?;
        let area = |r: &super::geometry::Rect| r.width() * r.height();
        self.doc.panel_items().iter().find_map(|(id, it)| {
            let alike = matches!(
                (&it.kind, r.kind),
                (PanelItemKind::Rail { .. }, DrawnRunKind::Rail(_)) | (PanelItemKind::Trunking { .. }, DrawnRunKind::Trunking(_))
            );
            if it.enclosure != self.plan.enclosure || it.face != face || !alike || known(id) || ecad_run(it)?.place.axis != r.place.axis {
                return None;
            }
            let here = item_rect(&it.kind)?;
            let (w, h) = (here.x1.min(there.x1) - here.x0.max(there.x0), here.y1.min(there.y1) - here.y0.max(there.y0));
            (w > 0.0 && h > 0.0 && w * h >= area(&here).min(area(&there)) / 2.0).then_some(*id)
        })
    }

    fn runs(&mut self) {
        for (id, r) in &self.file.runs {
            if self.is_elsewhere(*id) {
                continue;
            }
            let (who, known) = (self.run_who(*id, r.kind), self.item(*id).is_some());
            let name = words::run_left_out(&who, known, r);
            let face = match self.on_panel(r.place.face) {
                Ok(f) => f,
                Err(why) => {
                    self.leave_out(&name, why);
                    if known {
                        self.gone(Thing::Item(*id), &who, self.item(*id).is_some_and(|i| i.in_3d.is_some()));
                    }
                    continue;
                }
            };
            let Some(said) = run_said(r, face, &type_of(self.item(*id))) else {
                self.leave_out(&name, WhyLeftOut::UnknownProfile);
                continue;
            };
            self.plan.found.runs.insert(*id, face);
            let of = Thing::Item(*id);
            let Some(it) = self.doc.panel_items().get(id) else {
                if let Some(old) = self.twin(r, face) {
                    self.same_place(*id, old, r, &said);
                } else {
                    self.place(of, &who, None, r.place, None, Self::run_place);
                    self.unknown_style(of, &who, r);
                }
                continue;
            };
            let Some(ecad) = ecad_run(it) else { continue };
            let last = it.in_3d.as_ref().and_then(run_in_3d);
            let agreed = self.agreed(r.agreed, last.map(|l| l.0));
            self.place(of, &who, Some(ecad.place), r.place, agreed, Self::run_place);
            self.run_values(of, &who, it, r, &said);
        }
    }

    /// 3D's run `id` lies where ECAD's run `old` does. An answer to keep ECAD's is known by what 3D last said of `old`.
    fn same_place(&mut self, id: PanelItemId, old: PanelItemId, r: &DrawnRun, said: &ItemIn3d) {
        self.plan.found.twins.insert(id, old);
        let last = self.item(old).and_then(|i| i.in_3d.as_ref()).and_then(run_in_3d);
        let now = run_in_3d(said);
        let answered = last.zip(now).is_some_and(|((a, x, _), (b, y, _))| a.same(&b) && same(x, y));
        if !answered {
            let who = self.run_who(old, r.kind);
            self.ask(Thing::Item(old), What::Replacement, Group::ToAccept, Answer::In3d, words::replaced(&who, r.length));
        }
    }

    /// A new trunking run whose type 3D does not know is taken as slotted.
    fn unknown_style(&mut self, of: Thing, who: &Fill, r: &DrawnRun) {
        if r.kind == DrawnRunKind::Trunking(None) {
            self.plan.notes.push(Line { of, said: Sentence::new("{who}: its type is not known in 3D, taken as slotted").with("who", who.clone()) });
        }
    }

    /// Length, profile, section, type and part of a run both programs have.
    fn run_values(&mut self, of: Thing, who: &Fill, it: &PanelItem, r: &DrawnRun, said: &ItemIn3d) {
        let (Some(ecad), Some((_, length, part_no))) = (ecad_run(it), run_in_3d(said)) else { return };
        let last = it.in_3d.as_ref();
        let (was_length, was_part) = last.and_then(run_in_3d).map_or((None, None), |(_, l, p)| (Some(l), p));
        if !same(ecad.length, length) && !was_length.is_some_and(|w| same(w, length)) {
            let preset = Preset { from_3d: was_length.is_none_or(|w| same(w, ecad.length)), none: false };
            self.ask_value(of, What::Length, &preset, words::values(who.clone(), words::length(ecad.length), words::length(length), r.length_from));
        }
        match (&it.kind, said) {
            (PanelItemKind::Rail { profile: ours, .. }, ItemIn3d::Rail { profile: theirs, .. }) if ours != theirs => {
                let was = last.and_then(|l| if let ItemIn3d::Rail { profile, .. } = l { Some(*profile) } else { None });
                if was != Some(*theirs) {
                    let text = |p| Fill::from(super::profile_text(p));
                    let preset = Preset { from_3d: was.is_none_or(|w| w == *ours), none: false };
                    self.ask_value(of, What::Profile, &preset, words::values(who.clone(), text(*ours), text(*theirs), Origin::Measured));
                }
            }
            (
                PanelItemKind::Trunking { width, depth, trunking_type, .. },
                ItemIn3d::Trunking { width: their_width, depth: their_depth, trunking_type: their_type, .. },
            ) => {
                let was = last.and_then(|l| match l {
                    ItemIn3d::Trunking { width, depth, trunking_type, .. } => Some((Size2 { width: *width, height: *depth }, trunking_type)),
                    _ => None,
                });
                let (ours, theirs) = (Size2 { width: *width, height: *depth }, Size2 { width: *their_width, height: *their_depth });
                if !same_front(&ours, &theirs) && !was.is_some_and(|w| same_front(&w.0, &theirs)) {
                    let preset = Preset { from_3d: was.is_none_or(|w| same_front(&w.0, &ours)), none: false };
                    self.ask_value(
                        of,
                        What::Section,
                        &preset,
                        words::values(who.clone(), words::front(&ours), words::front(&theirs), Origin::Measured),
                    );
                }
                if trunking_type != their_type && was.map(|w| w.1.in_file()) != Some(their_type.in_file()) {
                    let preset = Preset { from_3d: was.is_none_or(|w| w.1 == trunking_type), none: false };
                    self.ask_value(
                        of,
                        What::Style,
                        &preset,
                        words::values(who.clone(), super::type_fill(trunking_type), super::type_fill(their_type), Origin::Measured),
                    );
                }
            }
            _ => {}
        }
        self.part(of, who, ecad.part_no, part_no, was_part);
    }

    /// A part number 3D gives that is not ECAD's.
    fn part(&mut self, of: Thing, who: &Fill, ours: Option<&PartText>, theirs: Option<&PartText>, was: Option<&PartText>) {
        let Some(theirs) = theirs.filter(|t| Some(*t) != ours && Some(*t) != was) else { return };
        let preset = Preset { from_3d: ours.is_some() && was == ours, none: ours.is_none() };
        self.ask_value(of, What::Part, &preset, words::parts(who, ours, theirs));
    }

    /// The last place the two programs agreed on.
    fn agreed<P>(&self, in_file: Option<P>, last: Option<P>) -> Option<P> {
        in_file.filter(|_| self.after_last_update).or(last)
    }

    fn cut_outs(&mut self) {
        for (id, c) in &self.file.cut_outs {
            if self.is_elsewhere(*id) {
                continue;
            }
            let (of, who) = (Thing::Item(*id), Fill::Word("a cut-out"));
            let ecad = self.doc.panel_items().get(id);
            let face = match self.on_panel(c.place.face) {
                Ok(f) => f,
                Err(why) => {
                    self.leave_out(&format!("cut-out {}", super::cut_out_text(&c.shape)), why);
                    if let Some(it) = ecad {
                        self.gone(of, &who, it.in_3d.is_some());
                    }
                    continue;
                }
            };
            self.plan.found.cut_outs.insert(*id, face);
            let Some((it, PanelItemKind::CutOut { at, shape })) = ecad.map(|it| (it, &it.kind)) else {
                self.place(of, &who, None, c.place, None, Self::cut_out_place);
                continue;
            };
            let last = it.in_3d.as_ref().and_then(|l| match l {
                ItemIn3d::CutOut { face, at, shape } => Some((CutOutPlace { face: EnclosureFace::of(*face)?, at: *at }, *shape)),
                _ => None,
            });
            let agreed = self.agreed(c.agreed, last.map(|l| l.0));
            let ecad = EnclosureFace::of(it.face).map(|face| CutOutPlace { face, at: *at });
            self.place(of, &who, ecad, c.place, agreed, Self::cut_out_place);
            if !same_shape(shape, &c.shape) && !last.is_some_and(|l| same_shape(&l.1, &c.shape)) {
                let preset = Preset { from_3d: last.is_none_or(|l| same_shape(&l.1, shape)), none: false };
                self.ask_value(of, What::Shape, &preset, words::values(who, words::shape(shape), words::shape(&c.shape), Origin::Measured));
            }
        }
    }

    fn devices(&mut self) {
        // One on two parts, or hidden behind the door it is on, is in the 3D design: its footprint stays as it is.
        let kept: BTreeSet<DeviceId> = (self.file.left_out.iter())
            .filter_map(|l| match l.why {
                LeftOutWhy::UsedTwice(d) | LeftOutWhy::BehindDoor(d) => Some(d),
                LeftOutWhy::NoDevice | LeftOutWhy::OffFace(_) => None,
            })
            .collect();
        for (id, d) in &self.file.devices {
            let id = *id;
            if !self.doc.devices().contains_key(&id) {
                if d.stands.is_some() {
                    self.leave_out(d.tag.as_ref().map_or("?", |t| t.as_str()), WhyLeftOut::NotInProject);
                }
                continue;
            }
            let tag = tag_words(self.doc, id);
            if super::enclosure_of(self.doc, id) != Some(self.plan.enclosure) {
                if d.stands.is_some() {
                    self.leave_out(&tag, WhyLeftOut::OtherEnclosure);
                }
                continue;
            }
            let ecad = self.on_page(id);
            // On a face the files have no word for: ECAD's alone, whatever 3D has.
            if ecad.as_ref().is_some_and(|p| device_place(p).is_none()) {
                continue;
            }
            let face = d.stands.as_ref().map(|s| (s, self.on_panel(s.place.face)));
            match face {
                Some((s, Ok(face))) => {
                    self.plan.found.devices.insert(id, face);
                    self.device(id, &tag, d, s, ecad.as_ref());
                }
                Some((_, Err(why))) => {
                    self.leave_out(&tag, why);
                    self.device_gone(id, tag, ecad.as_ref());
                }
                None if kept.contains(&id) => {}
                None => self.device_gone(id, tag, ecad.as_ref()),
            }
        }
    }

    /// The new pictures of what no change names.
    fn pictures(&mut self) {
        let mut found = Vec::new();
        let (now, was) = (&self.file.enclosure, self.enc.in_3d.as_deref());
        // A hole that is new or moved is said by its cut-out.
        let is_said = self.plan.changes.iter().any(|c| match c.of {
            Thing::Enclosure => true,
            Thing::Item(i) => self.plan.found.cut_outs.contains_key(&i),
            Thing::Device(_) => false,
        });
        let door = now.door.as_ref().filter(|_| self.enc.door.is_some()).map(|d| (d.view, was.and_then(|w| w.door).map(|d| d.view)));
        let sheets = [("the plate", Some((now.plate.view, was.map(|w| w.plate.view)))), ("the door", door)];
        for (name, _) in sheets.into_iter().filter(|(_, v)| !is_said && v.is_some_and(|(now, was)| Some(now) != was)) {
            found.push((Thing::Enclosure, Fill::Word(name)));
        }
        for id in self.plan.found.devices.keys() {
            let of = Thing::Device(*id);
            let Some(ecad) = self.on_page(*id) else { continue };
            let now = self.file.devices.get(id).and_then(|d| d.stands.as_ref()?.shape).map(|s| s.view);
            let was = ecad.in_3d.and_then(|d| d.shape).map(|s| s.picture.view);
            if now.is_some() && now != was && !self.plan.changes.iter().any(|c| c.of == of) {
                found.push((of, tag_words(self.doc, *id).into()));
            }
        }
        self.plan.pictures = found.into_iter().map(|(of, what)| Line { of, said: words::pictured(what) }).collect();
    }

    /// Device `id`'s footprint on this panel's page: one on another enclosure's page is none here.
    fn on_page(&self, id: DeviceId) -> Option<PanelPlacement> {
        let page = super::page_of(self.doc, self.plan.enclosure);
        let f = super::footprint_of(self.doc, id)?;
        (self.doc.representations().get(&f.rep).map(|r| r.page) == page).then_some(f.place)
    }

    fn device_gone(&mut self, id: DeviceId, tag: String, ecad: Option<&PanelPlacement>) {
        if let Some(p) = ecad {
            self.gone(Thing::Device(id), &tag.into(), p.in_3d.is_some());
        }
    }

    /// On the panel in ECAD and not in 3D. `held`: 3D had it when last asked. One it never had is asked about with the first drawing only:
    /// after that it is one that was kept, or that was put there in ECAD since.
    fn gone(&mut self, of: Thing, who: &Fill, held: bool) {
        if held || self.first {
            let preset = if held { Answer::In3d } else { Answer::Ecad };
            self.ask(of, What::Removal, Group::GoneFrom3d, preset, words::gone(who));
        }
    }

    fn device(&mut self, id: DeviceId, tag: &str, d: &DrawnDevice, s: &Stands, ecad: Option<&PanelPlacement>) {
        let (of, who) = (Thing::Device(id), Fill::from(tag));
        let last = ecad.and_then(|p| p.in_3d.as_deref());
        let agreed = self.agreed(d.agreed, last.and_then(place_in_3d));
        // The rail is said for the one place it belongs to.
        let rails = [ecad.and_then(|p| Some((device_place(p)?, p.rail))), Some((s.place, s.rail))];
        self.place(of, &who, ecad.and_then(device_place), s.place, agreed, |c, p| {
            let rail = rails.iter().flatten().find(|(q, _)| q == p).and_then(|(_, r)| *r);
            c.device_place(p, rail)
        });
        if let Some(shape) = &s.shape {
            self.shape(id, tag, shape, last);
        }
        let ours = self.doc.devices().get(&id).and_then(|d| d.main.as_ref()).and_then(|m| m.manufacturer_part_no.as_ref());
        self.part(of, &who, ours, part_text(&d.part.manufacturer_part_no).as_ref(), last.and_then(|l| l.part_no.as_ref()));
    }

    /// What 3D says of a device by its model. A stand-in says none of it.
    fn shape(&mut self, id: DeviceId, tag: &str, s: &DrawnShape, last: Option<&DeviceIn3d>) {
        let (of, who) = (Thing::Device(id), Fill::from(tag));
        if s.drawn == Drawn::TooHeavy {
            self.leave_out(tag, WhyLeftOut::TooHeavy);
        }
        let own = self.doc.devices().get(&id).and_then(|d| d.datasheet.size);
        let theirs = size_to_take(self.doc, id, s.size.into(), own);
        let was = last.and_then(|l| l.shape).map(|l| size_to_take(self.doc, id, l.size, own));
        if !own.is_some_and(|o| same_size(&o, &theirs)) && !was.is_some_and(|w| same_size(&w, &theirs)) {
            // A size with no depth lacks a value, when that is all that differs.
            let none = own.is_none_or(|o| o.depth.is_none() && same_front(&o.front(), &theirs.front()));
            let preset = Preset { from_3d: own.zip(was).is_some_and(|(o, w)| same_size(&o, &w)), none };
            let (ours, new) = (words::size(own, &theirs), words::size(Some(theirs), &own.unwrap_or(DeviceSize { depth: None, ..theirs })));
            self.ask_value(of, What::Size, &preset, words::values(who.clone(), ours, new, s.size_from));
        }
        if let Some((n, pitch)) = strip(self.doc, id)
            && (s.size.width.0 - n as f64 * pitch.0).abs() >= pitch.0 - SAME_MM
        {
            let said = Sentence::new("{who}: {n} positions are {ours} mm wide in ECAD, {theirs} mm in 3D");
            let said = said.with("who", who.clone()).with("n", n).with("ours", Fill::rounded(n as f64 * pitch.0));
            self.plan.notes.push(Line { of, said: said.with("theirs", Fill::rounded(s.size.width.0)) });
        }
    }

    /// The items 3D held when last asked and does not have now.
    fn gone_items(&mut self) {
        let (doc, here) = (self.doc, self.plan.enclosure);
        for (id, _) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == here && it.in_3d.is_some()) {
            let in_file = self.file.runs.contains_key(id) || self.file.cut_outs.contains_key(id);
            if in_file || self.is_elsewhere(*id) || self.plan.found.twins.values().any(|t| t == id) {
                continue;
            }
            let who = self.names.iter().find(|(r, _)| r == id).map_or(Fill::Word("a cut-out"), |(_, n)| n.lower().into());
            self.gone(Thing::Item(*id), &who, true);
        }
    }

    /// Whose location was renamed or changed in ECAD since the export: ECAD's stays. A renamed one is said once.
    fn locations(&mut self) {
        let mut renamed: Vec<(&str, String)> = Vec::new();
        let here = std::iter::once((Thing::Enclosure, &self.file.enclosure.location, Some(self.enc.location)));
        let of_devices = self.file.devices.iter().filter(|(id, _)| self.plan.found.devices.contains_key(id));
        let of_devices = of_devices.map(|(id, d)| (Thing::Device(*id), &d.location, crate::locations::location_id(self.doc, *id)));
        for (of, was, now) in here.chain(of_devices) {
            let Some(now) = now else { continue };
            let shown = self.doc.project().location_designation(now).unwrap_or_else(|| now.short());
            if shown == was.designation.as_str() {
                continue;
            }
            let said = match of {
                Thing::Device(d) if now != was.id => Sentence::new("{tag}: location {from} \u{2192} {to}").with("tag", tag_words(self.doc, d)),
                // One under a renamed location is not named beside it.
                _ if renamed.iter().any(|(from, to)| {
                    was.designation.as_str().strip_prefix(from).zip(shown.strip_prefix(to.as_str())).is_some_and(|(a, b)| a == b)
                }) =>
                {
                    continue;
                }
                _ => {
                    renamed.push((was.designation.as_str(), shown.clone()));
                    Sentence::new("Location renamed in ECAD since the export, {from} \u{2192} {to}")
                }
            };
            self.plan.notes.push(Line { of, said: said.with("from", was.designation.as_str()).with("to", shown) });
        }
    }

    fn face_or_rail(&self, face: EnclosureFace, rail: Option<PanelItemId>) -> Fill {
        match rail {
            Some(r) => self.run_who(r, DrawnRunKind::Rail(None)),
            None => words::face(face),
        }
    }

    fn device_place(&self, p: &DevicePlace, rail: Option<PanelItemId>) -> Sentence {
        words::device_at(self.face_or_rail(p.face, rail), &p.at, p.turn)
    }

    fn run_place(&self, p: &RunPlace) -> Sentence {
        words::run_at(words::face(p.face), &p.from, p.axis)
    }

    fn cut_out_place(&self, p: &CutOutPlace) -> Sentence {
        words::at(words::face(p.face), &p.at)
    }

    /// The plan, in the order a person reads: the same change on the same part number as one question.
    fn done(mut self) -> Plan {
        let part_of = |t: &Thing| match t {
            Thing::Device(d) => self.doc.devices().get(d).and_then(|x| x.main.as_ref()).filter(|m| m.manufacturer_part_no.is_some()),
            _ => None,
        };
        let name = |t: &Thing| match t {
            Thing::Enclosure => String::new(),
            Thing::Device(d) => tag_words(self.doc, *d),
            Thing::Item(i) => self.names.iter().find(|(r, _)| r == i).map_or_else(|| i.hex(), |(_, n)| n.lower().english()),
        };
        let by_name = |a: &Thing, b: &Thing| {
            let kind = |t: &Thing| match t {
                Thing::Enclosure => 0,
                Thing::Item(_) => 1,
                Thing::Device(_) => 2,
            };
            kind(a).cmp(&kind(b)).then_with(|| crate::locations::natural_cmp(&name(a), &name(b))).then(a.cmp(b))
        };
        self.plan.questions.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| by_name(&a.id.of, &b.id.of)).then(a.id.what.cmp(&b.id.what)));
        let mut out: Vec<Question> = Vec::new();
        for q in std::mem::take(&mut self.plan.questions) {
            let value = matches!(q.id.what, What::Size | What::Part);
            let part = part_of(&q.id.of).filter(|_| value);
            let same = part.and_then(|p| {
                let number = |x: &Question| part_of(&x.id.of).map(|m| (m.manufacturer(), m.manufacturer_part_no()));
                out.iter_mut().find(|x| {
                    (x.id.what, x.preset, number(x)) == (q.id.what, q.preset, Some((p.manufacturer(), p.manufacturer_part_no())))
                        && words::same_change(&x.said, &q.said)
                })
            });
            match same {
                Some(first) => first.of.extend(q.of),
                None => out.push(q),
            }
        }
        for q in out.iter_mut().filter(|q| q.of.len() > 1) {
            if let Some(p) = part_of(&q.id.of) {
                q.said = words::of_part(&q.said, p, q.of.len());
            }
        }
        for lines in [&mut self.plan.changes, &mut self.plan.pictures, &mut self.plan.stays, &mut self.plan.notes] {
            lines.sort_by(|a, b| by_name(&a.of, &b.of));
        }
        self.plan.questions = out;
        self.plan
    }
}
