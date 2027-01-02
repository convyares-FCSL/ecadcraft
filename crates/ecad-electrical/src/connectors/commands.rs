//! The rules of commands: `connector` (Place ▸ Connector: a row of
//! whole halves, pins on wires, or a bulkhead) and `pinlabel` (rename a pin on both halves, or move
//! one drawn pin to its half's next free pin). Each function reads the document and returns the ops
//! to commit and what to report; the engine crate's shims read the parameters, commit and answer
//! with [`ConnectorReply`] or [`PinlabelReply`].

use ecad_model::geometry::units::{Degrees, Radians};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use ecad_model::{
    ConnectionPoint, ConnectionPointId, Device, DeviceId, Document, IdAllocator, Ledger, Noun, Op, PageId, Placement, Pt, RouteId, Style, WireId,
};

use crate::commands::input::Words;
use crate::commands::run::Reply;
pub use crate::connectors::join_names;
use crate::connectors::{
    self as cn, FamilyRules, HALF_FIELDS, HALF_PREFIX, MAX_PINS, Names, PIN_NAMES_KEY, PINS_KEY, Shown, described_pin, parse_list, typed_names,
};
use crate::defaults::connectors::{ConnectorPiece, ConnectorSide};
use crate::defaults::{self};
use crate::devices::commands::place::{HalfPoint, Split};
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::language::{Language, Prints};
use crate::symbols::{Side, Starter};
use ecad_model::objects::devices::{ConnectorFamily, DeviceType, PinDescription, PinName};
use ecad_model::objects::loose_part::Qty;
use ecad_model::objects::parts::{Accessory, Half, PartLine, PartType};
use ecad_model::objects::styles::{ConnectorLayout, SavedConnector, StyleRef};
use ecad_model::registry::Scope;

/// The refusal of a `connector` call with nowhere to place.
pub(crate) const NEEDS_AT: &str = "connector needs at for a row, or line or wire for pins.";

/// The refusal of pins on wires turned a quarter.
pub(crate) const PINS_TURN: &str = "A pin lies along its wire: `rotation` is 0, or 180 to turn it end for end.";

/// The device `device` names: a hex ID or any tag the app prints for it
/// ([`crate::devices::tags::device_named`]; `None`: none named).
///
/// # Errors
/// It names no device, or two.
pub fn device(doc: &Document, device: Option<&str>) -> Result<Option<DeviceId>, CmdError> {
    device.map(|t| crate::devices::tags::device_named(doc, t)).transpose()
}

/// The connector (or other device) `device` names, for symbols of half `side`: a half's tag names that half.
///
/// # Errors
/// As [`device`], and the other half's tag.
pub fn device_for(doc: &Document, device: Option<&str>, side: Side) -> Result<Option<DeviceId>, CmdError> {
    let Some(t) = device else { return Ok(None) };
    let of = crate::devices::tags::device_or_half_named(doc, t)?;
    if let Some(h) = of.half {
        check_half(doc, t, of.device, h.into(), side)?;
    }
    Ok(Some(of.device))
}

/// Refuse the typed half `t` (half `h` of `c`) for symbols of the other half.
///
/// # Errors
/// `side` is the other half.
pub(crate) fn check_half(doc: &Document, t: &str, c: DeviceId, h: Side, side: Side) -> Result<(), CmdError> {
    if side == Side::Both || h == side {
        return Ok(());
    }
    let tag = crate::devices::tags::tag_words(doc, c);
    Err(CmdError::refused(format!(
        "{} is the {} half of {tag}; this symbol is a {} half. Name -{}'s {} half, or Enter for a new connector.",
        t.trim(),
        h.word(),
        side.word(),
        tag.trim_start_matches('-'),
        side.word()
    )))
}

/// The page `page` names, else `active`.
///
/// # Errors
/// No such page.
pub fn page(doc: &Document, page: Option<PageId>, active: PageId) -> Result<PageId, CmdError> {
    match page {
        Some(p) if doc.pages().contains_key(&p) => Ok(p),
        Some(_) => Err(CmdError::NotFound(Noun::Page)),
        None => Ok(active),
    }
}

/// How `names` was given: a word (`usual`, `numbers`, `letters`, or a list written as text) or a list.
#[derive(Debug, Clone, PartialEq)]
pub enum NamesInput {
    /// A list of pin names.
    List(Vec<String>),
    /// `usual`, `numbers`, `letters`, or the names as text (`L,N,PE`).
    Word(String),
}

/// The pin names a call asks for (absent: the registry's `connector.builder.names`).
///
/// # Errors
/// The registry asks for a list, or the names do not read.
pub fn names(doc: &Document, names: Option<&NamesInput>) -> Result<Names, CmdError> {
    match names {
        None => match ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_NAMES, Scope::project()).word() {
            "letters" => Ok(Names::Letters),
            "usual" => Ok(Names::Usual),
            "list" => Err(CmdError::refused("Give the pin names as a list: names [\"L\",\"N\",\"PE\"].")),
            _ => Ok(Names::Numbers),
        },
        Some(NamesInput::Word(w)) => match w.trim().to_ascii_lowercase().as_str() {
            "usual" => Ok(Names::Usual),
            "numbers" => Ok(Names::Numbers),
            "letters" => Ok(Names::Letters),
            _ => cn::parse_list(w).map(Names::List),
        },
        Some(NamesInput::List(a)) => {
            if a.len() > cn::MAX_PINS {
                return Err(CmdError::refused(format!("A connector has at most {} pins; got {}.", cn::MAX_PINS, a.len())));
            }
            let v: Vec<String> = a.iter().map(|s| s.trim().to_string()).collect();
            cn::check_list(&v)?;
            Ok(Names::List(v))
        }
    }
}

