//! The symbols a device has still to draw: what the Devices list and `place` with a device and no symbol place next.
//!
//! The main symbol comes first and alone (a contactor's coil before its contacts). After it come the contacts its part
//! offers and the page lacks, one entry for each kind, and a connector's missing half or pin. A terminal strip's are the
//! terminals it offers and a PLC slot's its channels, one after another.
//! Read only: `place` draws them.

use std::collections::BTreeSet;

use ecad_model::objects::devices::{Operator, PoleKind};
use ecad_model::{DeviceId, DeviceType, Document, Representation, Subject};

use crate::connectors;
use crate::devices::device_list::SymbolPage;
use crate::devices::placing::{join_labels, labels_of};
use crate::devices::tags::tag_words;
use crate::error::CmdError;
use crate::plc::channels;
use crate::references::devices::places::Places;
use crate::references::devices::{classify, parse, table};
use crate::symbols::{self, Kind, Side, Starter, StarterKey as K};
use crate::terminal_strips::strip_model::spare_positions;
use crate::terminal_strips::terminal_blocks as tt;

/// A symbol to draw: a built-in one, or one of the project's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Starter(K),
    Project { key: String, name: String },
}

/// One symbol a device has still to draw, with the labels its points get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextSymbol {
    pub what: What,
    pub labels: Vec<String>,
    /// Which one of its device it is, as `place` takes it in `pin`: a strip's terminal by its label, a slot's channel by
    /// its number. `None` where the symbol says it.
    pub pin: Option<String>,
}

impl NextSymbol {
    /// The key `place` takes as `symbol`.
    pub fn key(&self) -> String {
        match &self.what {
            What::Starter(k) => k.to_string(),
            What::Project { key, .. } => key.clone(),
        }
    }

    /// Its symbol's name, in English.
    pub fn name(&self) -> &str {
        match &self.what {
            What::Starter(k) => symbols::catalogue::starter(*k).name,
            What::Project { name, .. } => name,
        }
    }
}

/// The symbol the library lacks for fewer than three main contacts, in the refusals.
const NO_FEW_POLE_SYMBOL: &str = "The symbol library has no 1-pole or 2-pole power contacts";

/// Why a device has no symbol to place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoneLeft {
    /// Every symbol it has is drawn.
    Drawn,
    /// Every symbol it is known to have is drawn, and it is a relay or contactor whose contacts nobody has listed.
    NoContactsListed,
    /// Only main contacts are left, too few for the symbols there are ([`NoSymbol::FewMain`]).
    FewMain,
    /// A terminal strip whose offered terminals are all drawn: more are placed one by one.
    Strip,
    /// A busbar: it is drawn on the terminals it joins.
    Busbar,
}

impl NoneLeft {
    /// The refusal in words, for device `tag`.
    pub fn words(self, tag: &str) -> String {
        match self {
            NoneLeft::Drawn => format!("{tag} is fully drawn: it has no symbol left to place."),
            NoneLeft::NoContactsListed => {
                format!("{tag} is fully drawn: it lists no contacts. List them with setprop `contacts`, or name a symbol with `symbol`.")
            }
            NoneLeft::FewMain => {
                format!("{tag} has main contacts left to draw, fewer than the three or four that are drawn together. {NO_FEW_POLE_SYMBOL}.")
            }
            NoneLeft::Strip => {
                format!("Every terminal {tag} offers is drawn: place one more with `symbol` (`terminal_block`), or raise its offer.")
            }
            NoneLeft::Busbar => format!("{tag} is a busbar: it is drawn on the terminals it joins (`busbar`)."),
        }
    }
}

/// What a device can be placed as next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// These symbols, the first one first; more than one is a choice.
    Symbols(Vec<NextSymbol>),
    /// It is on no page and nothing says which symbol it has: any that it can take.
    Any,
    None(NoneLeft),
}

impl Next {
    /// The symbols to draw, first one first.
    pub fn symbols(&self) -> &[NextSymbol] {
        match self {
            Next::Symbols(v) => v,
            Next::Any | Next::None(_) => &[],
        }
    }
}

/// Whether `r` draws its device on a drawing page (a footprint on a panel layout page does not).
fn on_a_drawing(doc: &Document, r: &Representation) -> bool {
    SymbolPage::of(doc, r.page) != SymbolPage::Panel
}

