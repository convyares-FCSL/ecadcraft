//! The terminal plan as `stripplan` and `cablecores` answer it: each strip with its rows (terminal blocks and,
//! with accessories, gap rows), its types and jumper bars, and a cable's cores. Built from the report models
//! ([`crate::terminal_strips::strip_model`], [`crate::cables::cores`]); nothing here records anything.

use std::collections::BTreeMap;

use ecad_model::{ConnectionPointId, DeviceId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::Reply;
use crate::terminal_strips::accessories::{Acc, JumperBarInfo};
use crate::terminal_strips::strip_model::{BlockRow, PlanItem, SideCell, StripData};

// ---------------------------------------------------------------- stripplan

/// `stripplan`'s answer: a page of plan rows across the strips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StripplanReply {
    /// The strips with rows on this page, in tag order.
    pub strips: Vec<StripPlan>,
    /// Every row of every strip shown.
    pub total: usize,
    /// The row fields, which of them can be edited and by which command.
    pub fields: Vec<PlanField>,
    /// The `after` of the next page, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl Reply for StripplanReply {}

/// Where a plan field sits on the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FieldGroup {
    /// The wires on the block's clamps, each under the clamp it lands on.
    Clamps,
    /// The terminal block itself.
    Strip,
    /// The row as a whole: its place and its connection points.
    Either,
}

/// One field of a plan row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlanField {
    /// Where it sits.
    pub group: FieldGroup,
    /// Its key in a row (`inside[].wire`: in each inside cell).
    pub key: String,
    /// Whether a command changes it.
    pub editable: bool,
    /// The command that changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// One strip, with rows `first_row..` of its plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StripPlan {
    /// The strip.
    pub strip: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its location, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The positions offered, when an offer is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<String>,
    /// Positions drawn.
    pub drawn: usize,
    /// Positions spare.
    pub spare: usize,
    /// Positions per terminal block type, with their part.
    pub types: Vec<TypePlan>,
    /// The first row shown, when the strip does not start on this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_row: Option<usize>,
    /// The rows shown.
    pub rows: Vec<PlanRow>,
    /// With accessories: how many of each accessory the strip has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessories: Option<BTreeMap<Acc, usize>>,
    /// With accessories: the strip's jumper bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jumper_bars: Option<Vec<JumperBarPlan>>,
}

/// One terminal block type of a strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TypePlan {
    /// The type's code.
    pub code: String,
    /// Its name.
    pub name: String,
    /// Positions of it drawn.
    pub drawn: usize,
    /// Positions of it spare.
    pub spare: usize,
    /// Its description.
    pub description: String,
    /// Its part number, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
}

/// A plan row: a terminal block, or an accessory in a gap (only with accessories). `kind` says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanRow {
    /// A terminal block (one level of a position).
    TerminalBlock(Box<BlockPlan>),
    /// An accessory between positions.
    Accessory(GapPlan),
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RowState {
    /// Drawn on a page.
    Drawn,
    /// Offered but not drawn.
    Spare,
    /// Drawn with no wire landing on it.
    Free,
    /// An accessory row.
    Accessory,
}

