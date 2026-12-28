//! The shapes drawn on the pages, and the trunking runs and cut-outs of a panel layout page: their fill, and which of them lies on
//! top (`modifyshapes`).
//!
//! # Semantics
//! - Only a closed polyline or a circle has a fill. What is not said about it stays as it was.
//! - A fill lies under the whole drawing until its shape is brought to the front; then it covers what is behind it.
//! - Several shapes brought forward or sent back together keep their order among themselves.
//! - The lines of wires and the symbols keep their place: a shape goes in front of them or behind them.
//! - A trunking run or a cut-out is filled on the page it was filled on, which keeps that ([`ecad_model::PanelLooks`]). In front it covers
//!   the devices; the page's texts and dimensions are always readable over it. What is drawn on the page by hand lies over them all.

use std::collections::BTreeSet;

use ecad_model::{
    Color, Document, FillPattern, Item, ItemFill, ItemId, ItemKind, ItemLook, Noun, Op, PageId, PanelItemId, PanelItemKind, ShapeFill, Subject, Word,
};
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
        /// As it is drawn by itself: a trunking run hatched, anything else empty.
        Usual,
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

/// Fills shapes drawn on a page, or trunking runs and cut-outs of a panel layout page (`panel_items`), or puts them in front of the
/// drawing or behind it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModifyshapesParams {
    /// The shapes: lines, polylines, arcs, circles and texts drawn on a page, not wires or symbols.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<ItemId>,
    /// The trunking runs and cut-outs, in place of `shapes`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_items: Vec<PanelItemId>,
    /// The panel layout page `panel_items` are filled on (the page shown unless given); no other page changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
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
    /// The trunking runs and cut-outs that changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_items: Vec<PanelItemId>,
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
        FillKind::Usual | FillKind::None => return None,
        FillKind::Solid => FillPattern::Solid,
        FillKind::Lines => FillPattern::Lines { spacing },
        FillKind::Dots => FillPattern::Dots { spacing },
    };
    let usual = if kind == FillKind::Solid { FillColour::LightGrey } else { FillColour::Grey };
    // The usual colour of one kind of fill is not carried to another.
    let kept = was.filter(|f| FillKind::of(Some(*f)) == kind || f.color != FillColour::Grey.color() && f.color != FillColour::LightGrey.color());
    Some(ShapeFill { pattern, color: colour.or(kept.map(|f| f.color)).unwrap_or(usual.color()) })
}

/// The places of the chosen, now at `chosen`, once they are in front of, or behind, everything else, at `others`.
fn places(chosen: &[i32], others: impl Iterator<Item = i32>, to: Order) -> Vec<i32> {
    let now: BTreeSet<i32> = chosen.iter().copied().collect();
    let others = others.chain([0]);
    let (edge, there) = match to {
        Order::Front => (others.max().unwrap_or(0), now.first().copied()),
        Order::Back => (others.min().unwrap_or(0), now.last().copied()),
    };
    // They are there already.
    if there.is_some_and(|t| if to == Order::Front { t > edge } else { t < edge }) {
        return chosen.to_vec();
    }
    let place = |order: i32| {
        let (below, above) = (now.range(..order).count(), now.range(order..).count());
        let n = |c: usize| i32::try_from(c).unwrap_or(i32::MAX);
        if to == Order::Front { edge.saturating_add(1).saturating_add(n(below)) } else { edge.saturating_sub(n(above)) }
    };
    chosen.iter().map(|order| place(*order)).collect()
}

/// What the step is called.
fn label(p: &ModifyshapesParams, fills: bool) -> &'static str {
    match p.order {
        Some(Order::Front) if !fills => "Bring to front",
        Some(Order::Back) if !fills => "Send to back",
        _ => "Fill",
    }
}

/// Whether `kind` is one that is filled: a trunking run or a cut-out.
pub fn is_filled_on_panels(kind: &PanelItemKind) -> bool {
    matches!(kind, PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. })
}

