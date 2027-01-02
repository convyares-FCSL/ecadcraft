//! A strip's part slots: what each accessory, each terminal type, each jumper bar and one terminal is bought as, on a strip and as
//! the project's default for every strip.
//!
//! # Semantics
//! - A [`Slot`] is one thing a strip buys besides its own main part: an accessory part ([`StripPart`]), a terminal
//!   type other than feed-through, one jumper bar's own part, or one terminal's own part.
//! - A slot's line as the BOM reads it is the strip's own over the project's, field by field
//!   ([`ecad_model::objects::parts::PartLine::over`]); a jumper bar's own part is over the strip's jumper part, and a
//!   terminal's own over its type's.
//!   Feed-through's part is the strip's main part, over the project's feed-through default.
//! - The project has a default for every accessory part and terminal type; a jumper bar's and a terminal's own part are
//!   the strip's alone.
//!
//! This module reads and writes slots; the commands are `strippart` and `strip`
//! ([`crate::terminal_strips::commands::strip`]).

use std::collections::BTreeSet;

use ecad_model::objects::devices::{StripPart, TerminalStrip, TypePart};
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_model::{DeviceId, Document, Op};

use crate::CmdError;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};

pub use crate::terminal_strips::commands::edit_line::edit_line;

/// One part slot of a strip.
#[derive(Debug, Clone, PartialEq)]
pub enum Slot<'a> {
    Part(StripPart),
    Type(&'static BlockType),
    /// A jumper bar's own part, by its number.
    Jumper(u32),
    /// One terminal's own part, by its position label.
    Terminal(&'a str),
}

/// Whose slot: a strip's, or the project's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Strip(DeviceId),
    Project,
}