/// The halves as a call names them (`s`, `p` and `b` too).
impl Words for ConnectorSide {
    const WORDS: &'static [&'static str] = <ConnectorSide as ecad_model::Word>::WORDS;

    fn read(text: &str) -> Option<ConnectorSide> {
        match text.trim().to_ascii_lowercase().as_str() {
            "s" => Some(ConnectorSide::Socket),
            "p" => Some(ConnectorSide::Plug),
            "b" => Some(ConnectorSide::Both),
            w => <ConnectorSide as ecad_model::Word>::parse(w),
        }
    }
}

/// The halves a call asks for (absent: the registry's `connector.builder.halves`).
///
/// # Errors
/// A registry value that is not socket, plug or both.
pub fn halves(doc: &Document, halves: Option<ConnectorSide>) -> Result<Side, CmdError> {
    let w = match halves {
        Some(w) => w,
        None => ConnectorSide::read(ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_HALVES, Scope::project()).word())
            .ok_or(CmdError::input("`halves` is socket, plug or both"))?,
    };
    Ok(match w {
        ConnectorSide::Socket => Side::Socket,
        ConnectorSide::Plug => Side::Plug,
        ConnectorSide::Both => Side::Both,
    })
}

/// The pin count first offered for `family`: the registry's, else the smallest the family usually has.
pub fn first_pins(doc: &Document, family: &ConnectorFamily) -> usize {
    let n = builder_pins(doc);
    let sizes = family.sizes();
    if sizes.contains(&n) { n } else { sizes.first().copied().unwrap_or(n) }
}

/// The pin count a call asks for.
///
/// # Errors
/// A count outside 1 to [`cn::MAX_PINS`].
pub fn pins(pins: Option<u64>) -> Result<Option<usize>, CmdError> {
    match pins {
        None => Ok(None),
        Some(n) => usize::try_from(n)
            .ok()
            .filter(|n| (1..=cn::MAX_PINS).contains(n))
            .map(Some)
            .ok_or_else(|| CmdError::input(format!("`pins` is a whole number from 1 to {}.", cn::MAX_PINS))),
    }
}

/// Whether a call asks for the pins layout (absent: the registry's `connector.builder.layout`).
///
/// # Errors
/// A registry value that is not row or pins.
pub fn pins_layout(doc: &Document, layout: Option<ConnectorLayout>) -> Result<bool, CmdError> {
    let w = match layout {
        Some(w) => w,
        None => <ConnectorLayout as ecad_model::Word>::parse(
            ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_LAYOUT, Scope::project()).word(),
        )
        .ok_or(CmdError::input("`layout` is row or pins"))?,
    };
    Ok(w == ConnectorLayout::Pins)
}

/// The registry's first pin count.
fn builder_pins(doc: &Document) -> usize {
    let n = ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_PINS, Scope::project()).number();
    if n.is_finite() && n >= 1.0 && n <= cn::MAX_PINS as f64 { n as usize } else { 4 }
}

/// `1–4` or `3`.
pub fn span(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, .., b] => format!("{a}\u{2013}{b}"),
    }
}

/// What a placement made, for the result and the echo.
#[derive(Debug, Clone)]
pub struct Made {
    pub component: DeviceId,
    pub tag: String,
    pub new: bool,
    pub shown: Vec<Shown>,
    /// The routes split by pins: (route, its new second part).
    pub splits: Vec<(RouteId, RouteId)>,
    /// The transaction's ops.
    pub ops: Vec<Op>,
}

/// What `connector` is asked to place; absent words take the registry's
/// `connector.builder.*` answers.
#[derive(Debug, Clone, Default)]
pub struct ConnectorInput {
    /// The page (absent: the active one).
    pub page: Option<PageId>,
    /// The connector to join (an id or a tag; absent: a new connector).
    pub device: Option<String>,
    pub halves: Option<ConnectorSide>,
    /// Its type ([`cn::saved::read`]).
    pub family: Option<String>,
    pub pins: Option<u64>,
    pub names: Option<NamesInput>,
    /// What its pins carry, by pin name; absent: what a saved type says.
    pub descriptions: Option<Vec<(String, String)>>,
    /// The pieces to buy with each half, added under its Parts.
    pub parts: Vec<(Half, ConnectorPiece)>,
    /// The pieces of a saved type to leave out, by their number from 1.
    pub leave_out: BTreeSet<usize>,
    pub layout: Option<ConnectorLayout>,
    /// Where a row (or a bulkhead) goes.
    pub at: Option<Pt>,
    /// The line pins are placed along.
    pub line: Option<(Pt, Pt)>,
    /// The wire one pin lands on.
    pub wire: Option<WireId>,
    /// 0, 90, 180 or 270; pins lie along their wire, so 0 or 180 (turned end for end).
    pub degrees: Degrees,
    /// The halves swapped.
    pub swap: bool,
    /// The first pin's name.
    pub pin: Option<String>,
}

/// `piece` of half `half` of a connector of `pins` pins, as a line under its Parts: what it is called, how many, and no part
/// number yet.
fn accessory(half: Half, piece: ConnectorPiece, pins: usize, language: Language) -> Accessory {
    let line = PartLine {
        description: language.say(piece.name()).parse().ok(),
        qty: Some(Qty(Qty::ONE.0 * u64::try_from(if piece == ConnectorPiece::CrimpContacts { pins } else { 1 }).unwrap_or(1))),
        ..PartLine::default()
    };
    let cover = matches!(piece, ConnectorPiece::Hood | ConnectorPiece::DustCap);
    Accessory { part_type: Some(if cover { PartType::Cover } else { PartType::Plug }), half: Some(half), ..Accessory::of(line) }
}

/// The piece the builder ticks that accessory `a` is: the one it is named after.
pub fn piece_of(doc: &Document, a: &Accessory) -> Option<ConnectorPiece> {
    let (said, language) = (a.line.description.as_ref()?.as_str(), Language::of(doc));
    <ConnectorPiece as ecad_model::Word>::ALL.iter().copied().find(|p| said == p.name() || said == language.say(p.name()))
}

