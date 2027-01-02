//! `singlelinesymbol`, `singlelinefeed` and `singlelinebusbar`, and the properties of each: what is drawn on a single-line page.

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::single_line::BusbarName;
use ecad_model::{
    Aid, AidId, CableId, Definition, DefinitionId, DeviceId, Document, IdAllocator, ItemId, Ledger, Noun, Op, PageId, Placement, Pt,
    RepresentationId, SingleLine, SingleLineBusbar, SingleLineLine, Style,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{edit, end_near, is_for_single_line, path_through, read_conductors, type_conductors};
use crate::cables::commands::cables::{CableInput, CablenewParams, cable_named, plan_new};
use crate::commands::input::{Bounded, MAX_COORD, OUT_OF_RANGE, Point, TextOrNumber};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::commands::place as rules;
use crate::devices::tags::{TagHigh, tag_words};
use crate::error::CmdError;

/// Most bends of a line.
pub const MAX_BENDS: usize = 32;
/// Refused on a page of another type.
pub const NOT_THE_PAGE: &str = "This is drawn on a Single-line page: open one, or add one with the page type Single-line.";
/// Refused where a line starts or ends on nothing.
pub const NO_END: &str = "A single-line feed starts and ends on a point of a single-line symbol, or on a busbar.";
const SAME_END: &str = "The feed starts where it ends.";
const TWO_CABLES: &str = "Give `cable` or `new_cable`, not both.";

fn on_page(doc: &Document, page: Option<PageId>) -> Result<PageId, CmdError> {
    let page = page.ok_or(CmdError::refused("no active page"))?;
    if !doc.pages().contains_key(&page) {
        return Err(CmdError::NotFound(Noun::Page));
    }
    super::is_page(doc, page).then_some(page).ok_or(CmdError::refused(NOT_THE_PAGE))
}

fn in_range(p: Point) -> Result<Pt, CmdError> {
    (p.0.x.abs() <= MAX_COORD && p.0.y.abs() <= MAX_COORD).then_some(p.0).ok_or(CmdError::refused(OUT_OF_RANGE))
}

/// Places a device's single-line symbol on a Single-line page. The device is one the project has, or a new one, which is then
/// still to draw in the schematic. Its tag, data and location are the device's, and it joins no wire. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SinglelinesymbolParams {
    /// The symbol: the key or the ID of a single-line symbol of the project, or `library:key` of one in a library of this computer.
    pub symbol: String,
    /// Where its insertion point goes, on the sheet.
    pub at: Point,
    /// Turned, in degrees counter-clockwise (default 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Degrees>,
    /// Mirrored left to right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<bool>,
    /// The device it stands for: its ID or its tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// A new device's tag, or the device that has that tag. Without `device` and `tag` a new device gets the next free tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// A point of a single-line symbol, which lines end on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SymbolPoint {
    /// Its key in the symbol.
    pub key: String,
    /// Where it is on the sheet: what `singlelinefeed` takes as `from` and `to`.
    pub at: Point,
}

/// `singlelinesymbol`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SinglelinesymbolReply {
    /// The device it stands for.
    pub device: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Whether the device is new: then it is still to draw in the schematic.
    pub created: bool,
    /// The symbol's aid.
    pub aid: AidId,
    /// Its representation.
    pub representation: RepresentationId,
    /// Its item on the page.
    pub item: ItemId,
    /// The points its lines end on.
    pub points: Vec<SymbolPoint>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for SinglelinesymbolReply {}

/// `singlelinesymbol`: a device's single-line symbol.
pub enum Singlelinesymbol {}
impl Request for Singlelinesymbol {
    const ID: &'static str = "singlelinesymbol";
    type Params = SinglelinesymbolParams;
    type Reply = SinglelinesymbolReply;
}

