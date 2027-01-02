//! The records at [`crate::record::SCHEMA_VERSION`]: the file format's own types.
//!
//! These mirror `ecad-model` deliberately: the model may change shape without changing the
//! transaction records, while these types change only with a schema version. (Snapshot chunks
//! store the model types themselves; the crate doc says how the schema version covers them.) The model types a record holds as they are (a device's
//! `DeviceType`, `TagSlot`, `Place`, `UserValue`) are the format too; the crate doc says why and
//! how the golden fixture guards them. Every struct refuses unknown fields.
//! IDs use the model's ID types, whose serialised form (32 hex digits) is itself part of this
//! schema and fixed by the golden-file test.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model as m;
use ecad_model::objects::smart;
use ecad_model::{
    CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, LibraryId, PageId, RepresentationId, RouteId, TxId, WireId,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::change::{ChangeError, Changes};

/// A point `[x, y]`.
pub type Pt = [f64; 2];

fn pt(p: m::Pt) -> Pt {
    [p.x, p.y]
}
fn mpt(p: Pt) -> m::Pt {
    m::Pt::new(p[0], p[1])
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub title: m::PageTitle,
    /// Every optional field is left out while unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<m::PageNo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    #[serde(default, skip_serializing_if = "m::PageKind::is_drawn")]
    pub kind: m::PageKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_type: Option<m::StyleRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<SheetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_block: Option<m::StyleRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<m::LocationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<m::FunctionId>,
    #[serde(default, skip_serializing_if = "m::PanelLabels::is_default")]
    pub panel_labels: m::PanelLabels,
    /// How its trunking runs and cut-outs look where that differs; left out while none does.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub panel_looks: BTreeMap<m::PanelItemId, ItemLook>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: m::UserValues,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display: BTreeMap<String, String>,
}

/// A folder of pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    pub name: m::FolderName,
    pub parent: Option<FolderId>,
    /// Left out while unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<m::PageNo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridLabels {
    Letters,
    Numbers,
}

