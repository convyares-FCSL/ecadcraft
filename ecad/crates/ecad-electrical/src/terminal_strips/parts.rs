//! A strip's part slots: what each accessory, each terminal type and each jumper bar is bought as, on a strip and as
//! the project's default for every strip.
//!
//! # Semantics
//! - A [`Slot`] is one thing a strip buys besides its own main part: an accessory part ([`StripPart`]), a terminal
//!   type other than feed-through, or one jumper bar's own part.
//! - A slot's line as the BOM reads it is the strip's own over the project's, field by field
//!   ([`ecad_model::objects::parts::PartLine::over`]); a jumper bar's own part is over the strip's jumper part.
//!   Feed-through's part is the strip's main part, over the project's feed-through default.
//! - The project has a default for every accessory part and terminal type; a jumper bar's own part is the strip's
//!   alone.
//!
//! This module reads and writes slots; the commands are `strippart` and `strip`
//! ([`crate::terminal_strips::commands::strip`]).

use ecad_model::objects::devices::{StripPart, TerminalStrip, TypePart};
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_model::{DeviceId, Document, Op};

use crate::CmdError;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};

/// One part slot of a strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Part(StripPart),
    Type(&'static BlockType),
    /// A jumper bar's own part, by its number.
    Jumper(u32),
}

/// Whose slot: a strip's, or the project's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Strip(DeviceId),
    Project,
}

impl Slot {
    /// The slot an `item` word names (an accessory part, `end_plate_pe`, `jumper`, or a terminal type's offer code or
    /// key word), or jumper bar `jumper_bar`'s own part.
    ///
    /// # Errors
    /// A word that names no slot, or both a word and a jumper bar.
    pub fn read(item: Option<&str>, jumper_bar: Option<u32>) -> Result<Slot, CmdError> {
        use ecad_model::naming::words::Word;
        match (item.map(str::trim).filter(|w| !w.is_empty()), jumper_bar) {
            (None, Some(n)) => Ok(Slot::Jumper(n)),
            (Some(_), Some(_)) => Err(CmdError::input("Give `item` or `jumper_bar`, not both.")),
            (None, None) => Err(CmdError::input("`item` (an accessory or terminal type) or `jumper_bar` is required.")),
            (Some(w), None) => {
                if let Some(p) = StripPart::parse(w) {
                    return Ok(Slot::Part(p));
                }
                if let Some(t) = tt::by_word(w) {
                    return Ok(Slot::Type(t));
                }
                let words: Vec<&str> = <StripPart as Word>::WORDS.to_vec();
                Err(CmdError::refused(format!(
                    "\"{}\" is no strip part. Write {}, or a terminal type ({}).",
                    w.chars().take(24).collect::<String>(),
                    words.join(", "),
                    tt::TYPE_WORDS.join(", ")
                )))
            }
        }
    }

    /// In words: `end stop`, `x3 terminal`, `jumper bar 2`.
    pub fn words(&self) -> String {
        match self {
            Slot::Part(p) => ecad_model::naming::words::Word::word(*p).replace('_', " "),
            Slot::Type(t) => format!("{} terminal", t.type_word()),
            Slot::Jumper(n) => format!("jumper bar {n}"),
        }
    }
}

/// The slot's own line at `owner` (blank when it has none).
pub fn own(doc: &Document, owner: Owner, slot: Slot) -> PartLine {
    let defaults = &doc.settings().strips;
    let strip = |c| crate::terminal_strips::strip_of(doc, c);
    let line = match (owner, slot) {
        (Owner::Strip(c), Slot::Part(p)) => strip(c).and_then(|s| s.parts.get(&p)).cloned(),
        (Owner::Strip(c), Slot::Type(t)) if *t == *tt::feedthrough() => doc.devices().get(&c).and_then(|d| d.main.as_deref()).cloned(),
        (Owner::Strip(c), Slot::Type(t)) => strip(c).and_then(|s| s.terminal_part(tt::type_ref(t))).cloned(),
        (Owner::Strip(c), Slot::Jumper(n)) => strip(c).and_then(|s| s.jumper_bars.get(&n)).and_then(|j| j.part.clone()),
        (Owner::Project, Slot::Part(p)) => defaults.parts.get(&p).cloned(),
        (Owner::Project, Slot::Type(t)) => defaults.terminal_part(tt::type_ref(t)).cloned(),
        (Owner::Project, Slot::Jumper(_)) => None,
    };
    line.unwrap_or_default()
}