/// The ops and the answer of `singlelinesymbol`: `symbol` is the definition placed, `held` its ID in the project, and without one it is
/// put in the project in the same step.
///
/// # Errors
/// A page of another type, a symbol that is none of these, both a device and a tag, or a tag of a cable.
#[allow(clippy::too_many_arguments)]
pub fn plan_symbol(
    ledger: &Ledger, ids: &mut IdAllocator, tag_high: &mut TagHigh, style: Style, page: PageId, held: Option<DefinitionId>, symbol: Definition,
    p: &SinglelinesymbolParams,
) -> Result<(Vec<Op>, SinglelinesymbolReply), CmdError> {
    let doc = ledger.document();
    let at = in_range(p.at)?;
    let page = on_page(doc, p.page.or(Some(page)))?;
    if !is_for_single_line(&symbol) {
        return Err(CmdError::refused(format!("{} is not a single-line symbol.", symbol.name)));
    }
    rules::one_of(p.device.is_some(), p.tag.is_some(), "device")?;
    let (of, typed) = rules::project_target(doc, rules::device_id(doc, p.device.as_deref())?, p.tag.as_deref())?;
    let mut ops = Vec::new();
    let (device, tag) = match of {
        Some(d) => (d, tag_words(doc, d)),
        None => {
            let prefix = symbol.defaults.prefix.as_ref().map_or("X", |p| p.as_str());
            let given = tag_high.given(ledger, typed, prefix)?;
            let id: DeviceId = ids.fresh();
            ops.push(Op::CreateDevice { id, device: crate::devices::with_given(edit::new_device(doc, &symbol, page, at), &given)? });
            (id, given.shown())
        }
    };
    let placement = Placement { origin: at, rotation: Radians::from(p.rotation.unwrap_or_default()), mirror: p.mirror.unwrap_or(false), scale: 1.0 };
    let points = symbol.connection_points.iter().map(|d| SymbolPoint { key: d.key.to_string(), at: Point(placement.apply(d.at)) }).collect();
    let definition = held.unwrap_or_else(|| ids.fresh());
    if held.is_none() {
        ops.insert(0, Op::EmbedDefinition { id: definition, definition: symbol });
    }
    let planned = edit::plan_symbol(ids, page, style, device, definition, placement);
    ops.extend(planned.ops);
    let created = of.is_none();
    let message = match created {
        true => format!("Placed {tag}, a new device. It is still to draw in the schematic."),
        false => format!("Placed {tag} on the single-line page."),
    };
    let reply = SinglelinesymbolReply { device, tag, created, aid: planned.aid, representation: planned.rep, item: planned.item, points, message };
    Ok((ops, reply))
}

/// A cable made with the line that stands for it: the next free -W unless `tag` is given. It is on no wire yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCableParams {
    /// Its tag (-W05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Its cable type: a style ID or a name from the project's standards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<String>,
    /// Its length in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<TextOrNumber>,
}

impl NewCableParams {
    fn input(&self) -> CableInput {
        let text = |v: &Option<String>| v.clone().map(|t| Some(TextOrNumber::Text(t)));
        CablenewParams {
            tag: text(&self.tag),
            cable_type: text(&self.cable_type),
            length: self.length.clone().map(Some),
            ..CablenewParams::default()
        }
        .into()
    }
}

/// Draws a line on a Single-line page: one line for a whole circuit, from a point of a single-line symbol or a busbar to another.
/// It stands for a cable of the project (`cable`), for a new one (`new_cable`), or with neither for a feed with no cable. It is
/// never a wire: it is on no net and in no wire list. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SinglelinefeedParams {
    /// Where it starts: on a point of a single-line symbol, or on a busbar.
    pub from: Point,
    /// Where it ends, likewise.
    pub to: Point,
    /// The places it goes through, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Bounded<Point, 0, MAX_BENDS>>,
    /// The cable it stands for: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// A new cable it stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_cable: Option<NewCableParams>,
    /// The conductors its mark shows: 1 to 3 lines, then +N and +PE where there are (`3+N+PE`). Those a cable's type says come first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductors: Option<String>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `singlelinefeed`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SinglelinefeedReply {
    /// The cable it stands for (null: a feed with no cable).
    pub cable: Option<CableId>,
    /// That cable's tag.
    pub tag: Option<String>,
    /// Whether the cable is new.
    pub created: bool,
    /// The conductors its mark shows (null: nobody and no cable type says).
    pub conductors: Option<String>,
    /// The line's aid: what `setprop` takes in `aids`.
    pub aid: AidId,
    /// Its representation.
    pub representation: RepresentationId,
    /// Its item on the page.
    pub item: ItemId,
    /// What to tell the person.
    pub message: String,
}
impl Reply for SinglelinefeedReply {}