/// The trunking runs and cut-outs of `p` on their page, changed as it says.
fn on_panel(p: &ModifyshapesParams, colour: Option<Color>, cx: &Cx<'_>) -> Result<Outcome<ModifyshapesReply>, CmdError> {
    let doc = cx.doc;
    let id = p.page.or(cx.page).ok_or_else(|| CmdError::input("`page` (hex id) is required: no page is shown"))?;
    let before = doc.pages().get(&id).ok_or(CmdError::NotFound(Noun::Page))?;
    let chosen: BTreeSet<PanelItemId> = p.panel_items.iter().copied().collect();
    for i in &chosen {
        let it = doc.panel_items().get(i).ok_or(CmdError::NotFound(Noun::Object))?;
        if !is_filled_on_panels(&it.kind) {
            return Err(CmdError::refused("Only a trunking run or a cut-out of a panel is filled or put in front."));
        }
        if before.kind.enclosure() != Some(it.enclosure) {
            return Err(CmdError::refused("That is not on this page: give the panel layout page of its enclosure."));
        }
    }
    let look = |i: &PanelItemId| before.panel_looks.get(i).copied().unwrap_or_default();
    let orders: Vec<i32> = chosen.iter().map(|i| look(i).order).collect();
    let others = before.panel_looks.iter().filter(|(i, _)| !chosen.contains(i)).map(|(_, l)| l.order);
    let orders = p.order.map_or_else(|| orders.clone(), |to| places(&orders, others, to));
    let mut after = before.clone();
    let mut changed = Vec::new();
    for (i, order) in chosen.iter().zip(orders) {
        let was = look(i);
        let own = if let ItemFill::Own(f) = was.fill { Some(f) } else { None };
        let is_run = doc.panel_items().get(i).is_some_and(|it| matches!(it.kind, PanelItemKind::Trunking { .. }));
        let fill = match filled(own, p, colour) {
            Some(f) => ItemFill::Own(f),
            None => match p.fill {
                // A cut-out is empty by itself.
                Some(FillKind::None) if is_run => ItemFill::None,
                Some(_) => ItemFill::Usual,
                None => was.fill,
            },
        };
        let now = ItemLook { fill, order };
        if now != was {
            changed.push(*i);
            after.panel_looks.insert(*i, now);
        }
    }
    after.panel_looks.retain(|_, l| *l != ItemLook::default());
    let ops = if changed.is_empty() { Vec::new() } else { vec![Op::ModifyPage { id, before: before.clone(), after }] };
    let fills = p.fill.is_some() || colour.is_some() || p.spacing.is_some();
    Ok(Outcome::edit_if_any(label(p, fills), ops, ModifyshapesReply { changed: Vec::new(), panel_items: changed }))
}

impl Generic for Modifyshapes {
    const TITLE: &'static str = "Change Shapes";
    const PAGES: Pages = Pages::Any;

    fn run(p: ModifyshapesParams, cx: &mut Cx<'_>) -> Result<Outcome<ModifyshapesReply>, CmdError> {
        if p.spacing.is_some_and(|s| !s.is_finite() || s < FillPattern::MIN_SPACING) {
            return Err(CmdError::refused(format!("The spacing is a length in mm, {} or more.", FillPattern::MIN_SPACING)));
        }
        let colour = p.colour.as_deref().map(colour_said).transpose()?;
        if !p.panel_items.is_empty() {
            if !p.shapes.is_empty() {
                return Err(CmdError::refused("Give `shapes` or `panel_items`, not both."));
            }
            return on_panel(&p, colour, cx);
        }
        let doc = cx.doc;
        let not_one =
            || CmdError::refused("That is not a shape drawn on a page. Wires and symbols have no fill, and shapes go in front of or behind them.");
        let ids: BTreeSet<ItemId> = p.shapes.iter().copied().collect();
        let shapes = ids.iter().map(|id| Ok((*id, shape_of(doc, *id).ok_or_else(not_one)?))).collect::<Result<Vec<_>, CmdError>>()?;
        let Some((_, first)) = shapes.first() else { return Err(CmdError::refused("No shapes were given.")) };
        if shapes.iter().any(|(_, i)| i.page != first.page) {
            return Err(CmdError::refused("The shapes are on more than one page."));
        }
        let fills = p.fill.is_some() || colour.is_some() || p.spacing.is_some();
        if fills && !shapes.iter().any(|(_, i)| takes_fill(i)) {
            return Err(CmdError::refused("Only a closed polyline or a circle can be filled."));
        }
        let orders = p.order.map(|to| {
            let others = doc.items_on(first.page).filter(|(id, _)| !ids.contains(id)).map(|(_, i)| i.order);
            places(&shapes.iter().map(|(_, i)| i.order).collect::<Vec<_>>(), others, to)
        });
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
        Ok(Outcome::edit_if_any(label(&p, fills), ops, ModifyshapesReply { changed, panel_items: Vec::new() }))
    }
}