/// What a connector is built from, once the call, the saved type it names and the project's defaults have each had their say.
struct Build<'a> {
    family: ConnectorFamily,
    /// The saved type a new connector takes its values and parts from.
    from: Option<&'a SavedConnector>,
    pins: Option<usize>,
    names: Names,
    descriptions: Vec<(PinName, PinDescription)>,
    pins_layout: bool,
}

/// What `input` builds: what it says itself, else what the saved type it names says, else the project's defaults. `device` is
/// the connector it adds to, which keeps what it has.
fn build<'a>(doc: &'a Document, input: &ConnectorInput, device: Option<DeviceId>) -> Result<Build<'a>, CmdError> {
    let chosen = match (device, input.family.as_deref()) {
        (Some(c), None) => cn::saved::Chosen::Family(cn::half_family(doc, c, Side::Socket)),
        (_, Some(text)) => cn::saved::read(doc, text)?,
        (None, None) => cn::saved::first(doc)?,
    };
    let (family, from) = match chosen {
        cn::saved::Chosen::Family(f) => (f, None),
        cn::saved::Chosen::Saved(id) => {
            let from = cn::saved::get(doc, &id).ok_or(CmdError::refused("That connector type is not in the project."))?;
            (from.connector.family.clone(), device.is_none().then_some(from))
        }
    };
    let given = pins(input.pins)?;
    let own = from.map(SavedConnector::pins).filter(|v| input.names.is_none() && given.is_none_or(|n| n == v.len()));
    let same_pins = own.is_some();
    let (pins, names) = match own {
        Some(list) => (Some(list.len()), cn::saved::names_of(list)),
        None => (given, names(doc, input.names.as_ref())?),
    };
    let descriptions = match (&input.descriptions, from) {
        (Some(said), _) => {
            let read = said.iter().map(|(pin, text)| cn::described_pin(pin, Some(text))).collect::<Result<Vec<_>, _>>()?;
            read.into_iter().filter_map(|(pin, text)| Some((pin, text?))).collect()
        }
        (None, Some(from)) => {
            // Asked for with other pins, it says what those of the same name carry.
            let list = if same_pins { Vec::new() } else { pin_list(doc, &family, pins, &names)? };
            let kept = |pin: &PinName| same_pins || list.iter().any(|n| n == pin.as_str());
            from.connector.pin_descriptions.iter().filter(|(pin, _)| kept(pin)).map(|(p, t)| (p.clone(), t.clone())).collect()
        }
        (None, None) => Vec::new(),
    };
    let pins_layout = pins_layout(doc, input.layout.or(from.and_then(|f| f.layout)))?;
    Ok(Build { family, from, pins, names, descriptions, pins_layout })
}

/// The names of a new connector's pins.
fn pin_list(doc: &Document, family: &ConnectorFamily, pins: Option<usize>, names: &Names) -> Result<Vec<String>, CmdError> {
    let n = match (pins, names) {
        (Some(n), _) => n,
        (None, Names::List(v)) => v.len(),
        (None, _) => first_pins(doc, family),
    };
    cn::names_for(&names.clone().of(family, n), n)
}

/// What `connectortype` is asked to save.
#[derive(Debug, Clone, Default)]
pub struct TypeInput {
    pub name: String,
    /// Put it in the place of the type of that name.
    pub replace: bool,
    /// The connector it is saved from; absent: `build`.
    pub device: Option<String>,
    /// What it is built from, as `connector` takes it.
    pub build: ConnectorInput,
}

/// A connector type saved.
#[derive(Debug, Clone)]
pub struct Saved {
    pub id: StyleRef,
    /// Empty when the project has it so already.
    pub ops: Vec<Op>,
    pub label: String,
}

/// Plan `connectortype`: a drawn connector, or what the builder was told, saved as a type to pick again.
///
/// # Errors
/// A device that is no connector with halves, a one-piece type, a word that does not read, or a name that is taken.
pub fn plan_connectortype(doc: &Document, ids: &mut IdAllocator, input: &TypeInput) -> Result<Saved, CmdError> {
    let pattern = if let Some(c) = device(doc, input.device.as_deref())? {
        cn::saved::of_device(doc, c)?
    } else {
        let b = build(doc, &input.build, None)?;
        if b.family.bulkhead().is_some() {
            return Err(CmdError::refused(format!("{} is one piece with no pins to say anything of: pick it from the list.", b.family.name())));
        }
        let pins = pin_list(doc, &b.family, b.pins, &b.names)?;
        let language = Language::of(doc);
        let pieces = input.build.parts.iter().map(|(half, piece)| accessory(*half, *piece, pins.len(), language)).collect();
        let layout = if b.pins_layout { ConnectorLayout::Pins } else { ConnectorLayout::Row };
        cn::saved::built(doc, b.family, &pins, b.descriptions, b.from, &input.build.leave_out, pieces, layout)?
    };
    let (id, ops) = cn::saved::plan_save(doc, ids, &input.name, input.replace, pattern)?;
    Ok(Saved { id, ops, label: format!("Save connector type {}", input.name.trim()) })
}

/// A planned `connector` call.
#[derive(Debug, Clone)]
pub struct Connector {
    pub made: Made,
    /// The transaction's label.
    pub label: String,
    pub family: ConnectorFamily,
    pub halves: Side,
    pub pins_layout: bool,
}

