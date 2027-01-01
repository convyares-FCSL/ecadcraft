//! `panelcopy` makes one more of what is on a panel, and `panelarray` rows and columns of it.
//!
//! # Semantics
//! - A copy of a rail, trunking run, cut-out or fitted plate is one like any other: its sizes, part and note are its own from then on,
//!   and the BOM counts it. A copied rail comes without the devices on it.
//! - A device on a panel is the one real device, so its copy is a **new device**: of its type, with its part and the next
//!   free tag (as `ecadduplicate` makes one), standing where it was put and on no schematic page yet.
//! - A fitted plate is copied with the cut-outs in it, which are on the copy; a rail, trunking or device on it is not.
//!   The opening in the wall behind it is a cut-out of the wall, and stays one.
//! - A copy of what stands on a fitted plate is on that plate while its middle is over it, or on the one the call names.
//! - A dimension and a busbar are not copied: each is between two things that stay where they are.
//! - Copies that end up off the face or over something are listed by Checks, as anything moved there is.

use ecad_model::objects::panel::{Face, PanelPlacement};
use ecad_model::{DeviceId, Document, Form, Noun, Op, PanelItem, PanelItemId, PanelItemKind, Representation, RepresentationId, Role, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::footprints::{NOT_ON_PLATES, device_of, enclosure_of_page, landing, on_named_plate, tag};
use super::items::item_name;
use super::plates::{OnThePlate, middle, plate_after, plate_name, plate_there, shift};
use crate::commands::input::nullable;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::checks::code;
use crate::panel::footprint_of;

/// The most rows, and the most columns, of one array.
pub const MAX_ACROSS: u16 = 100;

/// Why an item of `kind` is not copied; `None` for one that is.
pub fn not_copied(kind: &PanelItemKind) -> Option<&'static str> {
    match kind {
        PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } => None,
        PanelItemKind::Dimension { .. } => Some("A dimension is between two things on the panel: draw another."),
        PanelItemKind::Busbar { .. } => Some("A comb busbar lies in one place: lay another across the other devices."),
    }
}

/// `it` once more, `by` millimetres away on `face`; the refusal of an item that is not copied.
fn copy_of(doc: &Document, it: &PanelItem, by: [f64; 2], face: Face) -> Result<PanelItem, CmdError> {
    if let Some(why) = not_copied(&it.kind) {
        return Err(CmdError::refused(why));
    }
    // What 3D said is of the first one.
    let mut copy = PanelItem { face, in_3d: None, ..it.clone() };
    shift(&mut copy.kind, by);
    copy.plate = plate_after(doc, it.plate, (it.face, middle(&it.kind)), (face, middle(&copy.kind)));
    super::has_face(doc, copy.enclosure, face)?;
    match copy.problem() {
        Some(why) => Err(CmdError::refused(format!("It cannot be so: {why}."))),
        None => Ok(copy),
    }
}

/// An item and its copy.
type Copied = (PanelItemId, PanelItemId);

/// The ops that fill each copy as the first one is on every page, and put it in front or behind alike.
fn alike_on_pages(doc: &Document, copies: &[Copied]) -> Vec<Op> {
    let of_page = |(id, before): (&ecad_model::PageId, &ecad_model::Page)| {
        let looks: Vec<_> = copies.iter().filter_map(|(of, copy)| Some((*copy, *before.panel_looks.get(of)?))).collect();
        let mut after = before.clone();
        after.panel_looks.extend(looks);
        (after != *before).then(|| Op::ModifyPage { id: *id, before: before.clone(), after })
    };
    doc.pages().iter().filter(|(_, p)| !p.panel_looks.is_empty()).filter_map(of_page).collect()
}

/// The copy `id` of item `of` with what is copied along: a fitted plate's cut-outs, on the copy. The ops, and each cut-out with its copy.
fn whole_copy(cx: &mut Cx<'_>, of: PanelItemId, id: PanelItemId, item: PanelItem, by: [f64; 2]) -> Result<(Vec<Op>, Vec<Copied>), CmdError> {
    let face = item.face;
    let mut cut = Vec::new();
    let mut ops = Vec::new();
    if item.is_fitted_plate() {
        let holes = OnThePlate::of(cx.doc, of).items.into_iter().filter(|(_, it)| matches!(it.kind, PanelItemKind::CutOut { .. }));
        for (first, hole) in holes {
            let new: PanelItemId = cx.ids.fresh();
            ops.push(Op::CreatePanelItem { id: new, item: PanelItem { plate: Some(id), ..copy_of(cx.doc, &hole, by, face)? } });
            cut.push((first, new));
        }
    }
    ops.insert(0, Op::CreatePanelItem { id, item });
    Ok((ops, cut))
}

/// ` with its 2 cut-outs`, for `n` more than none.
fn with_cut_outs(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => " with its cut-out".to_string(),
        n => format!(" with its {n} cut-outs"),
    }
}

