//! Drawing aids: continuations, location boxes, device outlines, revision clouds, node overviews and what is drawn on a
//! single-line page.
//!
//! # Semantics
//! - An [`Aid`] is drawn but is not a device: it has no tag, no part and no rating. A
//!   representation draws it ([`crate::Subject::Aid`]).
//! - A [`Aid::Continuation`] carries a net from one place to another by its name: every
//!   continuation with one name is one net. Two that name each other in their links are one net as well, named or not
//!   ([`crate::Document::linked_arrow`]); one that has neither joins nothing. Its caption is the text beside a run of arrows.
//! - A [`Aid::Box`] marks a location (and function) on a page; the devices inside it take its
//!   values unless their own are fixed. No box id is stored on a device.
//! - A [`Aid::Outline`] is the frame round what belongs to one device on a page: a drive drawn in pieces, a PLC card's
//!   channels. It names the device and is no symbol of it, so nothing counts it. A device deleted leaves its outline naming
//!   none.
//! - A [`Aid::Cloud`] goes round what a revision changed. It names its row of the revision table, not the rev it shows, so
//!   a revision given another rev renames its clouds.
//! - An [`Aid::Overview`] is a PLC node's overview: its slots side by side, each with its type, its tag and the page it is
//!   drawn on. It names the node alone; what it shows is read from the node each time it is drawn. It connects no wire.
//! - An [`Aid::SingleLine`] is a symbol, a line or a busbar of a single-line page ([`crate::objects::single_line`]).
//!
//! This module excludes how aids are drawn and edited (ecad-electrical, ecad-engine) and the
//! nets continuations join (connectivity).

use serde::{Deserialize, Serialize};

use crate::geometry::units::Celsius;
use crate::naming::id::{AidId, DeviceId, FunctionId, LocationId};
use crate::naming::text::{LongText, Text};
use crate::objects::single_line::SingleLine;
use crate::objects::styles::StyleRef;

/// Most characters of a continuation name.
pub const MAX_NAME: usize = 16;
/// Most characters of a continuation caption.
pub(crate) const MAX_CAPTION: usize = 80;

/// A continuation's name (`24V`): the net it carries.
pub type ContinuationName = Text<MAX_NAME>;
/// A continuation's caption beside its run of arrows: lines (`\n`) as typed.
pub type Caption = LongText<MAX_CAPTION>;

/// A row of the project's revision table, counted from 1: the revision a cloud marks. The row of the next issue may not be
/// in the table yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RevisionRow(pub u32);

crate::word_enum! {
    /// Which end of a reference is drawn here, as the person chose it. A wire's reference arrow and a cable's reference end
    /// have the same two.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ReferenceDirection {
        /// It leaves here and goes on to the other end: the arrow points away from its wire.
        To,
        /// It arrives here from the other end: the arrow points into its wire.
        From,
    }
}

impl ReferenceDirection {
    /// The direction of its other end.
    pub fn other(self) -> ReferenceDirection {
        match self {
            ReferenceDirection::To => ReferenceDirection::From,
            ReferenceDirection::From => ReferenceDirection::To,
        }
    }
}

/// Something drawn to help read a page, not a device (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::aid::{Aid, ContinuationName};
/// let a = Aid::Continuation { name: Some(ContinuationName::new("24V").unwrap()), caption: None, direction: None, link: None };
/// assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"continuation":{"name":"24V"}}"#);
/// assert_eq!(serde_json::from_str::<Aid>(r#"{"box":{}}"#).unwrap(), Aid::Box(Default::default()));
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Aid {
    /// A continuation arrow.
    Continuation {
        /// Its name, when it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<ContinuationName>,
        /// Its caption, when it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<Caption>,
        /// To or From, when a person chose it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direction: Option<ReferenceDirection>,
        /// Its other end, when a person joined the two. It holds while that one names this one back, so an end whose other
        /// end is deleted waits again.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<AidId>,
    },
    /// A location box.
    Box(LocationBox),
    /// A device's outline.
    Outline(DeviceOutline),
    /// A revision cloud, and the revision it marks.
    Cloud(RevisionRow),
    /// A PLC node's overview.
    Overview(NodeOverview),
    /// A symbol, a line or a busbar of a single-line page.
    SingleLine(SingleLine),
}

/// A PLC node's overview on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeOverview {
    /// The node whose slots it shows.
    pub node: DeviceId,
}

/// A device's outline on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceOutline {
    /// The device it goes round, which a person chose.
    pub device: DeviceId,
    /// Where its label sits; `None`: inside its top-left corner, upright.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<BoxLabel>,
}

