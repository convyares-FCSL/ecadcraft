//! The rules of the commands: `accessory` (end stops,
//! end plates, partitions, strip labels and markers at places of a strip) and `jumper` (make a jumper bar,
//! or edit one). Both change the strip's typed data in one `ModifyDevice`. Each function reads the document and
//! returns the ops to commit and what to report; the commands are generic ([`crate::commands::run`]), one definition
//! each ([`Accessory`], [`Jumper`]).

use std::collections::BTreeSet;

use ecad_model::connectivity::jumper_bars::{self, JumperBar, Positions};
use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{ConnectionPointId, DeviceId, Document, Noun, Op};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Bounded, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::accessories::{self as acc, Acc, Spot};
use crate::views::Views;

/// Most places one `accessory` call writes.
pub(crate) const MAX_AT: usize = 999;
/// Most terminals one `jumper` call picks.
pub(crate) const MAX_PICKS: usize = 999;
/// The refusal when a strip has no free jumper bar number.
const JUMPER_BARS_FULL: &str = "This strip has 999 jumper bars; delete one first.";

/// Words given as one text or as a list.
#[derive(Debug, Clone, PartialEq)]
pub enum Words {
    /// A list.
    List(Vec<String>),
    /// One text.
    Text(String),
}

impl Words {
    /// The words as one text, a list joined with commas.
    pub fn text(&self) -> String {
        match self {
            Words::List(v) => v.join(","),
            Words::Text(t) => t.clone(),
        }
    }
}

fn strip_words(doc: &Document, c: DeviceId) -> String {
    crate::devices::tags::tag_words(doc, c)
}

/// The strip a call names (`strip`, or `connection_point`'s), and the terminal's label.
fn strip_of(doc: &Document, strip: Option<DeviceId>, connection_point: Option<ConnectionPointId>) -> Result<(DeviceId, Option<String>), CmdError> {
    let (c, label) = match (strip, connection_point) {
        (Some(c), _) => (c, None),
        (None, Some(t)) => {
            let term = doc.connection_points().get(&t).ok_or(CmdError::NotFound(Noun::TerminalBlock))?;
            (term.device().ok_or(CmdError::NotFound(Noun::TerminalBlock))?, Some(crate::terminal_strips::terminal_blocks::position_label(doc, t)))
        }
        (None, None) => return Err(CmdError::input("`strip` or `connection_point` (hex id) is required")),
    };
    if !doc.devices().contains_key(&c) {
        return Err(CmdError::NotFound(Noun::Strip));
    }
    if crate::terminal_strips::strip_of(doc, c).is_none() {
        return Err(CmdError::refused(format!("{} is not a terminal strip. Pick a terminal of the strip.", strip_words(doc, c))));
    }
    Ok((c, label))
}

/// Strip `c`'s typed data, to change.
fn strip_data(doc: &Document, c: DeviceId) -> TerminalStrip {
    crate::terminal_strips::strip_of(doc, c).cloned().unwrap_or_default()
}

/// The `ModifyDevice` giving strip `c` the data `after`, when that changes it.
pub(crate) fn strip_op(doc: &Document, c: DeviceId, after: TerminalStrip) -> Option<Op> {
    let before = doc.devices().get(&c)?;
    if before.device_type.as_strip() == Some(&after) {
        return None;
    }
    let after = ecad_model::Device { device_type: ecad_model::DeviceType::TerminalStrip(after), ..before.clone() };
    Some(Op::ModifyDevice { id: c, before: before.clone(), after })
}

/// `-X01 has no position 15; it has 1…12. Pick one of those, or start/end.`
fn no_position(doc: &Document, c: DeviceId, label: &str, order: &[String]) -> CmdError {
    let has = match (order.first(), order.last()) {
        (Some(a), Some(b)) if a != b => format!("{a}\u{2026}{b}"),
        (Some(a), _) => a.clone(),
        _ => "no positions".into(),
    };
    let shown: String = label.chars().take(16).collect();
    CmdError::refused(format!("{} has no position {shown}; it has {has}. Pick one of those, or start/end.", strip_words(doc, c)))
}

/// An item list as given: `None` absent, `Some(None)` null (none), else the words.
fn item_list(given: Option<&Option<Words>>, on: bool) -> Result<Option<Vec<Acc>>, CmdError> {
    match given {
        None => Ok(None),
        Some(None) => Ok(Some(Vec::new())),
        Some(Some(Words::List(a))) => {
            if a.len() > acc::MAX_ITEMS {
                return Err(CmdError::refused(format!("A place holds at most {} accessories.", acc::MAX_ITEMS)));
            }
            acc::parse_items(&a.join(","), on).map(Some)
        }
        Some(Some(Words::Text(t))) => acc::parse_items(t, on).map(Some),
    }
}

fn plural(a: Acc, n: usize) -> String {
    let w = a.words();
    let w = if n == 1 { w.to_string() } else { format!("{w}s") };
    let mut ch = w.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().chain(ch).collect(),
        None => w,
    }
}

