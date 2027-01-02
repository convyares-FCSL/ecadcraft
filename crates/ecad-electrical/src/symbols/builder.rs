//! The symbol builder's commands: `symbolnew`, `symboledit`,
//! `symbolimpact` (read only), `symbolupdate` and `symboldelete`: params in, ops and the version written (or the
//! impact) out, with the content fields the builder's `makesymbol` shares. Generic ([`crate::commands::run`]); the rules
//! are in [`super::commands`].
//!
//! Excludes: `makesymbol` (it reads the selection on the page: the engine's session command).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{DefinitionId, PageId, RepresentationId, TextHAlign, TextVAlign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::commands::{self as rules, Content, ContentInput, MAX_COPIES, MAX_POINTS, MAX_SHAPES, MAX_SLOTS, PointInput, SlotInput, Update};
use super::smart;
use crate::commands::input::{Bounded, Point};
use crate::commands::run::{Access, Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::locations::natural_key;

// ---------------------------------------------------------------- content

/// The shapes of a symbol: file records (`{kind: line|polyline|arc|circle|text|point, …}`), kept as
/// JSON objects because their type is the file format's record, read when the content is checked.
pub type Shapes = Bounded<Map<String, Value>, 0, MAX_SHAPES>;
/// The connection points of a symbol.
pub type Points = Bounded<PointParam, 0, MAX_POINTS>;
/// The text slots of a symbol.
pub type Slots = Bounded<SlotParam, 0, MAX_SLOTS>;
/// The bridges of a symbol: lists of point keys.
pub type Bridges = Bounded<Bounded<String, 0, MAX_POINTS>, 0, MAX_POINTS>;
/// The states of a symbol: a file record, read when the content is checked.
pub type States = Map<String, Value>;
/// A file record that is read when the content is checked.
pub type Record = Map<String, Value>;
/// Representation IDs of placed copies.
pub type Copies = Bounded<RepresentationId, 0, MAX_COPIES>;

/// A point's key: text, or a number read as its text.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum PointKey {
    Text(String),
    Number(serde_json::Number),
}

/// A connection point of a symbol.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PointParam {
    /// Its key, unique in the symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<PointKey>,
    /// The label printed beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// How many wires it takes, 1 to 64 (default two).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<u64>,
    /// Whether it is the + or the - of a DC device: `plus` or `minus`; left out, it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<ecad_model::Polarity>,
    /// The side of its device it is on, for a power supply or a transformer: `supply` or `output`; left out, the
    /// point's marking says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ecad_model::PointRole>,
    /// Whether it is protective earth, yes or no; left out, a point with the key PE or PE2 is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earth: Option<bool>,
    /// What it does when there are more, in a symbol with `smart`: `repeats` or `end`. Left out: it is there once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<ecad_model::objects::smart::Role>,
}

/// A slot's horizontal alignment.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum HParam {
    Left,
    Center,
    Right,
}

/// A slot's vertical alignment.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum VParam {
    Baseline,
    Bottom,
    Middle,
    Top,
}

/// A text slot of a symbol.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SlotParam {
    /// The device text it places: tag, description, rating, `rating.<label>`, manufacturer_part_no, manufacturer,
    /// supplier_part_no, function or location.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Horizontal alignment (default left).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<HParam>,
    /// Vertical alignment (default baseline).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<VParam>,
    /// Degrees, counter-clockwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Degrees>,
}

/// The content fields every builder command takes, as read.
pub struct ContentFields {
    pub name: Option<String>,
    pub key: Option<String>,
    pub graphics: Option<Shapes>,
    pub points: Option<Points>,
    pub slots: Option<Slots>,
    pub defaults: Option<BTreeMap<String, String>>,
    pub bridges: Option<Bridges>,
    pub states: Option<States>,
    pub behaviour: Option<Record>,
    pub smart: Option<Record>,
    pub panel: Option<Record>,
    pub drawn_for: Option<ecad_model::DrawnFor>,
}