/// Copies a rail, trunking run, cut-out, fitted plate or device on a panel (`{item | device, by, face?}`). One transaction.
///
/// `by` is `[dx, dy]` in mm from the first one to its copy; `face` puts the copy on that face. A rail, trunking run or
/// cut-out is copied with its sizes, part and note, a rail without the devices on it; a fitted plate with the cut-outs in it
/// alone. A device's copy is a new device of
/// the same type, with its part and the next free tag, on no schematic page yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelcopyParams {
    /// The rail, trunking run, cut-out or fitted plate to copy.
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
    /// The fitted plate the copy goes on, one on the face it goes on (null: none). With none given a copy is on the plate the
    /// first one is on while its middle is over it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plate: Option<Option<PanelItemId>>,
}

/// What `panelcopy` and `panelarray` answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PanelcopyReply {
    /// The copies of a rail, trunking run, cut-out or fitted plate, each plate before the cut-outs in it.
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

/// The enclosure of `it` as its tag, and the words of `it`.
fn words(doc: &Document, id: PanelItemId, it: &PanelItem) -> (String, String) {
    let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
    (cp, item_name(doc, id, it))
}

fn copy_item(p: &PanelcopyParams, id: PanelItemId, cx: &mut Cx<'_>) -> Result<Outcome<PanelcopyReply>, CmdError> {
    let it = cx.doc.panel_items().get(&id).ok_or(CmdError::NotFound(Noun::Object))?;
    let mut copy = copy_of(cx.doc, it, p.by, p.face.unwrap_or(it.face))?;
    match p.plate {
        None => {}
        Some(None) => copy.plate = None,
        Some(Some(_)) if !it.stands_on_plates() => return Err(CmdError::refused(NOT_ON_PLATES)),
        Some(Some(plate)) => copy.plate = Some(plate_there(cx.doc, copy.enclosure, copy.face, plate)?),
    }
    let (cp, name) = words(cx.doc, id, it);
    let new: PanelItemId = cx.ids.fresh();
    let on = copy.plate.map_or_else(String::new, |p| format!(", onto {}", plate_name(cx.doc, p)));
    let off = if it.plate.is_some() && copy.plate.is_none() { ". The copy is on no fitted plate" } else { "" };
    let (mut ops, cut) = whole_copy(cx, id, new, copy, p.by)?;
    let message = format!("Copied the {name} on {cp}{}{on}{off}.", with_cut_outs(cut.len()));
    let copies: Vec<Copied> = std::iter::once((id, new)).chain(cut).collect();
    ops.extend(alike_on_pages(cx.doc, &copies));
    let items = copies.into_iter().map(|c| c.1).collect();
    let reply = PanelcopyReply { items, device: None, footprint: None, message };
    Ok(Outcome::edit(format!("Copy {name} on {cp}"), ops, reply).echo_message())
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
    let place = PanelPlacement { in_3d: None, ..on_named_plate(doc, e, d, landing(doc, e, &f, p.by, Some(face)), p.plate)? };
    let on = place.plate.map_or_else(String::new, |x| format!(", on {}", plate_name(doc, x)));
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
        draws: Default::default(),
    };
    ops.push(Op::LinkRepresentation { id: rep, rep: copy });
    let label = format!("Copy {first} on the panel");
    Ok(Outcome::edit_then(label, ops, move |doc| PanelcopyReply {
        items: Vec::new(),
        device: Some(new),
        footprint: Some(rep),
        message: format!("Made {}, a copy of {first}{on}. It is on no schematic page yet.", tag(doc, new)),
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

/// Rows and columns of a rail, trunking run, cut-out or fitted plate on a panel (`{item, rows, columns, spacing}`). One transaction.
///
/// The first one stays and is one of them: 2 rows of 5 columns make 9 copies. `spacing` is `[across, up]` in mm from each
/// to the next; a minus sign goes left or down. Each is a copy as `panelcopy` makes one. A device is copied one at a time.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelarrayParams {
    /// The rail, trunking run, cut-out or fitted plate.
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
        let (mut ops, mut copies, mut off, mut cut) = (Vec::new(), Vec::<Copied>::new(), 0, 0);
        let mut n = 0;
        for (row, column) in (0..p.rows).flat_map(|r| (0..p.columns).map(move |c| (r, c))).skip(1) {
            let by = [f64::from(column) * p.spacing[0], f64::from(row) * p.spacing[1]];
            let id: PanelItemId = cx.ids.fresh();
            let copy = copy_of(cx.doc, it, by, it.face)?;
            off += usize::from(it.plate.is_some() && copy.plate.is_none());
            let (more, holes) = whole_copy(cx, p.item, id, copy, by)?;
            ops.extend(more);
            cut = holes.len();
            copies.push((p.item, id));
            copies.extend(holes);
            n += 1;
        }
        ops.extend(alike_on_pages(cx.doc, &copies));
        let items = copies.into_iter().map(|c| c.1).collect();
        let shape = format!("{} \u{d7} {}", p.rows, p.columns);
        let each = with_cut_outs(cut);
        let off = if off > 0 { format!(" {off} of them on no fitted plate.") } else { String::new() };
        let message = format!("Made {n} cop{} of the {name} on {cp}{each}, {shape} with the first.{off}", if n == 1 { "y" } else { "ies" });
        let reply = PanelcopyReply { items, device: None, footprint: None, message };
        Ok(Outcome::edit(format!("Array {name} on {cp}, {shape}"), ops, reply).echo_message())
    }
}