/// Plan `connector` on `active` (or the page the input names).
///
/// # Errors
/// A word, page or device that does not read, or a refusal of the placement.
#[allow(clippy::too_many_arguments)]
pub fn plan_connector(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, active: PageId, style: Style, input: ConnectorInput, tol: f64,
) -> Result<Connector, CmdError> {
    let doc = ledger.document();
    let page = page(doc, input.page, active)?;
    // A half's tag says which half, when the call does not.
    let named = input.device.as_deref().map(|t| crate::devices::tags::device_or_half_named(doc, t)).transpose()?.and_then(|d| d.half);
    let halves = match (named, input.halves) {
        (Some(h), None) => Side::from(h),
        _ => halves(doc, input.halves)?,
    };
    let device = device_for(doc, input.device.as_deref(), halves)?;
    if let Some(c) = device
        && !cn::connector_of(doc, c).is_some_and(|x| x.mating)
    {
        return Err(CmdError::refused(cn::not_a_connector(doc, c)));
    }
    let Build { family, from, pins: pins_given, names, descriptions, pins_layout } = build(doc, &input, device)?;
    let (mut made, label) = if let Some(key) = family.bulkhead() {
        let at = input.at.ok_or(CmdError::refused(NEEDS_AT))?;
        (place_bulkhead(ledger, ids, high, page, style, key, at, input.degrees)?, "Place connector".to_string())
    } else if pins_layout {
        let (from, to) = match (input.line, input.wire) {
            (Some(l), _) => l,
            (None, Some(w)) => {
                let mid = crate::wires::routes::route_of_wire_on(doc, w, page)
                    .and_then(|r| route_point(doc, r))
                    .ok_or(CmdError::refused("That wire is not drawn on this page."))?;
                (mid, mid)
            }
            (None, None) => return Err(CmdError::refused(NEEDS_AT)),
        };
        let route = input.wire.and_then(|w| crate::wires::routes::route_of_wire_on(doc, w, page));
        let turned = match input.degrees.0 {
            0.0 => false,
            180.0 => true,
            _ => return Err(CmdError::refused(PINS_TURN)),
        };
        let pin = input.pin.as_deref();
        let pins = Pins { device, halves, family: &family, pins: pins_given, names, pin, from, to, route, turned, swap: input.swap };
        let made = place_pins(ledger, ids, high, page, style, pins, tol)?;
        let names: Vec<String> = made.shown.iter().filter(|x| x.side != Side::Plug || halves == Side::Plug).map(|x| x.name.clone()).collect();
        let label = format!("Place pins {}:{}", made.tag, span(&names));
        (made, label)
    } else {
        let at = input.at.ok_or(CmdError::refused(NEEDS_AT))?;
        let row = Row { device, halves, family: &family, pins: pins_given, names, at, degrees: input.degrees, swap: input.swap };
        let made = place_row(ledger, ids, high, page, style, row)?;
        let label = format!("Place connector {}", made.tag);
        (made, label)
    };
    let language = Language::of(doc);
    crate::devices::edit_planned(doc, &mut made.ops, made.component, |d| {
        if let Some(from) = from {
            cn::saved::fill(doc, from, halves, &input.leave_out, d);
        }
        let pins = made.shown.iter().filter(|x| made.shown.first().is_some_and(|f| f.side == x.side)).count();
        let DeviceType::Connector(x) = &mut d.device_type else { return };
        x.pin_descriptions.extend(descriptions);
        let pins = x.pins.map_or(pins, |n| usize::from(n.get()));
        d.accessories.extend(input.parts.iter().map(|(half, piece)| accessory(*half, *piece, pins, language)));
    });
    Ok(Connector { made, label, family, halves, pins_layout })
}

/// The echo after a commit, read from the document with the placement in.
pub fn echo(doc: &Document, c: &Connector) -> String {
    let m = &c.made;
    let side_names = |side: Side| -> Vec<String> { m.shown.iter().filter(|x| x.side == side).map(|x| x.name.clone()).collect() };
    let mut parts = Vec::new();
    for side in [Side::Socket, Side::Plug] {
        let names = side_names(side);
        if !names.is_empty() {
            parts.push(format!("{}:{}", cn::half_tag(doc, m.component, side), span(&names)));
        }
    }
    if c.pins_layout {
        let n = m.splits.len();
        let what = match c.halves {
            Side::Both => "pin pairs",
            Side::Socket => "socket pins",
            Side::Plug => "plug pins",
        };
        let names: Vec<String> = if c.halves == Side::Plug { side_names(Side::Plug) } else { side_names(Side::Socket) };
        if n > 0 {
            format!("Placed {}:{} on {n} wire{} ({what}).", m.tag, span(&names), if n == 1 { "" } else { "s" })
        } else {
            format!("Placed {}:{} ({what}).", m.tag, span(&names))
        }
    } else if c.family.bulkhead().is_some() {
        format!("Placed {} ({} bulkhead).", m.tag, c.family.name())
    } else {
        let n = cn::pin_count(doc, m.component, &cn::drawn(doc, m.component));
        format!("Placed {} ({}, {n} pins): {}.", m.tag, c.family.name(), parts.join(", "))
    }
}

/// A point on route `r`: the middle of its longest segment.
fn route_point(doc: &Document, r: RouteId) -> Option<Pt> {
    let v = &doc.routes().get(&r)?.points;
    let mut best: Option<(f64, Pt)> = None;
    for pair in v.windows(2) {
        let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else { continue };
        let d = a.dist(*b);
        if d.is_finite() && best.is_none_or(|(bd, _)| d > bd) {
            best = Some((d, Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)));
        }
    }
    best.map(|(_, p)| p)
}

/// A bulkhead (RJ45, USB): the one-piece symbol, a new device, as Find Symbol places it.
#[allow(clippy::too_many_arguments)]
fn place_bulkhead(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, key: &str, at: Pt, degrees: Degrees,
) -> Result<Made, CmdError> {
    let starter = crate::devices::json::starter(key)?;
    let placement = Placement { origin: at, rotation: Radians::from(degrees), mirror: false, scale: crate::symbols::drawn_scale(ledger.document()) };
    let plan = crate::devices::placing::plan_place(ledger, ids, high, page, style, starter, placement, crate::devices::placing::Target::New(None))?;
    Ok(Made { component: plan.component, tag: plan.tag, new: true, shown: Vec::new(), splits: Vec::new(), ops: plan.ops })
}