/// `singlelinefeed`: a line for a cable or a feed.
pub enum Singlelinefeed {}
impl Request for Singlelinefeed {
    const ID: &'static str = "singlelinefeed";
    type Params = SinglelinefeedParams;
    type Reply = SinglelinefeedReply;
}

/// The cable a line is given: one there is, or a new one with its ops.
struct Chosen {
    cable: Option<CableId>,
    tag: Option<String>,
    created: bool,
    ops: Vec<Op>,
}

fn chosen(cx: &mut Cx<'_>, cable: Option<&str>, new_cable: Option<&NewCableParams>) -> Result<Chosen, CmdError> {
    match (cable, new_cable) {
        (Some(_), Some(_)) => Err(CmdError::refused(TWO_CABLES)),
        (Some(text), None) => {
            let k = cable_named(cx.doc, text)?;
            Ok(Chosen { cable: Some(k), tag: Some(crate::cables::cable_title(cx.doc, k)), created: false, ops: Vec::new() })
        }
        (None, Some(new)) => {
            let made = plan_new(cx.ledger, cx.ids, cx.tag_high, &new.input())?;
            Ok(Chosen { cable: Some(made.id), tag: Some(made.tag), created: true, ops: made.ops })
        }
        (None, None) => Ok(Chosen { cable: None, tag: None, created: false, ops: Vec::new() }),
    }
}

impl Generic for Singlelinefeed {
    const TITLE: &'static str = "Draw Single-line Feed";

    fn run(p: SinglelinefeedParams, cx: &mut Cx<'_>) -> Result<Outcome<SinglelinefeedReply>, CmdError> {
        let page = on_page(cx.doc, p.page.or(cx.page))?;
        let (from, to) = (in_range(p.from)?, in_range(p.to)?);
        let via = p.via.map(|v| v.0).unwrap_or_default().into_iter().map(in_range).collect::<Result<Vec<Pt>, _>>()?;
        let end = |at| end_near(cx.doc, page, at, cx.tolerance).ok_or(CmdError::refused(NO_END));
        let ((a, at_a), (b, at_b)) = (end(from)?, end(to)?);
        let same_bar =
            matches!((&a, &b), (ecad_model::SingleLineEnd::Busbar { busbar: x, .. }, ecad_model::SingleLineEnd::Busbar { busbar: y, .. }) if x == y);
        if a == b || same_bar {
            return Err(CmdError::refused(SAME_END));
        }
        let conductors = p.conductors.as_deref().map(read_conductors).transpose()?;
        let clicked: Vec<Pt> = std::iter::once(at_a).chain(via).chain([at_b]).collect();
        let mut of = chosen(cx, p.cable.as_deref(), p.new_cable.as_ref())?;
        let line = SingleLineLine { ends: [a, b], cable: of.cable, conductors };
        let by_type = match (of.created, of.cable) {
            (false, Some(k)) => super::cable_conductors(cx.doc, k),
            (true, _) => p.new_cable.as_ref().and_then(|n| type_conductors(cx.doc, n.cable_type.as_deref()?)),
            (false, None) => None,
        };
        let planned = edit::plan_path(cx.ids, page, cx.plain.clone(), SingleLine::Line(line), path_through(&clicked));
        of.ops.extend(planned.ops);
        let message = match (&of.tag, of.created) {
            (Some(t), true) => format!("Drew the feed of {t}, a new cable."),
            (Some(t), false) => format!("Drew the feed of {t}."),
            (None, _) => "Drew a feed with no cable.".to_string(),
        };
        let reply = SinglelinefeedReply {
            cable: of.cable,
            tag: of.tag,
            created: of.created,
            conductors: by_type.or(conductors).map(super::conductor_words),
            aid: planned.aid,
            representation: planned.rep,
            item: planned.item,
            message,
        };
        Ok(Outcome::edit("Draw single-line feed", of.ops, reply).echo_message())
    }
}

/// Draws a busbar on a Single-line page: a line that others start from, with a name and its supply. It is on no net. One
/// transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SinglelinebusbarParams {
    /// Where it starts.
    pub from: Point,
    /// Where it ends.
    pub to: Point,
    /// Its name (`Main busbar`), at most 32 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What feeds it, as it is typed for a potential: `400/230 V 3~ 50 Hz`, `24 V DC`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `singlelinebusbar`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SinglelinebusbarReply {
    /// The busbar's aid: what `setprop` takes in `aids`.
    pub aid: AidId,
    /// Its representation.
    pub representation: RepresentationId,
    /// Its item on the page.
    pub item: ItemId,
}
impl Reply for SinglelinebusbarReply {}