impl ContentFields {
    /// The content they give.
    ///
    /// # Errors
    /// A shape that is not a file record, or the rules of [`rules::content`].
    pub fn content(self) -> Result<Content, CmdError> {
        let mut given = smart::Given { smart: self.smart, ..smart::Given::default() };
        let mut graphics = Vec::new();
        for m in self.graphics.map(|b| b.0).unwrap_or_default() {
            // Read as the one it is, so that what is wrong with it is named.
            let in_states = m.contains_key("graphic");
            let value = Value::Object(m);
            let rec = if in_states {
                serde_json::from_value(value).map(ecad_file::records::Graphic::Hidden)
            } else {
                serde_json::from_value(value).map(ecad_file::records::Graphic::Shape)
            };
            let rec = rec.map_err(|e| CmdError::input(format!("A shape could not be read: {e}")))?;
            given.graphics.push(rec.more());
            graphics.push(rec.into());
        }
        let points = self.points.map(|b| b.0).unwrap_or_default();
        given.points = points.iter().map(|p| p.more).collect();
        let points = points.into_iter().map(|p| PointInput {
            key: p.key.map(|k| match k {
                PointKey::Text(t) => t,
                PointKey::Number(n) => n.to_string(),
            }),
            label: p.label,
            at: p.at.map(|a| a.0),
            wires: p.wires,
            polarity: p.polarity,
            role: p.role,
            earth: p.earth,
        });
        let slots = self.slots.map(|b| b.0).unwrap_or_default().into_iter().map(|s| SlotInput {
            text: s.text,
            at: s.at.map(|a| a.0),
            h: match s.h {
                None | Some(HParam::Left) => TextHAlign::Left,
                Some(HParam::Center) => TextHAlign::Center,
                Some(HParam::Right) => TextHAlign::Right,
            },
            v: match s.v {
                None | Some(VParam::Baseline) => TextVAlign::Baseline,
                Some(VParam::Bottom) => TextVAlign::Bottom,
                Some(VParam::Middle) => TextVAlign::Middle,
                Some(VParam::Top) => TextVAlign::Top,
            },
            rotation: s.rotation.map(Radians::from).unwrap_or_default(),
        });
        let states = self.states.map(|m| serde_json::from_value::<ecad_file::records::SymbolStates>(Value::Object(m)));
        let states = states.transpose().map_err(|e| CmdError::input(format!("The states could not be read: {e}")))?;
        let content = rules::content(ContentInput {
            name: self.name,
            key: self.key,
            graphics,
            points: points.collect(),
            slots: slots.collect(),
            defaults: self.defaults.unwrap_or_default(),
            bridges: self.bridges.map(|b| b.0.into_iter().map(|g| g.0).collect()),
        })?;
        smart::drawn(
            Content {
                states: states.map(Into::into),
                behaviour: smart::behaviour(self.behaviour)?,
                panel: super::panel_side::read(self.panel)?,
                drawn_for: self.drawn_for,
                ..content
            },
            given,
        )
    }
}

