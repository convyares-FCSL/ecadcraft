//! A device's typed rating: reading its rating text into its group's fields with the model's
//! reader (`ecad_model::objects::devices::reading`, one reader for every group, a value to a field
//! by the field's type), keeping text that is no rating as the device's note, and the rating line
//! the drawing shows. Used by `setprop` (the UI, the CLI and MCP alike) and by a symbol's default
//! rating; a fuse bank's fuses and a strip's fuse positions are read one fuse at a time
//! ([`with_output_rating`], [`with_position_rating`]).
//!
//! # Semantics
//! - Text that reads as the group's rating fills its fields: `B16` on an MCB is curve B, 16 A.
//! - Ambiguous text is asked about, never guessed; values the device does not have are refused;
//!   both come back as a refusal naming the device.
//! - Text with a word that is no rating at all goes to the device's note with the typed fields
//!   left empty, so nothing typed is lost.
//! - The datasheet fields are set one at a time (`rating.<word>`) and kept when the rating text
//!   changes.
//! - The rating line on the drawing ([`fn@line`]) shows the fields the group's template names
//!   (`rating.template.<group>`, by default the plate and design fields), in its order; answers
//!   and the stored text keep every field.
//!
//! This module excludes the checks on a rating (the Checks rows read only the typed fields).
#![deny(clippy::wildcard_enum_match_arm)]
// Rating text is typed or imported: no indexing or slicing that can panic.
#![deny(clippy::indexing_slicing)]

use ecad_model::Device;
use ecad_model::objects::devices::reading::{Reading, read, read_fuse};
use ecad_model::objects::devices::{BlockFunction, DeviceType, FieldSource, PowerSupply, Protection, ProtectionKind, RatingNote};

use crate::error::CmdError;

pub mod dataset;
pub mod parse;

// ---------------------------------------------------------------- on a device

/// What `text` sets on a device of type `t`: its typed rating, or the note (`None` clears both).
/// The text gives the nameplate and design fields; the datasheet fields are set one at a time
/// (`rating.<word>`) and kept.
///
/// # Errors
/// Ambiguous or refused text, in words naming `who` and what is missing; a fuse bank's own rating
/// (its ratings are per fuse).
pub fn rated(t: &DeviceType, who: &str, text: Option<&str>) -> Result<(DeviceType, Option<RatingNote>), CmdError> {
    let (mut new, note) = read_rated(t, who, text)?;
    // What a protector's channels are set to is kept when the text gives none.
    if let (DeviceType::Protection(Protection::ElectronicProtector(old)), DeviceType::Protection(Protection::ElectronicProtector(p))) = (t, &mut new)
        && text.is_some_and(|x| !x.trim().is_empty())
        && p.settings.is_empty()
    {
        p.settings = old.settings.clone();
    }
    for f in t.group().rating_fields().iter().filter(|f| f.source == FieldSource::Datasheet) {
        // The same group's own field: it is either written or not on this kind.
        let _ = (f.set)(&mut new, (f.get)(t).as_deref());
    }
    Ok((new, note))
}

/// [`rated`] before the datasheet fields are carried over.
fn read_rated(t: &DeviceType, who: &str, text: Option<&str>) -> Result<(DeviceType, Option<RatingNote>), CmdError> {
    let text = text.map(str::trim).filter(|s| !s.is_empty());
    let note = |s: &str| RatingNote::new(s).map_err(|e| CmdError::refused(note_refusal(&e)));
    match t {
        DeviceType::Protection(p) if p.kind() == ProtectionKind::FuseBank => match text {
            None => Ok((t.clone(), None)),
            Some(_) => Err(CmdError::refused(format!("{who} is a fuse bank: its ratings are per fuse, rating.<n> (rating.1 4 A)."))),
        },
        DeviceType::Protection(_)
        | DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::PowerSupply(_)
        | DeviceType::Busbar(_) => {
            let Some(text) = text else { return Ok((t.unrated(), None)) };
            match read(t, text) {
                Reading::Rating(r) => Ok((*r, None)),
                Reading::Ask(q) => Err(CmdError::refused(format!("{who}'s rating '{text}' needs {q}"))),
                Reading::Refused(m) => Err(CmdError::refused(format!("{who}'s rating '{text}': {m}."))),
                Reading::NotARating => Ok((t.unrated(), Some(note(text)?))),
            }
        }
        // Groups with no rating of their own (a strip's are its fuse positions'): the text is the
        // note.
        DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) | DeviceType::General => {
            Ok((t.clone(), text.map(note).transpose()?))
        }
    }
}