impl<'a> Slot<'a> {
    /// The slot an `item` word names (an accessory part, `end_plate_pe`, `jumper_bar`, or a terminal type's offer code or
    /// key word), jumper bar `jumper_bar`'s own part, or that of the terminal at position `at`.
    ///
    /// # Errors
    /// A word that names no slot, or more than one of the three.
    pub fn read(doc: &Document, item: Option<&str>, jumper_bar: Option<u32>, at: Option<&'a str>) -> Result<Slot<'a>, CmdError> {
        let at = at.map(str::trim).filter(|l| !l.is_empty());
        match (item.map(str::trim).filter(|w| !w.is_empty()), jumper_bar, at) {
            (None, Some(n), None) => Ok(Slot::Jumper(n)),
            (None, None, Some(l)) => Ok(Slot::Terminal(l)),
            (Some(_), Some(_), None) => Err(CmdError::input("Give `item` or `jumper_bar`, not both.")),
            (None, None, None) => {
                Err(CmdError::input("`item` (an accessory or terminal type), `jumper_bar` or `at` (a terminal's position) is required."))
            }
            (_, _, Some(_)) => Err(CmdError::input("Give `at` (one terminal) without `item` and `jumper_bar`.")),
            (Some(w), None, None) => {
                if let Some(p) = StripPart::parse(w) {
                    return Ok(Slot::Part(p));
                }
                if let Some(t) = tt::by_word(doc, w) {
                    return Ok(Slot::Type(t));
                }
                let words: Vec<&str> = StripPart::BUILT_IN.iter().map(|(_, w)| *w).collect();
                Err(CmdError::refused(format!(
                    "\"{}\" is no strip part. Write {}, custom: and an accessory's name, or a terminal type ({}).",
                    w.chars().take(24).collect::<String>(),
                    words.join(", "),
                    tt::words(doc).join(", ")
                )))
            }
        }
    }

    /// In words: `end stop`, `x3 terminal`, `jumper bar 2`.
    pub fn words(&self) -> String {
        match self {
            Slot::Part(p) => p.words(),
            Slot::Type(t) => format!("{} terminal", t.type_word()),
            Slot::Jumper(n) => format!("jumper bar {n}"),
            Slot::Terminal(l) => format!("terminal {l}"),
        }
    }
}

/// The slot's own line at `owner` (blank when it has none).
pub fn own(doc: &Document, owner: Owner, slot: &Slot<'_>) -> PartLine {
    let defaults = &doc.settings().strips;
    let strip = |c| crate::terminal_strips::strip_of(doc, c);
    let line = match (owner, slot) {
        (Owner::Strip(c), Slot::Part(p)) => strip(c).and_then(|s| s.parts.get(p)).cloned(),
        (Owner::Strip(c), Slot::Type(t)) if **t == *tt::feedthrough() => doc.devices().get(&c).and_then(|d| d.main.as_deref()).cloned(),
        (Owner::Strip(c), Slot::Type(t)) => strip(c).and_then(|s| s.terminal_part(tt::type_ref(t))).cloned(),
        (Owner::Strip(c), Slot::Jumper(n)) => strip(c).and_then(|s| s.jumper_bars.get(n)).and_then(|j| j.part.clone()),
        (Owner::Strip(c), Slot::Terminal(l)) => strip(c).and_then(|s| s.block(l)).and_then(|b| b.part.as_deref().cloned()),
        (Owner::Project, Slot::Part(p)) => defaults.parts.get(p).cloned(),
        (Owner::Project, Slot::Type(t)) => defaults.terminal_part(tt::type_ref(t)).cloned(),
        (Owner::Project, Slot::Jumper(_) | Slot::Terminal(_)) => None,
    };
    line.unwrap_or_default()
}

/// The line a slot falls back to: the project's (a jumper bar's own part: the strip's jumper part as read; a terminal's: its
/// type's as read).
fn default_of(doc: &Document, c: DeviceId, slot: &Slot<'_>) -> PartLine {
    match slot {
        Slot::Jumper(_) => resolved(doc, c, &Slot::Part(StripPart::JumperBar)),
        Slot::Terminal(l) => {
            let ty = crate::terminal_strips::strip_of(doc, c).and_then(|s| s.block(l)).and_then(|b| tt::by_type_ref(doc, b.terminal_type));
            match (doc.devices().get(&c), ty) {
                (Some(d), Some(ty)) => crate::terminal_strips::strip_model::type_part(doc, d, ty),
                _ => PartLine::default(),
            }
        }
        Slot::Part(_) | Slot::Type(_) => own(doc, Owner::Project, slot),
    }
}

/// The slot's line on strip `c` as the BOM reads it ([`ecad_model::objects::parts::PartLine::over`]).
pub fn resolved(doc: &Document, c: DeviceId, slot: &Slot<'_>) -> PartLine {
    own(doc, Owner::Strip(c), slot).over(&default_of(doc, c, slot))
}

/// The fields of the slot on strip `c` that come from its default.
pub fn inherited(doc: &Document, c: DeviceId, slot: &Slot<'_>) -> Vec<PartField> {
    own(doc, Owner::Strip(c), slot).inherits(&default_of(doc, c, slot))
}

/// `strip` with the slot's own line set to `line` (blank: removed).
pub(crate) fn put(doc: &Document, strip: &mut TerminalStrip, slot: &Slot<'_>, line: PartLine) {
    match slot {
        Slot::Part(p) => {
            if line.is_blank() {
                strip.parts.remove(p);
            } else {
                strip.parts.insert(p.clone(), line);
            }
        }
        Slot::Type(t) => {
            let r = tt::type_ref(t);
            strip.terminal_parts.retain(|x| x.terminal_type != r);
            if !line.is_blank() {
                strip.terminal_parts.push(TypePart { terminal_type: r, part: line });
                strip
                    .terminal_parts
                    .sort_by_key(|x| tt::by_type_ref(doc, x.terminal_type).map_or((u16::MAX, true, x.terminal_type), tt::BlockType::place));
            }
        }
        Slot::Jumper(n) => {
            if let Some(j) = strip.jumper_bars.get_mut(n) {
                j.part = (!line.is_blank()).then_some(line);
            }
        }
        Slot::Terminal(l) => {
            if let Some(b) = strip.block_mut(l) {
                b.part = (!line.is_blank()).then(|| Box::new(line));
            }
        }
    }
}

/// The op giving the slot at `owner` the own line `line` (blank: removed), when that changes it.
///
/// # Errors
/// As [`set_ops`].
pub fn set_op(doc: &Document, owner: Owner, slot: Slot<'_>, line: PartLine) -> Result<Option<Op>, CmdError> {
    set_ops(doc, owner, vec![(slot, line)])
}

/// The one op giving each slot at `owner` its own line (blank: removed), when that changes anything.
///
/// # Errors
/// A line that is not well formed, a jumper bar or terminal the strip does not have, a jumper bar's or terminal's part on
/// the project, or `owner` no strip.
pub fn set_ops(doc: &Document, owner: Owner, edits: Vec<(Slot<'_>, PartLine)>) -> Result<Option<Op>, CmdError> {
    match owner {
        Owner::Strip(c) => {
            let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Strip))?;
            let mut after = d.clone();
            put_all(doc, c, &mut after, edits)?;
            Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
        }
        Owner::Project => {
            let before = doc.settings().clone();
            let mut holder =
                TerminalStrip { parts: before.strips.parts.clone(), terminal_parts: before.strips.terminal_parts.clone(), ..Default::default() };
            for (slot, line) in edits {
                well_formed(&slot, &line)?;
                if let Slot::Jumper(n) = slot {
                    return Err(CmdError::refused(format!("Jumper bar {n}'s own part is its strip's; give the strip.")));
                }
                if let Slot::Terminal(_) = slot {
                    return Err(CmdError::refused("A terminal's own part is its strip's; give the strip."));
                }
                put(doc, &mut holder, &slot, line);
            }
            let mut after = before.clone();
            after.strips.parts = holder.parts;
            after.strips.terminal_parts = holder.terminal_parts;
            Ok((after != before).then_some(Op::SetProjectSettings { before, after }))
        }
    }
}

