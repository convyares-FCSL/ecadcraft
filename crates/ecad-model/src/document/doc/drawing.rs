//! The drawing content: pages, folders, layers, items and representations.

use std::collections::BTreeMap;

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::document::book::PageNo;
use crate::document::page::{PageKind, PageTitle};
use crate::document::sheet::SheetSpec;
use crate::geometry::geom::{Placement, Pt};
use crate::geometry::units::Radians;
use crate::naming::id::{CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, PageId, RouteId, WireId};
use crate::naming::text::Text;

use super::Properties;
use super::text_places::TextPlaces;
use crate::objects::panel_labels::PanelLabels;
use crate::objects::panel_looks::PanelLooks;
use crate::objects::role::Role;
use crate::objects::styles::StyleRef;
use crate::objects::wire::End;

/// A page of the project.
///
/// What the page is ([`PageKind`]), its place in the book (`number`, `folder`) and its look
/// (`page_type`, `sheet`, `title_block`) are fields; `display` holds only presentation choices and
/// the defaults registry's page-level values. Every optional field is left out of records while
/// unset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[merge(show = crate::merge::shown::quoted_name)]
    pub title: PageTitle,
    /// The designer's page number (`100`, `105a`); `None` shows the book position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::quoted)]
    pub number: Option<PageNo>,
    /// The folder it is in; `None` at the top level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::page_folder)]
    pub folder: Option<FolderId>,
    /// What the page is; set when it is made.
    #[serde(default, skip_serializing_if = "PageKind::is_drawn")]
    pub kind: PageKind,
    /// Its page type (a style of catalogue `page`); `None` takes the type its kind
    /// implies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::quoted)]
    pub page_type: Option<StyleRef>,
    /// Its own sheet; `None` takes its page type's, else the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::page_sheet)]
    pub sheet: Option<SheetSpec>,
    /// The frame style whose title block it borrows; `None` takes its page type's,
    /// else its frame's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::quoted)]
    pub title_block: Option<StyleRef>,
    /// Its location (an entry of the project's list); `None` takes the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::page_location)]
    pub location: Option<crate::naming::id::LocationId>,
    /// Its function (an entry of the project's list); `None` takes the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::page_function)]
    pub function: Option<crate::naming::id::FunctionId>,
    /// A panel layout page's labels; a page of any other kind has none of its own.
    #[serde(default, skip_serializing_if = "PanelLabels::is_default")]
    #[merge(with = crate::merge::fields::panel_labels)]
    pub panel_labels: PanelLabels,
    /// How the trunking runs and cut-outs of a panel layout page look where that differs; a page of any other kind has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[merge(with = crate::merge::fields::panel_looks)]
    pub panel_looks: PanelLooks,
    /// Its values of a page's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[merge(with = crate::merge::fields::user)]
    pub user: crate::objects::user::UserValues,
    /// Presentation choices and registry values at page level.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[merge(with = crate::merge::fields::props)]
    pub display: Properties,
}

impl Page {
    /// A drawn page titled `title`, with nothing else set.
    pub fn new(title: PageTitle) -> Self {
        Page {
            title,
            number: None,
            folder: None,
            kind: PageKind::Drawn,
            page_type: None,
            sheet: None,
            title_block: None,
            location: None,
            function: None,
            panel_labels: PanelLabels::default(),
            panel_looks: PanelLooks::new(),
            user: Default::default(),
            display: Properties::new(),
        }
    }

    /// What differs between `self` (before) and `after`: the fields one by one, and the display
    /// keys whose value differs. The update maps read a `ModifyPage` through it.
    pub fn change<'a>(&'a self, after: &'a Page) -> PageChange<'a> {
        let display = self
            .display
            .keys()
            .chain(after.display.keys().filter(|k| !self.display.contains_key(*k)))
            .filter(|k| self.display.get(*k) != after.display.get(*k))
            .map(String::as_str)
            .collect();
        PageChange {
            title: self.title != after.title,
            number: self.number != after.number,
            folder: self.folder != after.folder,
            page_type: self.page_type != after.page_type,
            sheet: self.sheet != after.sheet,
            title_block: self.title_block != after.title_block,
            location: self.location != after.location,
            function: self.function != after.function,
            panel_labels: self.panel_labels != after.panel_labels,
            panel_looks: self.panel_looks != after.panel_looks,
            display,
        }
    }