/// The line a slot falls back to: the project's (a jumper bar's own part: the strip's jumper part as read).
fn default_of(doc: &Document, c: DeviceId, slot: Slot) -> PartLine {
    match slot {
        Slot::Jumper(_) => resolved(doc, c, Slot::Part(StripPart::Jumper)),
        Slot::Part(_) | Slot::Type(_) => own(doc, Owner::Project, slot),
    }
}

/// The slot's line on strip `c` as the BOM reads it ([`ecad_model::objects::parts::PartLine::over`]).
pub fn resolved(doc: &Document, c: DeviceId, slot: Slot) -> PartLine {
    own(doc, Owner::Strip(c), slot).over(&default_of(doc, c, slot))
}

/// The fields of the slot on strip `c` that come from its default.
pub fn inherited(doc: &Document, c: DeviceId, slot: Slot) -> Vec<PartField> {
    own(doc, Owner::Strip(c), slot).inherits(&default_of(doc, c, slot))
}

/// `strip` with the slot's own line set to `line` (blank: removed).
fn put(strip: &mut TerminalStrip, slot: Slot, line: PartLine) {
    match slot {
        Slot::Part(p) => {
            if line.is_blank() {
                strip.parts.remove(&p);
            } else {
                strip.parts.insert(p, line);
            }
        }
        Slot::Type(t) => {
            let r = tt::type_ref(t);
            strip.terminal_parts.retain(|x| x.terminal_type != r);
            if !line.is_blank() {
                strip.terminal_parts.push(TypePart { terminal_type: r, part: line });
                strip.terminal_parts.sort_by_key(|x| tt::by_type_ref(x.terminal_type).map_or(usize::MAX, tt::index_of));
            }
        }
        Slot::Jumper(n) => {
            if let Some(j) = strip.jumper_bars.get_mut(&n) {
                j.part = (!line.is_blank()).then_some(line);
            }
        }
    }
}

/// The op giving the slot at `owner` the own line `line` (blank: removed), when that changes it.
///
/// # Errors
/// As [`set_ops`].
pub fn set_op(doc: &Document, owner: Owner, slot: Slot, line: PartLine) -> Result<Option<Op>, CmdError> {
    set_ops(doc, owner, vec![(slot, line)])
}

/// The one op giving each slot at `owner` its own line (blank: removed), when that changes anything.
///
/// # Errors
/// A line that is not well formed, a jumper bar the strip does not have, a jumper bar's part on the project, or
/// `owner` no strip.
pub fn set_ops(doc: &Document, owner: Owner, edits: Vec<(Slot, PartLine)>) -> Result<Option<Op>, CmdError> {
    for (slot, line) in &edits {
        if let Some(p) = line.problem() {
            return Err(CmdError::refused(format!("The {} part: {p}.", slot.words())));
        }
    }
    match owner {
        Owner::Strip(c) => {
            let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Strip))?;
            let Some(s) = d.device_type.as_strip() else {
                return Err(CmdError::refused(format!("{} is not a terminal strip.", crate::devices::tags::tag_words(doc, c))));
            };
            let mut after = d.clone();
            let mut strip = s.clone();
            for (slot, line) in edits {
                match slot {
                    // Feed-through's part is the strip's main part.
                    Slot::Type(t) if *t == *tt::feedthrough() => after.main = (!line.is_blank()).then(|| Box::new(line)),
                    Slot::Jumper(n) if !strip.jumper_bars.contains_key(&n) => {
                        return Err(CmdError::refused(format!("{} has no jumper bar {n}.", crate::devices::tags::tag_words(doc, c))));
                    }
                    _ => put(&mut strip, slot, line),
                }
            }
            after.device_type = ecad_model::DeviceType::TerminalStrip(strip);
            Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
        }
        Owner::Project => {
            let before = doc.settings().clone();
            let mut holder =
                TerminalStrip { parts: before.strips.parts.clone(), terminal_parts: before.strips.terminal_parts.clone(), ..Default::default() };
            for (slot, line) in edits {
                if let Slot::Jumper(n) = slot {
                    return Err(CmdError::refused(format!("Jumper bar {n}'s own part is its strip's; give the strip.")));
                }
                put(&mut holder, slot, line);
            }
            let mut after = before.clone();
            after.strips.parts = holder.parts;
            after.strips.terminal_parts = holder.terminal_parts;
            Ok((after != before).then_some(Op::SetProjectSettings { before, after }))
        }
    }
}