/// `singlelinebusbar`: a busbar on a single-line page.
pub enum Singlelinebusbar {}
impl Request for Singlelinebusbar {
    const ID: &'static str = "singlelinebusbar";
    type Params = SinglelinebusbarParams;
    type Reply = SinglelinebusbarReply;
}

fn typed(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty())
}

fn name_of(text: Option<&str>) -> Result<Option<BusbarName>, CmdError> {
    typed(text).map(BusbarName::new).transpose().map_err(|e| CmdError::refused(format!("The busbar's name: {e}")))
}

/// What a busbar named `name` and fed by `supply`, both as typed, is.
///
/// # Errors
/// A name too long, or a supply that does not read.
pub fn busbar(name: Option<&str>, supply: Option<&str>) -> Result<SingleLineBusbar, CmdError> {
    Ok(SingleLineBusbar { name: name_of(name)?, supply: typed(supply).map(crate::devices::typed_supply::read).transpose()? })
}

impl Generic for Singlelinebusbar {
    const TITLE: &'static str = "Draw Single-line Busbar";

    fn run(p: SinglelinebusbarParams, cx: &mut Cx<'_>) -> Result<Outcome<SinglelinebusbarReply>, CmdError> {
        let page = on_page(cx.doc, p.page.or(cx.page))?;
        let (from, to) = (in_range(p.from)?, in_range(p.to)?);
        if from.near(to, cx.tolerance) {
            return Err(CmdError::refused(SAME_END));
        }
        let bar = busbar(p.name.as_deref(), p.supply.as_deref())?;
        let planned = edit::plan_path(cx.ids, page, cx.plain.clone(), SingleLine::Busbar(bar), vec![from, to]);
        let reply = SinglelinebusbarReply { aid: planned.aid, representation: planned.rep, item: planned.item };
        Ok(Outcome::edit("Draw single-line busbar", planned.ops, reply))
    }
}

/// The keys `setprop {aids}` takes for what is on a single-line page: a line's cable and conductors, a busbar's name and supply.
pub const CABLE_KEY: &str = "cable";
/// See [`CABLE_KEY`].
pub const CONDUCTORS_KEY: &str = "conductors";
/// See [`CABLE_KEY`].
pub const NAME_KEY: &str = "name";
/// See [`CABLE_KEY`].
pub const SUPPLY_KEY: &str = "supply";

/// The `ModifyAid` that gives `a`, a line or a busbar, `value` as its `key`; `None` or blank clears it. No op when it has it.
///
/// # Errors
/// A key it does not have, or a value that does not read.
pub(crate) fn plan_prop(doc: &Document, a: AidId, is: &SingleLine, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let value = typed(value);
    let mut after = is.clone();
    match (&mut after, key) {
        (SingleLine::Line(l), CABLE_KEY) => l.cable = value.map(|t| cable_named(doc, t)).transpose()?,
        (SingleLine::Line(l), CONDUCTORS_KEY) => l.conductors = value.map(read_conductors).transpose()?,
        (SingleLine::Busbar(b), NAME_KEY) => b.name = name_of(value)?,
        (SingleLine::Busbar(b), SUPPLY_KEY) => b.supply = value.map(crate::devices::typed_supply::read).transpose()?,
        (SingleLine::Symbol(_), _) => return Err(CmdError::refused("A single-line symbol says what its device says: change the device.")),
        (SingleLine::Line(_), _) => {
            return Err(CmdError::refused(format!("A single-line feed has a `{CABLE_KEY}` and `{CONDUCTORS_KEY}`, not `{key}`.")));
        }
        (SingleLine::Busbar(_), _) => {
            return Err(CmdError::refused(format!("A single-line busbar has a `{NAME_KEY}` and a `{SUPPLY_KEY}`, not `{key}`.")));
        }
    }
    Ok((after != *is).then(|| Op::ModifyAid { id: a, before: Aid::SingleLine(is.clone()), after: Aid::SingleLine(after) }))
}
