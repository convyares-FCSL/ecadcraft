//! The shapes drawn on the pages: their fill, and which of them lies on top (`modifyshapes`).
//!
//! # Semantics
//! - Only a closed polyline or a circle has a fill. What is not said about it stays as it was.
//! - A fill lies under the whole drawing until its shape is brought to the front; then it covers what is behind it.
//! - Several shapes brought forward or sent back together keep their order among themselves.
//! - The lines of wires and the symbols keep their place: a shape goes in front of them or behind them.

use std::collections::BTreeSet;

use ecad_model::{Color, Document, FillPattern, Item, ItemId, ItemKind, Op, ShapeFill, Subject, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::CmdError;
use crate::commands::run::{Cx, Generic, Outcome, Pages, Reply, Request};

/// How far apart lines and dots are when nobody says, in mm.
pub const SPACING_MM: f64 = 2.5;

ecad_model::word_enum! {
    /// What fills a shape.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FillKind {
        None,
        Solid,
        /// Lines at 45°.
        Lines,
        Dots,
    }
}

impl FillKind {
    pub fn of(fill: Option<ShapeFill>) -> FillKind {
        match fill.map(|f| f.pattern) {
            None => FillKind::None,
            Some(FillPattern::Solid) => FillKind::Solid,
            Some(FillPattern::Lines { .. }) => FillKind::Lines,
            Some(FillPattern::Dots { .. }) => FillKind::Dots,
        }
    }
}

ecad_model::word_enum! {
    /// Where a shape goes on its page.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Order {
        /// In front of everything.
        Front,
        /// Behind everything.
        Back,
    }
}

ecad_model::word_enum! {
    /// The colours a fill is given by name; any other is `#RRGGBB`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FillColour {
        /// Black on paper, as the drawing's lines are.
        Black,
        LightGrey,
        Grey,
        Yellow,
        Orange,
        Red,
        Green,
        Blue,
        Brown,
        White,
    }
}

impl FillColour {
    pub fn color(self) -> Color {
        match self {
            FillColour::Black => Color::Index(7),
            FillColour::LightGrey => Color::Rgb(0xD9_D9D9),
            FillColour::Grey => Color::Rgb(0x8C_8C8C),
            FillColour::Yellow => Color::Rgb(0xFF_D500),
            FillColour::Orange => Color::Rgb(0xF5_8220),
            FillColour::Red => Color::Rgb(0xD9_2D20),
            FillColour::Green => Color::Rgb(0x2E_9E4F),
            FillColour::Blue => Color::Rgb(0x1F_6FD1),
            FillColour::Brown => Color::Rgb(0x8B_5A2B),
            FillColour::White => Color::Rgb(0xFF_FFFF),
        }
    }
}

fn colour_said(said: &str) -> Result<Color, CmdError> {
    if let Some(c) = FillColour::parse(said) {
        return Ok(c.color());
    }
    let hex = said.trim().strip_prefix('#').filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()));
    let rgb = hex.and_then(|h| u32::from_str_radix(h, 16).ok());
    rgb.map(Color::Rgb).ok_or_else(|| CmdError::refused(format!("A fill's colour is {} or #RRGGBB.", FillColour::WORDS.join(", "))))
}

/// Fills shapes drawn on a page, or puts them in front of the drawing or behind it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModifyshapesParams {
    /// The shapes: lines, polylines, arcs, circles and texts drawn on a page, not wires or symbols.
    pub shapes: Vec<ItemId>,
    /// What fills them. Only a closed polyline or a circle has a fill; the other shapes are left as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillKind>,
    /// The fill's colour: `black`, `light_grey`, `grey`, `yellow`, `orange`, `red`, `green`, `blue`, `brown`, `white` or
    /// `#RRGGBB` (default: light grey for `solid`, grey for lines and dots).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// How far apart the lines or the dots are, in mm on the page (default 2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// Brings them in front of everything on the page, or sends them behind it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
}

/// The shapes that changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ModifyshapesReply {
    pub changed: Vec<ItemId>,
}
impl Reply for ModifyshapesReply {}

/// `modifyshapes`: the fill of shapes, and which lie on top.
pub enum Modifyshapes {}
impl Request for Modifyshapes {
    const ID: &'static str = "modifyshapes";
    type Params = ModifyshapesParams;
    type Reply = ModifyshapesReply;
}

/// The item, when it is a shape somebody drew: not a symbol, nor the line of a wire.
pub fn shape_of(doc: &Document, id: ItemId) -> Option<&Item> {
    let item = doc.items().get(&id)?;
    let wire = || doc.representation_of_item(id).is_some_and(|(_, r)| matches!(r.subject, Subject::Route(_)));
    (matches!(item.kind, ItemKind::Primitive(_)) && !wire()).then_some(item)
}

/// Whether `item` can be filled.
pub fn takes_fill(item: &Item) -> bool {
    matches!(&item.kind, ItemKind::Primitive(p) if p.takes_fill())
}