/// A sheet, in whole millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetSpec {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub column_labels: GridLabels,
    pub row_labels: GridLabels,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceStyle {
    PageColumnRow,
    PageColumn,
    /// Page, then zone: `2/B5`.
    PageZone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: m::LayerName,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Color {
    ByLayer,
    ByBlock,
    Index(u8),
    Rgb(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub layer: LayerId,
    pub color: Color,
    pub linetype: m::LinetypeName,
    pub lineweight: i16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Primitive {
    Line {
        a: Pt,
        b: Pt,
    },
    Polyline {
        vertices: Vec<Pt>,
        closed: bool,
        /// The arc segments, by the vertex each starts at; left out while every segment is straight.
        #[serde(default, skip_serializing_if = "m::Bulges::is_straight")]
        bulges: m::Bulges,
    },
    Arc {
        center: Pt,
        radius: f64,
        start: f64,
        end: f64,
    },
    Circle {
        center: Pt,
        radius: f64,
    },
    Text {
        at: Pt,
        height: f64,
        rotation: m::geometry::units::Radians,
        value: String,
        #[serde(default, skip_serializing_if = "is_left")]
        halign: m::TextHAlign,
        #[serde(default, skip_serializing_if = "is_baseline")]
        valign: m::TextVAlign,
        /// The width its lines are broken at.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
    },
    Point {
        at: Pt,
    },
}

/// A graphic of a symbol: its shape alone, or with the states it is hidden in and what it does when there are more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Graphic {
    Hidden(HiddenGraphic),
    Shape(Primitive),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenGraphic {
    pub graphic: Primitive,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_in: Vec<m::objects::behaviour::StateKey>,
    /// Of a symbol that draws itself; left out for what is drawn once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<smart::Role>,
}

impl Graphic {
    /// What it does when there are more.
    pub fn more(&self) -> Option<smart::Role> {
        match self {
            Graphic::Shape(_) => None,
            Graphic::Hidden(h) => h.more,
        }
    }

    /// `g` with what it does when there are more.
    pub fn once(g: &m::Graphic, more: Option<smart::Role>) -> Self {
        let graphic = Primitive::from(&g.shape);
        if g.hidden_in.is_empty() && more.is_none() {
            Graphic::Shape(graphic)
        } else {
            Graphic::Hidden(HiddenGraphic { graphic, hidden_in: g.hidden_in.clone(), more })
        }
    }
}

impl From<&m::Graphic> for Graphic {
    fn from(g: &m::Graphic) -> Self {
        Graphic::once(g, None)
    }
}

impl From<Graphic> for m::Graphic {
    fn from(g: Graphic) -> Self {
        match g {
            Graphic::Shape(shape) => m::Primitive::from(shape).into(),
            Graphic::Hidden(h) => m::Graphic { shape: h.graphic.into(), hidden_in: h.hidden_in },
        }
    }
}

/// The states of a symbol, and what is drawn in them alone.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolStates {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<m::objects::behaviour::SymbolState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_in: Vec<OnlyIn>,
}

/// Something that is drawn in some states alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnlyIn {
    pub states: Vec<m::objects::behaviour::StateKey>,
    pub graphic: Primitive,
}

impl From<SymbolStates> for m::objects::behaviour::SymbolStates {
    fn from(s: SymbolStates) -> Self {
        let only_in = s.only_in.into_iter().map(|o| m::objects::behaviour::OnlyIn { states: o.states, shape: o.graphic.into() });
        m::objects::behaviour::SymbolStates { list: s.list, only_in: only_in.collect() }
    }
}

impl SymbolStates {
    fn is_empty(&self) -> bool {
        self.list.is_empty() && self.only_in.is_empty()
    }
}

fn says_nothing(b: &m::objects::behaviour::Behaviour) -> bool {
    b.is_empty()
}

fn is_left(h: &m::TextHAlign) -> bool {
    *h == m::TextHAlign::Left
}

fn is_baseline(v: &m::TextVAlign) -> bool {
    *v == m::TextVAlign::Baseline
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub origin: Pt,
    /// Counter-clockwise.
    pub rotation: m::geometry::units::Radians,
    pub mirror: bool,
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolInstance {
    pub definition: DefinitionId,
    pub placement: Placement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemKind {
    Primitive(Primitive),
    Symbol(SymbolInstance),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub page: PageId,
    pub style: Style,
    pub kind: ItemKind,
    /// Left out while it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<ShapeFill>,
    /// Its place from back to front; left out at 0.
    #[serde(default, skip_serializing_if = "usual_order")]
    pub order: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeFill {
    pub pattern: FillPattern,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum FillPattern {
    Solid,
    Lines { spacing: f64 },
    Dots { spacing: f64 },
}

fn usual_order(n: &i32) -> bool {
    *n == 0
}

/// How a trunking run or a cut-out looks on a panel layout page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemLook {
    /// Left out while it is filled as such a thing is by itself.
    #[serde(default, skip_serializing_if = "ItemFill::is_usual")]
    pub fill: ItemFill,
    /// Its place from back to front; left out at 0.
    #[serde(default, skip_serializing_if = "usual_order")]
    pub order: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemFill {
    #[default]
    Usual,
    None,
    Own(ShapeFill),
}

impl ItemFill {
    fn is_usual(&self) -> bool {
        *self == ItemFill::Usual
    }
}

impl From<m::ShapeFill> for ShapeFill {
    fn from(f: m::ShapeFill) -> Self {
        let pattern = match f.pattern {
            m::FillPattern::Solid => FillPattern::Solid,
            m::FillPattern::Lines { spacing } => FillPattern::Lines { spacing },
            m::FillPattern::Dots { spacing } => FillPattern::Dots { spacing },
        };
        ShapeFill { pattern, color: (&f.color).into() }
    }
}

impl From<ShapeFill> for m::ShapeFill {
    fn from(f: ShapeFill) -> Self {
        let pattern = match f.pattern {
            FillPattern::Solid => m::FillPattern::Solid,
            FillPattern::Lines { spacing } => m::FillPattern::Lines { spacing },
            FillPattern::Dots { spacing } => m::FillPattern::Dots { spacing },
        };
        m::ShapeFill { pattern, color: f.color.into() }
    }
}

impl From<m::ItemLook> for ItemLook {
    fn from(l: m::ItemLook) -> Self {
        let fill = match l.fill {
            m::ItemFill::Usual => ItemFill::Usual,
            m::ItemFill::None => ItemFill::None,
            m::ItemFill::Own(f) => ItemFill::Own(f.into()),
        };
        ItemLook { fill, order: l.order }
    }
}

impl From<ItemLook> for m::ItemLook {
    fn from(l: ItemLook) -> Self {
        let fill = match l.fill {
            ItemFill::Usual => m::ItemFill::Usual,
            ItemFill::None => m::ItemFill::None,
            ItemFill::Own(f) => m::ItemFill::Own(f.into()),
        };
        m::ItemLook { fill, order: l.order }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    /// Validated on read (1 to 40 characters, no hidden character).
    pub tag: m::naming::tag::TagSlot,
    /// The text fields, validated on read.
    pub description: Option<m::objects::devices::Description>,
    /// Its main part; left out when none is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<Box<m::objects::parts::PartLine>>,
    /// Its accessories; left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<m::objects::parts::Accessory>,
    /// Ids of the project's lists, each with how it came to be.
    pub location: m::document::book::Place<m::LocationId>,
    /// Where its parts are when not where it is, by part; left out when none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub part_locations: std::collections::BTreeMap<m::PartPlace, m::LocationId>,
    pub function: m::document::book::Place<m::FunctionId>,
    /// The device it belongs to and its name there, for a sub-part; left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of: Option<Box<m::objects::sub_part::PartOf>>,
    /// Its mechanical links between its own symbols, each an ordered list of symbol ids, the leading one first; left
    /// out while it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbol_links: Vec<m::objects::symbol_link::SymbolLink>,
    /// Pictures of it kept in the project, in order; left out while it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<m::ImageId>,
    /// Where it joins each network it is on, in order; left out while it joins none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub network_connections: Vec<m::objects::network::NetworkConnection>,
    /// Whether it works one way round only, when a person has said so for this device; left out while it is as its
    /// symbol says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_polarity: Option<bool>,
    /// What it does in a circuit, over its part's and its symbol's own; left out while it is as they say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Box<m::objects::behaviour::Said>>,
    /// Text that did not read as the group's typed rating.
    pub rating_note: Option<m::objects::devices::RatingNote>,
    pub properties: BTreeMap<String, String>,
    pub definition: Option<DefinitionId>,
    /// What the device is: the model's own type, whose words and fields are
    /// strict.
    pub device_type: m::DeviceType,
    /// Its values of a device's user fields, by number (`"1"` to `"5"`); left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: m::UserValues,
    /// Its datasheet values: the model's strict struct; left out while empty.
    #[serde(default, skip_serializing_if = "m::Datasheet::is_empty")]
    pub datasheet: Box<m::Datasheet>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionPoint {
    pub owner: m::ConnectionPointOwner,
    pub label: Option<m::PointLabel>,
    pub key: Option<m::PointKey>,
    /// How many conductors it accepts, 1 to 64; left out at two.
    #[serde(default, skip_serializing_if = "m::Accepts::is_two")]
    pub accepts: m::Accepts,
    /// Whether it is a protective earth point; left out when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub protective_earth: bool,
    /// Its side of a device that passes power through (`supply`, `output`); left out when not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<m::PointRole>,
    /// The + or the − of a DC device (`plus`, `minus`); left out when it has none or it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<m::Polarity>,
    /// Whether it is marked not used; left out when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_used: bool,
    /// The heading over the group of points it belongs to; left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<m::PinHeading>,
    /// Where it is printed on its device's front; left out when nobody said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<m::Seat>,
    /// The test pulse it gives or expects; left out when nobody said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<m::objects::test_pulse::PointPulse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Subject {
    Device(DeviceId),
    Wire(WireId),
    Cable(CableId),
    Route(RouteId),
    Aid(m::AidId),
}

/// A route: a line drawn on a page and what its ends land on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub page: PageId,
    pub points: Vec<Pt>,
    pub ends: [RouteEnd; 2],
    /// The potential chosen for a line with a free end; left out when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<m::PotentialId>,
    /// Where its wire labels sit, millimetres along it from its first point: its number's own place, then its copies in the order made
    /// (for a cable drawn as text, one per leg moved); left out for the automatic places.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub label_at: Vec<f64>,
    /// How its wire number is drawn, `above` or `inline`; left out where it follows its wire's type and the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_form: Option<m::connectivity::wiring::LabelForm>,
    /// Where its cable's length text sits, millimetres along it from its first point; left out for the automatic place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_at: Option<f64>,
}

/// What one end of a route lands on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum RouteEnd {
    Point(ConnectionPointId),
    On { route: RouteId, at: Pt },
    Free,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Form {
    Drawn,
    Symbol,
    /// A footprint on a panel layout page: the model's strict placement.
    Footprint(m::PanelPlacement),
    /// A cable's slash, and the cores it shows.
    Slash {
        cores: BTreeSet<m::CoreId>,
    },
    /// A cable's reference end: To or From, and the end it is linked to; the link left out when none.
    CableEnd {
        direction: m::objects::aid::ReferenceDirection,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<RepresentationId>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Representation {
    pub subject: Subject,
    pub page: PageId,
    pub form: Form,
    pub role: m::Role,
    pub items: Vec<ItemId>,
    pub connection_points: BTreeMap<ConnectionPointId, Pt>,
    /// A symbol's own text places: the model's strict type, left out while empty.
    #[serde(default, skip_serializing_if = "m::TextPlaces::is_empty")]
    pub texts: m::TextPlaces,
    /// A device symbol's description (a contact's: what it switches); left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<m::ReferenceDescription>,
    /// A symbol locked in place; left out when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// How many a symbol that draws itself draws here, and which of its contacts; left out when it is as it starts.
    #[serde(default, skip_serializing_if = "m::objects::smart::Draws::is_empty")]
    pub draws: m::objects::smart::Draws,
}

/// A wire: its net, its conductor id, its place in the net's order, its two
/// connection points, its typed values (the model's own strict types) and its display choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire {
    pub net: m::NetId,
    pub conductor: m::ConductorId,
    pub net_order: u16,
    pub ends: [ConnectionPointId; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_from: Option<ecad_model::End>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<m::StyleRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<m::objects::wire::WireSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<m::objects::wire::Colours>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<m::objects::wire::WireNumber>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<m::PotentialId>,
    #[serde(default, skip_serializing_if = "m::objects::wire::WireInputs::is_empty")]
    pub rating: m::objects::wire::WireInputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_drawn: Option<m::geometry::units::Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_by: Option<m::objects::wire::ProtectedBy>,
    /// The busbar the wire is a run of; left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busbar: Option<DeviceId>,
    /// Its run length in metres; left out when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<m::objects::loose_part::Qty>,
    /// Its values of a wire's user fields, by number; left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: m::UserValues,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Core {
    /// The core's own id in its cable: what a slash names it by.
    pub id: m::CoreId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<m::CoreLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<m::objects::wire::Colours>,
    pub purpose: Purpose,
    pub position: CorePosition,
    /// The line the core's wire runs along; left out while the core is on no wire, or none was named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<RouteId>,
    /// The core's named points on the cable's references.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<m::ConnectionPointId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<m::objects::wire::WireSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u16>,
}

/// What a cable core is for, as written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    InUse,
    Spare,
    Drain,
}

impl From<m::Purpose> for Purpose {
    fn from(p: m::Purpose) -> Self {
        match p {
            m::Purpose::InUse => Purpose::InUse,
            m::Purpose::Spare => Purpose::Spare,
            m::Purpose::Drain => Purpose::Drain,
        }
    }
}

impl From<Purpose> for m::Purpose {
    fn from(p: Purpose) -> Self {
        match p {
            Purpose::InUse => m::Purpose::InUse,
            Purpose::Spare => m::Purpose::Spare,
            Purpose::Drain => m::Purpose::Drain,
        }
    }
}

/// Where a cable core is: stored as written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CorePosition {
    Unplaced,
    Route {
        route: RouteId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        landed: Option<ConnectionPointId>,
    },
    Wire(WireId),
}

impl From<m::CorePosition> for CorePosition {
    fn from(p: m::CorePosition) -> Self {
        match p {
            m::CorePosition::Unplaced => CorePosition::Unplaced,
            m::CorePosition::Route { route, landed } => CorePosition::Route { route, landed },
            m::CorePosition::Wire(w) => CorePosition::Wire(w),
        }
    }
}

impl From<CorePosition> for m::CorePosition {
    fn from(p: CorePosition) -> Self {
        match p {
            CorePosition::Unplaced => m::CorePosition::Unplaced,
            CorePosition::Route { route, landed } => m::CorePosition::Route { route, landed },
            CorePosition::Wire(w) => m::CorePosition::Wire(w),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cable {
    /// Validated on read; a cable's tag, as a device's.
    pub tag: m::naming::tag::TagSlot,
    pub description: Option<m::objects::devices::Description>,
    pub properties: BTreeMap<String, String>,
    pub cores: Vec<Core>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<m::objects::styles::cable::CoreOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<m::StyleRef>,
    /// Bought ready made or cut from a reel; left out when its type says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplied: Option<m::objects::styles::cable::Supplied>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<m::objects::styles::cable::Shield>,
    #[serde(default, skip_serializing_if = "m::objects::wire::CableInputs::is_empty")]
    pub rating: m::objects::wire::CableInputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_drawn: Option<m::geometry::units::Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_by: Option<m::objects::wire::ProtectedBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_end: Option<DeviceId>,
    /// What is bought; left out when none is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Box<m::objects::parts::PartLine>>,
    /// Its run length in metres; left out when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<m::objects::loose_part::Qty>,
    #[serde(default, skip_serializing_if = "m::CableEnds::is_empty")]
    pub ends: Box<m::CableEnds>,
    /// Its values of a cable's user fields, by number; left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: m::UserValues,
    /// How it is drawn (`slash` or `text`); left out when it follows the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<m::document::doc::cable::CableForm>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub library: LibraryId,
    pub definition: DefinitionId,
    pub library_seq: u64,
    pub content_hash: m::ContentHash,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionPointDef {
    pub key: m::PointKey,
    pub label: Option<m::PointLabel>,
    pub at: Pt,
    /// How many conductors the point accepts, 1 to 64; left out at two, so a
    /// definition without it is written, and hashed, exactly as before.
    #[serde(default, skip_serializing_if = "m::Accepts::is_two")]
    pub accepts: m::Accepts,
    /// The + or the − of a DC device (`plus`, `minus`); left out when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<m::Polarity>,
    /// The side of its device it is on (`supply`, `output`); left out when the symbol does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<m::PointRole>,
    /// Whether it is protective earth (`true`, `false`); left out when the symbol does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earth: Option<bool>,
    /// What it does when there are more, in a symbol that draws itself; left out for one that is there once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<smart::Role>,
}

/// How a symbol draws itself. Its `graphics` and `connection_points` are then what was drawn once, and the rest is worked out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Smart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<smart::Repeat>,
    /// Its ready contacts. Which there are is said by the ways of its behaviour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<SmartContacts>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmartContacts {
    pub at: Pt,
    pub spacing: f64,
    #[serde(default, skip_serializing_if = "by_nothing")]
    pub worked_by: smart::WorkedBy,
}

fn by_nothing(w: &smart::WorkedBy) -> bool {
    *w == smart::WorkedBy::Nothing
}

impl Smart {
    /// Its ready contacts.
    pub fn contacts(&self) -> Option<smart::Contacts> {
        self.contacts.as_ref().map(|c| smart::Contacts { at: mpt(c.at), spacing: c.spacing, worked_by: c.worked_by })
    }
}

impl From<&smart::Smart> for Smart {
    fn from(s: &smart::Smart) -> Self {
        let contacts = s.contacts.map(|c| SmartContacts { at: pt(c.at), spacing: c.spacing, worked_by: c.worked_by });
        Smart { repeat: s.repeat.clone(), contacts }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub name: m::DefinitionName,
    pub origin: Option<Origin>,
    pub graphics: Vec<Graphic>,
    pub connection_points: Vec<ConnectionPointDef>,
    /// Groups of terminal keys joined inside the device. Left out when empty, so
    /// a definition without bridges is written, and hashed, exactly as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridges: Vec<Vec<m::PointKey>>,
    /// Text slots. Left out when empty, so existing hashes hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextSlot>,
    /// The symbol's own defaults. Left out when empty.
    #[serde(default, skip_serializing_if = "m::SymbolDefaults::is_empty")]
    pub defaults: m::SymbolDefaults,
    /// The origin an edited copy came from. Left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<Origin>,
    /// What a device this symbol starts is. Left out for `general`.
    #[serde(default, skip_serializing_if = "m::DeviceType::is_general")]
    pub device_type: m::DeviceType,
    /// A placed copy's part in its device. Left out for `other`.
    #[serde(default, skip_serializing_if = "m::PartRole::is_other")]
    pub part_role: m::PartRole,
    /// What the device it draws does in a circuit. Left out while it says nothing.
    #[serde(default, skip_serializing_if = "says_nothing")]
    pub behaviour: Box<m::objects::behaviour::Behaviour>,
    /// The states it can be drawn in. Left out while it has none.
    #[serde(default, skip_serializing_if = "SymbolStates::is_empty")]
    pub states: SymbolStates,
    /// How it draws itself. Left out for a symbol that is as it is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Smart>,
    /// How the device it draws stands on a panel. Left out while it says nothing.
    #[serde(default, skip_serializing_if = "stands_unsaid")]
    pub panel: Box<m::PanelSide>,
    /// Which drawing it is made for. Left out for a schematic.
    #[serde(default, skip_serializing_if = "m::DrawnFor::is_schematic")]
    pub drawn_for: m::DrawnFor,
}

fn stands_unsaid(p: &m::PanelSide) -> bool {
    p.is_empty()
}

/// A text slot of a definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSlot {
    pub text: m::SlotText,
    pub at: Pt,
    #[serde(default, skip_serializing_if = "is_left")]
    pub h: m::TextHAlign,
    #[serde(default, skip_serializing_if = "is_baseline")]
    pub v: m::TextVAlign,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: m::geometry::units::Radians,
}

fn is_zero(x: &m::geometry::units::Radians) -> bool {
    // -0.0 too: the canonical form does not keep its sign, so writing it would give a content hash
    // that the read-back value (0.0, left out) does not match.
    x.0 == 0.0
}

fn origin(o: &m::Origin) -> Origin {
    Origin { library: o.library, definition: o.definition, library_seq: o.library_seq, content_hash: o.content_hash }
}

fn morigin(o: Origin) -> m::Origin {
    m::Origin { library: o.library, definition: o.definition, library_seq: o.library_seq, content_hash: o.content_hash }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    Millimetre,
    Inch,
}

/// Project settings. `tag_padding` and `tag_prefixes` are
/// left out while they hold their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSettings {
    pub length_unit: LengthUnit,
    /// Written only when the project chose a padding, even one equal to the
    /// built-in; absent follows the built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_padding: Option<u8>,
    /// One `{library, definition, prefix}` row per symbol, by the symbol's identity; read strictly.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "m::naming::prefix::by_symbol")]
    pub tag_prefixes: m::naming::prefix::TagPrefixes,
    /// The cable tag prefix, written only when the project chose one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_prefix: Option<m::naming::prefix::TagPrefix>,
    /// The busbar tag prefix, written only when the project chose one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busbar_prefix: Option<m::naming::prefix::TagPrefix>,
    /// What each type letter stands for, by the letter; left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub letter_words: m::naming::prefix::LetterWords,
    /// Wire numbering and potential defaults: left out at its default.
    #[serde(default, skip_serializing_if = "is_default_wiring")]
    pub wiring: WiringSettings,
    /// Written only when the project chose a sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<SheetSpec>,
    /// Written only when the project chose a step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number_step: Option<u32>,
    /// Written only when the project chose a style,
    /// `page_zone` included; absent follows the built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_style: Option<ReferenceStyle>,
    /// Left out at the default `below`.
    #[serde(default, skip_serializing_if = "ContactMirror::is_below")]
    pub contact_mirror: ContactMirror,
    /// The diversity groups, the model's strict record; left out while empty.
    #[serde(default, skip_serializing_if = "m::objects::power::PowerSettings::is_empty")]
    pub power: m::objects::power::PowerSettings,
    /// What every terminal strip's blank part fields, bar length and marker card take, the model's strict record; left out
    /// while empty.
    #[serde(default, skip_serializing_if = "m::objects::devices::StripDefaults::is_empty")]
    pub strips: m::objects::devices::StripDefaults,
    /// The project's required-field rules and display names, the model's strict record; left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: m::objects::fields::FieldRules,
    /// The checks the project switches on or off, by name; left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: m::objects::checks::CheckSwitches,
    /// The image that is the project's logo; left out while it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<m::ImageId>,
    /// The logo on a print in Black; left out while it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_black: Option<m::ImageId>,
}

/// Where contact mirror tables go by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactMirror {
    #[default]
    Below,
    Right,
    Off,
}

impl ContactMirror {
    fn is_below(&self) -> bool {
        *self == ContactMirror::Below
    }
}

fn is_default_wiring(w: &WiringSettings) -> bool {
    *w == WiringSettings::from(&m::connectivity::wiring::WiringSettings::default())
}

/// How automatic wire numbers are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scheme {
    #[serde(rename = "potential")]
    Potential,
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "page-column")]
    PageColumn,
}

fn yes() -> bool {
    true
}

/// One row of the potentials table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotentialDef {
    /// What wires, routes and wire types name the row by. Required: a row without one is a read error.
    pub id: m::PotentialId,
    pub name: m::connectivity::wiring::PotentialName,
    /// Left out when the potential's numbers have no prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<m::connectivity::wiring::NumberPrefix>,
    pub numbered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<m::connectivity::supply::Supply>,
    /// The supply is the project's incoming one; left out when it is the row's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_incoming: bool,
    /// Whether the checks on supplies and joins count it; left out when they do.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub checked: bool,
    /// The name is drawn past each open end of its lines; left out when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_at_ends: bool,
    /// Left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<m::connectivity::wiring::PotentialKind>,
    /// Left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fed_by: Option<DeviceId>,
    /// In amperes; left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_at: Option<m::geometry::units::Amps>,
    /// The wire type its wires take; left out when none is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<m::StyleRef>,
    /// The colour its wires take; left out when none is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<m::objects::wire::Colours>,
    /// The size its wires take, `0.75` or `18 AWG`; left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smallest_size: Option<m::objects::wire::WireSize>,
    /// What it says of its lines over its wire type; left out when nothing.
    #[serde(default, skip_serializing_if = "m::objects::styles::wire::LineLook::is_empty")]
    pub look: m::objects::styles::wire::LineLook,
    /// The test pulse a safety potential carries; left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<m::objects::test_pulse::TestPulse>,
    /// Left out when not typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<m::connectivity::wiring::PotentialText>,
}

/// Wiring settings. `colour_style` is left out at its default; the label height, rule
/// and shortest labelled wire are written only when the project chose them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WiringSettings {
    pub scheme: Scheme,
    /// Absent follows the built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digits: Option<u8>,
    /// Left out when a net with no potential is numbered with no prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unclassified_prefix: Option<m::connectivity::wiring::NumberPrefix>,
    pub potentials: Vec<PotentialDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour_style: Option<m::geometry::colour::ColourWords>,
    /// Written only when the project chose a height, even one equal to the
    /// built-in; absent follows the built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_height: Option<f64>,
    /// Left out at its default, like its neighbours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_rule: Option<m::connectivity::wiring::LabelRule>,
    /// Left out at its default, like its neighbours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_min_length: Option<f64>,
    /// What one wire number counts, `net` or `conductor`; left out at `net`.
    #[serde(default, skip_serializing_if = "m::connectivity::wiring::NumberBy::is_net")]
    pub number_by: m::connectivity::wiring::NumberBy,
    /// The connection point marked as the neutral and earth bond; left out when none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral_earth_bond: Option<ConnectionPointId>,
}

impl Default for WiringSettings {
    fn default() -> Self {
        WiringSettings::from(&m::connectivity::wiring::WiringSettings::default())
    }
}

impl From<&m::connectivity::wiring::WiringSettings> for WiringSettings {
    fn from(w: &m::connectivity::wiring::WiringSettings) -> Self {
        WiringSettings {
            scheme: match w.scheme {
                m::connectivity::wiring::Scheme::Potential => Scheme::Potential,
                m::connectivity::wiring::Scheme::Page => Scheme::Page,
                m::connectivity::wiring::Scheme::PageColumn => Scheme::PageColumn,
            },
            digits: w.digits,
            unclassified_prefix: w.unclassified_prefix.clone(),
            potentials: w
                .potentials
                .iter()
                .map(|p| PotentialDef {
                    id: p.id,
                    name: p.name.clone(),
                    prefix: p.prefix.clone(),
                    numbered: p.numbered,
                    supply: p.supply,
                    follows_incoming: p.follows_incoming,
                    checked: p.checked,
                    name_at_ends: p.name_at_ends,
                    kind: p.kind,
                    fed_by: p.fed_by,
                    protected_at: p.protected_at,
                    wire_type: p.wire_type.clone(),
                    colours: p.colours.clone(),
                    smallest_size: p.smallest_size,
                    look: p.look.clone(),
                    test_pulse: p.test_pulse.clone(),
                    description: p.description.clone(),
                })
                .collect(),
            colour_style: w.colour_style,
            label_height: w.label_height,
            label_rule: w.label_rule,
            label_min_length: w.label_min_length,
            number_by: w.number_by,
            neutral_earth_bond: w.neutral_earth_bond,
        }
    }
}

fn labels(l: m::GridLabels) -> GridLabels {
    match l {
        m::GridLabels::Letters => GridLabels::Letters,
        m::GridLabels::Numbers => GridLabels::Numbers,
    }
}

fn mlabels(l: GridLabels) -> m::GridLabels {
    match l {
        GridLabels::Letters => m::GridLabels::Letters,
        GridLabels::Numbers => m::GridLabels::Numbers,
    }
}

impl From<&m::SheetSpec> for SheetSpec {
    fn from(s: &m::SheetSpec) -> Self {
        SheetSpec {
            width: s.width,
            height: s.height,
            columns: s.columns,
            rows: s.rows,
            column_labels: labels(s.column_labels),
            row_labels: labels(s.row_labels),
        }
    }
}

impl From<WiringSettings> for m::connectivity::wiring::WiringSettings {
    fn from(w: WiringSettings) -> Self {
        m::connectivity::wiring::WiringSettings {
            scheme: match w.scheme {
                Scheme::Potential => m::connectivity::wiring::Scheme::Potential,
                Scheme::Page => m::connectivity::wiring::Scheme::Page,
                Scheme::PageColumn => m::connectivity::wiring::Scheme::PageColumn,
            },
            digits: w.digits,
            unclassified_prefix: w.unclassified_prefix,
            potentials: w
                .potentials
                .into_iter()
                .map(|p| m::connectivity::wiring::PotentialDef {
                    id: p.id,
                    name: p.name,
                    prefix: p.prefix,
                    numbered: p.numbered,
                    supply: p.supply,
                    follows_incoming: p.follows_incoming,
                    checked: p.checked,
                    name_at_ends: p.name_at_ends,
                    kind: p.kind,
                    fed_by: p.fed_by,
                    protected_at: p.protected_at,
                    wire_type: p.wire_type,
                    colours: p.colours,
                    smallest_size: p.smallest_size,
                    look: p.look,
                    test_pulse: p.test_pulse,
                    description: p.description,
                })
                .collect(),
            colour_style: w.colour_style,
            label_height: w.label_height,
            label_rule: w.label_rule,
            label_min_length: w.label_min_length,
            number_by: w.number_by,
            neutral_earth_bond: w.neutral_earth_bond,
        }
    }
}

impl From<SheetSpec> for m::SheetSpec {
    fn from(s: SheetSpec) -> Self {
        m::SheetSpec {
            width: s.width,
            height: s.height,
            columns: s.columns,
            rows: s.rows,
            column_labels: mlabels(s.column_labels),
            row_labels: mlabels(s.row_labels),
        }
    }
}

/// An entry of the tree of locations or of functions, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DesignationId {
    Location(m::LocationId),
    Function(m::FunctionId),
}

impl DesignationId {
    fn of(entry: &m::DesignationEntry) -> Self {
        match entry {
            m::DesignationEntry::Location(e) => DesignationId::Location(e.id),
            m::DesignationEntry::Function(e) => DesignationId::Function(e.id),
        }
    }

    /// The entry in `project`.
    fn entry(self, project: &m::Project) -> Option<m::DesignationEntry> {
        match self {
            DesignationId::Location(id) => project.location(id).cloned().map(m::DesignationEntry::Location),
            DesignationId::Function(id) => project.function(id).cloned().map(m::DesignationEntry::Function),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ObjectRef {
    Device(DeviceId),
    Wire(WireId),
    Cable(CableId),
    Page(PageId),
    Project,
    /// The standard's registry values.
    Standard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Author {
    User,
    Agent(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TxKind {
    Edit,
    Restore,
    Undo(TxId),
    Redo(TxId),
    /// A merge: `{"merge": {"source": hex, "source_head": {seq, chain},
    /// "ancestor": {branch, seq, chain}}}`.
    Merge(MergeKind),
}

/// Where a merge came from, as recorded (hex IDs and chain values).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeKind {
    pub source: Hex<16>,
    pub source_head: MergeStep,
    pub ancestor: MergeAncestor,
}

/// A step of the source: its `seq` and chain value.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeStep {
    pub seq: u64,
    pub chain: Hex<32>,
}

/// The common ancestor: a branch, its step and chain value.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeAncestor {
    pub branch: Hex<16>,
    pub seq: u64,
    pub chain: Hex<32>,
}

/// Bytes written as lower-case hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hex<const N: usize>(pub [u8; N]);

impl<const N: usize> Serialize for Hex<N> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }
}

impl<'de, const N: usize> Deserialize<'de> for Hex<N> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        let bad = || serde::de::Error::custom(format!("{t:?} is not {N} bytes of lower-case hex"));
        if t.len() != N * 2 || !t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(bad());
        }
        let mut out = [0u8; N];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = t.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(bad)?;
        }
        Ok(Hex(out))
    }
}

