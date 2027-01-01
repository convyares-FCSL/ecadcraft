//! What a check points at, and what it can be about.

use ecad_model::objects::checks::About;
use ecad_model::{ConnectionPointId, DeviceId, NetKey, RouteId, WireId};

/// What a row points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Object {
    Wire(WireId),
    /// A drawn route.
    Route(RouteId),
    ConnectionPoint(ConnectionPointId),
    Device(DeviceId),
    /// A drawing aid: a location box.
    Aid(ecad_model::AidId),
    /// A cable reference end.
    Reference(ecad_model::RepresentationId),
    Cable(ecad_model::CableId),
    Enclosure(ecad_model::EnclosureId),
    /// A rail, trunking run, cut-out or dimension.
    PanelItem(ecad_model::PanelItemId),
    None,
}

impl Object {
    /// The object by its id; `None` for a row that points at nothing.
    pub fn about(self) -> Option<About> {
        match self {
            Object::Wire(x) => Some(About::Wire(x)),
            Object::Route(x) => Some(About::Route(x)),
            Object::ConnectionPoint(x) => Some(About::ConnectionPoint(x)),
            Object::Device(x) => Some(About::Device(x)),
            Object::Aid(x) => Some(About::Aid(x)),
            Object::Reference(x) => Some(About::Symbol(x)),
            Object::Cable(x) => Some(About::Cable(x)),
            Object::Enclosure(x) => Some(About::Enclosure(x)),
            Object::PanelItem(x) => Some(About::PanelItem(x)),
            Object::None => None,
        }
    }
}

/// What a check can be about: an object of the project, or a net or a PLC channel, which have no stored id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    About(About),
    Net(NetKey),
    /// A channel of a PLC slot, which has no stored id.
    Channel(DeviceId, u32),
}

impl From<About> for Place {
    fn from(of: About) -> Self {
        Place::About(of)
    }
}

/// What a row is, as its checks are looked for: the objects it stands for, or the PLC channel.
pub type Row = Vec<Place>;
