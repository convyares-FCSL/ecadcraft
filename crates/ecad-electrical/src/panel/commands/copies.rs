//! `panelcopy` makes one more of what is on a panel, and `panelarray` rows and columns of it.
//!
//! # Semantics
//! - A copy of a rail, trunking run or cut-out is one like any other: its sizes, part and note are its own from then on,
//!   and the BOM counts it. A copied rail comes without the devices on it.
//! - A device on a panel is the one real device, so its copy is a **new device**: of its type, with its part and the next
//!   free tag (as `ecadduplicate` makes one), standing where it was put and on no schematic page yet.
//! - A dimension and a busbar are not copied: each is between two things that stay where they are.
//! - Copies that end up off the face or over something are listed by Checks, as anything moved there is.

use ecad_model::objects::panel::{Face, FacePt, PanelPlacement};
use ecad_model::{DeviceId, Document, Form, Noun, Op, PanelItem, PanelItemId, PanelItemKind, Representation, RepresentationId, Role, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::footprints::{device_of, enclosure_of_page, landing, tag};
use super::items::item_name;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::checks::code;
use crate::panel::footprint_of;

/// The most rows, and the most columns, of one array.
pub const MAX_ACROSS: u16 = 100;

/// `at` moved by `by` millimetres.
fn moved(at: FacePt, by: [f64; 2]) -> FacePt {
    FacePt::new(at.x.0 + by[0], at.y.0 + by[1])
}

/// Why an item of `kind` is not copied; `None` for one that is.
pub fn not_copied(kind: &PanelItemKind) -> Option<&'static str> {
    match kind {
        PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. } => None,
        PanelItemKind::Dimension { .. } => Some("A dimension is between two things on the panel: draw another."),
        PanelItemKind::Busbar { .. } => Some("A busbar is across its own devices: lay another across the other devices."),
    }
}

/// `it` once more, `by` millimetres away on `face`; the refusal of an item that is not copied.
fn copy_of(doc: &Document, it: &PanelItem, by: [f64; 2], face: Face) -> Result<PanelItem, CmdError> {
    if let Some(why) = not_copied(&it.kind) {
        return Err(CmdError::refused(why));
    }
    // What 3D said is of the first one.
    let mut copy = PanelItem { face, in_3d: None, ..it.clone() };
    match &mut copy.kind {
        PanelItemKind::Rail { from, .. } | PanelItemKind::Trunking { from, .. } => *from = moved(*from, by),
        PanelItemKind::CutOut { at, .. } => *at = moved(*at, by),
        PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
    }
    super::has_face(doc, copy.enclosure, face)?;
    match copy.problem() {
        Some(why) => Err(CmdError::refused(format!("It cannot be so: {why}."))),
        None => Ok(copy),
    }
}

/// Copies a rail, trunking run, cut-out or device on a panel (`{item | device, by, face?}`). One transaction.
///
/// `by` is `[dx, dy]` in mm from the first one to its copy; `face` puts the copy on that face. A rail, trunking run or
/// cut-out is copied with its sizes, part and note, a rail without the devices on it. A device's copy is a new device of
/// the same type, with its part and the next free tag, on no schematic page yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelcopyParams {
    /// The rail, trunking run or cut-out to copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The device to make another of: a tag or an ID. It is on the panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// How far the copy is from the first one, `[dx, dy]` in mm.
    pub by: [f64; 2],
    /// The face the copy goes on; the first one's unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
}

/// What `panelcopy` and `panelarray` answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PanelcopyReply {
    /// The copies of a rail, trunking run or cut-out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<PanelItemId>,
    /// The new device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// Its footprint on the panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<RepresentationId>,
    /// What was done, in words.
    pub message: String,
}
impl Reply for PanelcopyReply {}

/// `panelcopy`: one more of what is on a panel.
pub enum Panelcopy {}
impl Request for Panelcopy {
    const ID: &'static str = "panelcopy";
    type Params = PanelcopyParams;
    type Reply = PanelcopyReply;
}

/// The enclosure of `it` as its code, and the words of `it`.
fn words(doc: &Document, id: PanelItemId, it: &PanelItem) -> (String, String) {
    let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
    (cp, item_name(doc, id, it))
}

fn copy_item(p: &PanelcopyParams, id: PanelItemId, cx: &mut Cx<'_>) -> Result<Outcome<PanelcopyReply>, CmdError> {
    let it = cx.doc.panel_items().get(&id).ok_or(CmdError::NotFound(Noun::Object))?;
    let copy = copy_of(cx.doc, it, p.by, p.face.unwrap_or(it.face))?;
    let (cp, name) = words(cx.doc, id, it);
    let new: PanelItemId = cx.ids.fresh();
    let message = format!("Copied the {name} on {cp}.");
    let reply = PanelcopyReply { items: vec![new], device: None, footprint: None, message };
    Ok(Outcome::edit(format!("Copy {name} on {cp}"), vec![Op::CreatePanelItem { id: new, item: copy }], reply).echo_message())
}

