//! What the canvas's own commands answer an agent, as types: `describe_command` shows their schemas. The canvas makes
//! its replies itself; a contract test in `ecad-mcp` reads each one as its type.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A place on the page: x and y.
pub type At = [f64; 2];

/// The one shape made or changed, by its handle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OneShape {
    pub handle: String,
}

/// The shapes made or changed, by their handles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shapes {
    pub handles: Vec<String>,
}

/// How many shapes were moved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Moved {
    pub moved: usize,
}

/// How many shapes were stretched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stretched {
    pub stretched: usize,
}

/// How many shapes were erased.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Erased {
    pub erased: usize,
}

/// How many shapes came back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Restored {
    pub restored: usize,
}

/// How many copies were made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Created {
    pub created: usize,
}

/// The steps taken back, by their names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Undone {
    pub undone: Vec<String>,
    pub message: String,
}

/// The steps made again, by their names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Redone {
    pub redone: Vec<String>,
    pub message: String,
}

/// The page is in front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    pub ok: bool,
}

/// A setting of the drawing or of the canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub name: String,
    /// A number, a text or a place.
    pub value: Value,
}

/// `trim`: with `handle`, the shapes left of the one trimmed; with `fence` or `crossing`, how many were trimmed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Trimmed {
    Left(Shapes),
    Count(TrimmedCount),
}

/// How many shapes were trimmed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrimmedCount {
    pub trimmed: usize,
}

/// How many shapes were extended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Extended {
    pub extended: usize,
}

/// A shape of the drawing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShapeRow {
    pub handle: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub layer: String,
    pub color: String,
    /// A percentage, or `ByLayer` or `ByBlock`.
    pub transparency: Value,
    /// The shape's own measures, by its type.
    pub geometry: Value,
}

/// The shapes that match, a part at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShapeRows {
    /// How many match in all.
    pub count: usize,
    pub returned: usize,
    pub offset: usize,
    pub entities: Vec<ShapeRow>,
}

/// A text of the drawing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextRow {
    pub handle: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub layer: String,
    pub text: String,
    pub at: At,
    pub height: f64,
    /// In degrees.
    pub rotation: f64,
    pub style: String,
}

/// The texts that match, a part at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextRows {
    /// How many match in all.
    pub count: usize,
    pub returned: usize,
    pub offset: usize,
    pub texts: Vec<TextRow>,
}

/// Two corners of an outline in one place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Double {
    pub index: usize,
    pub distance: f64,
}

/// A closed shape, measured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Outline {
    pub handle: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub layer: String,
    pub perimeter: f64,
    pub area: f64,
    /// `ccw` or `cw`.
    pub winding: String,
    pub centroid: Option<At>,
    /// Where the outline first crosses itself (none: it does not, or it has more edges than are searched).
    pub self_intersection: Option<At>,
    pub duplicate_vertices: Vec<Double>,
}

/// The shapes of one type that have no closed outline, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Skipped {
    pub count: usize,
    pub reason: String,
}

/// The closed shapes, a part at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Outlines {
    /// How many there are in all.
    pub count: usize,
    pub returned: usize,
    pub offset: usize,
    pub shapes: Vec<Outline>,
    /// By the shape's type.
    pub skipped: BTreeMap<String, Skipped>,
}

/// Lines and arcs that close.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Loop {
    pub members: Vec<String>,
    pub perimeter: f64,
    pub area: f64,
    /// `ccw` or `cw`.
    pub winding: String,
}

/// Lines and arcs that meet and do not close.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    pub members: Vec<String>,
    /// How far apart its two ends are.
    pub gap: f64,
    pub at: At,
    pub ends: [At; 2],
    pub length: f64,
}

/// The chains that are open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chains {
    pub count: usize,
    pub chains: Vec<Chain>,
}

/// Three or more ends in one place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Junction {
    pub at: At,
    pub ends: usize,
    pub members: Vec<String>,
}

/// The places where three or more ends meet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Junctions {
    pub count: usize,
    pub junctions: Vec<Junction>,
}

/// The loops loose lines and arcs make, a part at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Loops {
    /// How many there are in all.
    pub count: usize,
    pub returned: usize,
    pub offset: usize,
    pub loops: Vec<Loop>,
    pub open_chains: Chains,
    pub junctions: Junctions,
}

/// How often a layer, a block, a text style or a line type is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UsageRow {
    /// `layer`, `block`, `textStyle` or `linetype`.
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    /// Shapes on the page.
    pub entities: usize,
    /// Shapes in blocks.
    pub block_entities: usize,
    /// Layers that name a line type.
    pub references: usize,
    pub used: bool,
    pub inside_blocks_only: bool,
    pub empty: bool,
    pub unused: bool,
    /// Whether a new shape gets it (a block has none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<bool>,
}

/// How many of one type there are, and how many of those are used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UsageSum {
    pub total: usize,
    pub used: usize,
    pub inside_blocks_only: usize,
    pub empty: usize,
    pub unused: usize,
}

/// What the drawing uses, a part at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    /// How many rows there are in all.
    pub count: usize,
    pub returned: usize,
    pub offset: usize,
    pub items: Vec<UsageRow>,
    /// By type: `layers`, `blocks`, `textStyles`, `linetypes`.
    pub summary: BTreeMap<String, UsageSum>,
}

/// A layer of the drawing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayerRow {
    pub name: String,
    pub on: bool,
    pub frozen: bool,
    pub locked: bool,
    pub color: String,
    pub linetype: String,
}

/// A distance measured, in the page's own unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Distance {
    pub distance: f64,
    pub horizontal: f64,
    pub vertical: f64,
    pub unit: String,
}

/// An area measured, in the page's own unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub area: f64,
    pub perimeter: f64,
    pub unit: String,
}

/// What part of the page is shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub center: At,
    pub height: f64,
}

/// The drawing of the active page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Drawing {
    pub title: String,
    pub path: Option<String>,
    pub dirty: bool,
    pub entity_count: usize,
    /// How many shapes of each type.
    pub counts: BTreeMap<String, usize>,
    /// Two corners round everything (none: the page is empty).
    pub extents: Option<[At; 2]>,
    pub layers: Vec<LayerRow>,
    pub current_layer: String,
    pub linetypes: Vec<String>,
    pub text_styles: Vec<String>,
    pub blocks: Vec<String>,
    /// The handles of what is selected.
    pub selection: Vec<String>,
    /// The last steps that can be undone, the newest first.
    pub undo: Vec<String>,
    pub view: View,
    /// The first shapes, up to `limit` (left out with `entities: false`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entities: Option<Vec<ShapeRow>>,
}