/// What `accessory` is asked to write.
#[derive(Debug, Clone, Default)]
pub(crate) struct AccessoryInput {
    pub strip: Option<DeviceId>,
    pub connection_point: Option<ConnectionPointId>,
    /// `start`, `end`, `all`, a position label, or a list of them (absent: `connection_point`'s position).
    pub at: Option<Words>,
    /// Markers on positions.
    pub on: bool,
    /// Replace the items (`Some(None)`: none).
    pub items: Option<Option<Words>>,
    /// Add these items (`Some(None)`: none).
    pub add: Option<Option<Words>>,
    /// Remove these items (`Some(None)`: none).
    pub remove: Option<Option<Words>>,
    /// Places emptied in the same transaction, by label (with `on`, the markers on them; else the gaps after
    /// them), even when the strip no longer has that position.
    pub clear: Option<Vec<String>>,
}

/// A planned `accessory` call.
#[derive(Debug, Clone)]
pub struct AccessoryPlan {
    pub strip: DeviceId,
    /// Per place: the place and its items after the call.
    pub places: Vec<(Spot, Vec<Acc>)>,
    pub ops: Vec<Op>,
    /// The transaction's label.
    pub label: String,
    pub message: String,
}

/// Plan `accessory`: one `ModifyDevice` of the strip.
///
/// # Errors
/// No such strip or terminal, a place or item that does not read, too many items at a place.
pub(crate) fn plan_accessory(doc: &Document, input: AccessoryInput) -> Result<AccessoryPlan, CmdError> {
    let on = input.on;
    let (c, label) = strip_of(doc, input.strip, input.connection_point)?;
    let clear = input.clear.unwrap_or_default();
    if clear.len() > MAX_AT {
        return Err(CmdError::refused(format!("`clear` names at most {MAX_AT} places.")));
    }
    let at: Vec<String> = match input.at {
        Some(Words::Text(t)) => vec![t.trim().to_string()],
        Some(Words::List(a)) => {
            if a.len() > MAX_AT {
                return Err(CmdError::refused(format!("`at` names at most {MAX_AT} places.")));
            }
            a.iter().map(|t| t.trim().to_string()).collect()
        }
        None if !clear.is_empty() => Vec::new(),
        None => vec![label.ok_or(CmdError::input("`at` is required: \"start\", \"end\", a position label or a list of them"))?],
    };
    if at.is_empty() && clear.is_empty() {
        return Err(CmdError::refused("`at` names no place."));
    }
    let (items, add, remove) = (item_list(input.items.as_ref(), on)?, item_list(input.add.as_ref(), on)?, item_list(input.remove.as_ref(), on)?);
    if !at.is_empty() && items.is_none() && add.is_none() && remove.is_none() {
        return Err(CmdError::input("Give `items` (replace), `add` or `remove`."));
    }
    let order = acc::positions(doc, c);
    // `at: "all"` names every position of the strip (the plan's Marker on every position).
    let at: Vec<String> = if at.len() == 1 && at.first().is_some_and(|a| a.eq_ignore_ascii_case("all")) { order.clone() } else { at };
    let mut spots: Vec<Spot> = Vec::new();
    let mut seen = BTreeSet::new();
    for a in &at {
        let spot = match (a.to_ascii_lowercase().as_str(), on) {
            ("start" | "end", true) => return Err(CmdError::refused("Markers go on a position. Pick a terminal, not start or end.")),
            ("start", false) => Spot::Start,
            ("end", false) => Spot::End,
            _ => {
                acc::check_label(a)?;
                if !order.iter().any(|o| o == a) {
                    return Err(no_position(doc, c, a, &order));
                }
                if on { Spot::On(a.clone()) } else { Spot::After(a.clone()) }
            }
        };
        if seen.insert(spot.clone()) {
            spots.push(spot);
        }
    }
    let mut strip = strip_data(doc, c);
    // `clear`: places emptied in the same transaction (the `accessory-orphan` fixes).
    for l in &clear {
        acc::check_label(l)?;
        let spot = if on { Spot::On(l.clone()) } else { Spot::After(l.clone()) };
        if !spots.contains(&spot) {
            spot.put(&mut strip, &[])?;
        }
    }
    let mut places: Vec<(Spot, Vec<Acc>)> = Vec::new();
    for spot in &spots {
        let mut list = match &items {
            Some(v) => v.clone(),
            None => spot.items(&strip),
        };
        if let Some(a) = &add {
            list.extend(a.iter().copied());
        }
        if let Some(r) = &remove {
            for x in r {
                if let Some(i) = list.iter().rposition(|y| y == x) {
                    list.remove(i);
                }
            }
        }
        if on {
            list.dedup();
        }
        if list.len() > acc::MAX_ITEMS {
            return Err(CmdError::refused(format!("A place holds at most {} accessories.", acc::MAX_ITEMS)));
        }
        spot.put(&mut strip, &list)?;
        places.push((spot.clone(), list));
    }
    let ops: Vec<Op> = strip_op(doc, c, strip).into_iter().collect();
    let tag = strip_words(doc, c);
    let place = |s: &Spot| match s {
        Spot::Start => format!("at the start of {tag}"),
        Spot::End => format!("at the end of {tag}"),
        Spot::After(l) => format!("after {tag}:{l}"),
        Spot::On(l) => format!("on {tag}:{l}"),
    };
    let where_ = match (spots.first(), spots.last()) {
        (Some(a), Some(b)) if spots.len() > 1 => match (a.label(), b.label()) {
            (Some(x), Some(y)) => format!("{} {tag}:{x}\u{2026}{y}", if on { "on" } else { "after" }),
            _ => format!("at {} places of {tag}", spots.len()),
        },
        (Some(a), _) => place(a),
        _ => tag.clone(),
    };
    let what = match (&items, &add, &remove) {
        _ if spots.is_empty() => "Cleared".to_string(),
        (Some(v), _, _) if v.is_empty() => "Cleared".to_string(),
        (_, Some(v), _) | (Some(v), _, _) if !v.is_empty() => v.iter().map(|a| plural(*a, spots.len())).collect::<Vec<_>>().join(", "),
        (_, _, Some(v)) if !v.is_empty() => format!("Removed {}", v.iter().map(|a| a.words()).collect::<Vec<_>>().join(", ")),
        _ => "Accessories".to_string(),
    };
    let message = format!("{what} {where_}.");
    let label = match spots.as_slice() {
        [one] => format!("Accessory {tag} {}", one.words()),
        [] => format!("Accessories {tag} cleared"),
        many => format!("Accessories {tag} ({} places)", many.len()),
    };
    Ok(AccessoryPlan { strip: c, places, ops, label, message })
}