fn copy_device(p: &PanelcopyParams, typed: &str, cx: &mut Cx<'_>) -> Result<Outcome<PanelcopyReply>, CmdError> {
    let doc = cx.doc;
    let d = device_of(doc, typed)?;
    let first = tag(doc, d);
    let f = footprint_of(doc, d).ok_or_else(|| CmdError::refused(format!("{first} is not on the panel.")))?;
    let drawn = doc.representations().get(&f.rep).ok_or(CmdError::NotFound(Noun::Object))?;
    let (e, _) = enclosure_of_page(doc, drawn.page)?;
    let face = p.face.unwrap_or(f.place.face);
    super::has_face(doc, e, face)?;
    // What 3D said is of the first one.
    let place = PanelPlacement { in_3d: None, ..landing(doc, e, &f, p.by, Some(face)) };
    if !place.is_valid() {
        return Err(CmdError::refused("A footprint's centre must be within 100 m."));
    }
    let (mut ops, new) = crate::devices::commands::duplicate::another(cx.ledger, cx.ids, cx.tag_high, d)?;
    let rep: RepresentationId = cx.ids.fresh();
    let copy = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Device(new),
        page: drawn.page,
        form: Form::Footprint(place),
        role: Role::Footprint,
        items: Vec::new(),
        connection_points: Default::default(),
        locked: false,
    };
    ops.push(Op::LinkRepresentation { id: rep, rep: copy });
    let label = format!("Copy {first} on the panel");
    Ok(Outcome::edit_then(label, ops, move |doc| PanelcopyReply {
        items: Vec::new(),
        device: Some(new),
        footprint: Some(rep),
        message: format!("Made {}, a copy of {first}. It is on no schematic page yet.", tag(doc, new)),
    })
    .echo_message())
}

impl Generic for Panelcopy {
    const TITLE: &'static str = "Copy on Panel";

    fn run(p: PanelcopyParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelcopyReply>, CmdError> {
        match (p.item, p.device.as_deref()) {
            (Some(id), None) => copy_item(&p, id, cx),
            (None, Some(d)) => copy_device(&p, d, cx),
            _ => Err(CmdError::refused("Give `device` or `item`.")),
        }
    }
}

/// Rows and columns of a rail, trunking run or cut-out on a panel (`{item, rows, columns, spacing}`). One transaction.
///
/// The first one stays and is one of them: 2 rows of 5 columns make 9 copies. `spacing` is `[across, up]` in mm from each
/// to the next; a minus sign goes left or down. Each is a copy as `panelcopy` makes one. A device is copied one at a time.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelarrayParams {
    /// The rail, trunking run or cut-out.
    pub item: PanelItemId,
    /// How many rows, the first one's among them: 1 to 100.
    pub rows: u16,
    /// How many columns, the first one's among them: 1 to 100.
    pub columns: u16,
    /// From one to the next, `[across, up]` in mm.
    pub spacing: [f64; 2],
}

/// `panelarray`: rows and columns of what is on a panel.
pub enum Panelarray {}
impl Request for Panelarray {
    const ID: &'static str = "panelarray";
    type Params = PanelarrayParams;
    type Reply = PanelcopyReply;
}

/// Why `rows` and `columns`, `spacing` apart, are no array; `None` when they are one.
pub fn array_problem(rows: u16, columns: u16, spacing: [f64; 2]) -> Option<String> {
    if !(1..=MAX_ACROSS).contains(&rows) || !(1..=MAX_ACROSS).contains(&columns) {
        return Some(format!("An array has 1 to {MAX_ACROSS} rows and 1 to {MAX_ACROSS} columns."));
    }
    if rows == 1 && columns == 1 {
        return Some("One row of one column is what is there already: give more rows or columns.".into());
    }
    let stacked = |n: u16, apart: f64| n > 1 && (apart == 0.0 || !apart.is_finite());
    (stacked(columns, spacing[0]) || stacked(rows, spacing[1])).then(|| "Give the spacing: with none the copies are on top of each other.".into())
}

impl Generic for Panelarray {
    const TITLE: &'static str = "Array on Panel";

    fn run(p: PanelarrayParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelcopyReply>, CmdError> {
        if let Some(why) = array_problem(p.rows, p.columns, p.spacing) {
            return Err(CmdError::refused(why));
        }
        let it = cx.doc.panel_items().get(&p.item).ok_or(CmdError::NotFound(Noun::Object))?;
        let (cp, name) = words(cx.doc, p.item, it);
        let (mut ops, mut items) = (Vec::new(), Vec::new());
        for (row, column) in (0..p.rows).flat_map(|r| (0..p.columns).map(move |c| (r, c))).skip(1) {
            let by = [f64::from(column) * p.spacing[0], f64::from(row) * p.spacing[1]];
            let id: PanelItemId = cx.ids.fresh();
            ops.push(Op::CreatePanelItem { id, item: copy_of(cx.doc, it, by, it.face)? });
            items.push(id);
        }
        let shape = format!("{} \u{d7} {}", p.rows, p.columns);
        let n = items.len();
        let message = format!("Made {n} cop{} of the {name} on {cp}, {shape} with the first.", if n == 1 { "y" } else { "ies" });
        let reply = PanelcopyReply { items, device: None, footprint: None, message };
        Ok(Outcome::edit(format!("Array {name} on {cp}, {shape}"), ops, reply).echo_message())
    }
}
