//! A slot's terminals as its part has them ([`SlotTerminals`]): which it has, what its points are labelled by them, and
//! the rows a person pastes.
//!
//! # Semantics
//! - A slot has the terminals set on it, else those the project keeps for its Manufacturer Part No ([`of`]). With neither
//!   its pins are counted from the channel numbers ([`crate::plc::channels::pins_for`]) and nothing here says otherwise.
//! - The label of a drawn point is stored on it, as any pin is. [`follow`], a pass of every edit, labels the points of the
//!   slots whose terminals the edit changed: by the new terminals, and by counting where they no longer say.
//! - Channels are written by the numbers the slot shows ([`read_rows`], [`rows_text`]) and stored from 0.
//! - A terminal no point draws (a second common, a shield, a supply out) is written beside its channels ([`beside`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::slot_terminals::{GroupName, SlotTerminal, SlotTerminals, SupplyGroup, TerminalName, TerminalRole};
use ecad_model::{ChannelRole, ConnectionPoint, Device, DeviceId, DeviceType, Document, Op, StyleCatalogue, Word};

use crate::CmdError;
use crate::plc::points::wiring_of;

ecad_model::word_enum! {
    /// Where the terminals a slot shows come from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Source {
        /// Counted from the channel numbers.
        #[default]
        Counted,
        /// Set on the slot.
        Slot,
        /// Its part's, by Manufacturer Part No.
        Part,
    }
}

impl Source {
    /// As a list and the slot's properties say it.
    pub fn label(self) -> &'static str {
        match self {
            Source::Counted => "Counted",
            Source::Slot => "Set on the slot",
            Source::Part => "From its part",
        }
    }
}

/// The terminals of device `d`, a slot, and where they come from.
fn of_device<'a>(doc: &'a Document, d: &'a Device) -> Option<(&'a SlotTerminals, Source)> {
    let DeviceType::PlcSlot(m) = &d.device_type else { return None };
    if let Some(own) = &m.terminals {
        return Some((own, Source::Slot));
    }
    let main = d.main.as_deref()?;
    let part = doc.plc_part(main.manufacturer_part_no()?, main.manufacturer())?;
    part.terminals.as_ref().map(|t| (t, Source::Part))
}

/// The terminals of slot `c` and where they come from; `None` when they are counted.
pub fn of(doc: &Document, c: DeviceId) -> Option<(&SlotTerminals, Source)> {
    of_device(doc, doc.devices().get(&c)?)
}

/// Where the terminals slot `c` shows come from.
pub fn source(doc: &Document, c: DeviceId) -> Source {
    of(doc, c).map_or(Source::Counted, |(_, s)| s)
}

/// The printed text `t` gives point `role` of channel `i` of slot `c`.
fn name_at<'a>(doc: &Document, c: DeviceId, t: &'a SlotTerminals, i: u32, role: ChannelRole) -> Option<&'a TerminalName> {
    let first = wiring_of(doc, c, i).and_then(|w| w.points().first().copied());
    t.at_point(i, role, first).map(|x| &x.name)
}

/// The printed text of point `role` of channel `i` of slot `c`; `None` where it is counted.
pub fn pin(doc: &Document, c: DeviceId, i: u32, role: ChannelRole) -> Option<String> {
    name_at(doc, c, of(doc, c)?.0, i, role).map(ToString::to_string)
}

/// The printed texts of channel `i`'s points, drawn or not, in the order its symbol draws them.
pub(crate) fn pins(doc: &Document, c: DeviceId, i: u32) -> Vec<(ChannelRole, String)> {
    let roles = wiring_of(doc, c, i).map(|w| w.points()).unwrap_or_default();
    roles.iter().filter_map(|r| Some((*r, pin(doc, c, i, *r)?))).collect()
}