/// Every slot of strip `c`: each accessory part, each terminal type, each jumper bar's own part.
pub fn slots_of(doc: &Document, c: DeviceId) -> Vec<Slot> {
    use ecad_model::naming::words::Word;
    let mut v: Vec<Slot> = tt::TYPES.iter().map(Slot::Type).collect();
    v.extend(<StripPart as Word>::ALL.iter().copied().map(Slot::Part));
    if let Some(s) = crate::terminal_strips::strip_of(doc, c) {
        v.extend(s.jumper_bars.keys().copied().map(Slot::Jumper));
    }
    v
}

/// Every project slot: each accessory part and each terminal type.
pub fn project_slots() -> Vec<Slot> {
    use ecad_model::naming::words::Word;
    let mut v: Vec<Slot> = tt::TYPES.iter().map(Slot::Type).collect();
    v.extend(<StripPart as Word>::ALL.iter().copied().map(Slot::Part));
    v
}

/// The Device panel row of the strip's offer (written by `strip {offer}`).
pub const OFFER_ROW: &str = "strip.offer";
/// The row of its jumper bars' length (`strip {bar_length}`).
pub const BAR_LENGTH_ROW: &str = "strip.bar_length";
/// The row of its markers per card (`strip {marker_card}`).
pub const MARKER_CARD_ROW: &str = "strip.marker_card";
const PART_ROW: &str = "strippart.";
const JUMPER_ROW: &str = "jumper.";

/// The panel row of one field of a slot's part: `strippart.end_stop.maker`, `strippart.terminal_block_pe.part_number`,
/// `strippart.jumper_bar.2.maker`.
pub fn part_row(slot: Slot, field: PartField) -> String {
    use ecad_model::naming::words::Word;
    let item = match slot {
        Slot::Part(p) => p.word().to_string(),
        Slot::Type(t) => t.key_word().to_string(),
        Slot::Jumper(n) => format!("jumper_bar.{n}"),
    };
    format!("{PART_ROW}{item}.{}", field.word())
}

/// The panel row of jumper bar `n`'s positions (written by `jumper {jumper_bar, positions}`).
pub fn jumper_row(n: u32) -> String {
    format!("{JUMPER_ROW}{n}")
}

/// The slots the Device panel shows for strip `c`: each accessory, then each terminal type it offers or draws.
pub fn panel_slots(doc: &Document, c: DeviceId) -> Vec<Slot> {
    use ecad_model::naming::words::Word;
    let mut v: Vec<Slot> = <StripPart as Word>::ALL.iter().copied().map(Slot::Part).collect();
    let offered = crate::terminal_strips::offer_of(doc, c).map(|o| o.counts).unwrap_or([0; tt::TYPE_COUNT]);
    let drawn: std::collections::BTreeSet<usize> = tt::positions(doc, c).iter().map(|p| tt::index_of(p.ty)).collect();
    for (i, t) in tt::TYPES.iter().enumerate() {
        if offered.get(i).is_some_and(|n| *n > 0) || drawn.contains(&i) {
            v.push(Slot::Type(t));
        }
    }
    v
}