/// `device`, a copy of strip `c`, with each slot's own line set (blank: removed). Everything else on it stays as it is.
///
/// # Errors
/// A line that is not well formed, a jumper bar or terminal the strip does not have, or `c` no strip.
pub(crate) fn put_all(doc: &Document, c: DeviceId, device: &mut ecad_model::Device, edits: Vec<(Slot<'_>, PartLine)>) -> Result<(), CmdError> {
    let refused = |what: String| CmdError::refused(format!("{} {what}.", crate::devices::tags::tag_words(doc, c)));
    let ecad_model::DeviceType::TerminalStrip(strip) = &mut device.device_type else {
        return Err(refused("is not a terminal strip".to_string()));
    };
    for (slot, line) in edits {
        well_formed(&slot, &line)?;
        match slot {
            // Feed-through's part is the strip's main part.
            Slot::Type(t) if *t == *tt::feedthrough() => device.main = (!line.is_blank()).then(|| Box::new(line)),
            Slot::Jumper(n) if !strip.jumper_bars.contains_key(&n) => return Err(refused(format!("has no jumper bar {n}"))),
            Slot::Terminal(l) if strip.block(l).is_none() => {
                return Err(refused(format!("has no position {}", l.chars().take(tt::MAX_POSITION_CHARS).collect::<String>())));
            }
            _ => put(doc, strip, &slot, line),
        }
    }
    Ok(())
}

fn well_formed(slot: &Slot<'_>, line: &PartLine) -> Result<(), CmdError> {
    line.problem().map_or(Ok(()), |p| Err(CmdError::refused(format!("The {} part: {p}.", slot.words()))))
}

/// The accessories of one's own strip `s` has, or has a part for, by name.
pub(crate) fn own_kinds(s: &TerminalStrip) -> BTreeSet<StripPart> {
    let placed = s.items.iter().filter_map(|i| Some(StripPart::of_gap(&i.as_accessory()?.item, false)));
    placed.chain(s.parts.keys().cloned()).filter(|p| p.own_name().is_some()).collect()
}

/// Every slot of strip `c`: each accessory part, each terminal type, each jumper bar's own part, and each terminal with a
/// part of its own.
pub fn slots_of(doc: &Document, c: DeviceId) -> Vec<Slot<'_>> {
    let mut v: Vec<Slot<'_>> = tt::types(doc).iter().copied().map(Slot::Type).collect();
    v.extend(StripPart::BUILT_IN.into_iter().map(|(p, _)| Slot::Part(p)));
    if let Some(s) = crate::terminal_strips::strip_of(doc, c) {
        v.extend(own_kinds(s).into_iter().map(Slot::Part));
        v.extend(s.jumper_bars.keys().copied().map(Slot::Jumper));
        v.extend(s.blocks().filter(|(_, b)| b.part.is_some()).map(|(_, b)| Slot::Terminal(b.label.as_str())));
    }
    v
}

/// Every project slot: each accessory part, each accessory of one's own that has a default, and each terminal type.
pub fn project_slots(doc: &Document) -> Vec<Slot<'static>> {
    let mut v: Vec<Slot<'_>> = tt::types(doc).iter().copied().map(Slot::Type).collect();
    v.extend(StripPart::BUILT_IN.into_iter().map(|(p, _)| Slot::Part(p)));
    v.extend(doc.settings().strips.parts.keys().filter(|p| p.own_name().is_some()).cloned().map(Slot::Part));
    v
}