fn note_refusal(e: &ecad_model::naming::text::TextError) -> String {
    match e {
        ecad_model::naming::text::TextError::TooLong { .. } => {
            format!("A rating that does not read is kept as a note of at most {} characters.", RatingNote::MAX)
        }
        ecad_model::naming::text::TextError::Hidden { .. } | ecad_model::naming::text::TextError::Lines => {
            "A rating is one line with no control or hidden characters.".into()
        }
        ecad_model::naming::text::TextError::Empty => "A rating is not empty.".into(),
    }
}

/// Device `d` with its rating set from `text` (`None` clears it). Its contacts and contact table
/// are not rating fields and are kept.
///
/// # Errors
/// [`rated`]'s.
pub(crate) fn with_rating(d: &Device, who: &str, text: Option<&str>) -> Result<Device, CmdError> {
    use crate::devices::traits::DeviceKind;
    let (mut device_type, rating_note) = rated(&d.device_type, who, text)?;
    if let (Some(old), Some(new)) = (d.device_type.as_contacts(), device_type.as_contacts_mut()) {
        *new.contacts_mut() = old.contacts().clone();
    }
    if let (DeviceType::Switching(old), DeviceType::Switching(new)) = (&d.device_type, &mut device_type) {
        new.contact_table = old.contact_table;
    }
    Ok(Device { device_type, rating_note, ..d.clone() })
}

/// Fuse bank `d` with output `n`'s rating set from `text`, or an electronic circuit protector with what channel `n` is
/// set to (`None` clears it); `outputs` are the device's output labels.
///
/// # Errors
/// Neither of the two, no such output, or text that does not read as a fuse's rating or a current.
pub(crate) fn with_output_rating(
    d: &Device, who: &str, outputs: &std::collections::BTreeSet<String>, n: &str, text: Option<&str>,
) -> Result<Device, CmdError> {
    let shown: String = n.chars().take(12).collect();
    if let DeviceType::Protection(Protection::ElectronicProtector(p)) = &d.device_type {
        let mut p = p.clone();
        let text = text.map(str::trim).filter(|s| !s.is_empty());
        let channel = n.parse::<u8>().ok().filter(|_| outputs.contains(n));
        match (channel, text) {
            (Some(c), Some(t)) => {
                let mut amps = None;
                if ecad_model::objects::devices::fields::put::<ecad_model::geometry::units::Amps>(&mut amps, Some(t)).is_err() {
                    return Err(CmdError::refused(format!("{who}:{c} is set to a current, such as 4 A, not '{t}'.")));
                }
                p.settings.extend(amps.map(|a| (c, a)));
            }
            (None, Some(_)) => return Err(CmdError::refused(format!("{who} has no channel {shown}."))),
            (_, None) => p.settings.retain(|c, _| c.to_string() != n),
        }
        let device_type = DeviceType::Protection(Protection::ElectronicProtector(p));
        return match device_type.problem().filter(|_| d.device_type.problem().is_none()) {
            Some(p) => Err(CmdError::refused(format!("{who}:{shown}: {p}."))),
            None => Ok(Device { device_type, ..d.clone() }),
        };
    }
    let DeviceType::Protection(Protection::FuseBank(bank)) = &d.device_type else {
        return Err(CmdError::refused(format!("rating.{shown} is for a fuse bank's fuses; {who} is not a fuse bank.")));
    };
    let mut bank = bank.clone();
    let text = text.map(str::trim).filter(|s| !s.is_empty());
    let out = n.parse::<u8>().ok().filter(|_| outputs.contains(n));
    match (out, text) {
        (Some(o), None) => {
            bank.outputs.remove(&o);
        }
        // Clearing an output the bank no longer has (an older symbol) is always allowed.
        (None, None) => {
            if let Ok(o) = n.parse::<u8>() {
                bank.outputs.remove(&o);
            }
        }
        (None, Some(_)) => return Err(CmdError::refused(format!("{who} has no fuse {shown}."))),
        (Some(o), Some(t)) => {
            let f = read_fuse(t).map_err(|m| CmdError::refused(format!("{who}:{o}'s rating '{t}': {m}.")))?;
            bank.outputs.insert(o, f);
        }
    }
    Ok(Device { device_type: DeviceType::Protection(Protection::FuseBank(bank)), ..d.clone() })
}