/// The labels symbol `s` gets when it joins device `c`: [`join_labels`], and a connector's half or pin by its own rules.
///
/// # Errors
/// The joining refusals.
pub fn labels_joining(doc: &Document, c: DeviceId, s: &Starter) -> Result<Vec<String>, CmdError> {
    let Kind::ConnectorHalf { side } = s.kind else { return join_labels(doc, c, s, &BTreeSet::new()) };
    if !connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        return Err(CmdError::refused(connectors::not_a_connector(doc, c)));
    }
    match connectors::size_of(s) {
        Some(n) => {
            connectors::check_whole_half(doc, c, side, &BTreeSet::new())?;
            Ok(connectors::commands::join_names(doc, c, n))
        }
        None => Ok(vec![connectors::next_pin(doc, c, side, &BTreeSet::new())?; s.labels().len()]),
    }
}

/// Symbol `key` as the next one of `c`, when it can join it.
fn joining(doc: &Document, c: DeviceId, key: K) -> Option<NextSymbol> {
    let labels = labels_joining(doc, c, symbols::catalogue::starter(key)).ok()?;
    Some(NextSymbol { what: What::Starter(key), labels, pin: None })
}

/// The terminals strip `c` offers and no page draws, first one first: a level that a terminal drawn in part lacks, then
/// the spares.
fn terminals(doc: &Document, c: DeviceId) -> Vec<NextSymbol> {
    let symbol = |key: K, label: String| NextSymbol { what: What::Starter(key), labels: vec![label.clone()], pin: Some(label) };
    let drawn = tt::positions(doc, c);
    let lacks = drawn.iter().flat_map(|p| {
        let levels = u32::try_from(p.ty.level_starters.len().max(1)).unwrap_or(1);
        let missing = (1..=levels).filter(|n| !p.has(*n));
        missing.map(|n| symbol(p.ty.starter_key(Some(n)), p.label.clone()))
    });
    let at: Vec<(&str, &'static tt::BlockType)> = drawn.iter().map(|p| (p.label.as_str(), p.ty)).collect();
    let offer = doc.devices().get(&c).and_then(|d| crate::terminal_strips::Offer::of_entries(&d.device_type.as_strip()?.offer));
    let spare = offer.map(|o| spare_positions(&o, &at)).unwrap_or_default();
    lacks.chain(spare.into_iter().map(|(n, ty)| symbol(ty.starter_key(None), n.to_string()))).collect()
}

/// Channel `i` of slot `c` as the next one, when no page draws it: the cell its signal is wired as.
fn channel(doc: &Document, c: DeviceId, i: u32) -> Option<NextSymbol> {
    let key = crate::plc::points::wiring_of(doc, c, i)?.cell();
    let shown = i + channels::first_number(doc, c);
    let join = channels::join(doc, c, symbols::catalogue::starter(key), Some(shown), &BTreeSet::new(), &BTreeSet::new()).ok()?;
    let labels = join.pins.into_iter().map(|(_, pin)| pin).collect();
    Some(NextSymbol { what: What::Starter(key), labels, pin: Some(shown.to_string()) })
}

/// The first channel of slot `c` that no page draws.
fn next_channel(doc: &Document, c: DeviceId) -> Option<NextSymbol> {
    let drawn = channels::points(doc, c);
    (0..crate::plc::rack::channel_count(doc, c)).filter(|i| !drawn.contains_key(i)).find_map(|i| channel(doc, c, i))
}

/// What device `c` can be placed as next. O(its symbols and points).
pub fn next(doc: &Document, c: DeviceId) -> Next {
    let Some(device) = doc.devices().get(&c) else { return Next::None(NoneLeft::Drawn) };
    match &device.device_type {
        // A strip that offers none starts with one.
        DeviceType::TerminalStrip(_) => {
            let first = terminals(doc, c).into_iter().next();
            let first = first.or_else(|| joining(doc, c, K::TerminalBlock).filter(|_| doc.connection_points_of(c).next().is_none()));
            return first.map_or(Next::None(NoneLeft::Strip), |n| Next::Symbols(vec![n]));
        }
        DeviceType::Busbar(_) => return Next::None(NoneLeft::Busbar),
        _ => {}
    }
    let def = device.definition.and_then(|d| doc.definitions().get(&d).map(|x| (d, x)));
    let own = def.and_then(|(_, d)| symbols::catalogue::of_definition(d));
    if connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        return list(connector(doc, c, own));
    }
    let drawn = doc.representations_of(Subject::Device(c)).any(|(_, r)| on_a_drawing(doc, r));
    let main = main_symbol(&device.device_type, own);
    // The main symbol first, also when contacts were drawn before it.
    if let Some(s) = main
        && crate::symbols::reps::main_symbol(doc, c).is_none()
        && let Some(n) = joining(doc, c, s.key)
    {
        return Next::Symbols(vec![n]);
    }
    if !drawn {
        if let Some(s) = own {
            return joining(doc, c, s.key).map_or(Next::Any, |n| Next::Symbols(vec![n]));
        }
        let project = def.and_then(|(id, d)| symbols::project::Version::of(id, d)).and_then(|v| {
            let newest = symbols::project::project_by_key(doc, v.key()?)?;
            let labels =
                newest.def.connection_points.iter().map(|p| p.label.as_ref().map_or_else(|| p.key.to_string(), ToString::to_string)).collect();
            Some(NextSymbol { what: What::Project { key: newest.key()?.to_string(), name: newest.def.name.to_string() }, labels, pin: None })
        });
        return project.or_else(|| next_channel(doc, c)).map_or(Next::Any, |n| Next::Symbols(vec![n]));
    }
    if matches!(device.device_type, DeviceType::PlcRack(_) | DeviceType::PlcModule(_)) {
        return list(next_channel(doc, c).into_iter().collect());
    }
    if main.is_some_and(|s| s.key == K::Coil) && parse::offer_of(doc, c).is_none() {
        return Next::None(NoneLeft::NoContactsListed);
    }
    contacts(doc, c, solid_state(&device.device_type))
}