/// Embeds version 1 of a project symbol. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewParams {
    /// The symbol's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its key: up to 32 letters, digits, - and _.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its shapes, as in the file record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics: Option<Shapes>,
    /// Its connection points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
    /// Where its device texts go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Slots>,
    /// Its defaults: prefix, description, rating, join (device or part), aliases, family, has_polarity (yes or no).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<BTreeMap<String, String>>,
    /// Groups of point keys joined inside the device (absent: as the symbol it is made from joins them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridges: Option<Bridges>,
    /// What it can be drawn as while a circuit is tried: `{"list": [{"key": "on", "name": "On", "when": "worked"}], "only_in": [{"states": ["on"],
    /// "graphic": <shape>}]}`. `when` is `worked`, `tripped` or `{"position": 1}`, and `function` names a further function of it. A shape of
    /// `graphics` that a state hides is `{"graphic": <shape>, "hidden_in": ["on"]}`. No two states of one function can hold at once. Left out:
    /// as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// What it does in a circuit, as the file says it, with points by their keys: `{"main": {"kind": "selector", "figures": {"position_names":
    /// ["1", "0", "2"], "rest": 1}, "ways": [{"pole": "no", "points": ["c1-1", "c1-2"], "closed_in": [0]}]}}`. `givekind` says it by labels. Left
    /// out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Record>,
    /// How it draws itself: then `graphics` and `points` are what is drawn once, each with `more` where it does something when there are more
    /// (`repeats`, `between`, `stretches`, `end`; a shape as `{"graphic": <shape>, "more": "repeats"}`). `repeat` is `{"spacing": 10, "allowed":
    /// {"fewest": 1, "most": 12}, "count": 3}`, with `direction` `down` and `numbers` `by_tens`, `behind` or `alike`. `contacts` is `{"at": [0, 0],
    /// "spacing": 10, "worked_by": "turn"}`; they are the ways of `behaviour` with the points `c1-1` and `c1-2`, `c2-1` and `c2-2`. Left out: it is as it
    /// is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Record>,
    /// How its device stands on a panel, as the file says it: `{"size": {"width": 45, "height": 90, "depth": 75}, "mounting": "rail", "rail_at": 35,
    /// "shape": {"stepped": {"nose": 45, "shoulder": 44}}, "cut_out":
    /// {"round": {"diameter": 22.5}}, "behind": 48, "seats": {"A1": {"edge": "top", "row": 1, "place": 1}}}`, lengths in mm, `seats` by the keys of its
    /// points, `rail_at` the middle of its rail above the lower edge of its front. A device says its own first. `{}` says nothing. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Record>,
    /// Which drawing it is made for: `schematic`, `single_line` or `panel`. One for a single line goes on a
    /// Single-line page only, one for a panel on no page yet. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_for: Option<ecad_model::DrawnFor>,
    /// What its tag prefix stands for in the project's words, for every symbol with that letter (`Contactors and relays`;
    /// blank: nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_words: Option<String>,
    /// The definition it is copied from (a built-in, or a symbol of the project).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<DefinitionId>,
}

/// What an edit of a symbol (the content as `symbolnew` takes it) would do: every placed copy with what an update
/// changes there and whether it clashes. Read only.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImpactParams {
    /// The version edited.
    pub definition: DefinitionId,
    /// The symbol's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its shapes, as in the file record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics: Option<Shapes>,
    /// Its connection points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
    /// Where its device texts go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Slots>,
    /// Its defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<BTreeMap<String, String>>,
    /// Groups of point keys joined inside the device (absent: as the symbol it is made from joins them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridges: Option<Bridges>,
    /// What it can be drawn as while a circuit is tried: `{"list": [{"key": "on", "name": "On", "when": "worked"}], "only_in": [{"states": ["on"],
    /// "graphic": <shape>}]}`. `when` is `worked`, `tripped` or `{"position": 1}`, and `function` names a further function of it. A shape of
    /// `graphics` that a state hides is `{"graphic": <shape>, "hidden_in": ["on"]}`. No two states of one function can hold at once. Left out:
    /// as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// What it does in a circuit, as the file says it, with points by their keys: `{"main": {"kind": "selector", "figures": {"position_names":
    /// ["1", "0", "2"], "rest": 1}, "ways": [{"pole": "no", "points": ["c1-1", "c1-2"], "closed_in": [0]}]}}`. `givekind` says it by labels. Left
    /// out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Record>,
    /// How it draws itself: then `graphics` and `points` are what is drawn once, each with `more` where it does something when there are more
    /// (`repeats`, `between`, `stretches`, `end`; a shape as `{"graphic": <shape>, "more": "repeats"}`). `repeat` is `{"spacing": 10, "allowed":
    /// {"fewest": 1, "most": 12}, "count": 3}`, with `direction` `down` and `numbers` `by_tens`, `behind` or `alike`. `contacts` is `{"at": [0, 0],
    /// "spacing": 10, "worked_by": "turn"}`; they are the ways of `behaviour` with the points `c1-1` and `c1-2`, `c2-1` and `c2-2`. Left out: it is as it
    /// is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Record>,
    /// How its device stands on a panel, as the file says it: `{"size": {"width": 45, "height": 90, "depth": 75}, "mounting": "rail", "rail_at": 35,
    /// "shape": {"stepped": {"nose": 45, "shoulder": 44}}, "cut_out":
    /// {"round": {"diameter": 22.5}}, "behind": 48, "seats": {"A1": {"edge": "top", "row": 1, "place": 1}}}`, lengths in mm, `seats` by the keys of its
    /// points, `rail_at` the middle of its rail above the lower edge of its front. A device says its own first. `{}` says nothing. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Record>,
    /// Which drawing it is made for: `schematic`, `single_line` or `panel`. One for a single line goes on a
    /// Single-line page only, one for a panel on no page yet. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_for: Option<ecad_model::DrawnFor>,
    /// Also the copies of an edited built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtins: Option<bool>,
}