/// The terminals of channel `i` that no point of its symbol is, and the supplies of its group: what each is for, and its
/// printed text.
pub fn beside(doc: &Document, c: DeviceId, i: u32) -> Vec<(TerminalRole, String)> {
    let Some((t, _)) = of(doc, c) else { return Vec::new() };
    let roles = wiring_of(doc, c, i).map(|w| w.points()).unwrap_or_default();
    let drawn: BTreeSet<&TerminalName> = roles.iter().filter_map(|r| name_at(doc, c, t, i, *r)).collect();
    let own = t.of_channel(i).filter(|x| !drawn.contains(&x.name)).map(|x| (x.role, x.name.to_string()));
    let supplies = t.group_of(i).into_iter().flat_map(|g| g.terminals.iter()).map(|n| (TerminalRole::SupplyIn, n.to_string()));
    own.chain(supplies).collect()
}

/// What a terminal is for, in words.
pub fn role_words(role: TerminalRole) -> &'static str {
    match role {
        TerminalRole::Signal => "signal",
        TerminalRole::SupplyOut => "supply out",
        TerminalRole::Common => "common",
        TerminalRole::Shield => "shield",
        TerminalRole::SupplyIn => "supply in",
    }
}

/// `2 supply out, 9 common`: the terminals of [`beside`], in the words `say` gives; those of one role together (`1, 5 supply in`).
pub(crate) fn beside_words(terminals: &[(TerminalRole, String)], say: impl Fn(&'static str) -> String) -> Vec<String> {
    let mut by_role: Vec<(TerminalRole, Vec<&str>)> = Vec::new();
    for (role, name) in terminals {
        match by_role.iter_mut().find(|(r, _)| r == role) {
            Some((_, names)) => names.push(name),
            None => by_role.push((*role, vec![name])),
        }
    }
    by_role.into_iter().map(|(r, names)| format!("{} {}", names.join(", "), say(role_words(r)))).collect()
}

/// The labels of the supply terminals that feed channel `i` of slot `c`; `None` when nobody says which do.
pub(crate) fn fed_by(doc: &Document, c: DeviceId, i: u32) -> Option<&[TerminalName]> {
    of(doc, c)?.0.group_of(i).map(|g| g.terminals.as_slice())
}

// ---------------------------------------------------------------- rows

/// Most characters of a pasted table.
const MAX_ROWS_TEXT: usize = 200_000;

/// The terminals `text` says, a line each, on a slot whose first channel is number `first`: the printed text, the role
/// (`signal` when left out), the channels (`1`, `0-3`, `1, 5`), the supply group and the point of the symbol, with a tab or
/// a semicolon between them. A single column is each channel's signal terminal, in channel order.
///
/// # Errors
/// The first line that does not read, by its number, or what [`SlotTerminals::new`] refuses.
pub fn read_rows(text: &str, first: u32) -> Result<SlotTerminals, CmdError> {
    if text.len() > MAX_ROWS_TEXT {
        return Err(CmdError::refused("That is more text than the terminals of one slot."));
    }
    let lines = text.lines().enumerate().map(|(n, l)| (n.saturating_add(1), l)).filter(|(_, l)| !l.trim().is_empty());
    let cells = |l: &str| -> Vec<String> { l.split(['\t', ';']).map(|c| c.trim().to_string()).collect() };
    let heading = |c: &[String]| c.first().is_some_and(|c| c.eq_ignore_ascii_case("terminal"));
    let rows: Vec<(usize, Vec<String>)> = lines.map(|(n, l)| (n, cells(l))).filter(|(_, c)| !heading(c)).collect();
    let single = rows.iter().all(|(_, c)| c.iter().skip(1).all(String::is_empty));
    let mut terminals = Vec::new();
    let mut groups: Vec<(GroupName, Vec<TerminalName>, BTreeSet<u16>)> = Vec::new();
    for (k, (n, row)) in rows.iter().enumerate() {
        let bad = |why: String| CmdError::refused(format!("Line {n}: {why}."));
        let cell = |i: usize| row.get(i).map(String::as_str).filter(|c| !c.is_empty());
        let name = TerminalName::new(cell(0).unwrap_or_default()).map_err(|e| bad(format!("the terminal: {e}")))?;
        let role = match cell(1) {
            None => TerminalRole::Signal,
            Some(w) => TerminalRole::parse(&w.replace(' ', "_")).ok_or_else(|| {
                let roles: Vec<&str> = TerminalRole::ALL.iter().map(|r| role_words(*r)).collect();
                bad(format!("{w} is not what a terminal is for: {}", roles.join(", ")))
            })?,
        };
        let channels = if single {
            vec![u16::try_from(k).unwrap_or(u16::MAX)]
        } else {
            read_channels(cell(2).unwrap_or_default(), first).map_err(|e| bad(e.to_string()))?
        };
        let point = cell(4).map(|w| ChannelRole::parse(w).ok_or_else(|| bad(format!("{w} is not a point of a channel's symbol")))).transpose()?;
        if let Some(g) = cell(3) {
            let g = GroupName::new(g).map_err(|e| bad(format!("the supply group: {e}")))?;
            let at = groups.iter().position(|x| x.0 == g).unwrap_or(groups.len());
            if at == groups.len() {
                groups.push((g, Vec::new(), BTreeSet::new()));
            }
            if let Some(x) = groups.get_mut(at) {
                x.2.extend(channels.iter().copied());
                if role == TerminalRole::SupplyIn {
                    x.1.push(name.clone());
                }
            }
        } else if role == TerminalRole::SupplyIn && !channels.is_empty() {
            return Err(bad(format!("{name} is a supply in: name its supply group")));
        }
        let channels = if role == TerminalRole::SupplyIn { Vec::new() } else { channels };
        terminals.push(SlotTerminal { name, role, channels, point });
    }
    let groups = groups.into_iter().map(|(name, terminals, channels)| SupplyGroup { name, terminals, channels: channels.into_iter().collect() });
    SlotTerminals::new(terminals, groups.collect()).map_err(refused)
}

/// A refusal of terminals that are not well formed.
fn refused(e: ecad_model::objects::slot_terminals::TerminalsError) -> CmdError {
    CmdError::refused(format!("The terminals are refused: {e}."))
}

/// Why a cell of channels does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum WrongChannel {
    #[error("{0:?} is not a channel number")]
    NotANumber(String),
    #[error("the channels start at {0}")]
    Before(u32),
    #[error("a slot has no channel {0}")]
    Beyond(u32),
}