/// A terminal block row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BlockPlan {
    /// Its terminal (its lowest clamp), when drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// Every connection point of its drawing (its clamps), when drawn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<ConnectionPointId>,
    /// The label shown.
    pub label: String,
    /// The position.
    pub position: String,
    /// The level, from 1.
    pub level: u32,
    /// The level's name.
    pub level_name: String,
    /// The type: `feed-through`, `pe`, or the type's code.
    #[serde(rename = "type")]
    pub kind: String,
    /// The type's name.
    pub type_name: String,
    /// Drawn, spare or free.
    pub state: RowState,
    /// Whether the level has a label of its own.
    pub label_overridden: bool,
    /// Whether the type breaks the circuit (a fuse or a disconnect).
    pub breaks: bool,
    /// The rating, for a type that breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    /// The part number of the part of its own, when it has one (else its type's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// The level bridged inside the block, when one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_bridge: Option<usize>,
    /// The wires on each clamp, clamp 1 first: each wire under the clamp it lands on.
    pub clamps: Vec<Vec<SideCellPlan>>,
    /// The first bridge it is on (1, 2… per strip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<usize>,
    /// Every wire bridge it is on, with the clamps its wires land on: a terminal that breaks the circuit may be on one at
    /// each clamp.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridges: Vec<BridgePlan>,
    /// Where it is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The fields a command can change on this row.
    pub editable: Vec<String>,
    /// With accessories: whether the position has a marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<bool>,
    /// With accessories: the jumper bars that run on this row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jumper_bars: Option<Vec<RowJumperBar>>,
    /// Its terminal's user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
}

/// A wire bridge a terminal block is on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BridgePlan {
    /// Its group (1, 2… per strip).
    pub group: usize,
    /// The clamps its wires land on.
    pub clamps: Vec<u8>,
}

/// One wire on a clamp of a terminal block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SideCellPlan {
    /// The wire; absent for a line ending in a continuation with no counterpart, which carries none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// Where it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Its wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_number: Option<String>,
    /// The cable it runs in (`?` for a cable with no tag).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// Its core in that cable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
}

/// A jumper bar that runs on a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RowJumperBar {
    /// The jumper bar's number.
    pub jumper_bar: u32,
    /// Its lane.
    pub lane: usize,
    /// The level it runs on (none: every level).
    pub level: Option<u32>,
}

/// An accessory row between positions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GapPlan {
    /// Always `accessory`.
    pub state: RowState,
    /// The accessory.
    pub accessory: Acc,
    /// Where it is: `start`, `end` or the position it follows.
    pub gap: String,
    /// Its part number, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
}

/// One jumper bar of a strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct JumperBarPlan {
    /// Its number.
    pub jumper_bar: u32,
    /// The positions it joins, as written (`1-4, 7`).
    pub positions: String,
    /// How many positions it spans.
    pub span: usize,
    /// Its lane.
    pub lane: usize,
    /// How many bars it takes.
    pub bars: usize,
    /// The level it runs on (none: every level).
    pub level: Option<u32>,
    /// The two levels a cross jumper bar joins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<[u32; 2]>,
    /// Its part number, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
}

/// The plan's fields.
pub(crate) fn plan_fields() -> Vec<PlanField> {
    super::terminal_strips::PLAN_FIELDS
        .iter()
        .map(|(group, key, editable, command)| PlanField {
            group: *group,
            key: (*key).to_string(),
            editable: *editable,
            command: command.map(str::to_string),
        })
        .collect()
}

fn side(c: &SideCell) -> SideCellPlan {
    SideCellPlan {
        wire: c.conductor,
        target: c.target.clone(),
        wire_number: c.wire.clone(),
        cable: c.cable.as_ref().map(|(_, t)| t.clone().unwrap_or_else(|| "?".into())),
        core: c.cable.as_ref().and(c.core.clone()),
    }
}