/// A new version of a symbol (the content as `symbolnew` takes it), and the chosen placed copies updated, in one
/// transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditParams {
    /// The version edited.
    pub definition: DefinitionId,
    /// The symbol's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its shapes, as in the file record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics: Option<Shapes>,
    /// Its connection points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
    /// Where its device texts go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Slots>,
    /// Its defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<BTreeMap<String, String>>,
    /// Groups of point keys joined inside the device (absent: as the symbol it is made from joins them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridges: Option<Bridges>,
    /// What it can be drawn as while a circuit is tried: `{"list": [{"key": "on", "name": "On", "when": "worked"}], "only_in": [{"states": ["on"],
    /// "graphic": <shape>}]}`. `when` is `worked`, `tripped` or `{"position": 1}`, and `function` names a further function of it. A shape of
    /// `graphics` that a state hides is `{"graphic": <shape>, "hidden_in": ["on"]}`. No two states of one function can hold at once. Left out:
    /// as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// What it does in a circuit, as the file says it, with points by their keys: `{"main": {"kind": "selector", "figures": {"position_names":
    /// ["1", "0", "2"], "rest": 1}, "ways": [{"pole": "no", "points": ["c1-1", "c1-2"], "closed_in": [0]}]}}`. `givekind` says it by labels. Left
    /// out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Record>,
    /// How it draws itself: then `graphics` and `points` are what is drawn once, each with `more` where it does something when there are more
    /// (`repeats`, `between`, `stretches`, `end`; a shape as `{"graphic": <shape>, "more": "repeats"}`). `repeat` is `{"spacing": 10, "allowed":
    /// {"fewest": 1, "most": 12}, "count": 3}`, with `direction` `down` and `numbers` `by_tens`, `behind` or `alike`. `contacts` is `{"at": [0, 0],
    /// "spacing": 10, "worked_by": "turn"}`; they are the ways of `behaviour` with the points `c1-1` and `c1-2`, `c2-1` and `c2-2`. Left out: it is as it
    /// is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Record>,
    /// How its device stands on a panel, as the file says it: `{"size": {"width": 45, "height": 90, "depth": 75}, "mounting": "rail", "rail_at": 35,
    /// "shape": {"stepped": {"nose": 45, "shoulder": 44}}, "cut_out":
    /// {"round": {"diameter": 22.5}}, "behind": 48, "seats": {"A1": {"edge": "top", "row": 1, "place": 1}}}`, lengths in mm, `seats` by the keys of its
    /// points, `rail_at` the middle of its rail above the lower edge of its front. A device says its own first. `{}` says nothing. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Record>,
    /// Which drawing it is made for: `schematic`, `single_line` or `panel`. One for a single line goes on a
    /// Single-line page only, one for a panel on no page yet. Left out: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_for: Option<ecad_model::DrawnFor>,
    /// What its tag prefix stands for in the project's words, for every symbol with that letter (`Contactors and relays`;
    /// blank: nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_words: Option<String>,
    /// Which placed copies to update: all (default), selected, none, or new (a new symbol).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<crate::commands::input::Said<Update>>,
    /// With `update: selected`: the copies (representation IDs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<Copies>,
    /// With `update: all`: also the copies of an edited built-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtins: Option<bool>,
}

/// Moves placed copies (`copies`, or every copy of a `lineage`) to a version of their symbol. Refused when a copy
/// would clash.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateParams {
    /// The copies to update (representation IDs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<Copies>,
    /// Without `copies`: every copy of this symbol (its lineage ID).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineage: Option<DefinitionId>,
    /// The version to move to (default: the newest).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<DefinitionId>,
}

/// Deletes a symbol of the project's own, with all its versions. One that a device or an arrow uses is refused, naming what
/// uses it and where. A built-in symbol cannot be deleted.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteParams {
    /// The symbol (its lineage ID).
    pub lineage: DefinitionId,
}

