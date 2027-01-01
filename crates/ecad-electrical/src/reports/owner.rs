//! What an entry of the BOM belongs to.

use ecad_model::{CableId, DeviceId, EnclosureId, LoosePartId, PanelItemId, WireId};

/// What a BOM entry belongs to: a device (or strip), a loose part (an
/// item), or what a panel layout draws (an enclosure, a rail or trunking run). Devices sort first;
/// everything else is an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// A device's main part (line 0) or one of its part lines.
    Device(DeviceId),
    /// An item: a loose part, always line 0.
    Loose(LoosePartId),
    /// An enclosure, by its own part, one piece.
    Enclosure(EnclosureId),
    /// A drawn rail or trunking run, by its part, its cut length in metres.
    PanelItem(PanelItemId),
    /// The gland at one end of a cable, by its gland type's part, one piece.
    Gland(CableId, crate::cables::Side),
    /// The ferrules on the wires of one wire type, or of one size, by the first of those wires.
    Ferrules(WireId),
}

impl Owner {
    /// The device, when it is one.
    pub fn device(self) -> Option<DeviceId> {
        match self {
            Owner::Device(c) => Some(c),
            Owner::Loose(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_) => None,
        }
    }

    /// The loose part, when it is one.
    pub fn loose(self) -> Option<LoosePartId> {
        match self {
            Owner::Loose(l) => Some(l),
            Owner::Device(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_) => None,
        }
    }
}