/// Whether a device's main contacts are a solid state relay's outputs: no other device's are drawn as one.
fn solid_state(t: &DeviceType) -> bool {
    matches!(t, DeviceType::Switching(s) if matches!(s.operator, Operator::SolidState(_)))
}

/// The main symbol of a device of `device_type` made with symbol `own`: that symbol when it is one, else what works its
/// contacts (a contactor made by its power contacts has a coil). `None` for a device of contacts alone.
fn main_symbol(device_type: &DeviceType, own: Option<&'static Starter>) -> Option<&'static Starter> {
    if let Some(s) = own.filter(|s| matches!(s.kind, Kind::Fixed { exclusive: true })) {
        return Some(s);
    }
    // One of the project's own symbols says for itself what it is.
    own?;
    match device_type {
        DeviceType::Switching(s) => match s.operator {
            Operator::Coil(_) => Some(symbols::catalogue::starter(K::Coil)),
            Operator::SolidState(_) => Some(symbols::catalogue::starter(K::Ssrin)),
            Operator::Manual => None,
        },
        _ => None,
    }
}

fn list(found: Vec<NextSymbol>) -> Next {
    if found.is_empty() { Next::None(NoneLeft::Drawn) } else { Next::Symbols(found) }
}

/// The contacts device `c`'s part offers and no page draws: the main contacts as the largest set that fits (an SSR's,
/// its output), then the next of each kind of auxiliary contact.
fn contacts(doc: &Document, c: DeviceId, solid_state: bool) -> Next {
    let Some((_, offer)) = parse::offer_of(doc, c) else { return Next::None(NoneLeft::Drawn) };
    let counts = table::counts(&classify::device(doc, c), &offer);
    let left = |power: bool, kind: PoleKind| counts.get(&(power, kind)).map_or(0, |(drawn, offered)| offered.saturating_sub(*drawn));
    let used = labels_of(doc, c);
    let sets: &[K] = if solid_state { &[K::Ssrout] } else { &[K::Power4, K::Power3] };
    let main = sets.iter().copied().find(|k| {
        let poles = symbols::catalogue::starter(*k).poles;
        poles.iter().all(|&(kind, power)| left(power, kind) >= poles.iter().filter(|p| **p == (kind, power)).count())
            && table::offer_pole_labels(doc, c, poles, &used).is_some()
    });
    let aux = [(PoleKind::No, K::No), (PoleKind::Nc, K::Nc), (PoleKind::Co, K::Co)];
    let found: Vec<NextSymbol> = main
        .into_iter()
        .chain(aux.into_iter().filter(|(kind, _)| left(false, *kind) > 0).map(|(_, k)| k))
        .filter_map(|k| joining(doc, c, k))
        .collect();
    if found.is_empty() && !solid_state && (1..3).contains(&left(true, PoleKind::No)) {
        return Next::None(NoneLeft::FewMain);
    }
    list(found)
}

/// Why a contact of a device's list that no page draws cannot be placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoSymbol {
    /// Main contacts are drawn three or four together, and fewer than three are left.
    FewMain,
    /// No built-in symbol draws a contact of its kind (a main contact that opens).
    Kind,
    /// Another connection point of the device has this number.
    Taken(String),
}