/// The channels `text` names by the numbers shown: `1`, `0-3`, `1, 5`.
fn read_channels(text: &str, first: u32) -> Result<Vec<u16>, WrongChannel> {
    let index = |t: &str| {
        let n: u32 = t.trim().parse().map_err(|_| WrongChannel::NotANumber(t.trim().to_string()))?;
        let i = n.checked_sub(first).ok_or(WrongChannel::Before(first))?;
        u16::try_from(i).ok().filter(|i| *i < ecad_model::objects::plc::MAX_CHANNELS).ok_or(WrongChannel::Beyond(n))
    };
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once(['-', '–']) {
            Some((a, b)) => out.extend(index(a)?..=index(b)?),
            None => out.push(index(part)?),
        }
    }
    Ok(out)
}

/// `channels` as [`read_channels`] reads them: `0-3, 5`.
fn channels_text(channels: &[u16], first: u32) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for c in channels.iter().map(|c| u32::from(*c).saturating_add(first)) {
        match runs.last_mut() {
            Some((_, b)) if b.saturating_add(1) == c => *b = c,
            _ => runs.push((c, c)),
        }
    }
    runs.into_iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(", ")
}

/// `t` as [`read_rows`] reads it back, tabs between the columns.
pub fn rows_text(t: &SlotTerminals, first: u32) -> String {
    let mut out = String::new();
    for x in t.terminals() {
        let group = match x.role {
            TerminalRole::SupplyIn => t.supply_groups().iter().find(|g| g.terminals.contains(&x.name)),
            _ => None,
        };
        let channels = group.map_or(x.channels.as_slice(), |g| &g.channels);
        let cells = [
            x.name.to_string(),
            role_words(x.role).to_string(),
            channels_text(channels, first),
            group.map(|g| g.name.to_string()).unwrap_or_default(),
            x.point.map(|p| p.word().to_string()).unwrap_or_default(),
        ];
        out.push_str(cells.join("\t").trim_end());
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------- the pass

/// The ops labelling the points of each slot whose terminals `ops` changed, on the document after them.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    // Each slot, and the terminals it had.
    let mut changed: BTreeMap<DeviceId, Option<SlotTerminals>> = BTreeMap::new();
    let mut parts: BTreeMap<String, Option<SlotTerminals>> = BTreeMap::new();
    for op in ops {
        match op {
            Op::SetStyle { catalogue: StyleCatalogue::PlcPart, before, after, .. } => {
                for r in [before, after].into_iter().flatten() {
                    let was = before.as_ref().filter(|b| b.name == r.name).and_then(|b| b.body.plc_part()).and_then(|p| p.terminals.clone());
                    parts.entry(r.name_str().to_lowercase()).or_insert(was);
                }
            }
            Op::ModifyDevice { id, before, after } => {
                let (was, is) = (of_device(doc, before).map(|x| x.0), of_device(doc, after).map(|x| x.0));
                if was != is {
                    changed.entry(*id).or_insert_with(|| was.cloned());
                }
            }
            _ => {}
        }
    }
    if !parts.is_empty() {
        // One pass over the devices, for an edit of a part only.
        for (c, d) in doc.devices() {
            let DeviceType::PlcSlot(m) = &d.device_type else { continue };
            let part = d.main.as_deref().and_then(|p| p.manufacturer_part_no()).and_then(|n| parts.get(&n.trim().to_lowercase()));
            if let Some(was) = part.filter(|_| m.terminals.is_none()) {
                changed.entry(*c).or_insert_with(|| was.clone());
            }
        }
    }
    changed.into_iter().flat_map(|(c, was)| relabel(doc, c, was.as_ref())).collect()
}

/// The ops labelling the drawn points of slot `c`, which had the terminals `was`: by those it has, and by counting for a
/// point that `was` named and nothing names now. A pin typed by hand stays where neither says.
fn relabel(doc: &Document, c: DeviceId, was: Option<&SlotTerminals>) -> Vec<Op> {
    let now = of(doc, c).map(|x| x.0);
    let mut labels = crate::devices::placing::labels_of(doc, c);
    let (mut named, mut counted) = (Vec::new(), Vec::new());
    for (i, points) in crate::plc::channels::points(doc, c) {
        for (role, t, label) in points {
            let at = |s: &SlotTerminals| name_at(doc, c, s, i, role).map(ToString::to_string);
            match now.and_then(at) {
                Some(n) if n != label => {
                    labels.remove(&label);
                    named.push((t, n));
                }
                None if was.and_then(at).is_some_and(|n| n == label) => {
                    labels.remove(&label);
                    counted.push((i, role, t));
                }
                _ => {}
            }
        }
    }
    labels.extend(named.iter().map(|(_, n)| n.clone()));
    for (i, role, t) in counted {
        named.push((t, crate::plc::channels::counted_pin(doc, c, i, role, &mut labels)));
    }
    // Every label that goes is let go before one takes its place.
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for (id, name) in named {
        let (Some(point), Ok(label)) = (doc.connection_points().get(&id), crate::devices::point_label(&name)) else { continue };
        off.push(Op::RemoveConnectionPoint { id, connection_point: point.clone() });
        on.push(Op::AddConnectionPoint { id, connection_point: ConnectionPoint { label: Some(label), ..point.clone() } });
    }
    off.append(&mut on);
    off
}