/// An op, at [`OP_VERSION`]. In the file each op is written flat:
/// `{"op": "<Name>", "v": 1, …fields…}` (see [`crate::record`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Op {
    AddPage {
        id: PageId,
        page: Page,
        index: u64,
    },
    RemovePage {
        id: PageId,
        page: Page,
        index: u64,
    },
    ModifyPage {
        id: PageId,
        changes: Changes,
    },
    AddLayer {
        id: LayerId,
        layer: Layer,
    },
    RemoveLayer {
        id: LayerId,
        layer: Layer,
    },
    AddItem {
        id: ItemId,
        item: Item,
    },
    ModifyItem {
        id: ItemId,
        changes: Changes,
    },
    RemoveItem {
        id: ItemId,
        item: Item,
    },
    CreateDevice {
        id: DeviceId,
        device: Device,
    },
    DeleteDevice {
        id: DeviceId,
        device: Device,
    },
    ModifyDevice {
        id: DeviceId,
        changes: Changes,
    },
    SetDeviceDefinition {
        id: DeviceId,
        before: Option<DefinitionId>,
        after: Option<DefinitionId>,
    },
    AddConnectionPoint {
        id: ConnectionPointId,
        connection_point: ConnectionPoint,
    },
    RemoveConnectionPoint {
        id: ConnectionPointId,
        connection_point: ConnectionPoint,
    },
    ModifyConnectionPoint {
        id: ConnectionPointId,
        changes: Changes,
    },
    LinkRepresentation {
        id: RepresentationId,
        rep: Representation,
    },
    ModifyRepresentation {
        id: RepresentationId,
        changes: Changes,
    },
    UnlinkRepresentation {
        id: RepresentationId,
        rep: Representation,
    },
    CreateWire {
        id: WireId,
        wire: Wire,
    },
    DeleteWire {
        id: WireId,
        wire: Wire,
    },
    ModifyWire {
        id: WireId,
        changes: Changes,
    },
    AddRoute {
        id: RouteId,
        route: Route,
    },
    RemoveRoute {
        id: RouteId,
        route: Route,
    },
    ModifyRoute {
        id: RouteId,
        changes: Changes,
    },
    CreateCable {
        id: CableId,
        cable: Cable,
    },
    DeleteCable {
        id: CableId,
        cable: Cable,
    },
    ModifyCable {
        id: CableId,
        changes: Changes,
    },
    SetProperty {
        object: ObjectRef,
        key: String,
        before: Option<String>,
        after: Option<String>,
    },
    EmbedDefinition {
        id: DefinitionId,
        definition: Definition,
    },
    RemoveDefinition {
        id: DefinitionId,
        definition: Definition,
    },
    SetProjectSettings {
        changes: Changes,
    },
    NameVersion {
        name: m::PointName,
        at: u64,
        /// A version's description; left out of the record when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    UnnameVersion {
        name: m::PointName,
        at: u64,
        /// A version's description; left out of the record when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    AddFolder {
        id: FolderId,
        folder: Folder,
        index: u64,
    },
    RemoveFolder {
        id: FolderId,
        folder: Folder,
        index: u64,
    },
    ModifyFolder {
        id: FolderId,
        changes: Changes,
    },
    /// One style record; changed whole when there is none before or after.
    SetStyle {
        layer: StyleLayer,
        catalogue: m::StyleCatalogue,
        id: m::StyleRef,
        changes: Changes,
    },
    /// A library the project uses, its copy with it: the fields that changed, or the whole of it where there is none before or after.
    SetLibrary {
        id: LibraryId,
        changes: Changes,
    },
    /// The library that is the project's standard.
    SetStandard {
        before: Option<LibraryId>,
        after: Option<LibraryId>,
    },
    /// One level's rule for a field, the model's strict record; changed whole when there is none before or after.
    SetFieldRule {
        at: m::objects::fields::RuleLevel,
        field: m::objects::fields::FieldId,
        changes: Changes,
    },
    /// One level's switch of a check (`null`: the level below decides).
    SetCheckSwitch {
        at: m::objects::fields::RuleLevel,
        check: m::objects::checks::CheckKind,
        before: Option<bool>,
        after: Option<bool>,
    },
    /// An output set made.
    CreateOutputSet {
        id: m::OutputSetId,
        set: m::objects::output_set::OutputSet,
    },
    /// An output set removed.
    DeleteOutputSet {
        id: m::OutputSetId,
        set: m::objects::output_set::OutputSet,
    },
    /// An output set's name or settings changed: anything but its pages.
    ModifyOutputSet {
        id: m::OutputSetId,
        changes: Changes,
    },
    /// What an output set leaves out of one page; changed whole when it is nothing before or after.
    SetOutputPage {
        id: m::OutputSetId,
        page: m::PageId,
        changes: Changes,
    },
    /// A report made, or a ready-made one changed for the first time (then its whole record).
    CreateReport {
        id: m::ReportId,
        report: m::objects::report::Report,
    },
    /// A report removed; a ready-made one is as shipped again.
    DeleteReport {
        id: m::ReportId,
        report: m::objects::report::Report,
    },
    /// The choices of a report changed.
    ModifyReport {
        id: m::ReportId,
        changes: Changes,
    },
    /// The Order qty of a BOM row typed, changed or cleared (`null`: worked out); the model's strict records.
    SetBomOrder {
        row: Box<m::objects::bom::BomRowId>,
        before: Option<m::objects::bom::OrderQty>,
        after: Option<m::objects::bom::OrderQty>,
    },
    /// A group of the parts list named, changed or taken away (`null`); the model's strict records.
    SetBomGroup {
        id: m::BomGroupId,
        before: Option<Box<m::objects::item_order::ItemGroup>>,
        after: Option<Box<m::objects::item_order::ItemGroup>>,
    },
    /// A part given its place in the parts list, moved, or left to wait again (`null`); the model's strict records.
    SetBomPlace {
        part: Box<m::objects::bom::RowPart>,
        before: Option<Box<m::objects::item_order::ItemPlace>>,
        after: Option<Box<m::objects::item_order::ItemPlace>>,
    },
    /// A finding ignored, its reason changed, or put back (`null`: not ignored); the model's strict records.
    SetIgnore {
        finding: m::objects::checks::Finding,
        before: Option<m::objects::checks::Ignore>,
        after: Option<m::objects::checks::Ignore>,
    },
    /// A location or function added, taken out, or changed (renamed, described, put under another parent); the
    /// model's strict records.
    AddDesignation(m::DesignationEntry),
    RemoveDesignation(m::DesignationEntry),
    ModifyDesignation {
        of: DesignationId,
        changes: Changes,
    },
    /// The project's own data, the model's strict record.
    ModifyProject {
        changes: Changes,
    },
    /// A link between two devices made or removed, the model's strict record.
    AddDeviceLink {
        id: m::LinkId,
        link: m::DeviceLink,
    },
    RemoveDeviceLink {
        id: m::LinkId,
        link: m::DeviceLink,
    },
    /// A drawing aid made, removed or changed, the model's strict record.
    CreateAid {
        id: m::AidId,
        aid: m::Aid,
    },
    DeleteAid {
        id: m::AidId,
        aid: m::Aid,
    },
    ModifyAid {
        id: m::AidId,
        changes: Changes,
    },
    /// A loose part made, removed or changed, the model's strict record.
    CreateLoosePart {
        id: m::LoosePartId,
        part: m::objects::loose_part::LoosePart,
    },
    DeleteLoosePart {
        id: m::LoosePartId,
        part: m::objects::loose_part::LoosePart,
    },
    ModifyLoosePart {
        id: m::LoosePartId,
        changes: Changes,
    },
    /// An enclosure made, removed or changed, the model's strict record.
    CreateEnclosure {
        id: m::EnclosureId,
        enclosure: m::Enclosure,
    },
    DeleteEnclosure {
        id: m::EnclosureId,
        enclosure: m::Enclosure,
    },
    ModifyEnclosure {
        id: m::EnclosureId,
        changes: Changes,
    },
    /// A panel item made, removed or changed, the model's strict record.
    CreatePanelItem {
        id: m::PanelItemId,
        item: m::PanelItem,
    },
    DeletePanelItem {
        id: m::PanelItemId,
        item: m::PanelItem,
    },
    ModifyPanelItem {
        id: m::PanelItemId,
        changes: Changes,
    },
    /// An underlay made, removed or changed, the model's strict record.
    CreateUnderlay {
        id: m::UnderlayId,
        underlay: Box<m::Underlay>,
    },
    DeleteUnderlay {
        id: m::UnderlayId,
        underlay: Box<m::Underlay>,
    },
    ModifyUnderlay {
        id: m::UnderlayId,
        changes: Changes,
    },
    /// An image kept in the project, made, removed or changed: its bytes are named by their hash.
    CreateImage {
        id: m::ImageId,
        image: Box<m::Image>,
    },
    DeleteImage {
        id: m::ImageId,
        image: Box<m::Image>,
    },
    ModifyImage {
        id: m::ImageId,
        changes: Changes,
    },
    CreateAttachment {
        id: m::AttachmentId,
        attachment: Box<m::Attachment>,
    },
    DeleteAttachment {
        id: m::AttachmentId,
        attachment: Box<m::Attachment>,
    },
    ModifyAttachment {
        id: m::AttachmentId,
        changes: Changes,
    },
    /// An image placed on a page, put there, removed or changed.
    CreatePlacedImage {
        id: m::PlacedImageId,
        placed: Box<m::PlacedImage>,
    },
    DeletePlacedImage {
        id: m::PlacedImageId,
        placed: Box<m::PlacedImage>,
    },
    ModifyPlacedImage {
        id: m::PlacedImageId,
        changes: Changes,
    },
}

