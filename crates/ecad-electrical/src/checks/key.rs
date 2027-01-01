//! What a check of the list belongs to. It names and no more: what is read for it, and whether its rows stay on a page with checks
//! off, is the list's to say ([`super::kept`]).

use super::about::Object;
use crate::reports::Owner;
use ecad_model::{CableId, ConnectionPointId, DeviceId, EnclosureId, LoosePartId, NetKey, PageId, RouteId, WireId};

/// What a check belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Net(NetKey),
    Wire(WireId),
    /// A drawn route's rows (open end, loose, looks connected, drawn away).
    Route(RouteId),
    ConnectionPoint(ConnectionPointId),
    Device(DeviceId),
    /// A device's wiring rows: a load shorted, a contact bypassed, a supply's outputs joined ([`super::miswired`]).
    Miswired(DeviceId),
    /// A device's poles where a supply goes nowhere ([`super::miswired`]).
    DeadEnd(DeviceId),
    /// A DC device connected the wrong way round ([`super::reversed`]).
    Reversed(DeviceId),
    /// A protective device whose poles are not marked ([`crate::symbols::poles`]).
    Poles(DeviceId),
    /// A device whose rating does not suit its supply ([`crate::devices::supply`]).
    Supply(DeviceId),
    /// A slot's signals between two supplies ([`super::signals`]): no rows of its own, but the nets they were read from.
    Signals(DeviceId),
    /// The rows of the supplies such signals run between.
    SignalReturns,
    /// The test pulses a device gives and expects ([`super::pulses`]).
    Pulses(DeviceId),
    /// A strip's terminals of one potential that are not linked ([`super::miswired`]).
    StripLinks(DeviceId),
    /// A continuation's rows (no partner).
    Aid(ecad_model::AidId),
    /// The reference ends of a cable (orphans).
    CableReferences(CableId),
    Cable(ecad_model::CableId),
    Project,
    /// A page's dash budget.
    Page(PageId),
    /// The texts of a page that print over something ([`super::text_over`]).
    Texts(PageId),
    /// The style rows (unknown styles, old settings, limits).
    Styles,
    /// The rows about the generated pages (a table grown over another page's number, a cover's cut legend, an order typed
    /// for another quantity), read with the reports.
    ReportPages,
    /// A rated subject's own rows.
    Rating(crate::circuits::RatedSubject),
    /// A load's volt drop from the supply ([`crate::circuits::load_drop`]).
    LoadDrop(DeviceId),
    /// The count rows, unread devices and the rating table's own rows.
    RatingSummary,
    /// The title block rows (cut values, unknown fields, sheets that differ).
    TitleBlocks,
    /// The panel layout rows about more than one enclosure: loose parts drawn too, notes with no room.
    Panel,
    /// The panel layout rows of an enclosure (rails, trunking, footprints, devices still to place).
    OnPanel(ecad_model::EnclosureId),
    /// What meets inside an enclosure with its door shut.
    InDepth(ecad_model::EnclosureId),
    /// The comb busbars laid in an enclosure that also join devices on another rail ([`crate::panel::busbar_rails`]).
    BusbarRails(ecad_model::EnclosureId),
    /// The Power rows of a device ([`crate::circuits::power_checks`]): of its data, as each source it is, and as a load.
    PowerOf(DeviceId),
    /// The Heat rows of an enclosure.
    Heat(ecad_model::EnclosureId),
    /// The Power rows that count over the project, and those of its potentials.
    Power,
    /// The images whose picture is lost ([`super::images`]).
    Images,
    /// The rows of panels that took a drawing from 3D, and those of their lost part views ([`crate::panel::from_3d`]).
    From3d,
    PartViews,
    /// An object's or the project's stored values the program cannot use ([`super::stored`]).
    Stored(Holder),
    /// A device's parts ([`super::bought`]).
    Bought(DeviceId),
    /// A loose part's.
    Item(ecad_model::LoosePartId),
    /// An enclosure's parts, and those of the runs on it.
    Enclosure(ecad_model::EnclosureId),
    /// A cable's cores against its type, its length and its glands.
    Cores(CableId),
    /// A terminal strip's positions, offer and accessories.
    Strip(DeviceId),
    /// A page's location boxes.
    Boxes(PageId),
    /// One part number under two supplier part numbers, kept under the first that buys it.
    Article(crate::reports::Owner, u8),
    /// The parts' rows that count over the project.
    BoughtCounts,
    /// One row per required field left blank.
    Required,
    /// A PLC node's or slot's rows, and those of all of them together.
    Plc(DeviceId),
    PlcProject,
}

/// What holds a stored value the program cannot use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Holder {
    /// The project: its own values, its settings and its standard.
    Project,
    Page(PageId),
    Device(DeviceId),
    Wire(WireId),
    Route(RouteId),
    Cable(CableId),
    Enclosure(EnclosureId),
    LoosePart(LoosePartId),
}

pub(crate) fn object_of(o: Owner) -> Object {
    match o {
        Owner::Device(c) => Object::Device(c),
        Owner::PanelItem(i) => Object::PanelItem(i),
        Owner::Enclosure(e) => Object::Enclosure(e),
        Owner::Gland(k, _) => Object::Cable(k),
        Owner::Ferrules(w) => Object::Wire(w),
        Owner::Loose(_) => Object::None,
    }
}