// ---------------------------------------------------------------- jumper

/// The positions a jumper bar names in plan order, with the labels it names that the strip lacks.
fn jumper_bar_labels(p: &Positions, order: &[String]) -> Vec<String> {
    let mut v: Vec<String> = p.select(order).into_iter().cloned().collect();
    for m in p.missing(order) {
        if !v.contains(&m) {
            v.push(m);
        }
    }
    v
}

/// Canonical jumper bar text on `level` (`1.2-8.2`; on level 1 the plain labels, `1-8`).
fn canonical_of(labels: &[String], order: &[String], level: u32, point: Option<u8>) -> String {
    let mut sorted: Vec<&String> = labels.iter().collect();
    sorted.sort_by_key(|l| (order.iter().position(|o| o == *l).unwrap_or(usize::MAX), jumper_bars::natural_key(l)));
    sorted.dedup();
    crate::terminal_strips::terminal_blocks::jumper_bar_text(&sorted, order, level, point)
}

/// Whether a jumper bar's items name more than one level or clamp: it is kept as written, item by item.
fn mixed(p: &Positions) -> bool {
    p.level().is_none() || p.point().is_none()
}

/// Labels from a text (`5,6` or `5-8`), its levels by number or name.
fn labels_of(doc: &Document, c: DeviceId, text: &str, order: &[String]) -> Result<Vec<String>, CmdError> {
    Ok(jumper_bar_labels(&stored(doc, c, text)?, order))
}

/// Whether a jumper bar's text writes a clamp out (`1.1/1-3.1/1`).
fn names_clamp(text: &str) -> bool {
    text.split([',', '-']).any(|end| matches!(jumper_bars::split_level(end.trim()), Ok((_, Some((_, Some(_)))))))
}

/// Whether a jumper bar's text writes a level out, by number or name (`1.1-3.1`, `1.N-3.N`).
fn names_level(doc: &Document, c: DeviceId, text: &str) -> bool {
    let named = crate::terminal_strips::terminal_blocks::jumper_bar_names_to_numbers(doc, c, text);
    named.split([',', '-']).any(|end| matches!(jumper_bars::split_level(end.trim()), Ok((_, Some(_)))))
}

/// That the levels `typed` names are there on strip `c`: two of its positions have the level of a bar on one level, and
/// each item of a bar on several names a level that is there. A position the strip does not draw may be of any type.
/// `what` begins the reason (`Jumper bar -X01 1-3 can't move to`).
///
/// # Errors
/// A level that is not there, in words.
fn has_levels(doc: &Document, c: DeviceId, what: &str, typed: &Positions) -> Result<(), CmdError> {
    let drawn = crate::terminal_strips::terminal_blocks::positions(doc, c);
    let order = acc::positions(doc, c);
    let without = |labels: &[String], level: u32| -> Vec<String> {
        labels.iter().filter(|l| drawn.iter().any(|p| p.label == **l && p.ty.count() < level)).cloned().collect()
    };
    let refused = |without: &[String], level: u32| {
        let words = if let [one] = without { format!("position {one} has") } else { format!("positions {} have", without.join(", ")) };
        Err(CmdError::refused(format!("{what} level {level}: {words} no level {level}.")))
    };
    if let Some(level) = typed.level() {
        let labels = jumper_bar_labels(typed, &order);
        let lacks = without(&labels, level);
        return if lacks.is_empty() || labels.len() >= lacks.len() + 2 { Ok(()) } else { refused(&lacks, level) };
    }
    for item in &typed.0 {
        let (labels, level) = match item.span() {
            jumper_bars::Span::Levels { position, hi, .. } => (vec![position], hi),
            jumper_bars::Span::Positions { level, .. } => (jumper_bar_labels(&Positions(vec![item.clone()]), &order), level),
        };
        let lacks = without(&labels, level);
        if !lacks.is_empty() && lacks.len() == labels.len() {
            return refused(&lacks, level);
        }
    }
    Ok(())
}