/// Where a style record lives.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StyleLayer {
    Standard,
    Project,
}

/// A style record: the model's strict record, its typed body as is.
pub type StyleRecord = m::StyleRecord;

fn layer(l: m::StyleLayer) -> StyleLayer {
    match l {
        m::StyleLayer::Standard => StyleLayer::Standard,
        m::StyleLayer::Project => StyleLayer::Project,
    }
}

fn mlayer(l: StyleLayer) -> m::StyleLayer {
    match l {
        StyleLayer::Standard => m::StyleLayer::Standard,
        StyleLayer::Project => m::StyleLayer::Project,
    }
}

/// The version every op is written in; an op of any other version is refused.
pub const OP_VERSION: u64 = 1;

// ---------------------------------------------------------------------------------------------
// model → record

impl From<&m::Color> for Color {
    fn from(c: &m::Color) -> Self {
        match *c {
            m::Color::ByLayer => Color::ByLayer,
            m::Color::ByBlock => Color::ByBlock,
            m::Color::Index(i) => Color::Index(i),
            m::Color::Rgb(v) => Color::Rgb(v),
        }
    }
}

impl From<&m::Style> for Style {
    fn from(s: &m::Style) -> Self {
        Style { layer: s.layer, color: (&s.color).into(), linetype: s.linetype.clone(), lineweight: s.lineweight }
    }
}

impl From<&m::Primitive> for Primitive {
    fn from(p: &m::Primitive) -> Self {
        match p {
            m::Primitive::Line { a, b } => Primitive::Line { a: pt(*a), b: pt(*b) },
            m::Primitive::Polyline { vertices, closed, bulges } => {
                Primitive::Polyline { vertices: vertices.iter().copied().map(pt).collect(), closed: *closed, bulges: bulges.clone() }
            }
            m::Primitive::Arc { center, radius, start, end } => Primitive::Arc { center: pt(*center), radius: *radius, start: *start, end: *end },
            m::Primitive::Circle { center, radius } => Primitive::Circle { center: pt(*center), radius: *radius },
            m::Primitive::Text { at, height, rotation, value, halign, valign, width } => Primitive::Text {
                at: pt(*at),
                height: *height,
                rotation: *rotation,
                value: value.clone(),
                halign: *halign,
                valign: *valign,
                width: *width,
            },
            m::Primitive::Point { at } => Primitive::Point { at: pt(*at) },
        }
    }
}

impl From<&m::Item> for Item {
    fn from(i: &m::Item) -> Self {
        let kind = match &i.kind {
            m::ItemKind::Primitive(p) => ItemKind::Primitive(p.into()),
            m::ItemKind::Symbol(s) => ItemKind::Symbol(SymbolInstance {
                definition: s.definition,
                placement: Placement {
                    origin: pt(s.placement.origin),
                    rotation: s.placement.rotation,
                    mirror: s.placement.mirror,
                    scale: s.placement.scale,
                },
            }),
        };
        Item { page: i.page, style: (&i.style).into(), kind, fill: i.fill.map(Into::into), order: i.order }
    }
}

impl From<&m::Device> for Device {
    fn from(c: &m::Device) -> Self {
        Device {
            tag: c.tag.clone(),
            description: c.description.clone(),
            main: c.main.clone(),
            accessories: c.accessories.clone(),
            location: c.location,
            part_locations: c.part_locations.clone(),
            function: c.function,
            part_of: c.part_of.clone(),
            symbol_links: c.symbol_links.clone(),
            images: c.images.clone(),
            network_connections: c.network_connections.clone(),
            has_polarity: c.has_polarity,
            behaviour: c.behaviour.clone(),
            rating_note: c.rating_note.clone(),
            properties: c.properties.clone(),
            definition: c.definition,
            device_type: c.device_type.clone(),
            user: c.user.clone(),
            datasheet: c.datasheet.clone(),
        }
    }
}

impl From<&m::ConnectionPoint> for ConnectionPoint {
    fn from(t: &m::ConnectionPoint) -> Self {
        ConnectionPoint {
            owner: t.owner,
            label: t.label.clone(),
            key: t.key.clone(),
            accepts: t.accepts,
            polarity: t.polarity,
            protective_earth: t.protective_earth,
            not_used: t.not_used,
            heading: t.heading.clone(),
            seat: t.seat,
            test_pulse: t.test_pulse.clone(),
            role: t.role,
        }
    }
}