    /// A drawn page titled `title`, if it is a valid title.
    ///
    /// # Errors
    /// Why the title was refused.
    pub fn titled(title: impl AsRef<str>) -> std::result::Result<Self, crate::naming::text::TextError> {
        PageTitle::new(title.as_ref()).map(Page::new)
    }
}

/// What a `ModifyPage` changed ([`Page::change`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageChange<'a> {
    pub title: bool,
    pub number: bool,
    pub folder: bool,
    pub page_type: bool,
    pub sheet: bool,
    pub title_block: bool,
    pub location: bool,
    pub function: bool,
    pub panel_labels: bool,
    pub panel_looks: bool,
    /// The display keys whose value changed.
    pub display: Vec<&'a str>,
}

/// Most characters of a folder name.
pub const MAX_FOLDER_NAME: usize = 100;
/// A folder's name.
pub type FolderName = Text<MAX_FOLDER_NAME>;
/// Most characters of a layer or linetype name.
pub const MAX_LAYER_NAME: usize = 255;
/// A layer's name.
pub type LayerName = Text<MAX_LAYER_NAME>;
/// A linetype's name (`ByLayer`, `Continuous`, `DASHED`).
pub type LinetypeName = Text<MAX_LAYER_NAME>;

/// A folder of pages: a name and a place in the tree. Pages name their
/// folder in their `folder` field; sibling order is the relative order in
/// [`Document::folder_order`](super::document::Document::folder_order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    #[merge(show = crate::merge::shown::quoted_name)]
    pub name: FolderName,
    /// The folder it is in; `None` at the top level.
    #[merge(label = "placed in", show = crate::merge::shown::folder_parent)]
    pub parent: Option<FolderId>,
    /// The number its pages are renumbered from; `None` keeps
    /// the run of the folder above. Left out of records while unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "start number", show = crate::merge::shown::quoted)]
    pub start: Option<PageNo>,
}

impl Folder {
    /// A folder named `name` in `parent`, with no start number.
    pub fn new(name: FolderName, parent: Option<FolderId>) -> Folder {
        Folder { name, parent, start: None }
    }
}

/// A layer. References use [`LayerId`]; the name is a property.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: LayerName,
}

/// Colour of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Color {
    ByLayer,
    ByBlock,
    /// AutoCAD colour index 1..=255.
    Index(u8),
    /// 0xRRGGBB.
    Rgb(u32),
}

/// How an item is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub layer: LayerId,
    pub color: Color,
    /// Linetype name (`ByLayer`, `Continuous`, …).
    pub linetype: LinetypeName,
    /// Lineweight code: -1 ByLayer, -2 ByBlock, -3 default, else hundredths of a millimetre.
    pub lineweight: i16,
}

/// How far one polyline segment bows out of its chord into an arc: the tangent of a quarter of the arc's sweep.
/// Positive bows to the right of the direction of travel, so the arc turns anticlockwise from the segment's start;
/// negative turns clockwise. Never zero (a straight segment has no bulge) and always finite.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Bulge(f64);

impl Bulge {
    /// The bulge `b`, or `None` for a straight segment (zero) or an unusable value.
    #[must_use]
    pub fn new(b: f64) -> Option<Bulge> {
        (b.is_finite() && b != 0.0).then_some(Bulge(b))
    }
    #[must_use]
    pub fn value(self) -> f64 {
        self.0
    }
    /// The same arc seen in a mirror: it turns the other way.
    #[must_use]
    pub fn mirrored(self) -> Bulge {
        Bulge(-self.0)
    }
}

/// Why a stored bulge was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BadBulge {
    #[error("a bulge must be a finite number other than 0, not {0}")]
    Value(f64),
    #[error("a bulge is keyed by a vertex number, not `{0}`")]
    Key(String),
}

impl TryFrom<f64> for Bulge {
    type Error = BadBulge;
    fn try_from(b: f64) -> Result<Self, Self::Error> {
        Bulge::new(b).ok_or(BadBulge::Value(b))
    }
}

impl From<Bulge> for f64 {
    fn from(b: Bulge) -> f64 {
        b.0
    }
}