/// A location box's values.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocationBox {
    /// The location it marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationId>,
    /// The function it marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<FunctionId>,
    /// The temperature inside the panel it marks, for ratings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_temperature: Option<Celsius>,
    /// Its own location style; `None`: the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleRef>,
    /// Where its label sits; `None`: inside its top-left corner, upright.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<BoxLabel>,
    /// What its label shows of each; `None`: as the project's default says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<BoxShows>,
}

crate::word_enum! {
    /// What a location box's label shows of its location and its function: the tag (`+CP1`), the description (Main room)
    /// or both.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum BoxShows {
        Tag,
        Description,
        #[default]
        Both,
    }
}

/// Where the label of a location box or a device's outline sits: at a side or corner of the box, inside or outside it, and
/// upright or reading upwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxLabel {
    /// The corner (`nw`, `ne`, `sw`, `se`) or side (`n`, `e`, `s`, `w`) of the box.
    pub anchor: crate::Compass8,
    /// 0 (upright) or 90 (reading upwards).
    #[serde(default, skip_serializing_if = "crate::TextTurn::is_upright")]
    pub rotation: crate::TextTurn,
    /// Outside the box, along its edge; left out: inside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
}

impl Default for BoxLabel {
    /// Inside the top-left corner, upright.
    fn default() -> Self {
        BoxLabel { anchor: crate::Compass8::Nw, rotation: crate::TextTurn::Upright, outside: false }
    }
}

impl BoxLabel {
    /// As a box stores it: nothing for the default place.
    pub fn stored(self) -> Option<BoxLabel> {
        (self != BoxLabel::default()).then_some(self)
    }
}

/// An aid's kind, without its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AidKind {
    Continuation,
    Box,
    Outline,
    Cloud,
    Overview,
    SingleLine,
}

impl Aid {
    /// Its kind.
    pub fn kind(&self) -> AidKind {
        match self {
            Aid::Continuation { .. } => AidKind::Continuation,
            Aid::Box(_) => AidKind::Box,
            Aid::Outline(_) => AidKind::Outline,
            Aid::Cloud(_) => AidKind::Cloud,
            Aid::Overview(_) => AidKind::Overview,
            Aid::SingleLine(_) => AidKind::SingleLine,
        }
    }

    /// Its continuation name, when it is a named continuation.
    pub fn continuation_name(&self) -> Option<&ContinuationName> {
        match self {
            Aid::Continuation { name, .. } => name.as_ref(),
            Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// Its caption, when it is a continuation with one.
    pub fn continuation_caption(&self) -> Option<&Caption> {
        match self {
            Aid::Continuation { caption, .. } => caption.as_ref(),
            Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// To or From, when it is a continuation given one.
    pub fn continuation_direction(&self) -> Option<ReferenceDirection> {
        match self {
            Aid::Continuation { direction, .. } => *direction,
            Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// The other end it names, when it is a continuation that names one.
    pub fn continuation_link(&self) -> Option<AidId> {
        match self {
            Aid::Continuation { link, .. } => *link,
            Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// Its box values, when it is a location box.
    pub fn as_box(&self) -> Option<&LocationBox> {
        match self {
            Aid::Box(b) => Some(b),
            Aid::Continuation { .. } | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// What it says as a device's outline, when it is one.
    pub fn as_outline(&self) -> Option<&DeviceOutline> {
        match self {
            Aid::Outline(o) => Some(o),
            Aid::Continuation { .. } | Aid::Box(_) | Aid::Cloud(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// The revision it marks, when it is a revision cloud.
    pub fn as_cloud(&self) -> Option<RevisionRow> {
        match self {
            Aid::Cloud(row) => Some(*row),
            Aid::Continuation { .. } | Aid::Box(_) | Aid::Outline(_) | Aid::Overview(_) | Aid::SingleLine(_) => None,
        }
    }

    /// The node it shows, when it is a node's overview.
    pub fn as_overview(&self) -> Option<DeviceId> {
        match self {
            Aid::Overview(o) => Some(o.node),
            Aid::Continuation { .. } | Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::SingleLine(_) => None,
        }
    }

    /// What it is on a single-line page, when it is drawn on one.
    pub fn as_single_line(&self) -> Option<&SingleLine> {
        match self {
            Aid::SingleLine(s) => Some(s),
            Aid::Continuation { .. } | Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) => None,
        }
    }

    /// Why it is not well formed, if it is not: a panel temperature that is not a number, no revision, or what a
    /// single-line page cannot have.
    pub fn problem(&self) -> Option<String> {
        match self {
            Aid::Continuation { .. } | Aid::Outline(_) | Aid::Overview(_) => None,
            Aid::SingleLine(s) => s.problem(),
            Aid::Cloud(row) => (row.0 == 0).then(|| "a cloud marks no row of the revision table".into()),
            Aid::Box(b) => b.panel_temperature.filter(|t| !t.0.is_finite()).map(|_| "the panel temperature is not a number".into()),
        }
    }
}