impl From<&m::Representation> for Representation {
    fn from(r: &m::Representation) -> Self {
        Representation {
            subject: match r.subject {
                m::Subject::Device(c) => Subject::Device(c),
                m::Subject::Wire(c) => Subject::Wire(c),
                m::Subject::Cable(c) => Subject::Cable(c),
                m::Subject::Route(c) => Subject::Route(c),
                m::Subject::Aid(c) => Subject::Aid(c),
            },
            page: r.page,
            form: match &r.form {
                m::Form::Drawn => Form::Drawn,
                m::Form::Symbol => Form::Symbol,
                m::Form::Footprint(p) => Form::Footprint(p.clone()),
                m::Form::Slash { cores } => Form::Slash { cores: cores.clone() },
                m::Form::CableEnd { direction, link } => Form::CableEnd { direction: *direction, link: *link },
            },
            role: r.role,
            items: r.items.clone(),
            connection_points: r.connection_points.iter().map(|(k, v)| (*k, pt(*v))).collect(),
            texts: r.texts.clone(),
            description: r.description.clone(),
            locked: r.locked,
            draws: r.draws.clone(),
        }
    }
}

impl From<&m::Wire> for Wire {
    fn from(c: &m::Wire) -> Self {
        Wire {
            net: c.net,
            conductor: c.conductor,
            net_order: c.net_order,
            ends: c.ends,
            order_from: c.order_from,
            wire_type: c.wire_type.clone(),
            size: c.size,
            colours: c.colours.clone(),
            number: c.number.clone(),
            potential: c.potential,
            rating: c.rating,
            current_drawn: c.current_drawn,
            protected_by: c.protected_by,
            busbar: c.busbar,
            length: c.length,
            user: c.user.clone(),
            display: c.display.clone(),
        }
    }
}

impl From<&m::Route> for Route {
    fn from(r: &m::Route) -> Self {
        let end = |e: m::RouteEnd| match e {
            m::RouteEnd::Point(t) => RouteEnd::Point(t),
            m::RouteEnd::On { route, at } => RouteEnd::On { route, at: pt(at) },
            m::RouteEnd::Free => RouteEnd::Free,
        };
        Route {
            page: r.page,
            points: r.points.iter().map(|p| pt(*p)).collect(),
            ends: r.ends.map(end),
            potential: r.potential,
            label_at: r.label_at.clone(),
            label_form: r.label_form,
            length_at: r.length_at,
        }
    }
}

impl From<Route> for m::Route {
    fn from(r: Route) -> Self {
        let end = |e: RouteEnd| match e {
            RouteEnd::Point(t) => m::RouteEnd::Point(t),
            RouteEnd::On { route, at } => m::RouteEnd::On { route, at: mpt(at) },
            RouteEnd::Free => m::RouteEnd::Free,
        };
        m::Route {
            page: r.page,
            points: r.points.into_iter().map(mpt).collect(),
            ends: r.ends.map(end),
            potential: r.potential,
            label_at: r.label_at,
            label_form: r.label_form,
            length_at: r.length_at,
        }
    }
}

impl From<&m::Core> for Core {
    fn from(c: &m::Core) -> Self {
        Core {
            id: c.id,
            label: c.label.clone(),
            colours: c.colours.clone(),
            purpose: c.purpose.into(),
            position: c.position.into(),
            line: c.line,
            through: c.through.clone(),
            size: c.size,
            group: c.group,
        }
    }
}

impl From<&m::Cable> for Cable {
    fn from(c: &m::Cable) -> Self {
        Cable {
            tag: c.tag.clone(),
            description: c.description.clone(),
            properties: c.properties.clone(),
            cores: c.cores.iter().map(Into::into).collect(),
            offer: c.offer.clone(),
            cable_type: c.cable_type.clone(),
            supplied: c.supplied,
            shield: c.shield,
            rating: c.rating,
            current_drawn: c.current_drawn,
            protected_by: c.protected_by,
            from_end: c.from_end,
            part: c.part.clone(),
            length: c.length,
            ends: c.ends.clone(),
            user: c.user.clone(),
            form: c.form,
        }
    }
}

fn point_def(t: &m::ConnectionPointDef, more: Option<smart::Role>) -> ConnectionPointDef {
    ConnectionPointDef {
        key: t.key.clone(),
        label: t.label.clone(),
        at: pt(t.at),
        accepts: t.accepts,
        polarity: t.polarity,
        role: t.role,
        earth: t.earth,
        more,
    }
}

impl From<&m::Definition> for Definition {
    fn from(d: &m::Definition) -> Self {
        // Of one that draws itself what was drawn once, and not what comes of it.
        let (graphics, connection_points) = match &d.smart {
            Some(s) => {
                (s.graphics.iter().map(|g| Graphic::once(&g.piece, g.more)).collect(), s.points.iter().map(|p| point_def(&p.piece, p.more)).collect())
            }
            None => (d.graphics.iter().map(Into::into).collect(), d.connection_points.iter().map(|t| point_def(t, None)).collect()),
        };
        Definition {
            name: d.name.clone(),
            origin: d.origin.as_ref().map(origin),
            graphics,
            connection_points,
            bridges: d.bridges.clone(),
            texts: d.texts.iter().map(|t| TextSlot { text: t.text.clone(), at: pt(t.at), h: t.h, v: t.v, rotation: t.rotation }).collect(),
            defaults: d.defaults.clone(),
            derived_from: d.derived_from.as_ref().map(origin),
            device_type: d.device_type.clone(),
            part_role: d.part_role,
            behaviour: d.behaviour.clone(),
            states: SymbolStates {
                list: d.states.list.clone(),
                only_in: d.states.only_in.iter().map(|o| OnlyIn { states: o.states.clone(), graphic: (&o.shape).into() }).collect(),
            },
            smart: d.smart.as_deref().map(Into::into),
            panel: d.panel.clone(),
            drawn_for: d.drawn_for,
        }
    }
}

impl From<&m::Page> for Page {
    fn from(p: &m::Page) -> Self {
        Page {
            title: p.title.clone(),
            number: p.number.clone(),
            folder: p.folder,
            kind: p.kind,
            page_type: p.page_type.clone(),
            sheet: p.sheet.as_ref().map(SheetSpec::from),
            title_block: p.title_block.clone(),
            location: p.location,
            function: p.function,
            panel_labels: p.panel_labels.clone(),
            panel_looks: p.panel_looks.iter().map(|(id, l)| (*id, (*l).into())).collect(),
            user: p.user.clone(),
            display: p.display.clone(),
        }
    }
}

impl From<Page> for m::Page {
    fn from(p: Page) -> Self {
        m::Page {
            title: p.title,
            number: p.number,
            folder: p.folder,
            kind: p.kind,
            page_type: p.page_type,
            sheet: p.sheet.map(m::SheetSpec::from),
            title_block: p.title_block,
            location: p.location,
            function: p.function,
            panel_labels: p.panel_labels,
            panel_looks: p.panel_looks.into_iter().map(|(id, l)| (id, l.into())).collect(),
            user: p.user,
            display: p.display,
        }
    }
}

impl From<&m::Folder> for Folder {
    fn from(f: &m::Folder) -> Self {
        Folder { name: f.name.clone(), parent: f.parent, start: f.start.clone() }
    }
}

impl From<Folder> for m::Folder {
    fn from(f: Folder) -> Self {
        m::Folder { name: f.name, parent: f.parent, start: f.start }
    }
}

impl From<&m::ProjectSettings> for ProjectSettings {
    fn from(s: &m::ProjectSettings) -> Self {
        ProjectSettings {
            length_unit: match s.length_unit {
                m::LengthUnit::Millimetre => LengthUnit::Millimetre,
                m::LengthUnit::Inch => LengthUnit::Inch,
            },
            tag_padding: s.tag_padding,
            tag_prefixes: s.tag_prefixes.clone(),
            cable_prefix: s.cable_prefix.clone(),
            busbar_prefix: s.busbar_prefix.clone(),
            letter_words: s.letter_words.clone(),
            wiring: WiringSettings::from(&s.wiring),
            sheet: s.sheet.as_ref().map(SheetSpec::from),
            page_number_step: s.page_number_step,
            reference_style: s.reference_style.map(|r| match r {
                m::ReferenceStyle::PageColumnRow => ReferenceStyle::PageColumnRow,
                m::ReferenceStyle::PageColumn => ReferenceStyle::PageColumn,
                m::ReferenceStyle::PageZone => ReferenceStyle::PageZone,
            }),
            contact_mirror: match s.contact_mirror {
                m::ContactMirror::Below => ContactMirror::Below,
                m::ContactMirror::Right => ContactMirror::Right,
                m::ContactMirror::Off => ContactMirror::Off,
            },
            power: s.power.clone(),
            strips: s.strips.clone(),
            fields: s.fields.clone(),
            checks: s.checks.clone(),
            logo: s.logo,
            logo_black: s.logo_black,
        }
    }
}

fn object(o: m::ObjectRef) -> ObjectRef {
    match o {
        m::ObjectRef::Device(c) => ObjectRef::Device(c),
        m::ObjectRef::Wire(c) => ObjectRef::Wire(c),
        m::ObjectRef::Cable(c) => ObjectRef::Cable(c),
        m::ObjectRef::Page(p) => ObjectRef::Page(p),
        m::ObjectRef::Project => ObjectRef::Project,
        m::ObjectRef::Standard => ObjectRef::Standard,
    }
}