/// The next free jumper bar number on a strip.
fn next_jumper_bar(strip: &TerminalStrip) -> Option<u32> {
    let high = strip.jumper_bars.keys().copied().filter(|n| *n <= jumper_bars::MAX_JUMPER_BAR).max().unwrap_or(0);
    (high < jumper_bars::MAX_JUMPER_BAR).then_some(high + 1)
}

/// The positions from `a` to `b` in plan order (either way round).
fn range_between(order: &[String], a: &str, b: &str) -> Vec<String> {
    let (i, j) = (order.iter().position(|o| o == a), order.iter().position(|o| o == b));
    match (i, j) {
        (Some(i), Some(j)) => order.get(i.min(j)..=i.max(j)).unwrap_or_default().to_vec(),
        _ => [a, b].iter().map(|x| x.to_string()).collect(),
    }
}

/// The jumper bar a `jumper` edit names.
#[derive(Debug, Clone, Default)]
pub(crate) struct JumperBarRef {
    pub strip: Option<DeviceId>,
    pub n: Option<u64>,
}

/// What `jumper` is asked to do: make a jumper bar (`jumper_bar` absent), or edit one.
#[derive(Debug, Clone, Default)]
pub(crate) struct JumperInput {
    /// The jumper bar to edit.
    pub jumper_bar: Option<JumperBarRef>,
    /// Make: the strip.
    pub strip: Option<DeviceId>,
    /// Make: the picked terminals.
    pub connection_points: Vec<ConnectionPointId>,
    /// Make: no ranges between consecutive picks.
    pub skip: bool,
    /// The positions as text (`1-4, 7`).
    pub positions: Option<String>,
    /// Edit: positions to add, as text.
    pub add: Option<String>,
    /// Edit: positions to remove, as text.
    pub remove: Option<String>,
    /// Edit: split the jumper bar after this position.
    pub split_at: Option<String>,
    /// Edit: drop the positions the strip lacks.
    pub drop_missing: bool,
    /// Edit: delete the jumper bar.
    pub delete: bool,
    /// Draw the jumper bar's pieces (true) or leave them off (false); a hidden jumper bar still joins its nets.
    pub shown: Option<bool>,
}

/// A planned `jumper` call.
#[derive(Debug, Clone)]
pub struct JumperPlan {
    pub strip: DeviceId,
    /// The jumper bar's number.
    pub n: u32,
    pub ops: Vec<Op>,
    /// The transaction's label.
    pub label: String,
    pub message: String,
    /// A split's new jumper bar: its number and positions.
    pub split: Option<(u32, String)>,
}

/// Jumper bar text read for storing: level names typed (`1.N-3.N`) become numbers.
fn stored(doc: &Document, c: DeviceId, text: &str) -> Result<Positions, CmdError> {
    let named = crate::terminal_strips::terminal_blocks::jumper_bar_names_to_numbers(doc, c, text);
    Ok(jumper_bars::parse(&named)?)
}

