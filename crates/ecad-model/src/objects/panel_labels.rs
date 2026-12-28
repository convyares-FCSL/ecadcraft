//! The labels of a panel layout page: what the page writes beside what it draws, and the few that differ.
//!
//! # Semantics
//! - A label says one thing ([`LabelShows`]: the tag, or the BOM ref) about one thing on the page ([`Labelled`]), in one
//!   look ([`LabelLook`]).
//! - A page holds one rule for everything on it: a look for its tags and one for its BOM refs (`None`: not shown). A new
//!   page shows its tags, in the devices.
//! - What differs from the rule is kept label by label ([`OwnLabel`]): another look, a place given by hand, or none.
//!   A label nobody placed says so ([`LabelPlace::Auto`]); where it stands then is worked out at each draw, never stored.
//! - A place given by hand is paper millimetres from the middle of what is labelled, so it moves with it.
//!
//! This module excludes where labels go (ecad-electrical's `panel::labels`) and the commands that change them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::units::Mm;
use crate::naming::id::{PanelItemId, RepresentationId};
use crate::objects::panel::MAX_MM;

crate::word_enum! {
    /// What a label says.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum LabelShows {
        Tag,
        /// The Item number of the row that lists it on the BOM.
        #[strum(serialize = "bom-ref")]
        BomRef,
    }
}

crate::word_enum! {
    /// How a label looks.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum LabelLook {
        /// In what it labels; outside with a line only where it does not fit.
        Inline,
        /// Outside, with a line to it.
        Leader,
        /// Outside, in a circle with a line to it.
        Balloon,
    }
}

/// What a label is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Labelled {
    /// A device, by its footprint.
    Footprint(RepresentationId),
    /// A busbar, rail or trunking run.
    Item(PanelItemId),
    /// The enclosure the page shows.
    Enclosure,
}

/// A label's place from the middle of what it labels, paper millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Offset {
    pub x: Mm,
    pub y: Mm,
}

/// Where a label stands.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LabelPlace {
    /// Where there is room, worked out at each draw.
    #[default]
    Auto,
    /// Where it was dragged.
    ByHand(Offset),
}

/// A label that differs from its page's rule.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OwnLabel {
    Shown {
        look: LabelLook,
        #[serde(default, skip_serializing_if = "is_auto")]
        place: LabelPlace,
    },
    /// Not shown, whatever the rule says.
    Removed,
}

fn is_auto(p: &LabelPlace) -> bool {
    *p == LabelPlace::Auto
}

/// One label of a page: what it is about and what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabelKey {
    pub of: Labelled,
    pub shows: LabelShows,
}

/// The labels of one panel layout page.
///
/// # Example
/// ```
/// use ecad_model::RepresentationId;
/// use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, OwnLabel, PanelLabels};
/// let mut labels = PanelLabels::default();
/// let tag = LabelKey { of: Labelled::Footprint(RepresentationId(1)), shows: LabelShows::Tag };
/// assert_eq!(labels.shown(tag), Some((LabelLook::Inline, LabelPlace::Auto)));
/// labels.own.insert(tag, OwnLabel::Removed);
/// assert_eq!(labels.shown(tag), None);
/// let json = serde_json::to_string(&labels).unwrap();
/// assert_eq!(serde_json::from_str::<PanelLabels>(&json).unwrap(), labels);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelLabels {
    /// How the page's tags look; `None` shows none.
    pub tag: Option<LabelLook>,
    /// How its BOM refs look; `None` shows none.
    pub bom_ref: Option<LabelLook>,
    /// The labels that differ.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "own_records")]
    pub own: BTreeMap<LabelKey, OwnLabel>,
}

// The offsets are numbers ([`PanelLabels::problem`] refuses any other), so equality is total.
impl Eq for PanelLabels {}

impl Default for PanelLabels {
    /// A new page's: its tags, in the devices.
    fn default() -> Self {
        PanelLabels { tag: Some(LabelLook::Inline), bom_ref: None, own: BTreeMap::new() }
    }
}

impl PanelLabels {
    /// Whether they are a new page's (left out of the page's record).
    pub fn is_default(&self) -> bool {
        *self == PanelLabels::default()
    }

    /// The page's look for its labels that say `shows`.
    pub fn rule(&self, shows: LabelShows) -> Option<LabelLook> {
        match shows {
            LabelShows::Tag => self.tag,
            LabelShows::BomRef => self.bom_ref,
        }
    }

    pub fn set_rule(&mut self, shows: LabelShows, look: Option<LabelLook>) {
        match shows {
            LabelShows::Tag => self.tag = look,
            LabelShows::BomRef => self.bom_ref = look,
        }
    }

    /// Label `key`'s look and place; `None` when it is not shown.
    pub fn shown(&self, key: LabelKey) -> Option<(LabelLook, LabelPlace)> {
        match self.own.get(&key) {
            Some(OwnLabel::Shown { look, place }) => Some((*look, *place)),
            Some(OwnLabel::Removed) => None,
            None => self.rule(key.shows).map(|look| (look, LabelPlace::Auto)),
        }
    }

    /// Set label `key` to `to` (`None`: not shown), kept only while it differs from the page's rule.
    pub fn set(&mut self, key: LabelKey, to: Option<(LabelLook, LabelPlace)>) {
        self.own.remove(&key);
        if self.shown(key) != to {
            self.own.insert(key, to.map_or(OwnLabel::Removed, |(look, place)| OwnLabel::Shown { look, place }));
        }
    }

    /// Whether a label may say a BOM ref: the page is then drawn from the BOM's rows.
    pub fn shows_bom_refs(&self) -> bool {
        self.bom_ref.is_some() || self.own.iter().any(|(k, o)| k.shows == LabelShows::BomRef && *o != OwnLabel::Removed)
    }

    /// Why they are not well formed, if they are not: a place that is not within 100 m.
    pub fn problem(&self) -> Option<&'static str> {
        let usable = |v: Mm| v.0.is_finite() && v.0.abs() <= MAX_MM;
        let bad = |o: &OwnLabel| matches!(o, OwnLabel::Shown { place: LabelPlace::ByHand(p), .. } if !(usable(p.x) && usable(p.y)));
        self.own.values().any(bad).then_some("a label's place must be numbers within 100 m")
    }
}

/// The labels that differ, as a list of records in their order.
mod own_records {
    use super::{BTreeMap, Deserialize, LabelKey, LabelShows, Labelled, OwnLabel, Serialize};
    use serde::de::Error as _;
    use serde::{Deserializer, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Record {
        of: Labelled,
        shows: LabelShows,
        label: OwnLabel,
    }

    pub(super) fn serialize<S: Serializer>(own: &BTreeMap<LabelKey, OwnLabel>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(own.iter().map(|(k, label)| Record { of: k.of, shows: k.shows, label: *label }))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<LabelKey, OwnLabel>, D::Error> {
        let mut out = BTreeMap::new();
        for r in Vec::<Record>::deserialize(d)? {
            if out.insert(LabelKey { of: r.of, shows: r.shows }, r.label).is_some() {
                return Err(D::Error::custom("a panel label is listed twice"));
            }
        }
        Ok(out)
    }
}