/// The Device panel row of the strip's offer (written by `strip {offer}`).
pub const OFFER_ROW: &str = "strip.offer";
/// The row of its jumper bars' length (`strip {bar_length}`).
pub const BAR_LENGTH_ROW: &str = "strip.bar_length";
/// The row of its markers per card (`strip {marker_card}`).
pub const MARKER_CARD_ROW: &str = "strip.marker_card";
pub(super) const PART_ROW: &str = "strippart.";
pub(super) const JUMPER_ROW: &str = "jumper_bar.";
pub(super) const TERMINAL_ROW: &str = "terminal.";

/// The panel row of one field of a slot's part: `strippart.end_stop.manufacturer`, `strippart.custom:Cover.manufacturer`, `strippart.terminal_block_pe.manufacturer_part_no`,
/// `strippart.jumper_bar.2.manufacturer`, `strippart.terminal.5.manufacturer`.
pub fn part_row(slot: &Slot<'_>, field: PartField) -> String {
    use ecad_model::naming::words::Word;
    let item = match slot {
        Slot::Part(p) => p.to_string(),
        Slot::Type(t) => t.key_word().to_string(),
        Slot::Jumper(n) => format!("jumper_bar.{n}"),
        Slot::Terminal(l) => format!("{TERMINAL_ROW}{l}"),
    };
    format!("{PART_ROW}{item}.{}", field.word())
}

/// Whether a panel row is a field of a slot's part ([`part_row`]).
pub fn is_part_row(key: &str) -> bool {
    key.starts_with(PART_ROW)
}

/// The panel row of jumper bar `n`'s positions (written by `jumperbar {jumper_bar, positions}`).
pub fn jumper_row(n: u32) -> String {
    format!("{JUMPER_ROW}{n}")
}

/// The slots the Device panel shows for strip `c`: each accessory (a test plug, a shield clamp and one's own while the
/// strip has it, or a part for it), then each terminal type it offers or draws.
pub fn panel_slots(doc: &Document, c: DeviceId) -> Vec<Slot<'static>> {
    let own = crate::terminal_strips::strip_of(doc, c);
    let has = |p: &StripPart| {
        own.is_some_and(|s| {
            s.parts.contains_key(p) || s.items.iter().any(|i| i.as_accessory().is_some_and(|a| StripPart::of_gap(&a.item, false) == *p))
        })
    };
    let shown = |p: &StripPart| !matches!(p, StripPart::TestPlug | StripPart::ShieldClamp) || has(p);
    let mut v: Vec<Slot<'_>> = StripPart::BUILT_IN.into_iter().map(|(p, _)| p).filter(shown).map(Slot::Part).collect();
    v.extend(own.into_iter().flat_map(own_kinds).map(Slot::Part));
    let offered = crate::terminal_strips::offer_of(doc, c).map(|o| o.counts).unwrap_or_default();
    let drawn: tt::Counts = tt::positions(doc, c).into_iter().map(|p| p.ty).collect();
    v.extend(tt::types(doc).iter().copied().filter(|t| offered.of(t) + drawn.of(t) > 0).map(Slot::Type));
    v
}

/// What to write instead, when `key` is one of the free-text keys strip data once had (`setprop` refuses them all).
pub fn moved_key(key: &str) -> Option<&'static str> {
    let k = key.trim();
    let starts = |p: &[&str]| p.iter().any(|x| k.starts_with(x));
    if k == "terminal_blocks" {
        Some("A strip's offer is written with `strip {strip, offer}`.")
    } else if starts(&["jumper_bar."]) {
        Some("Jumper bars are written with `jumperbar`, and their parts with `strippart {strip, jumper_bar}`.")
    } else if starts(&["acc."]) {
        Some("Accessories are placed with `accessory`.")
    } else if starts(&["block_label."]) {
        Some("A level's own label is written with `terminalblocklabel {text}`.")
    } else if starts(&["jumper.bar", "marker.per_card"]) {
        Some("A strip's jumper bar length and markers per card are written with `strip`.")
    } else if starts(&[
        "end_stop.",
        "end_plate.",
        "end_plate_pe.",
        "partition.",
        "marker.",
        "strip_label.",
        "jumper.",
        "manufacturer_part_no.terminal_block",
        "manufacturer.terminal_block",
        "description.terminal_block",
        "supplier_part_no.terminal_block",
    ]) {
        Some("A strip's accessory and terminal parts are written with `strippart`.")
    } else {
        None
    }
}

/// As [`moved_key`], for a project key (`strip_…`).
pub fn moved_project_key(key: &str) -> Option<&'static str> {
    key.trim()
        .starts_with("strip_")
        .then_some("The project's strip defaults are written with `strippart {project: true}` and `strip {project: true}`.")
}

