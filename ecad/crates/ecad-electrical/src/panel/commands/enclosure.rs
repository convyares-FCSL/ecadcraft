//! `enclosure`: makes or changes the enclosure of a location.
//!
//! # Semantics
//! - A new enclosure takes the standard's outer size (`panel.enclosure.size`), a plate that is the plate
//!   margin (`panel.plate.margin`) smaller on each side, and a door of the outer width and height.
//! - Changing the outer size moves a plate or door that still has its size from the old outer size to the
//!   new one's; a plate or door typed otherwise stays. Nothing placed moves: what ends up off a face is
//!   listed by Checks.

use ecad_model::objects::devices::PartText;
use ecad_model::objects::panel::{Size2, Size3};
use ecad_model::{Document, Enclosure, EnclosureId, LocationId, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;

/// The refusal of an outer size that does not read.
pub const ENCLOSURE_SIZE_WORDS: &str = "An enclosure's size is width x height x depth in mm, e.g. 600x800x250.";
/// The refusal of a plate or door size that does not read.
pub const FACE_SIZE_WORDS: &str = "A plate or door size is width x height in mm, e.g. 530x730.";

/// Makes the enclosure of a location, or changes it (`{location, size?, plate?, door?, part_number?,
/// maker?, article_number?}`). A new enclosure takes the standard's size, a plate the plate margin smaller
/// each side and a door of its outer width and height. One transaction.
///
/// Sizes are typed like `600x800x250` (outer) and `530x730` (plate, door); `door: "none"` takes the door away.
/// An empty part field clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct EnclosureParams {
    /// The location, by its code (`+CP1`).
    pub location: String,
    /// The outer size, width x height x depth in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// The mounting plate, width x height in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<String>,
    /// The door, width x height in mm, or `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<String>,
    /// The enclosure's part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_number: Option<String>,
    /// Its maker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
    /// Its article number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article_number: Option<String>,
}

/// What `enclosure` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct EnclosureReply {
    /// The enclosure.
    pub enclosure: EnclosureId,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for EnclosureReply {}

/// `enclosure`: the enclosure of a location.
pub enum EnclosureCmd {}
impl Request for EnclosureCmd {
    const ID: &'static str = "enclosure";
    type Params = EnclosureParams;
    type Reply = EnclosureReply;
}

/// The location with `code` (`+CP1`, without case).
pub fn location_of_code(doc: &Document, code: &str) -> Result<LocationId, CmdError> {
    let code = code.trim();
    doc.project()
        .locations
        .iter()
        .find(|l| l.code.as_str().eq_ignore_ascii_case(code))
        .map(|l| l.id)
        .ok_or_else(|| CmdError::refused(format!("{code} is not in the project's location list.")))
}

/// The plate of an enclosure of outer size `size` with no plate of its own: the plate margin smaller each side.
pub fn default_plate(doc: &Document, size: Size3) -> Size2 {
    let m = crate::defaults::panel::plate_margin(doc);
    Size2::new((size.width.0 - 2.0 * m).max(1.0), (size.height.0 - 2.0 * m).max(1.0))
}

/// A new enclosure at `location`, of the standard's size.
pub fn new_enclosure(doc: &Document, location: LocationId) -> Enclosure {
    let size = crate::defaults::panel::enclosure_size(doc);
    Enclosure { door: Some(size.front()), ..Enclosure::new(location, size, default_plate(doc, size)) }
}

pub(crate) fn part_text(v: &str) -> Result<Option<PartText>, CmdError> {
    let v = v.trim();
    if v.is_empty() {
        return Ok(None);
    }
    v.parse::<PartText>().map(Some).map_err(|_| CmdError::refused(format!("A part field is one line of at most {} characters.", PartText::MAX)))
}

/// The op of `enclosure` on `doc` (none when nothing changes) and the enclosure's id.
///
/// # Errors
/// A location not in the list; a size that does not read or is not well formed.
pub fn plan_enclosure(doc: &Document, ids: &mut ecad_model::IdAllocator, p: &EnclosureParams) -> Result<(EnclosureId, Option<Op>), CmdError> {
    let location = location_of_code(doc, &p.location)?;
    let existing = crate::panel::enclosure_at(doc, location);
    let before = existing.and_then(|id| doc.enclosures().get(&id).cloned());
    let mut e = before.clone().unwrap_or_else(|| new_enclosure(doc, location));
    if let Some(s) = &p.size {
        let size = Size3::read(s).ok_or_else(|| CmdError::refused(ENCLOSURE_SIZE_WORDS))?;
        if e.plate == default_plate(doc, e.size) {
            e.plate = default_plate(doc, size);
        }
        if e.door == Some(e.size.front()) {
            e.door = Some(size.front());
        }
        e.size = size;
    }
    if let Some(s) = &p.plate {
        e.plate = Size2::read(s).ok_or_else(|| CmdError::refused(FACE_SIZE_WORDS))?;
    }
    if let Some(s) = &p.door {
        e.door = if s.trim().eq_ignore_ascii_case("none") { None } else { Some(Size2::read(s).ok_or_else(|| CmdError::refused(FACE_SIZE_WORDS))?) };
    }
    let mut part = e.part.clone();
    if let Some(v) = &p.part_number {
        part.part_number = part_text(v)?;
    }
    if let Some(v) = &p.maker {
        part.manufacturer = part_text(v)?;
    }
    if let Some(v) = &p.article_number {
        part.article_number = part_text(v)?;
    }
    e.part = part;
    if let Some(why) = e.problem() {
        return Err(CmdError::refused(format!("The enclosure cannot be so: {why}.")));
    }
    Ok(match (existing, before) {
        (Some(id), Some(before)) => (id, (before != e).then_some(Op::ModifyEnclosure { id, before, after: e })),
        _ => {
            let id: EnclosureId = ids.fresh();
            (id, Some(Op::CreateEnclosure { id, enclosure: e }))
        }
    })
}

impl Generic for EnclosureCmd {
    const TITLE: &'static str = "Enclosure";

    fn run(p: EnclosureParams, cx: &mut Cx<'_>) -> Result<Outcome<EnclosureReply>, CmdError> {
        let (enclosure, op) = plan_enclosure(cx.doc, cx.ids, &p)?;
        let code = p.location.trim().to_string();
        let Some(op) = op else {
            return Ok(Outcome::answer(EnclosureReply { enclosure, changed: false, message: format!("{code}'s enclosure is already so.") }));
        };
        let (label, message) = match &op {
            Op::CreateEnclosure { enclosure: e, .. } => {
                (format!("Add enclosure {code}"), format!("Added {code}'s enclosure, {}.", crate::panel::enclosure_description(e).to_lowercase()))
            }
            _ => (format!("Change enclosure {code}"), format!("Changed {code}'s enclosure.")),
        };
        Ok(Outcome::edit(label, vec![op], EnclosureReply { enclosure, changed: true, message }).echo_message())
    }
}
