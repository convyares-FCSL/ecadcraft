//! The terminal plan as `stripplan` and `cablecores` answer it: each strip with its rows (terminal blocks and,
//! with accessories, gap rows), its types and jumper bars, and a cable's cores. Built from the report models
//! ([`crate::terminal_strips::strip_model`], [`crate::terminal_strips::cores`]); nothing here records anything.

use std::collections::BTreeMap;

use ecad_model::{CableId, ConnectionPointId, DeviceId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::Reply;
use crate::terminal_strips::accessories::{Acc, JumperBarInfo};
use crate::terminal_strips::cores::OfferSource;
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
    /// The inside wires.
    Inside,
    /// The terminal block itself.
    Strip,
    /// The outside wires.
    Outside,
    /// The row's place, either side.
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
    pub part_number: Option<String>,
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
    /// Its terminal, when drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// Its out terminal, for a level with two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<ConnectionPointId>,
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
    /// The level bridged inside the block, when one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_bridge: Option<usize>,
    /// The wires on the inside.
    pub inside: Vec<SideCellPlan>,
    /// The wires on the outside.
    pub outside: Vec<SideCellPlan>,
    /// The bridge group (1, 2… per strip) it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge_group: Option<usize>,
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
}

/// One wire on a side of a terminal block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SideCellPlan {
    /// The wire.
    pub conductor: WireId,
    /// Where it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Its wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
    /// Outside: the cable it runs in (`?` for a cable with no tag).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// Outside: its core in that cable.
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
    pub part_number: Option<String>,
    /// Its maker, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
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
    pub part_number: Option<String>,
    /// Its maker, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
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

fn side(c: &SideCell, outside: bool) -> SideCellPlan {
    SideCellPlan {
        conductor: c.conductor,
        target: c.target.clone(),
        wire: c.wire.clone(),
        cable: outside.then(|| c.cable.as_ref().map(|(_, t)| t.clone().unwrap_or_else(|| "?".into()))).flatten(),
        core: outside.then(|| c.core.clone()).flatten(),
    }
}

/// One terminal block row: `label` is the shown label, `type` keeps `feed-through` and `pe` and is the type code
/// otherwise.
pub fn block_plan(r: &BlockRow, style: ecad_model::ReferenceStyle) -> BlockPlan {
    let kind = match r.ty.code {
        "ft" => "feed-through",
        "pe" => "pe",
        c => c,
    };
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
        out: r.out,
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
        internal_bridge: r.internal_bridge,
        inside: r.inside.iter().map(|c| side(c, false)).collect(),
        outside: r.outside.iter().map(|c| side(c, true)).collect(),
        bridge_group: r.bridge_group,
        place: r.place.as_ref().map(|p| p.text(style)),
        editable,
        marker: None,
        jumper_bars: None,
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
        part_number: l.part_number.clone(),
        maker: l.maker.clone(),
    }
}

/// One strip with plan rows `first..end` of it. With `accessories` gap rows are in, terminal rows carry `marker`
/// and `jumper_bars`, and the strip carries `accessories` and `jumper_bars`.
pub(crate) fn strip_plan(s: &StripData, style: ecad_model::ReferenceStyle, first: usize, end: usize, accessories: bool) -> StripPlan {
    let types = s
        .types
        .iter()
        .map(|t| TypePlan {
            code: t.ty.code.to_string(),
            name: t.ty.name.to_string(),
            drawn: t.drawn,
            spare: t.spare,
            description: t.description.clone(),
            part_number: t.part_number.clone(),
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
                accessory: *acc,
                gap: (*gap).to_string(),
                part_number: s.acc.gap_part(*acc, crate::reports::gap_pe(s, gap)).cloned(),
                maker: s.acc.makers.get(acc.key()).cloned(),
            }),
            PlanItem::Block(i, r) => {
                let mut b = block_plan(r, style);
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
        offered: s.offer.map(|x| x.text()),
        drawn: s.drawn,
        spare: s.spare,
        types,
        first_row: (first > 0).then_some(first),
        rows,
        accessories: accessories.then(|| Acc::ALL.iter().map(|a| (*a, s.acc.count(*a))).collect()),
        jumper_bars: accessories.then(|| s.acc.jumper_bars.iter().map(jumper_bar).collect()),
    }
}

// ---------------------------------------------------------------- cablecores

/// `cablecores`' answer: a cable's offered cores, used, spare and over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablecoresReply {
    /// The cable.
    pub cable: CableId,
    /// Its tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The cores offered, as written (`4G`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// Where the offer comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<OfferSource>,
    /// How many cores are used.
    pub used: usize,
    /// The offered cores not used, when there is an offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare: Option<Vec<String>>,
    /// The cores: the offer's, in order, or every member's when there is no offer.
    pub cores: Vec<CoreRow>,
    /// Members beyond the offer.
    pub over: Vec<CoreRow>,
}
impl Reply for CablecoresReply {}

/// Whether a core is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CoreState {
    /// A wire runs on it.
    Used,
    /// Offered, with no wire.
    Spare,
    /// A wire beyond the offer.
    Over,
}

/// One core of a cable: a chain of members through continuations, From to To.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CoreRow {
    /// Its label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Used, spare or over.
    pub state: CoreState,
    /// The wire on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductor: Option<WireId>,
    /// That wire's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
    /// Where the chain starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Where it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