impl NoSymbol {
    /// The refusal in words, for the contact `contact` of device `tag`.
    fn words(&self, tag: &str, contact: &str) -> String {
        match self {
            NoSymbol::FewMain => {
                format!("{tag}'s {contact} is a main contact: they are drawn three or four together, and fewer are left. {NO_FEW_POLE_SYMBOL}.")
            }
            NoSymbol::Kind => format!("No symbol draws {tag}'s contact {contact}."),
            NoSymbol::Taken(l) => format!("{tag} already has connection point {l}, so its contact {contact} cannot be placed."),
        }
    }
}

/// A contact of a device's list that no page draws, and the symbol that draws it with its own numbers. A main contact
/// is drawn with the others of its symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undrawn {
    pub labels: Vec<String>,
    pub symbol: Result<NextSymbol, NoSymbol>,
}

/// The contacts device `c` lists and no page draws, in the contact table's order. O(its symbols and contacts).
pub fn undrawn(doc: &Document, c: DeviceId) -> Vec<Undrawn> {
    let Some((_, offer)) = parse::offer_of(doc, c) else { return Vec::new() };
    let rows = table::rows(&mut Places::new(doc), &classify::device(doc, c), Some(&offer));
    let spare: Vec<&table::Row> = rows.iter().filter(|r| r.state == table::State::Spare).collect();
    let main: Vec<&table::Row> = spare.iter().copied().filter(|r| r.power && r.kind == PoleKind::No).collect();
    // Two blocks may be marked alike (an emergency stop's `1/2 NC, 1/2 NC`): a number is taken once as many points
    // have it as the list gives it.
    let taken = |labels: &[String]| {
        let full = |l: &&String| {
            let points = doc.connection_points_of(c).filter(|(_, p)| p.label.as_ref().is_some_and(|x| x == l.as_str())).count();
            points >= offer.iter().filter(|o| o.labels.contains(l)).count()
        };
        labels.iter().find(full).cloned()
    };
    let solid_state = doc.devices().get(&c).is_some_and(|d| solid_state(&d.device_type));
    let symbol = |row: &table::Row| {
        let (key, labels) = match (row.power, row.kind) {
            (false, PoleKind::No) => (K::No, row.labels.clone()),
            (false, PoleKind::Nc) => (K::Nc, row.labels.clone()),
            (false, PoleKind::Co) => (K::Co, row.labels.clone()),
            (true, PoleKind::No) if solid_state => (K::Ssrout, row.labels.clone()),
            (true, PoleKind::No) => {
                let (key, n) = match main.len() {
                    0..=2 => return Err(NoSymbol::FewMain),
                    3 => (K::Power3, 3),
                    _ => (K::Power4, 4),
                };
                let at = main.iter().position(|r| std::ptr::eq(*r, row)).unwrap_or(0);
                let first = (at / n * n).min(main.len() - n);
                (key, main.iter().skip(first).take(n).flat_map(|r| r.labels.iter().cloned()).collect())
            }
            (true, _) => return Err(NoSymbol::Kind),
        };
        match taken(&labels) {
            Some(l) => Err(NoSymbol::Taken(l)),
            None => Ok(NextSymbol { what: What::Starter(key), labels, pin: None }),
        }
    };
    spare.iter().map(|row| Undrawn { labels: row.labels.clone(), symbol: symbol(row) }).collect()
}

/// What `text` names of device `c`: a contact of its list by its numbers (`21/22`), as the list writes it; an undrawn
/// terminal of a strip by its label, or an undrawn channel of a slot by its number.
pub fn listed(doc: &Document, c: DeviceId, text: &str) -> Option<String> {
    if let Some(n) = by_pin(doc, c, text) {
        return n.pin;
    }
    let want: Vec<&str> = text.split(['/', '\u{2013}']).map(str::trim).collect();
    let (_, offer) = parse::offer_of(doc, c)?;
    offer.iter().find(|o| o.labels.iter().map(String::as_str).eq(want.iter().copied())).map(|o| o.labels.join("/"))
}

/// The undrawn terminal of strip `c` with label `text`, or the undrawn channel of slot `c` with that number.
fn by_pin(doc: &Document, c: DeviceId, text: &str) -> Option<NextSymbol> {
    let text = text.trim();
    match doc.devices().get(&c)?.device_type {
        DeviceType::TerminalStrip(_) => terminals(doc, c).into_iter().find(|n| n.pin.as_deref() == Some(text)),
        DeviceType::PlcModule(_) => channel(doc, c, text.parse::<u32>().ok()?.checked_sub(channels::first_number(doc, c))?),
        _ => None,
    }
}