/// The arc segments of a polyline, by the index of the vertex each starts at (the closing segment of a closed
/// polyline starts at the last vertex). A segment not listed is straight.
/// Written as a map from the vertex number in words (`{"0": 0.52}`), as JSON keys are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "BTreeMap<String, Bulge>", into = "BTreeMap<String, Bulge>")]
pub struct Bulges(BTreeMap<u32, Bulge>);

impl TryFrom<BTreeMap<String, Bulge>> for Bulges {
    type Error = BadBulge;
    fn try_from(m: BTreeMap<String, Bulge>) -> Result<Self, Self::Error> {
        m.into_iter()
            .map(|(k, b)| match k.parse::<u32>() {
                Ok(i) if i.to_string() == k => Ok((i, b)),
                _ => Err(BadBulge::Key(crate::naming::text::clip(&k, 16))),
            })
            .collect::<Result<_, _>>()
            .map(Bulges)
    }
}

impl From<Bulges> for BTreeMap<String, Bulge> {
    fn from(b: Bulges) -> Self {
        b.0.into_iter().map(|(i, b)| (i.to_string(), b)).collect()
    }
}

impl Bulges {
    /// Every segment straight.
    pub const STRAIGHT: Bulges = Bulges(BTreeMap::new());

    /// The bulges of segments in order, one per segment; zeros are straight segments.
    #[must_use]
    pub fn from_values(values: impl IntoIterator<Item = f64>) -> Bulges {
        Bulges(values.into_iter().enumerate().filter_map(|(i, b)| Some((u32::try_from(i).ok()?, Bulge::new(b)?))).collect())
    }
    #[must_use]
    pub fn is_straight(&self) -> bool {
        self.0.is_empty()
    }
    /// The bulge of the segment starting at vertex `i`, 0 when it is straight.
    #[must_use]
    pub fn at(&self, i: usize) -> f64 {
        u32::try_from(i).ok().and_then(|i| self.0.get(&i)).map_or(0.0, |b| b.0)
    }
    /// Every arc turned the other way, as a mirror shows them.
    #[must_use]
    pub fn mirrored(&self) -> Bulges {
        Bulges(self.0.iter().map(|(i, b)| (*i, b.mirrored())).collect())
    }
    /// Whether every listed segment exists on a polyline of `vertices` points.
    #[must_use]
    pub fn fit(&self, vertices: usize, closed: bool) -> bool {
        let segments = if closed { vertices } else { vertices.saturating_sub(1) };
        self.0.keys().next_back().is_none_or(|i| (*i as usize) < segments)
    }
}

/// A drawn primitive in the ECAD-owned schema. Angles are radians.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Primitive {
    Line {
        a: Pt,
        b: Pt,
    },
    /// Segments between `vertices`, the last back to the first when `closed`. A segment is straight unless
    /// `bulges` gives it an arc (a revision cloud is a closed polyline whose every segment bulges); `bulges`
    /// is left out of the file while every segment is straight.
    Polyline {
        vertices: Vec<Pt>,
        closed: bool,
        #[serde(default, skip_serializing_if = "Bulges::is_straight")]
        bulges: Bulges,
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
    /// Text of one line or several in the standard style. `at` is its alignment point: the left end of the
    /// baseline unless `halign`/`valign` say otherwise (both are left out of the
    /// file at left/baseline).
    Text {
        at: Pt,
        height: f64,
        rotation: Radians,
        value: String,
        #[serde(default, skip_serializing_if = "is_default")]
        halign: TextHAlign,
        #[serde(default, skip_serializing_if = "is_default")]
        valign: TextVAlign,
        /// The width its lines are broken at; left out of the file when they are not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
    },
    Point {
        at: Pt,
    },
}

impl Primitive {
    /// The end points of an open path (line or open polyline), as conductor routes use them.
    pub fn path_ends(&self) -> Option<(Pt, Pt)> {
        match self {
            Primitive::Line { a, b } => Some((*a, *b)),
            Primitive::Polyline { vertices, closed: false, .. } => Some((*vertices.first()?, *vertices.last()?)),
            _ => None,
        }
    }

