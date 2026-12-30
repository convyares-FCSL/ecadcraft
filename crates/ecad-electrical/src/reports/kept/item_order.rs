//! The order a person gave the parts list and the purchase list ([`ecad_model::objects::item_order`]): where each row stands,
//! and the Item numbers that follow.
//!
//! As soon as the project has a group or a place, a part's Item number is where it stands in that order, on every list, page,
//! file and panel label, however each is grouped. Until then the numbers are the parts list's own.

use super::*;
use ecad_model::BomGroupId;
use ecad_model::objects::item_order::{ItemGroup, Place};

/// What a part is listed under in a person's own order, in the order they stand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Under {
    /// A group they named, where it stands among the groups.
    Group(Place, BomGroupId),
    /// What is cut or used up, and in no group.
    Consumables,
    /// Everything else in no group.
    NotGrouped,
}

impl Under {
    /// The group, when it is one a person named.
    pub(crate) fn group(&self) -> Option<BomGroupId> {
        match self {
            Under::Group(_, id) => Some(*id),
            Under::Consumables | Under::NotGrouped => None,
        }
    }
}

/// The heading of what is in no group.
pub const NOT_GROUPED: &str = "Not grouped";

impl ReportModels {
    /// Whether a person gave the parts an order of their own.
    pub fn has_own_order(&self) -> bool {
        !self.groups.is_empty() || !self.places.is_empty()
    }

    /// The groups a person named, in their order.
    pub fn item_groups(&self) -> Vec<(BomGroupId, &ItemGroup)> {
        let mut out: Vec<_> = self.groups.iter().map(|(id, g)| (*id, g)).collect();
        out.sort_by(|a, b| (&a.1.at, a.0).cmp(&(&b.1.at, b.0)));
        out
    }

    /// What row `r` is listed under in a person's own order. A group that is gone is none.
    pub(crate) fn item_under(&self, r: &BomRow) -> Under {
        let placed = r.id.as_ref().and_then(|id| self.places.get(&id.part)).and_then(|p| p.group);
        match placed.and_then(|id| Some((id, self.groups.get(&id)?))) {
            Some((id, g)) => Under::Group(g.at.clone(), id),
            None if r.consumable() => Under::Consumables,
            None => Under::NotGrouped,
        }
    }

    /// Where row `r` stands under its heading: its place, else one worked out from its tags or its description, the wires
    /// and cables last.
    pub(crate) fn item_at(&self, r: &BomRow) -> Place {
        let part = r.id.as_ref().map(|id| &id.part);
        if let Some(p) = part.and_then(|p| self.places.get(p)) {
            return p.at.clone();
        }
        let words = r.tags.first().or(r.description.as_ref()).map_or_else(|| r.name(), String::clone);
        let words = if r.section == Section::WiresAndCables { format!("~~{words}") } else { words };
        // The same words on two parts: told apart by what is bought.
        let own = part.map(|p| serde_json::to_string(p).unwrap_or_default()).unwrap_or_default();
        let own = own.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Place::natural(&words, own)
    }

    /// Every part once, in a person's own order, each with its Item number, what it is under and where it stands there.
    pub(crate) fn in_own_order(&self) -> Vec<(Under, Place, BomRow)> {
        let mut rows: Vec<_> = self.bom_with(Group::Part, false).into_iter().map(|r| (self.item_under(&r), self.item_at(&r), r)).collect();
        rows.sort_by(|(ua, pa, a), (ub, pb, b)| {
            let part = |r: &BomRow| r.id.as_ref().map(|id| id.part.clone());
            ua.cmp(ub).then_with(|| pa.cmp(pb)).then_with(|| part(a).cmp(&part(b)))
        });
        for (i, (.., r)) in rows.iter_mut().enumerate() {
            r.items = vec![i + 1];
        }
        rows
    }
}
