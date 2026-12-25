//! The parts of a device merged into another.
//!
//! # Semantics
//! - A merge says that two devices are one, so what both of them name is one thing to buy: one line, with the larger count.
//! - Whatever only one of them names is still bought. The device that stays keeps its main part, and takes the other's only
//!   when it has none; a second main part, or a second part for a connector half, becomes an accessory line, which a person
//!   can delete.
//! - A terminal strip's main part is what its feed-through terminals are bought as, one each. So the part of any other device
//!   that joins a strip is always an accessory of it, unless the strip's terminals are that very part.
//! - A part or line of a connector that draws one half is that half's when the two halves come together.

use ecad_model::objects::loose_part::ItemUnit;
use ecad_model::objects::parts::{Accessory, Half, MAX_ACCESSORIES, OnBom, PartLine};

use super::*;

/// The two devices as they were, and what a connector's halves say.
pub(super) struct Sides<'a> {
    /// The device merged away, and how it is named.
    pub(super) theirs: &'a Device,
    pub(super) from: String,
    /// How the device that stays is named.
    pub(super) who: String,
    /// The one half each draws (the one that stays, the one merged away), when two connectors become one that mates.
    pub(super) halves: Option<[Option<Half>; 2]>,
}

fn low(v: Option<&str>) -> String {
    v.unwrap_or_default().trim().to_lowercase()
}

/// Whether both give the same text, or one of them gives none.
fn agree(a: Option<&str>, b: Option<&str>) -> bool {
    let (a, b) = (low(a), low(b));
    a.is_empty() || b.is_empty() || a == b
}

/// Whether two lines name one thing to buy: one manufacturer part number, or one supplier part number where neither has
/// the other, counted alike and listed in one place. Two lengths to cut are the same only when they are as long.
pub(super) fn is_same(a: &PartLine, b: &PartLine) -> bool {
    let named = match (a.part_number(), b.part_number()) {
        (Some(x), Some(y)) => low(Some(x)) == low(Some(y)),
        (None, None) => a.order_code().is_some() && low(a.order_code()) == low(b.order_code()) && agree(a.supplier(), b.supplier()),
        (Some(_), None) | (None, Some(_)) => false,
    };
    named
        && agree(a.maker(), b.maker())
        && a.counted_in() == b.counted_in()
        && (a.counted_in() == ItemUnit::Pcs || a.count() == b.count())
        && a.on_bom.unwrap_or(OnBom::Listed) == b.on_bom.unwrap_or(OnBom::Listed)
}

/// Whether two accessories are one: the same thing to buy, for the same use.
fn same_use(a: &Accessory, b: &Accessory) -> bool {
    is_same(&a.line, &b.line)
        && (a.half, &a.kit, &a.applies_to) == (b.half, &b.kit, &b.applies_to)
        && (a.part_type.is_none() || b.part_type.is_none() || a.part_type == b.part_type)
}

/// `ours` and `theirs` as one line, blanks filled from `theirs`; and what `theirs` gave differently, in words.
fn one_line(ours: &PartLine, theirs: &PartLine) -> (PartLine, Vec<String>) {
    let mut line = ours.over(theirs);
    line.quantity = Some(ours.count().max(theirs.count()));
    let lost = not_kept(&line, theirs);
    (line, lost)
}

/// What `theirs` gave that `line`, which stands for it, says differently, in words.
pub(super) fn not_kept(line: &PartLine, theirs: &PartLine) -> Vec<String> {
    let text = |l: &PartLine| l.description.as_ref().map(ToString::to_string);
    let packs = |l: &PartLine| (!l.packs.is_empty()).then(|| l.packs.to_string());
    let length = |l: &PartLine| l.stock_length.map(|q| q.to_string());
    let lost = [
        ("Supplier", line.supplier().map(str::to_string), theirs.supplier().map(str::to_string)),
        ("Supplier Part No", line.order_code().map(str::to_string), theirs.order_code().map(str::to_string)),
        ("Description", text(line), text(theirs)),
        ("Pack size", packs(line), packs(theirs)),
        ("Stock length", length(line), length(theirs)),
        ("Contacts", line.text("contacts"), theirs.text("contacts")),
    ];
    let lost = lost.into_iter().filter(|(_, kept, had)| !agree(kept.as_deref(), had.as_deref()));
    lost.filter_map(|(name, _, had)| Some(format!("{name} {}", had?))).collect()
}

/// What a line is called in the answer: its part number, else its supplier's, else its words.
pub(super) fn name(l: &PartLine) -> String {
    let description = l.description.as_ref().map(|t| t.as_str());
    l.part_number().or(l.order_code()).or(description).or(l.maker()).or(l.supplier()).unwrap_or("a part with no number").to_string()
}