    /// The same path with one end moved (`End::A` = first vertex).
    pub fn with_path_end(&self, end: End, to: Pt) -> Option<Primitive> {
        match self {
            Primitive::Line { a, b } => Some(if end == End::A { Primitive::Line { a: to, b: *b } } else { Primitive::Line { a: *a, b: to } }),
            Primitive::Polyline { vertices, closed: false, bulges } => {
                let mut v = vertices.clone();
                let slot = if end == End::A { v.first_mut()? } else { v.last_mut()? };
                *slot = to;
                Some(Primitive::Polyline { vertices: v, closed: false, bulges: bulges.clone() })
            }
            _ => None,
        }
    }

    /// Whether it has an inside: a closed polyline or a circle.
    pub fn takes_fill(&self) -> bool {
        matches!(self, Primitive::Circle { .. } | Primitive::Polyline { closed: true, .. })
    }

    /// Whether every bulge of a polyline is on one of its segments (true for other kinds).
    pub(crate) fn bulges_fit(&self) -> bool {
        match self {
            Primitive::Polyline { vertices, closed, bulges } => bulges.fit(vertices.len(), *closed),
            _ => true,
        }
    }

    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Primitive::Line { a, b } => a.is_finite() && b.is_finite(),
            Primitive::Polyline { vertices, .. } => vertices.iter().all(|p| p.is_finite()),
            Primitive::Arc { center, radius, start, end } => center.is_finite() && radius.is_finite() && start.is_finite() && end.is_finite(),
            Primitive::Circle { center, radius } => center.is_finite() && radius.is_finite(),
            Primitive::Text { at, height, rotation, width, .. } => {
                at.is_finite() && height.is_finite() && rotation.is_finite() && width.is_none_or(f64::is_finite)
            }
            Primitive::Point { at } => at.is_finite(),
        }
    }
}

/// A text's horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextHAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// A text's vertical alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextVAlign {
    #[default]
    Baseline,
    Bottom,
    Middle,
    Top,
}

pub(super) fn is_default<T: Default + PartialEq>(t: &T) -> bool {
    *t == T::default()
}

/// A placed instance of an embedded definition (symbol form).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolInstance {
    pub definition: DefinitionId,
    pub placement: Placement,
}

/// What an item is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ItemKind {
    Primitive(Primitive),
    Symbol(SymbolInstance),
}

/// What fills a closed polyline or a circle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShapeFill {
    pub pattern: FillPattern,
    pub color: Color,
}

/// How a fill covers its shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FillPattern {
    Solid,
    /// Lines rising to the right at 45°, `spacing` mm apart.
    Lines {
        spacing: f64,
    },
    /// Dots in rows, `spacing` mm apart both ways.
    Dots {
        spacing: f64,
    },
}

impl ShapeFill {
    /// Whether its lines or dots are far enough apart.
    pub fn is_drawable(&self) -> bool {
        self.pattern.spacing().is_none_or(|s| s.is_finite() && s >= FillPattern::MIN_SPACING)
    }
}

impl FillPattern {
    /// The closest its lines or dots may be, in mm.
    pub const MIN_SPACING: f64 = 0.1;

    /// How far apart its lines or dots are; `None` for one colour.
    pub fn spacing(self) -> Option<f64> {
        match self {
            FillPattern::Solid => None,
            FillPattern::Lines { spacing } | FillPattern::Dots { spacing } => Some(spacing),
        }
    }
}

/// One drawn item on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub page: PageId,
    pub style: Style,
    pub kind: ItemKind,
    /// What fills it: only a closed polyline or a circle has one ([`Primitive::takes_fill`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<ShapeFill>,
    /// Its place from back to front on its page. At 0 it is drawn in the order it was made and its fill lies under the
    /// whole drawing; above 0 it is in front of the drawing and its fill covers what is behind it; below 0 it is behind.
    #[serde(default, skip_serializing_if = "is_default")]
    pub order: i32,
}

impl Item {
    /// An item without a fill, in its usual place in the drawing.
    pub fn new(page: PageId, style: Style, kind: ItemKind) -> Item {
        Item { page, style, kind, fill: None, order: 0 }
    }

    /// Whether its fill is one it can have.
    pub(crate) fn fill_fits(&self) -> bool {
        let Some(fill) = self.fill else { return true };
        fill.is_drawable() && matches!(&self.kind, ItemKind::Primitive(p) if p.takes_fill())
    }
}