/// Plan `jumper`: make a jumper bar, or edit one; one `ModifyDevice` of the strip.
///
/// # Errors
/// No such strip or terminal, positions that do not read, a jumper bar the rules refuse.
pub(crate) fn plan_jumper(doc: &Document, input: JumperInput) -> Result<JumperPlan, CmdError> {
    // The level the jumper bar runs on, or a cross-level jumper bar's positions.
    let mut level: u32 = 1;
    let mut point: Option<u8> = None;
    let mut cross: Option<Positions> = None;
    let (c, n, before_text, labels, label, extra) = if let Some(l) = &input.jumper_bar {
        let c = l.strip.ok_or(CmdError::input("`strip` (hex id) is required"))?;
        let (c, _) = strip_of(doc, Some(c), None)?;
        let n = l.n.and_then(|n| u32::try_from(n).ok()).filter(|n| (1..=jumper_bars::MAX_JUMPER_BAR).contains(n));
        let n = n.ok_or(CmdError::input("`jumper_bar.n` must be a whole number from 1 to 999"))?;
        let strip = strip_data(doc, c);
        let parsed = strip.jumper_bars.get(&n).map(|j| j.positions.clone());
        let parsed = parsed.ok_or_else(|| CmdError::refused(format!("{} has no jumper bar {n}.", strip_words(doc, c))))?;
        let cur_text = parsed.text();
        let order = acc::positions(doc, c);
        level = parsed.level().unwrap_or(1);
        point = parsed.point().flatten();
        let cur = jumper_bar_labels(&parsed, &order);
        let tag = strip_words(doc, c);
        if input.delete {
            let mut after = strip.clone();
            after.jumper_bars.remove(&n);
            return Ok(JumperPlan {
                strip: c,
                n,
                ops: strip_op(doc, c, after).into_iter().collect(),
                label: format!("Delete jumper bar {tag} {cur_text}"),
                message: format!("Deleted jumper bar {tag} {cur_text}."),
                split: None,
            });
        }
        // Only `shown`: hide or show the jumper bar, nothing else changes.
        let only_shown =
            input.positions.is_none() && input.add.is_none() && input.remove.is_none() && input.split_at.is_none() && !input.drop_missing;
        if let Some(shown) = input.shown.filter(|_| only_shown) {
            let mut after = strip.clone();
            let verb = if shown { "Show" } else { "Hide" };
            if let Some(j) = after.jumper_bars.get_mut(&n) {
                j.shown = shown;
            }
            let ops: Vec<Op> = strip_op(doc, c, after).into_iter().collect();
            let message = match (ops.is_empty(), shown) {
                (true, true) => format!("Jumper bar {tag} {cur_text} is already drawn."),
                (true, false) => format!("Jumper bar {tag} {cur_text} is already hidden."),
                (false, true) => format!("Jumper bar {tag} {cur_text} is drawn again."),
                (false, false) => format!("Jumper bar {tag} {cur_text} is hidden; it still joins its positions."),
            };
            return Ok(JumperPlan { strip: c, n, ops, label: format!("{verb} jumper bar {tag} {cur_text}"), message, split: None });
        }
        // Typed positions on more than one level or clamp replace it as written; a jumper bar on more than one is
        // changed only that way (an edit by labels would put it all on one).
        let typed = input.positions.as_deref().map(|v| stored(doc, c, v)).transpose()?;
        // A level typed is the level it moves to: level 1 too, which the text read leaves out; no level typed keeps it.
        if let Some(typed) = &typed
            && input.positions.as_deref().is_some_and(|v| names_level(doc, c, v))
        {
            has_levels(doc, c, &format!("Jumper bar {tag} {cur_text} can't move to"), typed)?;
            level = typed.level().unwrap_or(level);
        }
        for v in [&input.add, &input.remove].into_iter().flatten() {
            if let Some(other) = stored(doc, c, v)?.level().filter(|l| *l != level && !mixed(&parsed) && names_level(doc, c, v)) {
                return Err(CmdError::refused(format!(
                    "Jumper bar {tag} {cur_text} is on level {level} and {v} is on level {other}; to join both levels or move it, give all its positions."
                )));
            }
        }
        if let Some(t) = typed.clone().filter(mixed) {
            cross = Some(t);
        } else if let Some(t) = typed.as_ref().filter(|_| mixed(&parsed)) {
            level = t.level().unwrap_or(1);
        } else if mixed(&parsed) {
            return Err(CmdError::refused(format!(
                "Jumper bar {tag} {cur_text} joins more than one level or clamp; give all its positions, or delete it and draw it again."
            )));
        }
        // A clamp typed is the clamp it moves to: clamp 1 too, which the text read leaves out; no clamp typed keeps it.
        if let Some(typed) = typed.and_then(|t| t.point().flatten()) {
            point = Some(typed);
        } else if input.positions.as_deref().is_some_and(names_clamp) {
            point = None;
        }
        let mut next = cur.clone();
        if let Some(v) = input.positions.as_deref().filter(|_| cross.is_none()) {
            next = labels_of(doc, c, v, &order)?;
        }
        if let Some(v) = &input.add {
            for l in labels_of(doc, c, v, &order)? {
                if !next.contains(&l) {
                    next.push(l);
                }
            }
        }
        if let Some(v) = &input.remove {
            let r = labels_of(doc, c, v, &order)?;
            next.retain(|l| !r.contains(l));
        }
        if input.drop_missing {
            next.retain(|l| order.contains(l));
        }
        let mut extra: Option<(u32, Vec<String>)> = None;
        if let Some(at) = &input.split_at {
            let i = order.iter().position(|o| o == at).ok_or_else(|| no_position(doc, c, at, &order))?;
            let (first, rest): (Vec<String>, Vec<String>) =
                next.iter().cloned().partition(|l| order.iter().position(|o| o == l).is_some_and(|j| j <= i));
            if first.is_empty() || rest.is_empty() {
                return Err(CmdError::refused(format!("Jumper bar {cur_text} has no positions on both sides of {at}; pick a position inside it.")));
            }
            // A side of one position would be no jumper bar; never dropped.
            if first.len() < 2 || rest.len() < 2 {
                let one = if first.len() < 2 { &first } else { &rest };
                return Err(CmdError::refused(format!(
                    "Splitting jumper bar {cur_text} after {at} would leave {} alone. Shorten the jumper bar instead (remove {}), or split it at another position.",
                    one.join(", "),
                    one.join(", ")
                )));
            }
            let m = next_jumper_bar(&strip).ok_or(CmdError::refused(JUMPER_BARS_FULL))?;
            next = first;
            extra = Some((m, rest));
        }
        let verb = if extra.is_some() {
            "Split"
        } else if next.len() > cur.len() {
            "Extend"
        } else if next.len() < cur.len() {
            "Shorten"
        } else {
            "Change"
        };
        (c, n, Some(cur_text), next, format!("{verb} jumper bar {tag}"), extra)
    } else {
        // Make a new jumper bar.
        let picks = &input.connection_points;
        let c = match (input.strip, picks.first()) {
            (Some(c), _) => c,
            (None, Some(t)) => doc.connection_points().get(t).and_then(|x| x.device()).ok_or(CmdError::NotFound(Noun::TerminalBlock))?,
            (None, None) => return Err(CmdError::input("`strip` with `positions`, or `connection_points`, is required")),
        };
        let (c, _) = strip_of(doc, Some(c), None)?;
        let order = acc::positions(doc, c);
        let mut labels: Vec<String> = Vec::new();
        // The picks as runs on one level each: consecutive picks on one level are a run (with the positions between
        // them unless `skip`); a pick on another level starts a new run. A jumper bar names exactly the levels picked,
        // never a level between two picked levels of one position.
        let mut runs: Vec<(u32, Vec<String>)> = Vec::new();
        for t in picks {
            let term = doc.connection_points().get(t).ok_or(CmdError::NotFound(Noun::TerminalBlock))?;
            if term.device() != Some(c) {
                return Err(CmdError::refused(format!(
                    "{} is on another strip; a jumper bar stays on one strip. Pick a terminal of {}.",
                    crate::terminal_strips::connection_point_words(doc, *t),
                    strip_words(doc, c)
                )));
            }
            let (lv, _) = crate::terminal_strips::terminal_blocks::level_of(doc, *t);
            let l = crate::terminal_strips::terminal_blocks::position_label(doc, *t);
            match runs.last_mut() {
                Some((n, run)) if *n == lv => {
                    let add = match (run.last(), input.skip) {
                        (Some(a), false) => range_between(&order, a, &l),
                        _ => vec![l.clone()],
                    };
                    for x in add {
                        if !run.contains(&x) {
                            run.push(x);
                        }
                    }
                }
                _ => runs.push((lv, vec![l])),
            }
        }
        if let [(n, run)] = runs.as_slice() {
            level = *n;
            labels.clone_from(run);
        } else if !runs.is_empty() {
            // Picks on several levels: each run written on its own level (`2.2, 2.5`), joined as one jumper bar.
            if input.positions.is_some() {
                return Err(CmdError::refused(
                    "Picked terminals on several levels can't be combined with typed positions; pick them all, or type them all.",
                ));
            }
            let text: Vec<String> = runs.iter().map(|(n, run)| canonical_of(run, &order, *n, None)).collect();
            cross = Some(jumper_bars::parse(&text.join(", "))?);
        }
        if let Some(v) = &input.positions {
            // Typed positions keep their level and point (`1.3-4.3`); a typed
            // cross-level jumper bar, or one whose items are on different levels or clamps, is kept as written.
            let typed = stored(doc, c, v)?;
            has_levels(doc, c, &format!("Jumper bar {} {} can't be on", strip_words(doc, c), typed.text()), &typed)?;
            if picks.is_empty() {
                if mixed(&typed) {
                    cross = Some(typed.clone());
                }
                level = typed.level().unwrap_or(1);
                point = typed.point().flatten();
            } else if typed.level().unwrap_or(1) != level {
                return Err(CmdError::refused(
                    "The typed positions are on another level than the picked terminals; type them on that level, or pick only.",
                ));
            }
            for l in jumper_bar_labels(&typed, &order) {
                if !labels.contains(&l) {
                    labels.push(l);
                }
            }
        }
        let n = next_jumper_bar(&strip_data(doc, c)).ok_or(CmdError::refused(JUMPER_BARS_FULL))?;
        (c, n, None, labels, format!("Jumper bar {}", strip_words(doc, c)), None)
    };
    let order = acc::positions(doc, c);
    let tag = strip_words(doc, c);
    let mut strip = strip_data(doc, c);
    let own_part = strip.jumper_bars.get(&n).and_then(|j| j.part.clone());
    // Whether it is drawn: as asked, else as it was (a new jumper bar is drawn).
    let shown = input.shown.unwrap_or_else(|| strip.jumper_bars.get(&n).is_none_or(|j| j.shown));
    let set = |strip: &mut TerminalStrip, n: u32, p: Positions| {
        let j = strip.jumper_bars.entry(n).or_insert_with(|| JumperBar::of(Positions::default()));
        j.positions = p;
        j.shown = shown;
    };
    let text = if let Some(p) = cross.clone() {
        let t = p.text();
        set(&mut strip, n, p);
        Some(t)
    } else if labels.len() < 2 {
        if before_text.is_none() {
            return Err(CmdError::refused("A jumper bar joins at least 2 positions. Pick another terminal, or type positions like 1-4."));
        }
        strip.jumper_bars.remove(&n);
        None
    } else {
        let t = canonical_of(&labels, &order, level, point);
        let p = jumper_bars::parse(&t)?;
        let t = p.text();
        set(&mut strip, n, p);
        Some(t)
    };
    let mut extra_text = None;
    if let Some((m, rest)) = &extra
        && rest.len() >= 2
    {
        let p = jumper_bars::parse(&canonical_of(rest, &order, level, point))?;
        let t = p.text();
        // Both halves keep the jumper bar's own part.
        strip.jumper_bars.insert(*m, JumperBar { positions: p, part: own_part, shown });
        extra_text = Some((*m, t));
    }
    let ops: Vec<Op> = strip_op(doc, c, strip).into_iter().collect();
    let shown = text.clone().unwrap_or_else(|| "(removed)".into());
    let tx_label = match (&before_text, &extra_text) {
        (Some(b), Some((_, e))) => format!("{label} {b} \u{2192} {shown} + {e}"),
        (Some(b), None) => format!("{label} {b} \u{2192} {shown}"),
        (None, _) => format!("{label} {shown}"),
    };
    let message = match (&before_text, &text) {
        (Some(b), None) => format!("Removed jumper bar {tag} {b} (fewer than 2 positions)."),
        (Some(_), Some(_)) => format!("{tx_label}."),
        (None, _) => format!("Jumper bar {tag} {shown}."),
    };
    // A range of levels joins every level from one end to the other: said, so it never joins one unseen.
    let between: Vec<String> = cross
        .iter()
        .flat_map(Positions::spans)
        .filter_map(|sp| match sp {
            jumper_bars::Span::Levels { position, lo, hi } if hi > lo + 1 => {
                let mid: Vec<String> = ((lo + 1)..hi).map(|l| format!("{position}.{l}")).collect();
                let mid = mid.join(", ");
                Some(format!("{position}.{lo}-{position}.{hi} also joins {mid}; to join only its two ends, write {position}.{lo}, {position}.{hi}"))
            }
            _ => None,
        })
        .collect();
    let message = if between.is_empty() || text.is_none() { message } else { format!("{message} {}.", between.join("; ")) };
    Ok(JumperPlan { strip: c, n, ops, label: tx_label, message, split: extra_text })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Words written as one text or as a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum WordsParam {
    /// A list.
    List(Vec<String>),
    /// One text (items and positions: comma-separated).
    Text(String),
}

/// Puts accessories on a strip's places (`strip` or a terminal, and `at`): replaces them (`items`), adds or
/// removes some, or empties places by label (`clear`: the gaps after them, with `on` their markers), even a label
/// the strip no longer has. All in one transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessoryParams {
    /// The strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// A terminal of the strip (its position is the place when `at` is absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// "start", "end", "all", a position label, or a list of them (at most 999).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<WordsParam>,
    /// Markers on positions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// The items to put there (replace; null: none): end_stop, end_plate, partition, strip_label;
    /// with `on`: marker.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub items: Option<Option<WordsParam>>,
    /// Items to add.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub add: Option<Option<WordsParam>>,
    /// Items to remove.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub remove: Option<Option<WordsParam>>,
    /// Places emptied in the same transaction, by position label (at most 999).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<Vec<String>>,
}