/// Device `d`'s main part as a line that is listed where the BOM listed it.
fn main_line(d: &Device) -> Option<PartLine> {
    let mut line = d.main.as_deref()?.clone();
    if line.on_bom.is_none() {
        line.on_bom = Some(crate::reports::bom::main_on_bom(d)).filter(|on| *on != OnBom::Listed);
    }
    Some(line)
}

/// Gives `after`, the device that stays, the parts of the one merged away; what a person should know of it, in sentences.
///
/// # Errors
/// More accessories together than one device holds.
pub(super) fn take(after: &mut Device, sides: &Sides<'_>) -> Result<Vec<String>, CmdError> {
    let Sides { theirs, from, who, halves } = sides;
    let [our_half, their_half] = halves.unwrap_or_default();
    let mut said = Vec::new();
    let mut bring: Vec<Accessory> = Vec::new();
    // Their main part. A strip's is its feed-through terminals' (`strips`).
    if let Some(line) = main_line(theirs).filter(|_| theirs.device_type.as_strip().is_none()) {
        let strip = after.device_type.as_strip().is_some();
        let mut accessory = |line: &PartLine| {
            let description = line.description.clone();
            let words = || theirs.description.as_ref().and_then(|t| ecad_model::objects::parts::PartDescription::new(t.as_str()).ok());
            let line =
                PartLine { quantity: Some(line.count()), unit: Some(line.counted_in()), description: description.or_else(words), ..line.clone() };
            bring.push(Accessory { half: their_half, ..Accessory::of(line) });
        };
        match main_line(after) {
            Some(ours) if strip && ours.is_bought() && is_same(&ours, &line) => {
                said.push(format!("Both had {}: {who} buys it for its terminals.", name(&ours)));
            }
            _ if strip => {
                if line.is_bought() {
                    said.push(format!("{from}'s {} is now an accessory of {who}: delete it if it is not needed.", name(&line)));
                    accessory(&line);
                }
            }
            Some(ours) if ours.is_bought() => {
                if is_same(&ours, &line) {
                    let (both, lost) = one_line(&ours, &line);
                    said.push(once(&both, from, &lost));
                    after.main = Some(Box::new(both));
                } else if line.is_bought() {
                    said.push(format!(
                        "{who} keeps its main part {}; {from}'s {} is now an accessory: delete it if it is not needed.",
                        name(&ours),
                        name(&line)
                    ));
                    accessory(&line);
                }
            }
            ours => {
                if line.is_bought() {
                    said.push(format!("{who} had no part and takes {}.", name(&line)));
                }
                let words = ours.unwrap_or_default();
                let contacts = if line.contacts.is_empty() { words.contacts } else { line.contacts.clone() };
                after.main = Some(Box::new(PartLine { description: line.description.clone().or(words.description), contacts, ..line }));
            }
        }
    }
    // The parts of its halves that found no place on a half of the one that stays.
    if let Some(x) = theirs.device_type.as_connector() {
        for (plug, half) in [(false, Half::Socket), (true, Half::Plug)] {
            let line = x.half(plug).clone();
            let ours = after.device_type.as_connector().filter(|_| halves.is_some()).map(|x| x.half(plug));
            if line.is_bought() && !ours.is_some_and(|o| is_same(o, &line)) {
                said.push(format!("{from}'s {} is now an accessory: delete it if it is not needed.", name(&line)));
                bring.push(Accessory { half: halves.is_some().then_some(half), ..Accessory::of(line) });
            }
        }
    }
    // A line that named no half was its first half's, which the other connector may now draw.
    if our_half != their_half {
        for a in &mut after.accessories {
            a.half = a.half.or(our_half);
        }
    }
    bring.extend(theirs.accessories.iter().map(|a| Accessory { half: a.half.or(their_half), ..a.clone() }));
    // Each line of ours is one of theirs once: two lines of one part stay two.
    let mut unmatched: Vec<usize> = (0..after.accessories.len()).collect();
    for a in bring {
        let at = unmatched.iter().position(|i| after.accessories.get(*i).is_some_and(|o| same_use(o, &a)));
        match at.map(|i| unmatched.remove(i)).and_then(|i| after.accessories.get_mut(i)) {
            Some(ours) => {
                let (both, lost) = one_line(&ours.line, &a.line);
                said.push(once(&both, from, &lost));
                ours.line = both;
                ours.part_type = ours.part_type.take().or(a.part_type);
            }
            None => after.accessories.push(a),
        }
    }
    crate::references::devices::parse::parts_fit(after, who)?;
    if after.accessories.len() > MAX_ACCESSORIES {
        return Err(CmdError::refused(format!(
            "{who} and {from} have {} accessories together; a device holds {MAX_ACCESSORIES}.",
            after.accessories.len()
        )));
    }
    Ok(said)
}

fn once(line: &PartLine, from: &str, lost: &[String]) -> String {
    let said = format!("Both had {}: it is listed once, quantity {}.", name(line), line.count());
    if lost.is_empty() { said } else { format!("{said} Not kept from {from}: {}.", lost.join(", ")) }
}