/// The command line a strip's panel row writes, for the rows this module keys (none for another key).
pub fn edit_line(c: DeviceId, key: &str, value: Option<&str>) -> Option<String> {
    use crate::commands::request::line;
    use crate::terminal_strips::commands::accessories::{Jumper, JumperBarParam, JumperParams, WordsParam};
    use crate::terminal_strips::commands::strip::{Strip, StripParams, Strippart, StrippartParams};
    use ecad_model::naming::words::Word;
    let v = value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let number = |v: &Option<String>| -> Option<Option<u32>> {
        match v {
            None => Some(None),
            Some(t) => t.parse().ok().map(Some),
        }
    };
    let strip = || StripParams { strip: Some(c), ..StripParams::default() };
    match key {
        OFFER_ROW => return line::<Strip>(&StripParams { offer: Some(v), ..strip() }).ok(),
        BAR_LENGTH_ROW => return line::<Strip>(&StripParams { bar_length: Some(number(&v)?), ..strip() }).ok(),
        MARKER_CARD_ROW => return line::<Strip>(&StripParams { marker_card: Some(number(&v)?), ..strip() }).ok(),
        _ => {}
    }
    if let Some(n) = key.strip_prefix(JUMPER_ROW).and_then(|n| n.parse::<u64>().ok()) {
        let p = JumperParams {
            jumper_bar: Some(JumperBarParam { strip: Some(c), n: Some(n) }),
            positions: v.map(WordsParam::Text),
            delete: value.is_none_or(|t| t.trim().is_empty()).then_some(true),
            ..JumperParams::default()
        };
        return line::<Jumper>(&p).ok();
    }
    let (item, field) = key.strip_prefix(PART_ROW)?.rsplit_once('.')?;
    let field = PartField::parse(field)?;
    let mut p = StrippartParams { strip: Some(c), ..StrippartParams::default() };
    match item.strip_prefix("jumper_bar.").map(str::parse::<u32>) {
        Some(n) => p.jumper_bar = Some(n.ok()?),
        None => p.item = Some(item.to_string()),
    }
    match field {
        PartField::Maker => p.maker = Some(v),
        PartField::PartNumber => p.part_number = Some(v),
        PartField::Supplier => p.supplier = Some(v),
        PartField::OrderCode => p.order_code = Some(v),
        PartField::Description => p.description = Some(v),
        PartField::Pack => p.pack = Some(v),
        PartField::OnBom => p.on_bom = Some(v.as_deref().and_then(ecad_model::naming::words::Word::parse)),
        PartField::Quantity | PartField::Unit | PartField::StockLength => return None,
    }
    line::<Strippart>(&p).ok()
}

/// What to write instead, when `key` is one of the free-text keys strip data once had (`setprop` refuses them all).
pub fn moved_key(key: &str) -> Option<&'static str> {
    let k = key.trim();
    let starts = |p: &[&str]| p.iter().any(|x| k.starts_with(x));
    if k == "terminal_blocks" {
        Some("A strip's offer is written with `strip {strip, offer}`.")
    } else if starts(&["jumper_bar."]) {
        Some("Jumper bars are written with `jumper`, and their parts with `strippart {strip, jumper_bar}`.")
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
        "part_number.terminal_block",
        "maker.terminal_block",
        "description.terminal_block",
        "article_number.terminal_block",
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

/// Whether a change of the project's strip defaults from `before` to `after` changes what strip `c` reads: a part
/// it buys (an accessory it has placed, a jumper part when it has jumper bars, one of `types`, the terminal types it
/// has) that takes a field from the default, or a size it uses and has none of its own of.
pub fn defaults_reach<'a>(
    doc: &Document, c: DeviceId, types: impl IntoIterator<Item = &'a BlockType>, before: &ecad_model::objects::devices::StripDefaults,
    after: &ecad_model::objects::devices::StripDefaults,
) -> bool {
    let Some(d) = doc.devices().get(&c) else { return false };
    let Some(s) = d.device_type.as_strip() else { return false };
    let blank = PartLine::default();
    let differs =
        |own: &PartLine, b: Option<&PartLine>, a: Option<&PartLine>| b != a && own.over(b.unwrap_or(&blank)) != own.over(a.unwrap_or(&blank));
    let mut used: std::collections::BTreeSet<StripPart> = std::collections::BTreeSet::new();
    for g in s.items.iter().filter_map(|i| i.as_accessory()).map(|a| a.item) {
        // An end plate is bought as the PE end plate after a PE position: either may be read.
        used.insert(StripPart::of_gap(g, false));
        used.insert(StripPart::of_gap(g, true));
    }
    let marked = s.blocks().any(|(_, b)| b.marker);
    if marked {
        used.insert(StripPart::Marker);
    }
    if !s.jumper_bars.is_empty() {
        used.insert(StripPart::Jumper);
    }
    let parts = used.iter().any(|p| differs(s.parts.get(p).unwrap_or(&blank), before.parts.get(p), after.parts.get(p)));
    let types = types.into_iter().any(|t| {
        let r = tt::type_ref(t);
        let own = if *t == *tt::feedthrough() { d.main.as_deref() } else { s.terminal_part(r) };
        differs(own.unwrap_or(&blank), before.terminal_part(r), after.terminal_part(r))
    });
    let bar = !s.jumper_bars.is_empty() && s.bar_length.is_none() && before.bar_length != after.bar_length;
    let card = marked && s.marker_card.is_none() && before.marker_card != after.marker_card;
    parts || types || bar || card
}