/// What a representation depicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Subject {
    Device(DeviceId),
    Wire(WireId),
    Cable(CableId),
    /// A route's drawing.
    Route(RouteId),
    /// A drawing aid's drawing.
    Aid(crate::naming::id::AidId),
}

/// The representation forms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Form {
    /// Page items in page coordinates; terminal positions stored as connection points.
    Drawn,
    /// One symbol-instance item; terminal positions derived from its placement.
    Symbol,
    /// A device's footprint on a panel layout page: no items and no connection points; its outline is
    /// computed from the device's datasheet values at this placement.
    Footprint(crate::objects::panel::PanelPlacement),
    /// A cable's slash: a line in page coordinates, and the cores it shows. They are set when it is drawn, never read
    /// from what the line crosses, and a core that goes, or leaves the page, leaves them
    /// ([`crate::connectivity::wire_order::slashes`]).
    Slash { cores: std::collections::BTreeSet<crate::naming::id::CoreId> },
    /// A cable's reference end: a point in page coordinates, whether the cable leaves or arrives there, and the reference end
    /// it is linked to. One end of a pair names the other; a link to an end that is gone is none.
    CableEnd { direction: crate::objects::aid::ReferenceDirection, link: Option<crate::naming::id::RepresentationId> },
}

impl Form {
    /// The footprint's placement, if it is a footprint.
    pub fn footprint(&self) -> Option<&crate::objects::panel::PanelPlacement> {
        match self {
            Form::Footprint(p) => Some(p),
            Form::Drawn | Form::Symbol | Form::Slash { .. } | Form::CableEnd { .. } => None,
        }
    }

    /// The part views of a footprint's pictures from 3D.
    pub fn views(&self) -> impl Iterator<Item = crate::objects::underlay::AssetHash> + use<> {
        self.footprint().and_then(|p| p.in_3d.as_ref()?.shape).into_iter().flat_map(|s| s.views())
    }

    /// The cores it shows, if it is a cable's slash.
    pub fn slash(&self) -> Option<&std::collections::BTreeSet<crate::naming::id::CoreId>> {
        match self {
            Form::Slash { cores } => Some(cores),
            Form::Drawn | Form::Symbol | Form::Footprint(_) | Form::CableEnd { .. } => None,
        }
    }

    /// Whether the cable leaves or arrives here, and the reference end it names, if it is a cable's reference end.
    pub fn cable_end(&self) -> Option<(crate::objects::aid::ReferenceDirection, Option<crate::naming::id::RepresentationId>)> {
        match self {
            Form::CableEnd { direction, link } => Some((*direction, *link)),
            Form::Drawn | Form::Symbol | Form::Footprint(_) | Form::Slash { .. } => None,
        }
    }
}

/// A depiction of a subject on one page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Representation {
    pub subject: Subject,
    pub page: PageId,
    pub form: Form,
    /// What it is for its subject: a device symbol's part, or a fixed role.
    pub role: Role,
    pub items: Vec<ItemId>,
    /// Drawn form: where each connection point sits on the page. Symbol form: empty for a symbol of the
    /// component's own definition, whose terminals are matched to
    /// the definition by key; otherwise where each terminal sits in the **definition's local
    /// frame**, so the terminals follow the instance's placement.
    pub connection_points: BTreeMap<ConnectionPointId, Pt>,
    /// Symbol form: where its tag and its connection point labels go, and which of them are hidden; empty (and left
    /// out of records) while every text takes its default.
    #[serde(default, skip_serializing_if = "TextPlaces::is_empty")]
    pub texts: TextPlaces,
    /// A reference arrow's or a cable's reference end's description: where it leads (`TO PSU`), printed in front of it. A
    /// device's symbol says its device's.
    /// One line, at most [`MAX_DESCRIPTION`] characters; on nothing else (I14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<ReferenceDescription>,
    /// A symbol locked in place: moving, turning and lining up leave it where it is; left out of records when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Symbol form, of a symbol that draws itself: how many and which contacts are drawn here, where that is not what the symbol starts with.
    #[serde(default, skip_serializing_if = "crate::objects::smart::Draws::is_empty")]
    pub draws: crate::objects::smart::Draws,
}

/// Most characters of a reference's description.
pub const MAX_DESCRIPTION: usize = 40;
/// A reference's description: one line of text.
pub type ReferenceDescription = crate::naming::text::Text<MAX_DESCRIPTION>;