/// A place and the accessories on it now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Placed {
    /// "start", "end", or the position label (the gap after it, or with `on` the position itself).
    pub at: String,
    /// Whether it is a position's marker place.
    pub on: bool,
    /// The accessories on it, in order.
    pub items: Vec<Acc>,
}

/// `accessory`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AccessoryReply {
    /// The strip.
    pub strip: DeviceId,
    /// The places written.
    pub places: Vec<Placed>,
    /// Whether anything changed.
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for AccessoryReply {}

/// `accessory`: put accessories on a strip.
pub enum Accessory {}
impl Request for Accessory {
    const ID: &'static str = "accessory";
    type Params = AccessoryParams;
    type Reply = AccessoryReply;
}

/// The jumper bar a `jumper` edit names.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JumperBarParam {
    /// The strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// The jumper bar's number, 1 to 999.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
}

/// Makes a jumper bar (`{strip | connection_points, positions?, skip?, shown?}`: ranges between consecutive picks on one
/// level unless `skip`; picks on several levels join exactly the levels picked, never one between them), or edits one
/// (`{jumper_bar, add?, remove?, positions?, split_at?, drop_missing?, delete?, shown?}`); `shown`
/// alone hides or shows it. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JumperParams {
    /// Edit: the jumper bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jumper_bar: Option<JumperBarParam>,
    /// Make: the strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// Make: the picked terminals (at most 999).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_points: Option<Bounded<ConnectionPointId, 0, MAX_PICKS>>,
    /// Make: no ranges between consecutive picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<bool>,
    /// The positions: text like "1-4, 7" or a list of labels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions: Option<WordsParam>,
    /// Edit: positions to add ("5,6" or a list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add: Option<WordsParam>,
    /// Edit: positions to remove ("5" or a list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<WordsParam>,
    /// Edit: split the jumper bar after this position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_at: Option<String>,
    /// Edit: drop the positions the strip lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_missing: Option<bool>,
    /// Edit: delete the jumper bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<bool>,
    /// Draw the jumper bar at its terminals (true, the default) or hide it (false). A hidden jumper bar still joins its
    /// positions' nets and is still bought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
}