/// The step between the pins of a row, mm: that of the ready-drawn halves.
const PIN_STEP: f64 = 5.0;

/// The symbol of one pin of `halves`.
fn pin_key(halves: Side) -> &'static str {
    match halves {
        Side::Both => "pinpair",
        Side::Socket => "pins",
        Side::Plug => "pinp",
    }
}

/// What a row places.
struct Row<'a> {
    device: Option<DeviceId>,
    halves: Side,
    family: &'a ConnectorFamily,
    pins: Option<usize>,
    names: Names,
    at: Pt,
    degrees: Degrees,
    swap: bool,
}

/// Row: whole halves: Both places the plug at `at` and the socket 5 mm above it
/// in the pair's frame (below with `swap`), so their bodies share an edge. A half with no ready-drawn symbol for its pin
/// count is drawn as its pins, side by side.
fn place_row(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, r: Row<'_>) -> Result<Made, CmdError> {
    let doc = ledger.document();
    let (device, halves, family, at, swap) = (r.device, r.halves, r.family, r.at, r.swap);
    let n = match (r.pins, device) {
        (Some(n), _) => n,
        (None, Some(c)) => cn::pin_count(doc, c, &cn::drawn(doc, c)),
        (None, None) => match &r.names {
            Names::List(v) => v.len(),
            _ => first_pins(doc, family),
        },
    };
    let names = r.names.of(family, n);
    let sides: Vec<Side> = match halves {
        Side::Both => vec![Side::Plug, Side::Socket],
        s => vec![s],
    };
    let taken = BTreeSet::new();
    if let Some(c) = device {
        for side in &sides {
            cn::check_whole_half(doc, c, *side, &taken)?;
        }
    }
    let pin_names = match device {
        Some(c) if !matches!(names, Names::List(_)) => join_names(doc, c, n),
        _ => cn::names_for(&names, n)?,
    };
    let list = matches!(names, Names::List(_)).then_some(pin_names.as_slice());
    let new = cn::NewConnector { pins: Some(n), names: list, family: Some(family) };
    let rot = Radians::from(r.degrees);
    let (sin, cos) = rot.sin_cos();
    let up = if swap { -1.0 } else { 1.0 } * crate::symbols::symbol_step(doc);
    let mut ops = Vec::new();
    let mut shown = Vec::new();
    let mut made: Option<(DeviceId, String, bool)> = device.map(|c| (c, crate::devices::tags::tag_words(doc, c), false));
    let keys: Option<Vec<(Side, String)>> = sides.iter().map(|side| Some((*side, family.half_key(*side, n)?))).collect();
    let Some(keys) = keys else {
        let starter = crate::devices::json::starter(pin_key(halves))?;
        let def = crate::symbols::drawn::definition_for(doc, ids, starter, &mut ops)?;
        let (component, tag, new) = match made {
            Some(made) => made,
            None => {
                let (c, tag) = cn::create_ops(ledger, ids, high, starter, def, None, &new, &mut ops)?;
                (c, tag, true)
            }
        };
        for (i, name) in pin_names.iter().enumerate() {
            let along = i as f64 * PIN_STEP * crate::symbols::drawn_scale(doc);
            let placement = placed(doc, Pt::new(at.x + cos * along, at.y + sin * along), rot, swap);
            let (_, _, sh) = cn::symbol_ops(doc, ids, page, style.clone(), def, starter, component, std::slice::from_ref(name), placement, &mut ops)?;
            shown.extend(sh);
        }
        return Ok(Made { component, tag, new, shown, splits: Vec::new(), ops });
    };
    for (side, key) in keys {
        let starter = crate::devices::json::starter(&key)?;
        let def = crate::symbols::drawn::definition_for(doc, ids, starter, &mut ops)?;
        let origin = if side == Side::Socket && halves == Side::Both { Pt::new(at.x - sin * up, at.y + cos * up) } else { at };
        let placement = placed(doc, origin, rot, swap);
        let c = match &made {
            Some((c, _, _)) => *c,
            None => {
                let (c, tag) = cn::create_ops(ledger, ids, high, starter, def, None, &new, &mut ops)?;
                made = Some((c, tag, true));
                c
            }
        };
        let (_, _, sh) = cn::symbol_ops(doc, ids, page, style.clone(), def, starter, c, &pin_names, placement, &mut ops)?;
        shown.extend(sh);
    }
    let (component, tag, new) = made.ok_or(CmdError::refused("Nothing to place."))?;
    Ok(Made { component, tag, new, shown, splits: Vec::new(), ops })
}

/// A connector symbol at `origin` turned by `rotation`; with `swap` its halves change places and its texts keep their side.
fn placed(doc: &Document, origin: Pt, rotation: Radians, swap: bool) -> Placement {
    let rotation = if swap { Radians(rotation.0 + std::f64::consts::PI) } else { rotation };
    Placement { origin, rotation, mirror: swap, scale: crate::symbols::drawn_scale(doc) }
}

/// The rotation of a pin symbol on a route segment: its points along the route.
pub fn along_wire(doc: &Document, on: &crate::wires::placing::OnRoute) -> Radians {
    let Some(v) = doc.routes().get(&on.route).map(|r| &r.points) else { return Radians(0.0) };
    match (v.get(on.segment), v.get(on.segment + 1)) {
        (Some(a), Some(b)) if (b.x - a.x).abs() > (b.y - a.y).abs() => Radians(std::f64::consts::FRAC_PI_2),
        _ => Radians(0.0),
    }
}