/// Terminal strip `d` with fuse position `p`'s rating set from `text` (`None` clears it);
/// `fuse_positions` are the strip's fuse position labels.
///
/// # Semantics
/// The text is read as one fuse (`reading::read_fuse`); text that is no fuse rating is refused, never
/// kept as a note (a position has no note). Clearing always works, also on a position that is no
/// longer a fuse position.
///
/// # Errors
/// Not a terminal strip, not a fuse position, or text that does not read as a fuse's rating.
pub(crate) fn with_position_rating(
    d: &Device, who: &str, fuse_positions: &std::collections::BTreeSet<String>, p: &str, text: Option<&str>,
) -> Result<Device, CmdError> {
    // Capped before any lookup: only the first 12 characters are ever shown.
    let max = crate::symbols::rules::MAX_FUSE_LABEL;
    let shown: String = p.chars().take(max).collect();
    let more = if p.chars().nth(max).is_some() { "…" } else { "" };
    let DeviceType::TerminalStrip(strip) = &d.device_type else {
        return Err(CmdError::refused(format!("rating.{shown}{more} is for a strip's fuse positions; {who} is not a terminal strip.")));
    };
    let mut strip = strip.clone();
    match text.map(str::trim).filter(|s| !s.is_empty()) {
        None => {
            if let Some(ecad_model::objects::devices::TerminalBlock { function: BlockFunction::Fuse(f), .. }) = strip.block_mut(p) {
                *f = Default::default();
            }
        }
        Some(t) => {
            let not_fuse = || format!("{who}:{shown}{more} is not a fuse position; rating.<position> is the rating of a fuse position.");
            let block = strip.block_mut(p).filter(|_| fuse_positions.contains(p)).ok_or_else(|| CmdError::refused(not_fuse()))?;
            let f = read_fuse(t).map_err(|m| CmdError::refused(format!("{who}:{}'s rating '{t}': {m}.", block.label)))?;
            block.function = BlockFunction::Fuse(f);
        }
    }
    Ok(Device { device_type: DeviceType::TerminalStrip(strip), ..d.clone() })
}

/// Device `d`'s rating line on the drawing: its set fields that the project's template for its group
/// names (`rating.template.<group>`), in that order; its note when no rating field is set.
pub fn line(doc: &ecad_model::Document, d: &Device) -> Option<String> {
    let Some(entry) = crate::defaults::rating::template_entry(d.device_type.group()) else { return d.rating_shown() };
    if d.device_type.rating().is_none() {
        return d.rating_note.as_ref().map(ToString::to_string);
    }
    let text = ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project()).text();
    let words = crate::defaults::rating::template_words(d.device_type.group(), &text).unwrap_or_else(|| d.device_type.group().default_template());
    d.device_type.rating_line(&words)
}

/// The fields of [`rated_at`] on a protective device: its setting range or its current, and its curve or class.
const RATED_AT: &[&str] = &["curve", "current", "current_range", "trip_class", "class"];

