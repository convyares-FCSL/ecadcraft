//! `singlelinesymbol`, `singlelinesupply`, `singlelineway`, `singlelinefeed` and `singlelinebusbar`, and the properties of each: what is drawn on a single-line page.

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::devices::fields::{FieldError, FieldValue};
use ecad_model::objects::single_line::{FaultLevel, SingleLineName};
use ecad_model::{
    Aid, AidId, CableId, Definition, DefinitionId, DeviceId, Document, IdAllocator, ItemId, Ledger, Noun, Op, PageId, Placement, Pt,
    RepresentationId, SingleLine, SingleLineBusbar, SingleLineLine, SingleLineSupply, SingleLineSymbol, SingleLineWay, Style,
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
            // One of ECAD's own takes the letter that the project gives its key, as it does in the schematic.
            let own = crate::symbols::catalogue::of_definition(&symbol).map(|s| crate::devices::prefix_for(doc, s));
            let prefix = own.unwrap_or_else(|| symbol.defaults.prefix.as_ref().map_or("X", |p| p.as_str()).to_string());
            let given = tag_high.given(ledger, typed, &prefix)?;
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
    let planned = edit::plan_symbol(ids, page, style, SingleLine::Symbol(SingleLineSymbol { device }), definition, placement);
    ops.extend(planned.ops);
    let created = of.is_none();
    let message = match created {
        true => format!("Placed {tag}, a new device. It is still to draw in the schematic."),
        false => format!("Placed {tag} on the single-line page."),
    };
    let reply = SinglelinesymbolReply { device, tag, created, aid: planned.aid, representation: planned.rep, item: planned.item, points, message };
    Ok((ops, reply))
}

/// What both `singlelinesupply` and `singlelineway` answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SingleLineEndReply {
    /// Its aid: what `setprop` takes in `aids`.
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
impl Reply for SingleLineEndReply {}

/// Places the project's incoming supply on a Single-line page: where the page starts. It shows the incoming supply that Settings has for
/// the project, and is no device. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SinglelinesupplyParams {
    /// Where its insertion point goes, on the sheet.
    pub at: Point,
    /// Its name (`Utility supply`), at most 32 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its fault level, as a current or as a power (`25 kA`, `500 MVA`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault_level: Option<String>,
    /// The symbol, as `singlelinesymbol` takes it (default: the library's incoming supply).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `singlelinesupply`: the project's incoming supply.
pub enum Singlelinesupply {}
impl Request for Singlelinesupply {
    const ID: &'static str = "singlelinesupply";
    type Params = SinglelinesupplyParams;
    type Reply = SingleLineEndReply;
}

/// Places a way on a Single-line page: an arrow for a feeder that goes somewhere else, or for a spare one. It is no device: a load that
/// is one of the project is placed with `singlelinesymbol`. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SinglelinewayParams {
    /// Where its insertion point goes, on the sheet.
    pub at: Point,
    /// What it goes to (`Workshop`), at most 32 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The power it is for (`15 kW`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<TextOrNumber>,
    /// The current it is for (`32 A`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<TextOrNumber>,
    /// Nothing is on it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare: Option<bool>,
    /// The symbol, as `singlelinesymbol` takes it (default: the library's arrow for any other load).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `singlelineway`: a feeder that leaves the page, or a spare one.
pub enum Singlelineway {}
impl Request for Singlelineway {
    const ID: &'static str = "singlelineway";
    type Params = SinglelinewayParams;
    type Reply = SingleLineEndReply;
}

/// What the supply named `name`, with `fault_level`, both as typed, is.
///
/// # Errors
/// A name too long, or a fault level that does not read.
pub fn supply(name: Option<&str>, fault_level: Option<&str>) -> Result<SingleLine, CmdError> {
    Ok(SingleLine::Supply(SingleLineSupply { name: name_of(name)?, fault_level: fault_level_of(fault_level)? }))
}