/// The rotation a pin symbol asked for at `degrees` takes on a route segment: along it, turned end for end from a half
/// turn up. A quarter turn off the wire never leaves the pin across it.
pub fn turned_along_wire(doc: &Document, on: &crate::wires::placing::OnRoute, degrees: Degrees) -> Radians {
    let turn = if degrees.0.rem_euclid(360.0) >= 180.0 { std::f64::consts::PI } else { 0.0 };
    Radians(along_wire(doc, on).0 + turn)
}

/// What a pins placement places.
struct Pins<'a> {
    device: Option<DeviceId>,
    halves: Side,
    family: &'a ConnectorFamily,
    pins: Option<usize>,
    names: Names,
    pin: Option<&'a str>,
    from: Pt,
    to: Pt,
    route: Option<RouteId>,
    /// Turned end for end on the wire.
    turned: bool,
    swap: bool,
}

/// Pins: one pin symbol on each wire the line crosses.
fn place_pins(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, a: Pins<'_>, tol: f64,
) -> Result<Made, CmdError> {
    let doc = ledger.document();
    let (device, halves, from, to) = (a.device, a.halves, a.from, a.to);
    let mut names = a.names;
    let crossings: Vec<crate::wires::placing::OnRoute> = if from.near(to, 1e-9) {
        let r = a
            .route
            .or_else(|| crate::wires::placing::route_at(doc, page, from, crate::wires::on_wire(doc), None).map(|o| o.route))
            .ok_or(CmdError::refused("Click on a wire, or draw a line across the wires."))?;
        vec![crate::wires::placing::on_route_of(doc, r, from).ok_or(CmdError::refused("That wire is not drawn here."))?]
    } else {
        let found = crate::cables::slash::crossings(doc, page, from, to, tol);
        if found.members.len() > cn::MAX_PINS {
            return Err(CmdError::refused(format!(
                "That line crosses {} wires; a connector has at most {} pins. Draw a shorter line.",
                found.members.len(),
                cn::MAX_PINS
            )));
        }
        found.members.iter().filter_map(|m| crate::wires::placing::on_route_of(doc, m.route, m.at)).collect()
    };
    if crossings.is_empty() {
        return Err(CmdError::refused("The line crosses no wire. Draw it across the wires."));
    }
    let starter: &Starter = crate::devices::json::starter(pin_key(halves))?;
    let mut ops = Vec::new();
    let def = crate::symbols::drawn::definition_for(doc, ids, starter, &mut ops)?;
    // A new connector: its names first, then numbers past them (Numbers only).
    let (component, tag, new, mut fresh) = match device {
        Some(c) => (c, crate::devices::tags::tag_words(doc, c), false, Vec::new()),
        None => {
            let n = match (a.pins, &names) {
                (Some(n), _) => n,
                (None, Names::List(v)) => v.len(),
                (None, _) => first_pins(doc, a.family).max(crossings.len().min(cn::MAX_PINS)),
            };
            names = names.of(a.family, n);
            let list = cn::names_for(&names, n)?;
            let typed = matches!(names, Names::List(_)).then_some(list.as_slice());
            let new = cn::NewConnector { pins: Some(n), names: typed, family: Some(a.family) };
            let (c, t) = cn::create_ops(ledger, ids, high, starter, def, None, &new, &mut ops)?;
            (c, t, true, list)
        }
    };
    let mut taken: BTreeSet<(Side, String)> = BTreeSet::new();
    let mut named = a.pin.map(str::to_string);
    let mut shown_all = Vec::new();
    let mut splits = Vec::new();
    let take = |side: Side, name: &str, taken: &mut BTreeSet<(Side, String)>| match side {
        Side::Both => {
            taken.insert((Side::Socket, name.to_string()));
            taken.insert((Side::Plug, name.to_string()));
        }
        s => {
            taken.insert((s, name.to_string()));
        }
    };
    // A group of pins joining a connector with `names`: the crossings take them in order (`pin` first, when the list
    // does not start with it).
    let given: Option<Vec<String>> = match (new, &names) {
        (false, Names::List(v)) => {
            let mut v = v.clone();
            if let Some(p) = named.take()
                && v.first() != Some(&p)
            {
                v.insert(0, p);
            }
            if v.len() < crossings.len() {
                return Err(CmdError::refused(format!(
                    "{} pin names given; the line crosses {} wires. Name a pin for each wire, or draw a shorter line.",
                    v.len(),
                    crossings.len()
                )));
            }
            Some(v)
        }
        _ => None,
    };
    // The routes the pins change, planned together: a wire teed onto two leads changes once.
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    for (i, on) in crossings.into_iter().enumerate() {
        let name = match given.as_ref().and_then(|v| v.get(i)).cloned().or_else(|| named.take()) {
            Some(n) => {
                if !new {
                    cn::check_named_pin(doc, component, halves, &n, &taken)?;
                } else {
                    cn::check_name(&n)?;
                }
                n
            }
            None if new => match fresh.get(i) {
                Some(n) => n.clone(),
                None if matches!(names, Names::Numbers) => {
                    let k = fresh.len() + 1;
                    if k > cn::MAX_PINS {
                        return Err(CmdError::refused(format!("A connector has at most {} pins.", cn::MAX_PINS)));
                    }
                    fresh.push(k.to_string());
                    k.to_string()
                }
                None => {
                    return Err(CmdError::refused(format!(
                        "{tag} has {} named pins; the line crosses more wires. Name more pins, or draw a shorter line.",
                        fresh.len()
                    )));
                }
            },
            None => cn::next_pin(doc, component, halves, &taken)?,
        };
        if new && taken.iter().any(|(_, n)| *n == name) {
            return Err(CmdError::refused(format!("{tag}:{name} is already being drawn. Pick another pin.")));
        }
        take(halves, &name, &mut taken);
        let turn = if a.turned { std::f64::consts::PI } else { 0.0 };
        let placement = placed(doc, on.at, Radians(along_wire(doc, &on).0 + turn), a.swap);
        let (_, _, shown) = cn::symbol_ops(doc, ids, page, style.clone(), def, starter, component, std::slice::from_ref(&name), placement, &mut ops)?;
        let land =
            cn::land_pin_in(doc, ids, on, &shown, placement, &mut edits).map_err(|e| match crate::wires::routes::wire_of_route(doc, on.route) {
                Some(w) => CmdError::refused(format!("{e} (wire {})", crate::cables::slash::wire_words(doc, w))),
                None => e,
            })?;
        splits.push((land.route, land.new));
        ops.extend(land.ops);
        shown_all.extend(shown);
    }
    ops.extend(edits.ops());
    Ok(Made { component, tag, new, shown: shown_all, splits, ops })
}