/// What `symboledit` answers: the version written, and the copies updated and left.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct SymbolEdited {
    /// The version written.
    #[serde(flatten)]
    pub version: rules::SymbolVersion,
    /// How many copies were updated.
    pub updated: usize,
    /// How many were left on their version.
    pub left: usize,
}
impl Reply for SymbolEdited {}

/// What `symbolupdate` answers: the version moved to, and how many copies.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct SymbolUpdated {
    /// The version moved to.
    #[serde(flatten)]
    pub version: rules::SymbolVersion,
    /// How many copies were updated.
    pub updated: usize,
}
impl Reply for SymbolUpdated {}

/// What `symboldelete` answers: the symbol that is gone, as its newest version was.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct SymbolDeleted {
    /// Its newest version.
    #[serde(flatten)]
    pub version: rules::SymbolVersion,
}
impl Reply for SymbolDeleted {}

/// What `symbolimpact` answers: every placed copy and what an update does there.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ImpactReply {
    /// The symbol's name as edited.
    pub name: String,
    /// The version the save would make.
    pub version: u64,
    /// The edited symbol is a built-in.
    pub builtin: bool,
    /// How many copies.
    pub copies: usize,
    /// On how many pages.
    pub pages: usize,
    /// How many would clash.
    pub clashes: usize,
    /// The copies, by page and then by tag.
    pub rows: Vec<rules::ImpactRow>,
    /// Every rule the content breaks, in words.
    pub problems: Vec<String>,
}
impl Reply for ImpactReply {}
impl Reply for rules::SymbolVersion {}

/// `symbolnew`.
pub enum Symbolnew {}
impl Request for Symbolnew {
    const ID: &'static str = "symbolnew";
    type Params = NewParams;
    type Reply = rules::SymbolVersion;
}

/// `symbolimpact`.
pub enum Symbolimpact {}
impl Request for Symbolimpact {
    const ID: &'static str = "symbolimpact";
    type Params = ImpactParams;
    type Reply = ImpactReply;
}

/// `symboledit`.
pub enum Symboledit {}
impl Request for Symboledit {
    const ID: &'static str = "symboledit";
    type Params = EditParams;
    type Reply = SymbolEdited;
}

/// `symbolupdate`.
pub enum Symbolupdate {}
impl Request for Symbolupdate {
    const ID: &'static str = "symbolupdate";
    type Params = UpdateParams;
    type Reply = SymbolUpdated;
}

/// `symboldelete`.
pub enum Symboldelete {}
impl Request for Symboldelete {
    const ID: &'static str = "symboldelete";
    type Params = DeleteParams;
    type Reply = SymbolDeleted;
}

/// `ops` with what the type letter of `content` stands for, when `words` are given with it.
///
/// # Errors
/// The symbol has no tag prefix, or [`crate::devices::type_letters::with_words`] refuses the words.
pub fn with_letter_words(
    doc: &ecad_model::Document, ops: Vec<ecad_model::Op>, content: &Content, words: Option<&str>,
) -> Result<Vec<ecad_model::Op>, CmdError> {
    let Some(words) = words else { return Ok(ops) };
    let prefix =
        content.defaults.prefix.as_ref().ok_or_else(|| CmdError::refused("Give the symbol a tag prefix, then what its letter stands for."))?;
    crate::devices::type_letters::with_words(doc, ops, prefix.as_str(), words)
}

impl Generic for Symbolnew {
    const TITLE: &'static str = "New Symbol";

    fn run(p: NewParams, cx: &mut Cx<'_>) -> Result<Outcome<rules::SymbolVersion>, CmdError> {
        let fields = ContentFields {
            name: p.name,
            key: p.key,
            graphics: p.graphics,
            points: p.points,
            slots: p.slots,
            defaults: p.defaults,
            bridges: p.bridges,
            states: p.states,
            behaviour: p.behaviour,
            smart: p.smart,
            panel: p.panel,
            drawn_for: p.drawn_for,
        };
        let content = fields.content()?;
        let plan = rules::plan_new(cx.doc, cx.ids, &content, p.from)?;
        let id = plan.id;
        let ops = with_letter_words(cx.doc, plan.ops, &content, p.letter_words.as_deref())?;
        Ok(Outcome::edit_then(plan.label, ops, move |doc| rules::result(doc, id)))
    }
}