/// What the way that says these, as typed, is.
///
/// # Errors
/// A name too long, or a power or a current that does not read.
pub fn way(name: Option<&str>, power: Option<&str>, current: Option<&str>, spare: bool) -> Result<SingleLine, CmdError> {
    Ok(SingleLine::Way(SingleLineWay { name: name_of(name)?, power: value_of("power", power)?, current: value_of("current", current)?, spare }))
}

/// The ops and the answer of `singlelinesupply` and `singlelineway`: `is` at `at` on `page`, drawn with `symbol`, which the project has as
/// `held` or gets in the same step.
///
/// # Errors
/// A page of another type, a symbol for another drawing, or a place off the sheet's range.
pub fn plan_end(
    doc: &Document, ids: &mut IdAllocator, style: Style, page: PageId, held: Option<DefinitionId>, symbol: Definition, is: SingleLine, at: Point,
) -> Result<(Vec<Op>, SingleLineEndReply), CmdError> {
    let (at, page) = (in_range(at)?, on_page(doc, Some(page))?);
    if !is_for_single_line(&symbol) {
        return Err(CmdError::refused(format!("{} is not a single-line symbol.", symbol.name)));
    }
    let message = match &is {
        SingleLine::Supply(_) if crate::wires::incoming::chosen(doc).0.is_none() => {
            "Placed the incoming supply. It has no voltage yet: choose the Incoming supply, over the potentials in Wiring.".to_string()
        }
        _ => format!("Placed the {}.", super::called(doc, &is)),
    };
    let placement = Placement { origin: at, ..Placement::default() };
    let points = symbol.connection_points.iter().map(|d| SymbolPoint { key: d.key.to_string(), at: Point(placement.apply(d.at)) }).collect();
    let definition = held.unwrap_or_else(|| ids.fresh());
    let mut ops: Vec<Op> = held.is_none().then_some(Op::EmbedDefinition { id: definition, definition: symbol }).into_iter().collect();
    let planned = edit::plan_symbol(ids, page, style, is, definition, placement);
    ops.extend(planned.ops);
    Ok((ops, SingleLineEndReply { aid: planned.aid, representation: planned.rep, item: planned.item, points, message }))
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
    /// The current it is rated for (`250 A`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<TextOrNumber>,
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

fn name_of(text: Option<&str>) -> Result<Option<SingleLineName>, CmdError> {
    typed(text).map(SingleLineName::new).transpose().map_err(|e| CmdError::refused(format!("The name: {e}")))
}

fn fault_level_of(text: Option<&str>) -> Result<Option<FaultLevel>, CmdError> {
    let wrong = || CmdError::refused("The fault level is a current or a power with its unit, such as 25 kA or 500 MVA.");
    typed(text).map(|t| FaultLevel::parse(t).ok_or_else(wrong)).transpose()
}

/// The value of `what`, as typed.
fn value_of<T: FieldValue>(what: &str, text: Option<&str>) -> Result<Option<T>, CmdError> {
    typed(text).map(T::parse).transpose().map_err(|e| match e {
        FieldError::Bad(why) => CmdError::refused(format!("The {what} is {why}.")),
        FieldError::NotHere => CmdError::refused(format!("It has no {what}.")),
    })
}

/// What a busbar named `name`, fed by `supply` and rated for `current`, all as typed, is.
///
/// # Errors
/// A name too long, or a supply or a current that does not read.
pub fn busbar(name: Option<&str>, supply: Option<&str>, current: Option<&str>) -> Result<SingleLineBusbar, CmdError> {
    let supply = typed(supply).map(crate::devices::typed_supply::read).transpose()?;
    Ok(SingleLineBusbar { name: name_of(name)?, supply, rated_current: value_of("rated current", current)? })
}

impl Generic for Singlelinebusbar {
    const TITLE: &'static str = "Draw Single-line Busbar";

    fn run(p: SinglelinebusbarParams, cx: &mut Cx<'_>) -> Result<Outcome<SinglelinebusbarReply>, CmdError> {
        let page = on_page(cx.doc, p.page.or(cx.page))?;
        let (from, to) = (in_range(p.from)?, in_range(p.to)?);
        if from.near(to, cx.tolerance) {
            return Err(CmdError::refused(SAME_END));
        }
        let current = p.rated_current.as_ref().map(TextOrNumber::text);
        let bar = busbar(p.name.as_deref(), p.supply.as_deref(), current.as_deref())?;
        let planned = edit::plan_path(cx.ids, page, cx.plain.clone(), SingleLine::Busbar(bar), vec![from, to]);
        let reply = SinglelinebusbarReply { aid: planned.aid, representation: planned.rep, item: planned.item };
        Ok(Outcome::edit("Draw single-line busbar", planned.ops, reply))
    }
}

/// The keys `setprop {aids}` takes for what is on a single-line page: a line's cable and conductors, a name, a busbar's supply and rated
/// current, a supply's fault level, and what a way carries or that it is spare.
pub const CABLE_KEY: &str = "cable";
/// See [`CABLE_KEY`].
pub const CONDUCTORS_KEY: &str = "conductors";
/// See [`CABLE_KEY`].
pub const NAME_KEY: &str = "name";
/// See [`CABLE_KEY`].
pub const SUPPLY_KEY: &str = "supply";
/// See [`CABLE_KEY`].
pub const CURRENT_KEY: &str = "rated_current";
/// See [`CABLE_KEY`].
pub const POWER_KEY: &str = "power";
/// See [`CABLE_KEY`].
pub const FAULT_LEVEL_KEY: &str = "fault_level";
/// See [`CABLE_KEY`].
pub const SPARE_KEY: &str = "spare";

/// The `ModifyAid` that gives `a`, which is no device's symbol, `value` as its `key`; `None` or blank clears it. No op when it has it.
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
        (SingleLine::Busbar(b), CURRENT_KEY) => b.rated_current = value_of("rated current", value)?,
        (SingleLine::Supply(s), NAME_KEY) => s.name = name_of(value)?,
        (SingleLine::Supply(s), FAULT_LEVEL_KEY) => s.fault_level = fault_level_of(value)?,
        (SingleLine::Way(w), NAME_KEY) => w.name = name_of(value)?,
        (SingleLine::Way(w), POWER_KEY) => w.power = value_of("power", value)?,
        (SingleLine::Way(w), CURRENT_KEY) => w.current = value_of("current", value)?,
        (SingleLine::Way(w), SPARE_KEY) => {
            let said = value.map(|t| ecad_model::naming::words::flag(t).ok_or_else(|| CmdError::refused("A way is spare, `yes` or `no`.")));
            w.spare = said.transpose()?.unwrap_or_default();
        }
        (SingleLine::Supply(_), _) => {
            return Err(CmdError::refused(format!(
                "The supply here has a `{NAME_KEY}` and a `{FAULT_LEVEL_KEY}`. Its voltage is the project's Incoming supply, over the potentials in Wiring."
            )));
        }
        (SingleLine::Way(_), _) => {
            return Err(CmdError::refused(format!(
                "A single-line way has a `{NAME_KEY}`, a `{POWER_KEY}`, a `{CURRENT_KEY}` and `{SPARE_KEY}`, not `{key}`."
            )));
        }
        (SingleLine::Symbol(_), _) => return Err(CmdError::refused("A single-line symbol says what its device says: change the device.")),
        (SingleLine::Line(_), _) => {
            return Err(CmdError::refused(format!("A single-line feed has a `{CABLE_KEY}` and `{CONDUCTORS_KEY}`, not `{key}`.")));
        }
        (SingleLine::Busbar(_), _) => {
            return Err(CmdError::refused(format!("A single-line busbar has a `{NAME_KEY}`, a `{SUPPLY_KEY}` and a `{CURRENT_KEY}`, not `{key}`.")));
        }
    }
    Ok((after != *is).then(|| Op::ModifyAid { id: a, before: Aid::SingleLine(is.clone()), after: Aid::SingleLine(after) }))
}