// ---------------------------------------------------------------- pinlabel

/// What `pinlabel` is asked to rename.
#[derive(Debug, Clone, Default)]
pub struct PinlabelInput {
    /// The connector (an id or a tag).
    pub device: Option<String>,
    /// With `device`: the pin's current name.
    pub pin: Option<String>,
    /// One drawn pin.
    pub connection_point: Option<ConnectionPointId>,
    /// The new name, or `next`.
    pub to: String,
}

/// A planned `pinlabel` call.
#[derive(Debug, Clone)]
pub enum Pinlabel {
    /// The pin already has that name.
    Unchanged { component: DeviceId, to: String },
    /// One drawn pin moves to its half's next free pin.
    Moved { component: DeviceId, from: String, to: String, ops: Vec<Op>, label: String, message: String },
    /// The pin is renamed on both halves; [`renamed_message`] says so after the commit.
    Renamed { component: DeviceId, tag: String, from: String, to: String, ops: Vec<Op>, label: String },
}

/// Plan `pinlabel`.
///
/// # Errors
/// No such device or connection point, not a connector, a name that does not read or is taken.
pub fn plan_pinlabel(doc: &Document, input: PinlabelInput) -> Result<Pinlabel, CmdError> {
    let PinlabelInput { device: dev, pin, connection_point, to } = input;
    let to = to.trim().to_string();
    let (c, old) = match (connection_point, device(doc, dev.as_deref())?) {
        (Some(t), _) => {
            let x = doc.connection_points().get(&t).ok_or(CmdError::NotFound(Noun::ConnectionPoint))?;
            (
                x.device().ok_or(CmdError::NotFound(Noun::ConnectionPoint))?,
                x.label.as_ref().map(ToString::to_string).ok_or(CmdError::refused("That pin has no name."))?,
            )
        }
        (None, Some(c)) => (c, pin.map(|p| p.trim().to_string()).ok_or(CmdError::input("`pin` (the pin's current name) is required with `device`"))?),
        (None, None) => return Err(CmdError::input("`device` and `pin`, or `connection_point`, is required")),
    };
    if !cn::connector_of(doc, c).is_some_and(|x| x.mating) {
        return Err(CmdError::refused(format!(
            "{} is not a connector; rename its connection points in Properties.",
            crate::devices::tags::tag_words(doc, c)
        )));
    }
    let tag = crate::devices::tags::tag_words(doc, c);
    // `to: "next"`: one drawn pin moves to its half's next free pin (the pin-twice fix).
    if to.eq_ignore_ascii_case("next") {
        let t = connection_point.ok_or(CmdError::input("`to: \"next\"` moves one drawn pin: give its `connection_point`"))?;
        let side = cn::side_of(doc, t).ok_or(CmdError::refused("That is not a connector pin."))?;
        let x = doc.connection_points().get(&t).ok_or(CmdError::NotFound(Noun::ConnectionPoint))?.clone();
        // The pin itself is not free for itself: drawn once more on this side.
        let next = cn::next_pin(doc, c, side, &BTreeSet::new())?;
        let after = ConnectionPoint { label: Some(crate::devices::point_label(&next)?), ..x.clone() };
        let ops = vec![Op::RemoveConnectionPoint { id: t, connection_point: x }, Op::AddConnectionPoint { id: t, connection_point: after }];
        let half = cn::half_tag(doc, c, side);
        let message = format!("{half}:{old} is now {half}:{next}.");
        return Ok(Pinlabel::Moved { component: c, label: format!("Move pin {half}:{old}"), from: old, to: next, ops, message });
    }
    cn::check_name(&to)?;
    let targets: Vec<(ConnectionPointId, ConnectionPoint)> =
        doc.connection_points_of(c).filter(|(_, x)| x.label.as_deref() == Some(old.as_str())).map(|(t, x)| (t, x.clone())).collect();
    if targets.is_empty() {
        return Err(CmdError::refused(format!("{tag} has no pin {old}.")));
    }
    if to == old {
        return Ok(Pinlabel::Unchanged { component: c, to });
    }
    if doc.connection_points_of(c).any(|(_, x)| x.label.as_deref() == Some(to.as_str())) || cn::pin_names(doc, c).is_some_and(|l| l.contains(&to)) {
        return Err(CmdError::refused(format!("{tag} already has a pin {to}. Pick another name, or rename that pin first.")));
    }
    let mut ops = Vec::new();
    for (t, x) in &targets {
        ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
    }
    let to_label = crate::devices::point_label(&to)?;
    for (t, x) in targets {
        ops.push(Op::AddConnectionPoint { id: t, connection_point: ConnectionPoint { label: Some(to_label.clone()), ..x } });
    }
    // A typed list keeps the pin's place under its new name.
    if let Some(list) = cn::pin_names(doc, c)
        && list.contains(&old)
    {
        let after: Vec<String> = list.iter().map(|n| if *n == old { to.clone() } else { n.clone() }).collect();
        let names = cn::typed_names(&after)?;
        crate::devices::edit_planned(doc, &mut ops, c, |d| {
            if let ecad_model::DeviceType::Connector(x) = &mut d.device_type {
                x.pin_names = names;
            }
        });
    }
    // What the pin carries goes with it.
    if let Some(text) = cn::connector_of(doc, c).and_then(|x| x.pin_description(&old)).map(str::to_string) {
        let (pin, text) = cn::described_pin(&to, Some(&text))?;
        crate::devices::edit_planned(doc, &mut ops, c, |d| {
            if let DeviceType::Connector(x) = &mut d.device_type {
                x.pin_descriptions.retain(|n, _| n.as_str() != old);
                x.pin_descriptions.extend(text.map(|t| (pin, t)));
            }
        });
    }
    let label = format!("Rename pin {tag}:{old}");
    Ok(Pinlabel::Renamed { component: c, tag, from: old, to, ops, label })
}