/// The jumper bar a split made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SplitOff {
    /// Its number.
    pub jumper_bar: u32,
    /// Its positions.
    pub positions: String,
}

/// `jumper`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct JumperReply {
    /// The strip.
    pub strip: DeviceId,
    /// The jumper bar's number.
    pub jumper_bar: u32,
    /// Its positions now (none: it was removed).
    pub positions: Option<String>,
    /// Whether it is drawn at its terminals (false: hidden, or removed).
    pub shown: bool,
    /// How many bars it takes.
    pub bars: usize,
    /// Whether anything changed.
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
    /// The jumper bar a split made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<SplitOff>,
}
impl Reply for JumperReply {}

/// `jumper`: make or edit a jumper bar.
pub enum Jumper {}
impl Request for Jumper {
    const ID: &'static str = "jumper";
    type Params = JumperParams;
    type Reply = JumperReply;
}

impl WordsParam {
    fn words(self) -> Words {
        match self {
            WordsParam::List(v) => Words::List(v),
            WordsParam::Text(t) => Words::Text(t),
        }
    }
}

impl Generic for Accessory {
    const TITLE: &'static str = "Strip Accessory";

    fn run(p: AccessoryParams, cx: &mut Cx<'_>) -> Result<Outcome<AccessoryReply>, CmdError> {
        let words = |w: Option<Option<WordsParam>>| w.map(|w| w.map(WordsParam::words));
        let input = AccessoryInput {
            strip: p.strip,
            connection_point: p.connection_point,
            at: p.at.map(WordsParam::words),
            on: p.on.unwrap_or(false),
            items: words(p.items),
            add: words(p.add),
            remove: words(p.remove),
            clear: p.clear,
        };
        let done = plan_accessory(cx.doc, input)?;
        let changed = !done.ops.is_empty();
        let places = done.places.iter().map(|(s, items)| Placed { at: s.gap(), on: s.is_on(), items: items.clone() }).collect();
        let answer = AccessoryReply { strip: done.strip, places, changed, message: done.message };
        Ok(Outcome::edit_if_any(done.label, done.ops, answer).echo_message())
    }
}

