//! The names of an enclosure's faces and of what stands on it: its location's tag, and each rail, trunking run and fitted plate by its
//! number; and the location a typed tag names.

use crate::checks::{Fill, Sentence};
use crate::error::CmdError;
use crate::panel::geometry::item_rect;
use ecad_model::objects::panel::{Face, PanelItemKind, PlateUse};
use ecad_model::{DeviceId, Document, Enclosure, EnclosureId, LocationId, PanelItem, PanelItemId};
use std::collections::BTreeMap;

/// The location tag of enclosure `enc` (`+CP1`).
pub fn code(doc: &Document, enc: &Enclosure) -> String {
    doc.project().location_designation(enc.location).unwrap_or_else(|| enc.location.short())
}

/// Enclosure `e`'s location tag.
pub fn enclosure_tag(doc: &Document, e: EnclosureId) -> String {
    let loc = doc.enclosures().get(&e).map(|x| x.location);
    loc.and_then(|l| doc.project().location_designation(l)).unwrap_or_else(|| e.hex())
}

/// The location `code` names: its full designation, or its own tag where no other location has it.
pub fn location_of_code(doc: &Document, code: &str) -> Result<LocationId, CmdError> {
    let code = code.trim();
    use crate::locations::designations::{Aspect, lookup, raw};
    lookup(doc, Aspect::Location, code)?
        .and_then(|e| raw(&e.key))
        .map(LocationId)
        .ok_or_else(|| CmdError::not_found("location", format!("{code} is not in the project's location list.")))
}

pub(crate) fn face_word(face: Face) -> Fill {
    Fill::Word(match face {
        Face::Plate => "the plate",
        Face::DoorOutside => "the door (outside)",
        Face::DoorInside => "the door (inside)",
        Face::LeftOutside => "the left side (outside)",
        Face::LeftInside => "the left side (inside)",
        Face::RightOutside => "the right side (outside)",
        Face::RightInside => "the right side (inside)",
        Face::TopOutside => "the top (outside)",
        Face::TopInside => "the top (inside)",
        Face::BottomOutside => "the bottom (outside)",
        Face::BottomInside => "the bottom (inside)",
        Face::BackOutside => "the back (outside)",
    })
}

/// A rail, trunking run or fitted plate by its number on its enclosure (`Rail 2`, `Gland plate 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunName {
    Rail(usize),
    Trunking(usize),
    Plate(PlateUse, usize),
}

impl RunName {
    /// `Rail 2`, `Trunking 1`, as a sentence of its own.
    pub fn sentence(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("Rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("Trunking {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Gland, n) => Sentence::new("Gland plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Connector, n) => Sentence::new("Connector plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Mounting, n) => Sentence::new("Side mounting plate {n}").with("n", Fill::own(n.to_string())),
        }
    }

    /// `rail 2`, `trunking 1`: in the middle of a sentence.
    pub fn lower(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("trunking {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Gland, n) => Sentence::new("gland plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Connector, n) => Sentence::new("connector plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Mounting, n) => Sentence::new("side mounting plate {n}").with("n", Fill::own(n.to_string())),
        }
    }
}

/// The number of each rail, trunking run and fitted plate of enclosure `e` (`Rail 2`), in English.
pub fn run_numbers(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, String)> {
    run_names(doc, e).into_iter().map(|(id, n)| (id, n.sentence().english())).collect()
}

/// The number of each rail, each trunking run and each fitted plate of one use of enclosure `e`: the plate's, then the door's, then the walls',
/// on each top to bottom, then left to right; ID order only between runs at the same place.
pub fn run_names(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, RunName)> {
    let mut items: Vec<_> = doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).collect();
    // Higher on the face first (face millimetres grow upwards), then further left.
    let place = |kind: &PanelItemKind| item_rect(kind).map_or((0.0, 0.0), |r| (-r.y1, r.x0));
    items.sort_by(|(_, a), (_, b)| {
        let (pa, pb) = (place(&a.kind), place(&b.kind));
        a.face.cmp(&b.face).then(pa.0.total_cmp(&pb.0)).then(pa.1.total_cmp(&pb.1))
    });
    let (mut rails, mut runs) = (0, 0);
    let mut plates: BTreeMap<PlateUse, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for (id, it) in items {
        match it.kind {
            PanelItemKind::Rail { .. } => {
                rails += 1;
                out.push((*id, RunName::Rail(rails)));
            }
            PanelItemKind::Trunking { .. } => {
                runs += 1;
                out.push((*id, RunName::Trunking(runs)));
            }
            PanelItemKind::FittedPlate { usage, .. } => {
                let n = plates.entry(usage).or_default();
                *n += 1;
                out.push((*id, RunName::Plate(usage, *n)));
            }
            PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
        }
    }
    out
}

/// The name of item `id` in words (`rail 2`, `trunking 1`, `gland plate 1`, `cut-out`, `dimension`, `comb busbar -WB1`).
pub fn item_name(doc: &Document, id: PanelItemId, it: &PanelItem) -> String {
    run_numbers(doc, it.enclosure).into_iter().find(|(r, _)| *r == id).map_or_else(
        || match &it.kind {
            PanelItemKind::CutOut { .. } => "cut-out".to_string(),
            PanelItemKind::Dimension { .. } => "dimension".to_string(),
            PanelItemKind::Rail { .. } => "rail".to_string(),
            PanelItemKind::Trunking { .. } => "trunking".to_string(),
            PanelItemKind::FittedPlate { usage, .. } => usage.name().to_string(),
            PanelItemKind::Busbar { device, .. } => busbar_words(doc, *device),
        },
        |(_, n)| n.to_lowercase(),
    )
}

pub(super) fn busbar_words(doc: &Document, device: DeviceId) -> String {
    format!("comb busbar {}", crate::devices::tags::tag_words(doc, device))
}