/// One rating for a list: the parts of the rating line that say it (each field's word and its text, `curve B`
/// then `16 A`, or `2.5–4 A` then `class 10`), and the current it sorts by, in amperes (a range's top).
#[derive(Debug, Clone, PartialEq)]
pub struct RatedAt {
    pub parts: Vec<(&'static str, String)>,
    pub amps: Option<f64>,
}

/// What device `c`, a protective device, a switching device or a supply, is rated or set at: one [`RatedAt`], or for a fuse bank one
/// for each different fuse rating and for a protector one for each current its channels are set to. A contactor says its AC-3 current, else its thermal one; a power supply its output
/// current, else its power; a transformer its power, and sorts by its output current. Empty for any other device, and
/// when none of these is set.
pub fn rated_at(doc: &ecad_model::Document, c: ecad_model::DeviceId) -> Vec<RatedAt> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let DeviceType::PowerSupply(PowerSupply::Transformer(_)) = &d.device_type else { return rated_by_type(&d.device_type) };
    let parts: Vec<_> = d.device_type.rating_parts().into_iter().filter(|(word, _)| *word == "apparent_power").collect();
    let amps = crate::circuits::trace::amps_of(doc, c, None);
    if parts.is_empty() { Vec::new() } else { vec![RatedAt { parts, amps }] }
}

/// [`rated_at`] of a device whose type alone says it: every one but a transformer, whose current goes by its points too.
fn rated_by_type(t: &DeviceType) -> Vec<RatedAt> {
    let one = |words: &[&str], amps: Option<f64>| {
        let mut parts = t.rating_parts();
        parts.retain(|(word, _)| words.contains(word));
        Some(RatedAt { parts, amps }).filter(|r| !r.parts.is_empty()).into_iter().collect::<Vec<_>>()
    };
    let bank = match t {
        DeviceType::Protection(Protection::FuseBank(bank)) => bank,
        // Each current its channels are set to, once.
        DeviceType::Protection(Protection::ElectronicProtector(p)) => {
            let mut set: Vec<f64> = p.settings.values().map(|a| a.0).collect();
            set.sort_by(f64::total_cmp);
            set.dedup();
            let at = |a: f64| RatedAt { parts: vec![("current", ecad_model::geometry::units::Amps(a).to_string())], amps: Some(a) };
            return set.into_iter().map(at).collect();
        }
        // With a setting range typed, that says what it is set at.
        DeviceType::Protection(Protection::MotorBreaker(m)) if m.current_range.is_some() => {
            return one(&["current_range", "trip_class"], m.current_range.map(|r| r.high.0));
        }
        DeviceType::Protection(p) => return one(RATED_AT, p.rated_current(None).map(|a| a.0)),
        DeviceType::Switching(s) => {
            let word = if s.ac3_current.is_some() { "ac3_current" } else { "thermal_current" };
            return one(&[word], s.ac3_current.or(s.thermal_current).map(|a| a.0));
        }
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => {
            let word = if p.output_current.is_some() { "current" } else { "power" };
            return one(&[word], p.output_current.map(|a| a.0));
        }
        DeviceType::PowerSupply(PowerSupply::Transformer(_))
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Busbar(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::General => return Vec::new(),
    };
    let mut out: Vec<RatedAt> = Vec::new();
    for rating in bank.outputs.values() {
        let fuse = Protection::Fuse(ecad_model::objects::devices::SingleFuse { rating: rating.clone(), serves: None });
        for r in rated_by_type(&DeviceType::Protection(fuse)) {
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out
}

/// What a command that set `key` on `d` says it read: `Read: curve B, 16 A.`, or that the text
/// was kept as a note; `None` for any other key, or nothing set.
pub fn echo(d: &Device, key: &str) -> Option<String> {
    if key == ecad_model::objects::devices::RATING_KEY {
        if let Some(r) = d.device_type.rating() {
            return Some(format!("Read: {r}."));
        }
        return d.rating_note.as_ref().map(|n| {
            if d.device_type.has_rating_fields() {
                format!("'{n}' is not a rating ECAD reads; kept as a note (the device has no rating).")
            } else {
                format!("Kept as a note: {n}.")
            }
        });
    }
    let rest = key.strip_prefix(ecad_model::objects::devices::RATING_OF_PREFIX)?;
    if let Some(f) = d.device_type.group().rating_field(rest) {
        return Some(match (f.get)(&d.device_type) {
            Some(v) => format!("{}: {v}.", f.label),
            None => format!("{}: not set.", f.label),
        });
    }
    d.value(key).map(|r| format!("Read: {r}."))
}