impl Generic for Jumper {
    const TITLE: &'static str = "Jumper bar";

    fn run(p: JumperParams, cx: &mut Cx<'_>) -> Result<Outcome<JumperReply>, CmdError> {
        let text = |w: Option<WordsParam>| w.map(|w| w.words().text());
        let input = JumperInput {
            jumper_bar: p.jumper_bar.map(|l| JumperBarRef { strip: l.strip, n: l.n }),
            strip: p.strip,
            connection_points: p.connection_points.map(|t| t.0).unwrap_or_default(),
            skip: p.skip.unwrap_or(false),
            positions: text(p.positions),
            add: text(p.add),
            remove: text(p.remove),
            split_at: p.split_at,
            drop_missing: p.drop_missing.unwrap_or(false),
            delete: p.delete.unwrap_or(false),
            shown: p.shown,
        };
        let typed = input.positions.clone().or_else(|| input.add.clone());
        let done = plan_jumper(cx.doc, input)?;
        let (c, n) = (done.strip, done.n);
        let changed = !done.ops.is_empty();
        // A position labelled like a level end (`2.1`) is read as the level: say how to write the position.
        let note = typed.as_deref().and_then(|t| crate::terminal_strips::terminal_blocks::dotted_position_words(cx.doc, c, t));
        let message = match note {
            Some(w) => format!("{} {w}", done.message),
            None => done.message,
        };
        let split = done.split;
        let answer = move |doc: &Document, views: &mut Views| {
            let bar = crate::terminal_strips::strip_of(doc, c).and_then(|s| s.jumper_bars.get(&n));
            let positions = bar.map(|j| j.positions.text());
            let shown = bar.is_some_and(|j| j.shown);
            let bars = views.reports(doc).strips.get(c).and_then(|d| d.acc.jumper_bars.iter().find(|l| l.n == n)).map_or(0, |l| l.bars);
            let split = split.map(|(jumper_bar, positions)| SplitOff { jumper_bar, positions });
            JumperReply { strip: c, jumper_bar: n, positions, shown, bars, changed, message, split }
        };
        Ok(Outcome::edit_then_derived(done.label, done.ops, answer).echo_message())
    }
}