impl Generic for Symbolimpact {
    const TITLE: &'static str = "Symbol Impact";
    const ACCESS: Access = Access::Reads;

    fn run(p: ImpactParams, cx: &mut Cx<'_>) -> Result<Outcome<ImpactReply>, CmdError> {
        let fields = ContentFields {
            name: p.name,
            key: p.key,
            graphics: p.graphics,
            points: p.points,
            slots: p.slots,
            defaults: p.defaults,
            bridges: p.bridges,
            states: p.states,
            behaviour: p.behaviour,
            smart: p.smart,
            panel: p.panel,
            drawn_for: p.drawn_for,
        };
        let content = fields.content()?;
        let builtins = p.builtins.unwrap_or(false);
        let doc = cx.doc;
        let i = rules::plan_impact(doc, cx.ids, p.definition, &content, builtins)?;
        let pages: BTreeSet<PageId> = i.rows.iter().map(|r| r.page).collect();
        let book = ecad_model::document::book::Book::of(doc);
        let mut places = crate::references::devices::places::Places::new(doc);
        let mut rows: Vec<rules::ImpactRow> = i.rows.iter().map(|r| rules::impact_row(r, doc, book, &mut places)).collect();
        rows.sort_by_cached_key(|r| (book.position(r.page), natural_key(&r.tag), natural_key(&r.place)));
        Ok(Outcome::answer(ImpactReply {
            name: content.name.clone(),
            version: i.version,
            builtin: i.builtin,
            copies: i.rows.len(),
            pages: pages.len(),
            clashes: i.rows.iter().filter(|r| r.clash.is_some()).count(),
            rows,
            problems: i.problems.iter().map(ToString::to_string).collect(),
        }))
    }
}

impl Generic for Symboledit {
    const TITLE: &'static str = "Edit Symbol";

    fn run(p: EditParams, cx: &mut Cx<'_>) -> Result<Outcome<SymbolEdited>, CmdError> {
        let fields = ContentFields {
            name: p.name,
            key: p.key,
            graphics: p.graphics,
            points: p.points,
            slots: p.slots,
            defaults: p.defaults,
            bridges: p.bridges,
            states: p.states,
            behaviour: p.behaviour,
            smart: p.smart,
            panel: p.panel,
            drawn_for: p.drawn_for,
        };
        let content = fields.content()?;
        let update = Update::or_all(p.update.map(|u| u.0));
        let copies = p.copies.map(|c| c.0);
        let builtins = p.builtins.unwrap_or(false);
        let plan = rules::plan_edit(cx.doc, cx.ids, p.definition, &content, update, copies, builtins)?;
        let (id, updated, left) = (plan.id, plan.updated, plan.left);
        let ops = with_letter_words(cx.doc, plan.ops, &content, p.letter_words.as_deref())?;
        Ok(Outcome::edit_then(plan.label, ops, move |doc| SymbolEdited { version: rules::result(doc, id), updated, left }))
    }
}

impl Generic for Symbolupdate {
    const TITLE: &'static str = "Update Symbol";

    fn run(p: UpdateParams, cx: &mut Cx<'_>) -> Result<Outcome<SymbolUpdated>, CmdError> {
        let copies = p.copies.map(|c| c.0);
        let plan = rules::plan_update(cx.doc, cx.ids, copies, p.lineage, p.to)?;
        let (id, updated) = (plan.id, plan.updated);
        Ok(Outcome::edit_then(plan.label, plan.ops, move |doc| SymbolUpdated { version: rules::result(doc, id), updated }))
    }
}

impl Generic for Symboldelete {
    const TITLE: &'static str = "Delete Symbol";

    fn run(p: DeleteParams, cx: &mut Cx<'_>) -> Result<Outcome<SymbolDeleted>, CmdError> {
        let plan = rules::plan_delete(cx.doc, p.lineage)?;
        // Read before it goes.
        let version = rules::result(cx.doc, plan.id);
        Ok(Outcome::edit_then(plan.label, plan.ops, move |_| SymbolDeleted { version }))
    }
}