impl Op {
    /// The record of `op`: a change of an object holds only the fields that differ.
    ///
    /// # Errors
    /// An object that cannot be written as a record.
    pub fn of(op: &m::Op) -> Result<Op, serde_json::Error> {
        let ix = |i: usize| i as u64;
        Ok(match op {
            m::Op::AddPage { id, page, index } => Op::AddPage { id: *id, page: page.into(), index: ix(*index) },
            m::Op::RemovePage { id, page, index } => Op::RemovePage { id: *id, page: page.into(), index: ix(*index) },
            m::Op::ModifyPage { id, before, after } => Op::ModifyPage { id: *id, changes: changed::<_, Page>(before, after)? },
            m::Op::AddLayer { id, layer } => Op::AddLayer { id: *id, layer: Layer { name: layer.name.clone() } },
            m::Op::RemoveLayer { id, layer } => Op::RemoveLayer { id: *id, layer: Layer { name: layer.name.clone() } },
            m::Op::AddItem { id, item } => Op::AddItem { id: *id, item: item.into() },
            m::Op::ModifyItem { id, before, after } => Op::ModifyItem { id: *id, changes: changed::<_, Item>(before, after)? },
            m::Op::RemoveItem { id, item } => Op::RemoveItem { id: *id, item: item.into() },
            m::Op::CreateDevice { id, device } => Op::CreateDevice { id: *id, device: device.into() },
            m::Op::DeleteDevice { id, device } => Op::DeleteDevice { id: *id, device: device.into() },
            m::Op::ModifyDevice { id, before, after } => Op::ModifyDevice { id: *id, changes: changed::<_, Device>(before, after)? },
            m::Op::SetDeviceDefinition { id, before, after } => Op::SetDeviceDefinition { id: *id, before: *before, after: *after },
            m::Op::AddConnectionPoint { id, connection_point } => Op::AddConnectionPoint { id: *id, connection_point: connection_point.into() },
            m::Op::RemoveConnectionPoint { id, connection_point } => Op::RemoveConnectionPoint { id: *id, connection_point: connection_point.into() },
            m::Op::ModifyConnectionPoint { id, before, after } => {
                Op::ModifyConnectionPoint { id: *id, changes: changed::<_, ConnectionPoint>(before, after)? }
            }
            m::Op::LinkRepresentation { id, rep } => Op::LinkRepresentation { id: *id, rep: rep.into() },
            m::Op::ModifyRepresentation { id, before, after } => {
                Op::ModifyRepresentation { id: *id, changes: changed::<_, Representation>(before, after)? }
            }
            m::Op::UnlinkRepresentation { id, rep } => Op::UnlinkRepresentation { id: *id, rep: rep.into() },
            m::Op::CreateWire { id, wire } => Op::CreateWire { id: *id, wire: wire.into() },
            m::Op::DeleteWire { id, wire } => Op::DeleteWire { id: *id, wire: wire.into() },
            m::Op::ModifyWire { id, before, after } => Op::ModifyWire { id: *id, changes: changed::<_, Wire>(before, after)? },
            m::Op::AddRoute { id, route } => Op::AddRoute { id: *id, route: route.into() },
            m::Op::RemoveRoute { id, route } => Op::RemoveRoute { id: *id, route: route.into() },
            m::Op::ModifyRoute { id, before, after } => Op::ModifyRoute { id: *id, changes: changed::<_, Route>(before, after)? },
            m::Op::CreateCable { id, cable } => Op::CreateCable { id: *id, cable: cable.into() },
            m::Op::DeleteCable { id, cable } => Op::DeleteCable { id: *id, cable: cable.into() },
            m::Op::ModifyCable { id, before, after } => Op::ModifyCable { id: *id, changes: changed::<_, Cable>(before, after)? },
            m::Op::SetProperty { object: o, key, before, after } => {
                Op::SetProperty { object: object(*o), key: key.clone(), before: before.clone(), after: after.clone() }
            }
            m::Op::EmbedDefinition { id, definition } => Op::EmbedDefinition { id: *id, definition: definition.into() },
            m::Op::RemoveDefinition { id, definition } => Op::RemoveDefinition { id: *id, definition: definition.into() },
            m::Op::SetProjectSettings { before, after } => Op::SetProjectSettings { changes: changed::<_, ProjectSettings>(before, after)? },
            m::Op::NameVersion { name, at, description } => Op::NameVersion { name: name.clone(), at: *at, description: description.clone() },
            m::Op::UnnameVersion { name, at, description } => Op::UnnameVersion { name: name.clone(), at: *at, description: description.clone() },
            m::Op::AddFolder { id, folder, index } => Op::AddFolder { id: *id, folder: folder.into(), index: ix(*index) },
            m::Op::RemoveFolder { id, folder, index } => Op::RemoveFolder { id: *id, folder: folder.into(), index: ix(*index) },
            m::Op::ModifyFolder { id, before, after } => Op::ModifyFolder { id: *id, changes: changed::<_, Folder>(before, after)? },
            m::Op::SetStyle { layer: l, catalogue, id, before, after } => {
                Op::SetStyle { layer: layer(*l), catalogue: *catalogue, id: id.clone(), changes: Changes::between(before.as_ref(), after.as_ref())? }
            }
            m::Op::SetLibrary { id, before, after } => Op::SetLibrary { id: *id, changes: Changes::between(before.as_deref(), after.as_deref())? },
            m::Op::SetStandard { before, after } => Op::SetStandard { before: *before, after: *after },
            m::Op::SetFieldRule { at, field, before, after } => {
                Op::SetFieldRule { at: *at, field: *field, changes: Changes::between(before.as_ref(), after.as_ref())? }
            }
            m::Op::AddDesignation(e) => Op::AddDesignation(e.clone()),
            m::Op::RemoveDesignation(e) => Op::RemoveDesignation(e.clone()),
            m::Op::ModifyDesignation { before, after } => {
                Op::ModifyDesignation { of: DesignationId::of(before), changes: Changes::between(Some(before), Some(after))? }
            }
            m::Op::ModifyProject { before, after } => Op::ModifyProject { changes: Changes::between(Some(before), Some(after))? },
            m::Op::SetCheckSwitch { at, check, before, after } => Op::SetCheckSwitch { at: *at, check: *check, before: *before, after: *after },
            m::Op::CreateOutputSet { id, set } => Op::CreateOutputSet { id: *id, set: set.clone() },
            m::Op::DeleteOutputSet { id, set } => Op::DeleteOutputSet { id: *id, set: set.clone() },
            m::Op::CreateReport { id, report } => Op::CreateReport { id: *id, report: report.clone() },
            m::Op::DeleteReport { id, report } => Op::DeleteReport { id: *id, report: report.clone() },
            m::Op::ModifyReport { id, before, after } => Op::ModifyReport { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::ModifyOutputSet { id, before, after } => Op::ModifyOutputSet { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::SetOutputPage { id, page, before, after } => {
                Op::SetOutputPage { id: *id, page: *page, changes: Changes::between(before.as_ref(), after.as_ref())? }
            }
            m::Op::SetBomOrder { row, before, after } => Op::SetBomOrder { row: row.clone(), before: before.clone(), after: after.clone() },
            m::Op::SetBomGroup { id, before, after } => Op::SetBomGroup { id: *id, before: before.clone(), after: after.clone() },
            m::Op::SetBomPlace { part, before, after } => Op::SetBomPlace { part: part.clone(), before: before.clone(), after: after.clone() },
            m::Op::SetIgnore { finding, before, after } => Op::SetIgnore { finding: finding.clone(), before: before.clone(), after: after.clone() },
            m::Op::AddDeviceLink { id, link } => Op::AddDeviceLink { id: *id, link: *link },
            m::Op::RemoveDeviceLink { id, link } => Op::RemoveDeviceLink { id: *id, link: *link },
            m::Op::CreateAid { id, aid } => Op::CreateAid { id: *id, aid: aid.clone() },
            m::Op::DeleteAid { id, aid } => Op::DeleteAid { id: *id, aid: aid.clone() },
            m::Op::ModifyAid { id, before, after } => Op::ModifyAid { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreateLoosePart { id, part } => Op::CreateLoosePart { id: *id, part: part.clone() },
            m::Op::DeleteLoosePart { id, part } => Op::DeleteLoosePart { id: *id, part: part.clone() },
            m::Op::ModifyLoosePart { id, before, after } => Op::ModifyLoosePart { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreateEnclosure { id, enclosure } => Op::CreateEnclosure { id: *id, enclosure: enclosure.clone() },
            m::Op::DeleteEnclosure { id, enclosure } => Op::DeleteEnclosure { id: *id, enclosure: enclosure.clone() },
            m::Op::ModifyEnclosure { id, before, after } => Op::ModifyEnclosure { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreatePanelItem { id, item } => Op::CreatePanelItem { id: *id, item: item.clone() },
            m::Op::DeletePanelItem { id, item } => Op::DeletePanelItem { id: *id, item: item.clone() },
            m::Op::ModifyPanelItem { id, before, after } => Op::ModifyPanelItem { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreateUnderlay { id, underlay } => Op::CreateUnderlay { id: *id, underlay: underlay.clone() },
            m::Op::DeleteUnderlay { id, underlay } => Op::DeleteUnderlay { id: *id, underlay: underlay.clone() },
            m::Op::ModifyUnderlay { id, before, after } => Op::ModifyUnderlay { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreateImage { id, image } => Op::CreateImage { id: *id, image: image.clone() },
            m::Op::DeleteImage { id, image } => Op::DeleteImage { id: *id, image: image.clone() },
            m::Op::ModifyImage { id, before, after } => Op::ModifyImage { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreateAttachment { id, attachment } => Op::CreateAttachment { id: *id, attachment: attachment.clone() },
            m::Op::DeleteAttachment { id, attachment } => Op::DeleteAttachment { id: *id, attachment: attachment.clone() },
            m::Op::ModifyAttachment { id, before, after } => Op::ModifyAttachment { id: *id, changes: Changes::between(Some(before), Some(after))? },
            m::Op::CreatePlacedImage { id, placed } => Op::CreatePlacedImage { id: *id, placed: placed.clone() },
            m::Op::DeletePlacedImage { id, placed } => Op::DeletePlacedImage { id: *id, placed: placed.clone() },
            m::Op::ModifyPlacedImage { id, before, after } => {
                Op::ModifyPlacedImage { id: *id, changes: Changes::between(Some(before), Some(after))? }
            }
        })
    }
}

impl From<&m::Author> for Author {
    fn from(a: &m::Author) -> Self {
        match a {
            m::Author::User => Author::User,
            m::Author::Agent(n) => Author::Agent(n.clone()),
        }
    }
}

impl From<&m::TxKind> for TxKind {
    fn from(k: &m::TxKind) -> Self {
        match *k {
            m::TxKind::Edit => TxKind::Edit,
            m::TxKind::Restore => TxKind::Restore,
            m::TxKind::Undo { of } => TxKind::Undo(of),
            m::TxKind::Redo { of } => TxKind::Redo(of),
            m::TxKind::Merge { source, source_head, ancestor } => TxKind::Merge(MergeKind {
                source: Hex(source),
                source_head: MergeStep { seq: source_head.seq, chain: Hex(source_head.chain) },
                ancestor: MergeAncestor { branch: Hex(ancestor.branch), seq: ancestor.seq, chain: Hex(ancestor.chain) },
            }),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// record → model

fn index(i: u64) -> Result<usize, ChangeError> {
    usize::try_from(i).map_err(|_| ChangeError::Index(i))
}

impl From<Color> for m::Color {
    fn from(c: Color) -> Self {
        match c {
            Color::ByLayer => m::Color::ByLayer,
            Color::ByBlock => m::Color::ByBlock,
            Color::Index(i) => m::Color::Index(i),
            Color::Rgb(v) => m::Color::Rgb(v),
        }
    }
}

impl From<Primitive> for m::Primitive {
    fn from(p: Primitive) -> Self {
        match p {
            Primitive::Line { a, b } => m::Primitive::Line { a: mpt(a), b: mpt(b) },
            Primitive::Polyline { vertices, closed, bulges } => {
                m::Primitive::Polyline { vertices: vertices.into_iter().map(mpt).collect(), closed, bulges }
            }
            Primitive::Arc { center, radius, start, end } => m::Primitive::Arc { center: mpt(center), radius, start, end },
            Primitive::Circle { center, radius } => m::Primitive::Circle { center: mpt(center), radius },
            Primitive::Text { at, height, rotation, value, halign, valign, width } => {
                m::Primitive::Text { at: mpt(at), height, rotation, value, halign, valign, width }
            }
            Primitive::Point { at } => m::Primitive::Point { at: mpt(at) },
        }
    }
}

impl From<Item> for m::Item {
    fn from(i: Item) -> Self {
        let kind = match i.kind {
            ItemKind::Primitive(p) => m::ItemKind::Primitive(p.into()),
            ItemKind::Symbol(s) => m::ItemKind::Symbol(m::SymbolInstance {
                definition: s.definition,
                placement: m::Placement {
                    origin: mpt(s.placement.origin),
                    rotation: s.placement.rotation,
                    mirror: s.placement.mirror,
                    scale: s.placement.scale,
                },
            }),
        };
        m::Item {
            page: i.page,
            style: m::Style { layer: i.style.layer, color: i.style.color.into(), linetype: i.style.linetype, lineweight: i.style.lineweight },
            kind,
            fill: i.fill.map(Into::into),
            order: i.order,
        }
    }
}

impl From<Device> for m::Device {
    fn from(c: Device) -> Self {
        m::Device {
            tag: c.tag,
            description: c.description,
            main: c.main,
            accessories: c.accessories,
            location: c.location,
            part_locations: c.part_locations,
            function: c.function,
            part_of: c.part_of,
            symbol_links: c.symbol_links,
            images: c.images,
            network_connections: c.network_connections,
            has_polarity: c.has_polarity,
            behaviour: c.behaviour.clone(),
            rating_note: c.rating_note,
            properties: c.properties,
            definition: c.definition,
            device_type: c.device_type,
            user: c.user,
            datasheet: c.datasheet,
        }
    }
}

impl From<ConnectionPoint> for m::ConnectionPoint {
    fn from(t: ConnectionPoint) -> Self {
        m::ConnectionPoint {
            owner: t.owner,
            label: t.label,
            key: t.key,
            accepts: t.accepts,
            polarity: t.polarity,
            protective_earth: t.protective_earth,
            not_used: t.not_used,
            heading: t.heading,
            seat: t.seat,
            test_pulse: t.test_pulse.clone(),
            role: t.role,
        }
    }
}

impl From<Representation> for m::Representation {
    fn from(r: Representation) -> Self {
        m::Representation {
            subject: match r.subject {
                Subject::Device(c) => m::Subject::Device(c),
                Subject::Wire(c) => m::Subject::Wire(c),
                Subject::Cable(c) => m::Subject::Cable(c),
                Subject::Route(c) => m::Subject::Route(c),
                Subject::Aid(c) => m::Subject::Aid(c),
            },
            page: r.page,
            form: match r.form {
                Form::Drawn => m::Form::Drawn,
                Form::Symbol => m::Form::Symbol,
                Form::Footprint(p) => m::Form::Footprint(p),
                Form::Slash { cores } => m::Form::Slash { cores },
                Form::CableEnd { direction, link } => m::Form::CableEnd { direction, link },
            },
            role: r.role,
            items: r.items,
            connection_points: r.connection_points.into_iter().map(|(k, v)| (k, mpt(v))).collect(),
            texts: r.texts,
            description: r.description,
            locked: r.locked,
            draws: r.draws.clone(),
        }
    }
}

impl From<Wire> for m::Wire {
    fn from(c: Wire) -> Self {
        m::Wire {
            net: c.net,
            conductor: c.conductor,
            net_order: c.net_order,
            ends: c.ends,
            order_from: c.order_from,
            wire_type: c.wire_type,
            size: c.size,
            colours: c.colours,
            number: c.number,
            potential: c.potential,
            rating: c.rating,
            current_drawn: c.current_drawn,
            protected_by: c.protected_by,
            busbar: c.busbar,
            length: c.length,
            user: c.user,
            display: c.display,
        }
    }
}

impl From<Core> for m::Core {
    fn from(c: Core) -> Self {
        m::Core {
            id: c.id,
            label: c.label,
            colours: c.colours,
            purpose: c.purpose.into(),
            position: c.position.into(),
            line: c.line,
            through: c.through,
            size: c.size,
            group: c.group,
        }
    }
}

impl From<Cable> for m::Cable {
    fn from(c: Cable) -> Self {
        m::Cable {
            tag: c.tag,
            description: c.description,
            properties: c.properties,
            cores: c.cores.into_iter().map(Into::into).collect(),
            offer: c.offer,
            cable_type: c.cable_type,
            supplied: c.supplied,
            shield: c.shield,
            rating: c.rating,
            current_drawn: c.current_drawn,
            protected_by: c.protected_by,
            from_end: c.from_end,
            part: c.part,
            length: c.length,
            ends: c.ends,
            user: c.user,
            form: c.form,
        }
    }
}

impl From<Definition> for m::Definition {
    fn from(d: Definition) -> Self {
        let point = |t: ConnectionPointDef| smart::Once {
            more: t.more,
            piece: m::ConnectionPointDef {
                key: t.key,
                label: t.label,
                at: mpt(t.at),
                accepts: t.accepts,
                polarity: t.polarity,
                role: t.role,
                earth: t.earth,
            },
        };
        let graphics = d.graphics.into_iter().map(|g| smart::Once { more: g.more(), piece: m::Graphic::from(g) });
        let points = d.connection_points.into_iter().map(point);
        let (graphics, points) = (graphics.collect::<Vec<_>>(), points.collect::<Vec<_>>());
        // A piece that says what it does when there are more is never read as if it said nothing.
        let says_more = graphics.iter().any(|g| g.more.is_some()) || points.iter().any(|p| p.more.is_some());
        let smart = d.smart.or_else(|| says_more.then_some(Smart { repeat: None, contacts: None }));
        let (graphics, connection_points, smart) = match smart {
            None => (graphics.into_iter().map(|g| g.piece).collect(), points.into_iter().map(|p| p.piece).collect(), None),
            Some(s) => {
                let contacts = s.contacts();
                let once = smart::Smart { graphics, points, repeat: s.repeat, contacts };
                (Vec::new(), Vec::new(), Some(Box::new(once)))
            }
        };
        let mut made = m::Definition {
            name: d.name,
            origin: d.origin.map(morigin),
            graphics,
            connection_points,
            bridges: d.bridges,
            texts: d.texts.into_iter().map(|t| m::TextSlot { text: t.text, at: mpt(t.at), h: t.h, v: t.v, rotation: t.rotation }).collect(),
            defaults: d.defaults,
            derived_from: d.derived_from.map(morigin),
            device_type: d.device_type,
            part_role: d.part_role,
            behaviour: d.behaviour,
            states: Box::new(d.states.into()),
            smart,
            panel: d.panel,
            drawn_for: d.drawn_for,
        };
        made.draw_itself();
        made
    }
}

impl From<ProjectSettings> for m::ProjectSettings {
    fn from(s: ProjectSettings) -> Self {
        m::ProjectSettings {
            length_unit: match s.length_unit {
                LengthUnit::Millimetre => m::LengthUnit::Millimetre,
                LengthUnit::Inch => m::LengthUnit::Inch,
            },
            tag_padding: s.tag_padding,
            tag_prefixes: s.tag_prefixes,
            cable_prefix: s.cable_prefix,
            busbar_prefix: s.busbar_prefix,
            letter_words: s.letter_words,
            wiring: s.wiring.into(),
            sheet: s.sheet.map(Into::into),
            page_number_step: s.page_number_step,
            reference_style: s.reference_style.map(|r| match r {
                ReferenceStyle::PageColumnRow => m::ReferenceStyle::PageColumnRow,
                ReferenceStyle::PageColumn => m::ReferenceStyle::PageColumn,
                ReferenceStyle::PageZone => m::ReferenceStyle::PageZone,
            }),
            contact_mirror: match s.contact_mirror {
                ContactMirror::Below => m::ContactMirror::Below,
                ContactMirror::Right => m::ContactMirror::Right,
                ContactMirror::Off => m::ContactMirror::Off,
            },
            power: s.power,
            strips: s.strips,
            fields: s.fields,
            checks: s.checks,
            logo: s.logo,
            logo_black: s.logo_black,
        }
    }
}

fn mobject(o: ObjectRef) -> m::ObjectRef {
    match o {
        ObjectRef::Device(c) => m::ObjectRef::Device(c),
        ObjectRef::Wire(c) => m::ObjectRef::Wire(c),
        ObjectRef::Cable(c) => m::ObjectRef::Cable(c),
        ObjectRef::Page(p) => m::ObjectRef::Page(p),
        ObjectRef::Project => m::ObjectRef::Project,
        ObjectRef::Standard => m::ObjectRef::Standard,
    }
}

impl Op {
    /// The op as the model reads it: whole, or, for a change of an object, by its changed fields.
    ///
    /// # Errors
    /// A value the model cannot hold.
    pub fn recorded(self) -> Result<m::RecordedOp, ChangeError> {
        Ok(m::RecordedOp::Whole(Box::new(match self {
            Op::AddPage { id, page, index: i } => m::Op::AddPage { id, page: page.into(), index: index(i)? },
            Op::RemovePage { id, page, index: i } => m::Op::RemovePage { id, page: page.into(), index: index(i)? },
            Op::AddLayer { id, layer } => m::Op::AddLayer { id, layer: m::Layer { name: layer.name } },
            Op::RemoveLayer { id, layer } => m::Op::RemoveLayer { id, layer: m::Layer { name: layer.name } },
            Op::AddItem { id, item } => m::Op::AddItem { id, item: item.into() },
            Op::RemoveItem { id, item } => m::Op::RemoveItem { id, item: item.into() },
            Op::CreateDevice { id, device } => m::Op::CreateDevice { id, device: device.into() },
            Op::DeleteDevice { id, device } => m::Op::DeleteDevice { id, device: device.into() },
            Op::SetDeviceDefinition { id, before, after } => m::Op::SetDeviceDefinition { id, before, after },
            Op::AddConnectionPoint { id, connection_point } => m::Op::AddConnectionPoint { id, connection_point: connection_point.into() },
            Op::RemoveConnectionPoint { id, connection_point } => m::Op::RemoveConnectionPoint { id, connection_point: connection_point.into() },
            Op::LinkRepresentation { id, rep } => m::Op::LinkRepresentation { id, rep: rep.into() },
            Op::UnlinkRepresentation { id, rep } => m::Op::UnlinkRepresentation { id, rep: rep.into() },
            Op::CreateWire { id, wire } => m::Op::CreateWire { id, wire: wire.into() },
            Op::DeleteWire { id, wire } => m::Op::DeleteWire { id, wire: wire.into() },
            Op::AddRoute { id, route } => m::Op::AddRoute { id, route: route.into() },
            Op::RemoveRoute { id, route } => m::Op::RemoveRoute { id, route: route.into() },
            Op::CreateCable { id, cable } => m::Op::CreateCable { id, cable: cable.into() },
            Op::DeleteCable { id, cable } => m::Op::DeleteCable { id, cable: cable.into() },
            Op::SetProperty { object, key, before, after } => m::Op::SetProperty { object: mobject(object), key, before, after },
            Op::EmbedDefinition { id, definition } => m::Op::EmbedDefinition { id, definition: definition.into() },
            Op::RemoveDefinition { id, definition } => m::Op::RemoveDefinition { id, definition: definition.into() },
            Op::NameVersion { name, at, description } => m::Op::NameVersion { name, at, description },
            Op::UnnameVersion { name, at, description } => m::Op::UnnameVersion { name, at, description },
            Op::AddFolder { id, folder, index: i } => m::Op::AddFolder { id, folder: folder.into(), index: index(i)? },
            Op::RemoveFolder { id, folder, index: i } => m::Op::RemoveFolder { id, folder: folder.into(), index: index(i)? },
            Op::AddDesignation(e) => m::Op::AddDesignation(e),
            Op::RemoveDesignation(e) => m::Op::RemoveDesignation(e),
            Op::SetStandard { before, after } => m::Op::SetStandard { before, after },
            Op::SetCheckSwitch { at, check, before, after } => m::Op::SetCheckSwitch { at, check, before, after },
            Op::CreateOutputSet { id, set } => m::Op::CreateOutputSet { id, set },
            Op::DeleteOutputSet { id, set } => m::Op::DeleteOutputSet { id, set },
            Op::CreateReport { id, report } => m::Op::CreateReport { id, report },
            Op::DeleteReport { id, report } => m::Op::DeleteReport { id, report },
            Op::SetBomOrder { row, before, after } => m::Op::SetBomOrder { row, before, after },
            Op::SetBomGroup { id, before, after } => m::Op::SetBomGroup { id, before, after },
            Op::SetBomPlace { part, before, after } => m::Op::SetBomPlace { part, before, after },
            Op::SetIgnore { finding, before, after } => m::Op::SetIgnore { finding, before, after },
            Op::AddDeviceLink { id, link } => m::Op::AddDeviceLink { id, link },
            Op::RemoveDeviceLink { id, link } => m::Op::RemoveDeviceLink { id, link },
            Op::CreateAid { id, aid } => m::Op::CreateAid { id, aid },
            Op::DeleteAid { id, aid } => m::Op::DeleteAid { id, aid },
            Op::CreateLoosePart { id, part } => m::Op::CreateLoosePart { id, part },
            Op::DeleteLoosePart { id, part } => m::Op::DeleteLoosePart { id, part },
            Op::CreateEnclosure { id, enclosure } => m::Op::CreateEnclosure { id, enclosure },
            Op::DeleteEnclosure { id, enclosure } => m::Op::DeleteEnclosure { id, enclosure },
            Op::CreatePanelItem { id, item } => m::Op::CreatePanelItem { id, item },
            Op::DeletePanelItem { id, item } => m::Op::DeletePanelItem { id, item },
            Op::CreateUnderlay { id, underlay } => m::Op::CreateUnderlay { id, underlay },
            Op::DeleteUnderlay { id, underlay } => m::Op::DeleteUnderlay { id, underlay },
            Op::CreateImage { id, image } => m::Op::CreateImage { id, image },
            Op::CreateAttachment { id, attachment } => m::Op::CreateAttachment { id, attachment },
            Op::DeleteImage { id, image } => m::Op::DeleteImage { id, image },
            Op::DeleteAttachment { id, attachment } => m::Op::DeleteAttachment { id, attachment },
            Op::CreatePlacedImage { id, placed } => m::Op::CreatePlacedImage { id, placed },
            Op::DeletePlacedImage { id, placed } => m::Op::DeletePlacedImage { id, placed },
            change @ (Op::ModifyPage { .. }
            | Op::ModifyItem { .. }
            | Op::ModifyDevice { .. }
            | Op::ModifyConnectionPoint { .. }
            | Op::ModifyRepresentation { .. }
            | Op::ModifyWire { .. }
            | Op::ModifyRoute { .. }
            | Op::ModifyCable { .. }
            | Op::SetProjectSettings { .. }
            | Op::ModifyFolder { .. }
            | Op::SetStyle { .. }
            | Op::SetLibrary { .. }
            | Op::SetFieldRule { .. }
            | Op::ModifyOutputSet { .. }
            | Op::SetOutputPage { .. }
            | Op::ModifyReport { .. }
            | Op::ModifyDesignation { .. }
            | Op::ModifyProject { .. }
            | Op::ModifyAid { .. }
            | Op::ModifyLoosePart { .. }
            | Op::ModifyEnclosure { .. }
            | Op::ModifyPanelItem { .. }
            | Op::ModifyUnderlay { .. }
            | Op::ModifyImage { .. }
            | Op::ModifyAttachment { .. }
            | Op::ModifyPlacedImage { .. }) => return Ok(m::RecordedOp::Change(std::sync::Arc::new(ChangeOp(change)))),
        })))
    }
}

impl From<Author> for m::Author {
    fn from(a: Author) -> Self {
        match a {
            Author::User => m::Author::User,
            Author::Agent(n) => m::Author::Agent(n),
        }
    }
}

impl From<TxKind> for m::TxKind {
    fn from(k: TxKind) -> Self {
        match k {
            TxKind::Edit => m::TxKind::Edit,
            TxKind::Restore => m::TxKind::Restore,
            TxKind::Undo(of) => m::TxKind::Undo { of },
            TxKind::Redo(of) => m::TxKind::Redo { of },
            TxKind::Merge(k) => m::TxKind::Merge {
                source: k.source.0,
                source_head: m::StepPoint { seq: k.source_head.seq, chain: k.source_head.chain.0 },
                ancestor: m::BranchPoint { branch: k.ancestor.branch.0, seq: k.ancestor.seq, chain: k.ancestor.chain.0 },
            },
        }
    }
}

// ---------------------------------------------------------------------------------------------
// a change of an object ↔ the whole object before and after

/// What changed from the object `before` to the object `after`, by their records `R`.
fn changed<'a, M, R: From<&'a M> + Serialize>(before: &'a M, after: &'a M) -> Result<Changes, serde_json::Error> {
    Changes::between(Some(&R::from(before)), Some(&R::from(after)))
}

/// A recorded change of an object (an [`Op`] with `changes`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeOp(Op);

impl m::RecordedChange for ChangeOp {
    fn op(&self, doc: &m::Document, side: m::OpSide) -> m::Result<m::Op> {
        self.0.changing(doc, side).map_err(|e| m::ModelError::Precondition(e.to_string()))
    }

    fn same(&self, other: &dyn m::RecordedChange) -> bool {
        (other as &dyn std::any::Any).downcast_ref::<ChangeOp>().is_some_and(|o| o == self)
    }
}

/// One object's value on both sides of its change, from the one the document holds.
struct Sides<'a> {
    changes: &'a Changes,
    side: m::OpSide,
}

impl Sides<'_> {
    /// The values before and after, the one held being `now`; `None` is no value. `what` names it in an error.
    fn values<T: Clone + Serialize + DeserializeOwned>(
        &self, now: Option<&T>, what: impl Fn() -> String,
    ) -> Result<(Option<T>, Option<T>), ChangeError> {
        let named = |e| ChangeError::Object(what(), Box::new(e));
        Ok(match self.side {
            m::OpSide::Before => (now.cloned(), self.changes.after(now).map_err(named)?),
            m::OpSide::After => (self.changes.before(now).map_err(named)?, now.cloned()),
        })
    }

    /// The object before and after, the one held being `now`, which must be there.
    fn object<T: Clone + Serialize + DeserializeOwned>(&self, now: Option<&T>, what: impl Fn() -> String) -> Result<(T, T), ChangeError> {
        if now.is_none() {
            return Err(ChangeError::Missing(what()));
        }
        match self.values(now, &what)? {
            (Some(before), Some(after)) => Ok((before, after)),
            _ => Err(ChangeError::Removed(what())),
        }
    }

    /// [`Sides::object`] of an object whose record is a type of its own, `R`.
    fn record<M, R>(&self, now: Option<&M>, what: impl Fn() -> String) -> Result<(M, M), ChangeError>
    where
        M: Clone + From<R>,
        R: for<'a> From<&'a M> + Serialize + DeserializeOwned + Clone,
    {
        let held = now.map(R::from);
        let (before, after) = self.object(held.as_ref(), &what)?;
        // The one held is the document's own, never a copy that went through its record.
        let now = now.ok_or_else(|| ChangeError::Missing(what()))?.clone();
        Ok(match self.side {
            m::OpSide::Before => (now, after.into()),
            m::OpSide::After => (before.into(), now),
        })
    }
}

impl Op {
    /// The op of a recorded change, whole: `doc` holds its object as `side` says.
    fn changing(&self, doc: &m::Document, side: m::OpSide) -> Result<m::Op, ChangeError> {
        let of = |changes| Sides { changes, side };
        Ok(match self {
            Op::ModifyPage { id, changes } => {
                let (before, after) = of(changes).record::<_, Page>(doc.pages().get(id), || format!("page {id}"))?;
                m::Op::ModifyPage { id: *id, before, after }
            }
            Op::ModifyItem { id, changes } => {
                let (before, after) = of(changes).record::<_, Item>(doc.items().get(id), || format!("item {id}"))?;
                m::Op::ModifyItem { id: *id, before, after }
            }
            Op::ModifyDevice { id, changes } => {
                let (before, after) = of(changes).record::<_, Device>(doc.devices().get(id), || format!("device {id}"))?;
                m::Op::ModifyDevice { id: *id, before, after }
            }
            Op::ModifyConnectionPoint { id, changes } => {
                let (before, after) =
                    of(changes).record::<_, ConnectionPoint>(doc.connection_points().get(id), || format!("connection point {id}"))?;
                m::Op::ModifyConnectionPoint { id: *id, before, after }
            }
            Op::ModifyRepresentation { id, changes } => {
                let (before, after) = of(changes).record::<_, Representation>(doc.representations().get(id), || format!("representation {id}"))?;
                m::Op::ModifyRepresentation { id: *id, before, after }
            }
            Op::ModifyWire { id, changes } => {
                let (before, after) = of(changes).record::<_, Wire>(doc.wires().get(id), || format!("wire {id}"))?;
                m::Op::ModifyWire { id: *id, before, after }
            }
            Op::ModifyRoute { id, changes } => {
                let (before, after) = of(changes).record::<_, Route>(doc.routes().get(id), || format!("route {id}"))?;
                m::Op::ModifyRoute { id: *id, before, after }
            }
            Op::ModifyCable { id, changes } => {
                let (before, after) = of(changes).record::<_, Cable>(doc.cables().get(id), || format!("cable {id}"))?;
                m::Op::ModifyCable { id: *id, before, after }
            }
            Op::ModifyFolder { id, changes } => {
                let (before, after) = of(changes).record::<_, Folder>(doc.folders().get(id), || format!("folder {id}"))?;
                m::Op::ModifyFolder { id: *id, before, after }
            }
            Op::ModifyReport { id, changes } => {
                let (before, after) = of(changes).object(doc.reports().get(id), || format!("report {id}"))?;
                m::Op::ModifyReport { id: *id, before, after }
            }
            Op::ModifyAid { id, changes } => {
                let (before, after) = of(changes).object(doc.aids().get(id), || format!("drawing aid {id}"))?;
                m::Op::ModifyAid { id: *id, before, after }
            }
            Op::ModifyLoosePart { id, changes } => {
                let (before, after) = of(changes).object(doc.loose_parts().get(id), || format!("loose part {id}"))?;
                m::Op::ModifyLoosePart { id: *id, before, after }
            }
            Op::ModifyEnclosure { id, changes } => {
                let (before, after) = of(changes).object(doc.enclosures().get(id), || format!("enclosure {id}"))?;
                m::Op::ModifyEnclosure { id: *id, before, after }
            }
            Op::ModifyPanelItem { id, changes } => {
                let (before, after) = of(changes).object(doc.panel_items().get(id), || format!("panel item {id}"))?;
                m::Op::ModifyPanelItem { id: *id, before, after }
            }
            Op::ModifyUnderlay { id, changes } => {
                let (before, after) = of(changes).object(doc.underlays().get(id), || format!("underlay {id}"))?;
                m::Op::ModifyUnderlay { id: *id, before: Box::new(before), after: Box::new(after) }
            }
            Op::ModifyImage { id, changes } => {
                let (before, after) = of(changes).object(doc.images().get(id), || format!("image {id}"))?;
                m::Op::ModifyImage { id: *id, before: Box::new(before), after: Box::new(after) }
            }
            Op::ModifyAttachment { id, changes } => {
                let (before, after) = of(changes).object(doc.attachments().get(id), || format!("attachment {id}"))?;
                m::Op::ModifyAttachment { id: *id, before: Box::new(before), after: Box::new(after) }
            }
            Op::ModifyPlacedImage { id, changes } => {
                let (before, after) = of(changes).object(doc.placed_images().get(id), || format!("placed image {id}"))?;
                m::Op::ModifyPlacedImage { id: *id, before: Box::new(before), after: Box::new(after) }
            }
            Op::ModifyOutputSet { id, changes } => {
                let (before, after) = of(changes).object(doc.output_sets().get(id).map(|s| &s.settings), || format!("output set {id}"))?;
                m::Op::ModifyOutputSet { id: *id, before, after }
            }
            Op::SetOutputPage { id, page, changes } => {
                let now = doc.output_sets().get(id).and_then(|s| s.left_out.get(page));
                let (before, after) = of(changes).values(now, || format!("what output set {id} leaves out of page {page}"))?;
                m::Op::SetOutputPage { id: *id, page: *page, before, after }
            }
            Op::ModifyDesignation { of: entry, changes } => {
                let (before, after) = of(changes).object(entry.entry(doc.project()).as_ref(), || format!("{entry:?}"))?;
                m::Op::ModifyDesignation { before, after }
            }
            Op::ModifyProject { changes } => {
                let (before, after) = of(changes).object(Some(doc.project()), || "the project's own data".into())?;
                m::Op::ModifyProject { before, after }
            }
            Op::SetProjectSettings { changes } => {
                let (before, after) = of(changes).record::<_, ProjectSettings>(Some(doc.settings()), || "the project settings".into())?;
                m::Op::SetProjectSettings { before, after }
            }
            Op::SetStyle { layer, catalogue, id, changes } => {
                let styles = match layer {
                    StyleLayer::Project => Some(doc.styles()),
                    StyleLayer::Standard => doc.company().map(|s| &s.styles),
                };
                let now = styles.and_then(|s| s.get(catalogue)).and_then(|c| c.get(id));
                let (before, after) = of(changes).values(now, || format!("style {catalogue}/{id}"))?;
                m::Op::SetStyle { layer: mlayer(*layer), catalogue: *catalogue, id: id.clone(), before, after }
            }
            Op::SetLibrary { id, changes } => {
                let (before, after) = of(changes).values(doc.libraries().get(id), || format!("library {id}"))?;
                m::Op::SetLibrary { id: *id, before: before.map(Box::new), after: after.map(Box::new) }
            }
            Op::SetFieldRule { at, field, changes } => {
                let rules = match at {
                    m::objects::fields::RuleLevel::Project => Some(&doc.settings().fields),
                    m::objects::fields::RuleLevel::Standard => doc.company().map(|s| &s.fields),
                };
                let (before, after) = of(changes).values(rules.and_then(|r| r.get(field)), || format!("the rule for {}", field.word()))?;
                m::Op::SetFieldRule { at: *at, field: *field, before, after }
            }
            _ => return Err(ChangeError::NotAChange),
        })
    }
}