/// What is printed of the parts of a run of terminals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunParts {
    pub(crate) manufacturer: Option<String>,
    pub(crate) manufacturer_part_no: Option<String>,
}

/// The parts of the run of strip `c` that starts at symbol `first`, where a terminal of it has another part than the strip's own; `None`
/// where all have that. `run`: the symbols of the run, asked for only on a strip that has terminals of another part.
///
/// # Semantics
/// The strip's own part number comes first, when a terminal of the run has it, then each other with the terminals that have it:
/// `T4; 5: T4-PE`. Where the whole run has one part it is that part's manufacturer and number. A terminal type with no part number has none
/// printed.
pub(crate) fn parts_of_run(
    doc: &Document, c: DeviceId, first: &ecad_model::Representation, run: impl FnOnce() -> Option<Vec<ecad_model::RepresentationId>>,
) -> Option<RunParts> {
    use crate::terminal_strips::terminal_blocks::rep_type;
    let strip = doc.devices().get(&c)?;
    let own = strip.device_type.as_strip()?;
    let has_one = own.blocks().any(|(_, b)| b.part.is_some());
    if !has_one && own.terminal_parts.is_empty() && doc.settings().strips.terminal_parts.is_empty() {
        return None;
    }
    rep_type(doc, first)?;
    let said = |v: Option<&str>| v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let main = || (said(strip.get("manufacturer").as_deref()), said(strip.get("manufacturer_part_no").as_deref()));
    // Each other part with the terminals of it, in the order of the run.
    let (mut others, mut has_own): (Vec<(PartLine, Vec<String>)>, bool) = (Vec::new(), false);
    for r in run()?.iter().filter_map(|r| doc.representations().get(r)) {
        let Some((ty, _)) = rep_type(doc, r) else { continue };
        let names: Vec<String> =
            r.connection_points.keys().filter_map(|t| doc.connection_points().get(t)?.label.as_ref().map(ToString::to_string)).collect();
        let of_type = || type_part(doc, strip, ty);
        let line = match names.first().and_then(|l| own.block(l)).and_then(|b| b.part.as_deref()) {
            Some(one) => Some(one.over(&of_type())),
            None => (*ty != *tt::feedthrough()).then(of_type),
        };
        let Some(line) = line.filter(|l| l.manufacturer_part_no().is_some() && said(l.manufacturer_part_no()) != main().1) else {
            has_own = true;
            continue;
        };
        let at = match others.iter().position(|(x, _)| x.manufacturer_part_no() == line.manufacturer_part_no()) {
            Some(at) => at,
            None => {
                others.push((line, Vec::new()));
                others.len() - 1
            }
        };
        if let Some((_, of)) = others.get_mut(at) {
            for name in names {
                if !of.contains(&name) {
                    of.push(name);
                }
            }
        }
    }
    let (manufacturer, number) = main();
    match others.as_slice() {
        [] => None,
        [(one, _)] if !has_own => {
            Some(RunParts { manufacturer: said(one.manufacturer()).or(manufacturer), manufacturer_part_no: said(one.manufacturer_part_no()) })
        }
        _ => {
            let other = |(line, of): &(PartLine, Vec<String>)| Some(format!("{}: {}", of.join(", "), line.manufacturer_part_no()?));
            let own = number.filter(|_| has_own);
            let all: Vec<String> = own.into_iter().chain(others.iter().filter_map(other)).collect();
            Some(RunParts { manufacturer, manufacturer_part_no: Some(all.join("; ")) })
        }
    }
}

/// One type's part line on strip device `strip`: feed-through's is the device's main part, over the strip's own
/// entry for it; any other type's is the strip's entry; each over the project's ([`ecad_model::objects::parts::PartLine::over`]).
pub fn type_part(
    doc: &Document, strip: &ecad_model::Device, ty: &crate::terminal_strips::terminal_blocks::BlockType,
) -> ecad_model::objects::parts::PartLine {
    let r = crate::terminal_strips::terminal_blocks::type_ref(ty);
    let mut line = strip.device_type.as_strip().and_then(|s| s.terminal_part(r)).cloned().unwrap_or_default();
    if *ty == *tt::feedthrough()
        && let Some(main) = &strip.main
    {
        line = main.over(&line);
    }
    match doc.settings().strips.terminal_part(r) {
        Some(d) => line.over(d),
        None => line,
    }
}