/// The echo of a rename, read from the document with it in.
pub fn renamed_message(doc: &Document, c: DeviceId, tag: &str, from: &str, to: &str) -> String {
    let d = cn::drawn(doc, c);
    let both = d.socket.contains_key(to) && d.plug.contains_key(to);
    format!("{tag}:{from} is now {tag}:{to}{}.", if both { " (both halves)" } else { "" })
}

/// What `connector` answers: the connector, the pins it drew and the wires its pins split.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ConnectorReply {
    /// The connector.
    pub device: DeviceId,
    /// Its tag, in words.
    pub tag: String,
    /// Whether the connector is new (not joined).
    pub new: bool,
    /// The pins drawn.
    pub connection_points: Vec<HalfPoint>,
    /// The wires split where a pin landed.
    pub split: Vec<Split>,
    /// What the command line echoes.
    pub echo: String,
    /// What to tell the person (the same words as `echo`).
    pub message: String,
}
impl Reply for ConnectorReply {}

impl ConnectorReply {
    /// The reply for connector `m`, saying `message`.
    pub fn of(doc: &Document, m: &Made, message: &str) -> ConnectorReply {
        ConnectorReply {
            device: m.component,
            tag: m.tag.clone(),
            new: m.new,
            connection_points: m
                .shown
                .iter()
                .map(|x| HalfPoint {
                    connection_point: x.connection_point,
                    side: x.side,
                    key: x.side.key(),
                    label: x.name.clone(),
                    pin: x.name.clone(),
                    name: cn::pin_name(doc, x.connection_point).unwrap_or_else(|| format!("{}:{}", m.tag, x.name)),
                })
                .collect(),
            split: m.splits.iter().map(|(route, new)| Split { route: *route, new: *new }).collect(),
            echo: message.to_string(),
            message: message.to_string(),
        }
    }
}

/// What `pinlabel` answers: the pin's name before and after, and what to tell the person when it changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct PinlabelReply {
    /// Whether anything changed (false: the pin already had the name).
    pub changed: bool,
    /// The connector.
    pub device: DeviceId,
    /// The pin's name before (only when it changed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The pin's name now.
    pub to: String,
    /// What to tell the person (only when it changed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl Reply for PinlabelReply {}

/// Whether a point may not be used: not finite, or beyond [`crate::commands::input::MAX_COORD`].
pub fn out_of_range(p: Pt) -> bool {
    !(p.is_finite() && p.x.abs() <= crate::commands::input::MAX_COORD && p.y.abs() <= crate::commands::input::MAX_COORD)
}

/// Connector `d` (named `tag` in refusals) with the field `setprop`'s `key` names set to `value`
/// (`None`, or blank, clears it).
///
/// # Errors
/// Not a connector; a pin count out of range; a bad pin name list or pin description; an unknown side or half
/// field; text a field refuses.
pub fn with_field(d: &Device, tag: &str, key: &str, value: Option<&str>) -> Result<Device, CmdError> {
    let mut out = d.clone();
    let DeviceType::Connector(x) = &mut out.device_type else {
        return Err(CmdError::refused(format!("{tag} is not a connector: `{key}` is a connector's.")));
    };
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    if key == PINS_KEY {
        x.pins = match value {
            None => None,
            Some(v) => Some(
                v.parse::<u8>()
                    .ok()
                    .filter(|n| (1..=ecad_model::objects::devices::MAX_PINS).contains(n))
                    .and_then(ecad_model::objects::devices::PinCount::new)
                    .ok_or_else(|| CmdError::refused(format!("`pins` is a whole number from 1 to {MAX_PINS}.")))?,
            ),
        };
    } else if key == PIN_NAMES_KEY {
        x.pin_names = match value {
            None => Vec::new(),
            Some(v) => typed_names(&parse_list(v)?)?,
        };
    } else if let Some(pin) = ecad_model::objects::devices::Connector::pin_described(key) {
        match described_pin(pin, value)? {
            (name, Some(text)) => x.pin_descriptions.insert(name, text),
            (name, None) => x.pin_descriptions.remove(&name),
        };
    } else if let Some(rest) = key.strip_prefix(HALF_PREFIX) {
        let (letter, field) = rest.split_once('.').unwrap_or((rest, ""));
        let plug = match letter {
            "s" => false,
            "p" => true,
            _ => {
                let shown: String = letter.chars().take(8).filter(|c| !c.is_control()).collect();
                return Err(CmdError::refused(format!("{tag} has no half \"{shown}\". Use half.s.* or half.p.*.")));
            }
        };
        if !HALF_FIELDS.contains(&field) {
            return Err(CmdError::refused(format!("A half's field is one of {}: half.{letter}.description.", HALF_FIELDS.join(", "))));
        }
        let h = x.half_mut(plug);
        *h = crate::reports::commands::parts::with_field(h, field, value)?;
    } else {
        return Err(CmdError::refused(format!("`{key}` is not a connector's field.")));
    }
    Ok(out)
}