/// One terminal block row: `label` is the shown label, `type` the type's word ([`BlockType::type_word`]).
///
/// [`BlockType::type_word`]: crate::terminal_strips::terminal_blocks::BlockType::type_word
pub fn block_plan(r: &BlockRow, style: ecad_model::ReferenceStyle) -> BlockPlan {
    let kind = r.ty.type_word();
    let state = if r.free {
        RowState::Free
    } else if r.connection_point.is_none() {
        RowState::Spare
    } else {
        RowState::Drawn
    };
    let mut editable: Vec<String> = ["position", "label", "jumper_bars", "marker"].map(String::from).to_vec();
    if r.breaks() {
        editable.push("rating".into());
    }
    BlockPlan {
        connection_point: r.connection_point,
        points: r.points.clone(),
        label: r.shown.clone(),
        position: r.label.clone(),
        level: r.level,
        level_name: r.level_name.clone(),
        kind: kind.to_string(),
        type_name: r.ty.name.to_string(),
        state,
        label_overridden: r.label_overridden,
        breaks: r.breaks(),
        rating: r.rating.clone(),
        manufacturer_part_no: r.part.as_ref().and_then(|p| p.manufacturer_part_no()).map(str::to_string),
        internal_bridge: r.internal_bridge,
        clamps: r.clamps.iter().map(|v| v.iter().map(side).collect()).collect(),
        bridge: r.bridges.first().map(|b| b.group),
        bridges: r.bridges.iter().map(|b| BridgePlan { group: b.group, clamps: b.clamps.iter().copied().collect() }).collect(),
        place: r.place.as_ref().map(|p| p.text(style)),
        editable,
        marker: None,
        jumper_bars: None,
        user_fields: Vec::new(),
    }
}

fn jumper_bar(l: &JumperBarInfo) -> JumperBarPlan {
    JumperBarPlan {
        jumper_bar: l.n,
        positions: l.text.clone(),
        span: l.span,
        lane: l.lane,
        bars: l.bars,
        level: l.level,
        levels: l.cross.map(|(lo, hi)| [lo, hi]),
        manufacturer_part_no: l.manufacturer_part_no(),
        manufacturer: l.part.manufacturer().map(str::to_string),
    }
}

/// One strip with plan rows `first..end` of it. With `accessories` gap rows are in, terminal rows carry `marker`
/// and `jumper_bars`, and the strip carries `accessories` and `jumper_bars`.
pub(crate) fn strip_plan(
    doc: &ecad_model::Document, s: &StripData, style: ecad_model::ReferenceStyle, first: usize, end: usize, accessories: bool,
) -> StripPlan {
    let types = s
        .types
        .iter()
        .map(|t| TypePlan {
            code: t.ty.type_word(),
            name: t.ty.name.to_string(),
            drawn: t.drawn,
            spare: t.spare,
            description: t.description.clone(),
            manufacturer_part_no: t.manufacturer_part_no.clone(),
        })
        .collect();
    let plan = s.plan(accessories);
    let rows = plan
        .get(first..end)
        .unwrap_or_default()
        .iter()
        .map(|item| match item {
            PlanItem::Gap { gap, acc } => PlanRow::Accessory(GapPlan {
                state: RowState::Accessory,
                accessory: (*acc).clone(),
                gap: (*gap).to_string(),
                manufacturer_part_no: s.acc.gap_part(acc, crate::terminal_strips::checks::gap_pe(s, gap)).cloned(),
                manufacturer: s.acc.makers.get(&acc.part(crate::terminal_strips::checks::gap_pe(s, gap))).cloned(),
            }),
            PlanItem::Block(i, r) => {
                let mut b = block_plan(r, style);
                b.user_fields = crate::user_fields::rows(doc, ecad_model::objects::fields::Object::TerminalBlock, &r.user);
                if accessories {
                    b.marker = Some(s.acc.markers.contains(&r.label));
                    b.jumper_bars = Some(
                        s.jumper_bars_at(*i)
                            .iter()
                            .filter(|(_, on)| *on)
                            .map(|(l, _)| RowJumperBar { jumper_bar: l.n, lane: l.lane, level: l.level })
                            .collect(),
                    );
                }
                PlanRow::TerminalBlock(Box::new(b))
            }
        })
        .collect();
    StripPlan {
        strip: s.component,
        tag: s.tag.clone(),
        location: s.location.clone(),
        offered: s.offer.as_ref().map(|x| x.text()),
        drawn: s.drawn,
        spare: s.spare,
        types,
        first_row: (first > 0).then_some(first),
        rows,
        accessories: accessories.then(|| s.acc.placed()),
        jumper_bars: accessories.then(|| s.acc.jumper_bars.iter().map(jumper_bar).collect()),
    }
}