/// The fill `was` with what `p` says of it.
fn filled(was: Option<ShapeFill>, p: &ModifyshapesParams, colour: Option<Color>) -> Option<ShapeFill> {
    let kind = p.fill.unwrap_or(FillKind::of(was));
    let spacing = p.spacing.or(was.and_then(|f| f.pattern.spacing())).unwrap_or(SPACING_MM);
    let pattern = match kind {
        FillKind::None => return None,
        FillKind::Solid => FillPattern::Solid,
        FillKind::Lines => FillPattern::Lines { spacing },
        FillKind::Dots => FillPattern::Dots { spacing },
    };
    let usual = if kind == FillKind::Solid { FillColour::LightGrey } else { FillColour::Grey };
    // The usual colour of one kind of fill is not carried to another.
    let kept = was.filter(|f| FillKind::of(Some(*f)) == kind || f.color != FillColour::Grey.color() && f.color != FillColour::LightGrey.color());
    Some(ShapeFill { pattern, color: colour.or(kept.map(|f| f.color)).unwrap_or(usual.color()) })
}

/// The places of `shapes` once they are in front of, or behind, everything else on their page.
fn places(doc: &Document, shapes: &[(ItemId, &Item)], to: Order) -> Vec<i32> {
    let chosen: BTreeSet<ItemId> = shapes.iter().map(|(id, _)| *id).collect();
    let page = shapes.first().map(|(_, i)| i.page);
    let others = || page.into_iter().flat_map(|p| doc.items_on(p)).filter(|(id, _)| !chosen.contains(id)).map(|(_, i)| i.order).chain([0]);
    let now: BTreeSet<i32> = shapes.iter().map(|(_, i)| i.order).collect();
    let (edge, there) = match to {
        Order::Front => (others().max().unwrap_or(0), now.first().copied()),
        Order::Back => (others().min().unwrap_or(0), now.last().copied()),
    };
    // They are there already.
    if there.is_some_and(|t| if to == Order::Front { t > edge } else { t < edge }) {
        return shapes.iter().map(|(_, i)| i.order).collect();
    }
    let place = |order: i32| {
        let (below, above) = (now.range(..order).count(), now.range(order..).count());
        let n = |c: usize| i32::try_from(c).unwrap_or(i32::MAX);
        if to == Order::Front { edge.saturating_add(1).saturating_add(n(below)) } else { edge.saturating_sub(n(above)) }
    };
    shapes.iter().map(|(_, i)| place(i.order)).collect()
}

impl Generic for Modifyshapes {
    const TITLE: &'static str = "Change Shapes";
    const PAGES: Pages = Pages::Any;

    fn run(p: ModifyshapesParams, cx: &mut Cx<'_>) -> Result<Outcome<ModifyshapesReply>, CmdError> {
        let doc = cx.doc;
        let not_one =
            || CmdError::refused("That is not a shape drawn on a page. Wires and symbols have no fill, and shapes go in front of or behind them.");
        let ids: BTreeSet<ItemId> = p.shapes.iter().copied().collect();
        let shapes = ids.iter().map(|id| Ok((*id, shape_of(doc, *id).ok_or_else(not_one)?))).collect::<Result<Vec<_>, CmdError>>()?;
        let Some((_, first)) = shapes.first() else { return Err(CmdError::refused("No shapes were given.")) };
        if shapes.iter().any(|(_, i)| i.page != first.page) {
            return Err(CmdError::refused("The shapes are on more than one page."));
        }
        if p.spacing.is_some_and(|s| !s.is_finite() || s < FillPattern::MIN_SPACING) {
            return Err(CmdError::refused(format!("The spacing is a length in mm, {} or more.", FillPattern::MIN_SPACING)));
        }
        let colour = p.colour.as_deref().map(colour_said).transpose()?;
        let fills = p.fill.is_some() || colour.is_some() || p.spacing.is_some();
        if fills && !shapes.iter().any(|(_, i)| takes_fill(i)) {
            return Err(CmdError::refused("Only a closed polyline or a circle can be filled."));
        }
        let orders = p.order.map(|to| places(doc, &shapes, to));
        let mut ops = Vec::new();
        for (n, (id, before)) in shapes.iter().enumerate() {
            let mut after = (*before).clone();
            if fills && takes_fill(before) {
                after.fill = filled(before.fill, &p, colour);
            }
            if let Some(order) = orders.as_ref().and_then(|o| o.get(n)) {
                after.order = *order;
            }
            if after != **before {
                ops.push(Op::ModifyItem { id: *id, before: (*before).clone(), after });
            }
        }
        let changed = ops.iter().filter_map(|o| if let Op::ModifyItem { id, .. } = o { Some(*id) } else { None }).collect();
        let label = match p.order {
            Some(Order::Front) if !fills => "Bring to front",
            Some(Order::Back) if !fills => "Send to back",
            _ => "Fill",
        };
        Ok(Outcome::edit_if_any(label, ops, ModifyshapesReply { changed }))
    }
}