/// The symbol that draws what `text` names of device `c`: a contact of its list (`21/22`) with its own numbers, a strip's
/// terminal or a slot's channel.
///
/// # Errors
/// The device lists no contacts, or not that one; it is drawn already; no symbol draws it.
pub fn contact(doc: &Document, c: DeviceId, text: &str) -> Result<NextSymbol, CmdError> {
    if let Some(n) = by_pin(doc, c, text) {
        return Ok(n);
    }
    let tag = tag_words(doc, c);
    match doc.devices().get(&c).map(|d| &d.device_type) {
        Some(DeviceType::TerminalStrip(_)) => {
            return Err(CmdError::refused(format!("{tag} offers no undrawn terminal {}.", text.trim())));
        }
        Some(DeviceType::PlcModule(_)) => return Err(CmdError::refused(format!("{tag} has no undrawn channel {}.", text.trim()))),
        _ => {}
    }
    let Some((all, _)) = parse::offer_of(doc, c) else {
        return Err(CmdError::refused(format!("{tag} lists no contacts. List them with setprop `contacts`.")));
    };
    let Some(name) = listed(doc, c, text) else {
        return Err(CmdError::refused(format!("{tag} lists no contact {}: its contacts are {all}.", text.trim())));
    };
    match undrawn(doc, c).into_iter().find(|u| u.labels.join("/") == name) {
        Some(u) => u.symbol.map_err(|why| CmdError::refused(why.words(&tag, &name))),
        None => Err(CmdError::refused(format!("{tag}'s contact {name} is drawn already."))),
    }
}

/// The halves or pins connector `c` lacks: a whole half's mate as a whole half of its size, else pin by pin. On no page
/// yet, either half of the symbol it was made with, or its first pin pair.
fn connector(doc: &Document, c: DeviceId, own: Option<&'static Starter>) -> Vec<NextSymbol> {
    let d = connectors::drawn(doc, c);
    let whole = connectors::whole_halves(doc, c);
    let half = |like: &Starter, side: Side| {
        symbols::catalogue::STARTERS
            .iter()
            .find(|s| {
                s.side() == Some(side)
                    && connectors::size_of(s).is_some()
                    && connectors::size_of(s) == connectors::size_of(like)
                    && connectors::family_of(s) == connectors::family_of(like)
            })
            .map(|s| s.key)
    };
    let keys: Vec<K> = if d.socket.is_empty() && d.plug.is_empty() {
        match own.filter(|s| connectors::size_of(s).is_some()) {
            Some(s) => [Side::Socket, Side::Plug].into_iter().filter_map(|side| half(s, side)).collect(),
            None => vec![K::Pinpair],
        }
    } else {
        let lacks = |side: Side| d.order.iter().any(|n| !d.has(side, n));
        let missing = |side: Side, pin: K| {
            let mate = whole.iter().find(|(_, s, _)| *s == side.other()).filter(|_| d.side(side).is_none_or(|m| m.is_empty()));
            lacks(side).then(|| mate.and_then(|(_, _, s)| half(s, side)).unwrap_or(pin))
        };
        let mates: Vec<K> = [missing(Side::Socket, K::Pins), missing(Side::Plug, K::Pinp)].into_iter().flatten().collect();
        // Every pin drawn has its mate: the pins the connector has and no page draws.
        let pins = connectors::pins_prop(doc, c).or_else(|| connectors::pin_names(doc, c).map(|v| v.len())).unwrap_or(0);
        if mates.is_empty() && d.order.len() < pins { vec![K::Pinpair] } else { mates }
    };
    keys.into_iter().filter_map(|k| joining(doc, c, k)).collect()
}

/// The one symbol `place` draws for device `c` when none is named.
///
/// # Errors
/// More than one could be next (the refusal names them), none is known, or none is left.
pub fn only(doc: &Document, c: DeviceId) -> Result<NextSymbol, CmdError> {
    let tag = tag_words(doc, c);
    match next(doc, c) {
        Next::None(why) => Err(CmdError::refused(why.words(&tag))),
        Next::Any => Err(CmdError::refused(format!("{tag} is on no page and has no symbol of its own yet: name one with `symbol` (see `symbols`)."))),
        Next::Symbols(mut v) if v.len() == 1 => Ok(v.remove(0)),
        Next::Symbols(v) => {
            let each: Vec<String> = v.iter().map(|n| format!("{} ({}, {})", n.key(), n.name(), n.labels.join("/"))).collect();
            Err(CmdError::refused(format!("{tag} has more than one symbol to draw next: name one with `symbol`: {}.", each.join("; "))))
        }
    }
}
