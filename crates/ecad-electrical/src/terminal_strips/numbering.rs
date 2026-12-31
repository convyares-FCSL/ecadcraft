//! How a strip's terminal blocks number the wires through them: the `setprop` keys `numbering` (the strip's) and
//! `numbering.<position>` (a position's own). A new-number block gives the new number to the wires on its second clamp.
//!
//! The split itself is the numbering pass's ([`ecad_model::connectivity::wiring::units`]); this module only writes
//! the strip's fields.

use std::collections::BTreeSet;

use ecad_model::naming::words::Word;
use ecad_model::objects::devices::{DeviceType, TerminalNumbering};
use ecad_model::{Document, ObjectRef, Op};

use crate::CmdError;
use crate::terminal_strips::Offer;

/// The strip's numbering.
pub const NUMBERING_KEY: &str = "numbering";
/// A position's own numbering: `numbering.<position>`.
pub const NUMBERING_PREFIX: &str = "numbering.";
/// The word that gives a position the strip's numbering again.
pub const AS_STRIP: &str = "as_strip";

/// Whether `key` is one of this module's keys.
pub fn is_key(key: &str) -> bool {
    key == NUMBERING_KEY || key.starts_with(NUMBERING_PREFIX)
}

/// The `ModifyDevice` setting strip `o`'s `key` to `value` (`pass_through`, `new_number`); empty
/// clears it back to the default (a position back to the strip's, as [`AS_STRIP`] does). `None` when nothing changes.
///
/// # Errors
/// A word the key does not take, or a position the strip does not have, in words.
pub(crate) fn value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let ObjectRef::Device(c) = o else { return Err(CmdError::NotFound(ecad_model::Noun::Object)) };
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let DeviceType::TerminalStrip(s) = &d.device_type else { return Err(CmdError::refused("Only a terminal strip numbers its blocks.")) };
    let mut s = s.clone();
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let numbering = |v: &str| {
        <TerminalNumbering as Word>::parse(v)
            .ok_or_else(|| CmdError::refused(format!("Numbering is {}, not {v:?}.", <TerminalNumbering as Word>::WORDS.join(" or "))))
    };
    match key.strip_prefix(NUMBERING_PREFIX) {
        Some(p) => {
            let held = doc.connection_points_of(c).any(|(_, t)| t.label.as_ref().is_some_and(|l| l.as_str() == p));
            let own = v.filter(|v| *v != AS_STRIP).map(numbering).transpose()?;
            match s.block_mut(p).filter(|_| held) {
                Some(b) => b.numbering = own,
                None => return Err(CmdError::refused(format!("This strip has no position {p:?}."))),
            }
        }
        None => s.numbering = v.map(numbering).transpose()?.unwrap_or_default(),
    }
    let after = ecad_model::Device { device_type: DeviceType::TerminalStrip(s), ..d.clone() };
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// The terminal blocks on a strip's rail, in rail order, each with its type: what a spare keeps its number or name and its
/// type by ([`spare_positions`]).
pub(crate) fn listed(
    strip: &ecad_model::objects::devices::TerminalStrip,
) -> Vec<(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)> {
    strip.blocks().filter_map(|(_, b)| Some((b.label.as_str(), crate::terminal_strips::terminal_blocks::by_type_ref(b.terminal_type)?))).collect()
}

/// The spare positions offer `off` gives a strip whose drawn positions are `drawn` (label and type), per type in the
/// offer's order. One on the rail already (`listed`) keeps its number or name while the offer has one of its type left, the
/// first on the rail first. The rest are given the lowest free numbers, type by type (feed-through first). An offer with no
/// type codes gives its new PE spares after the last drawn PE terminal, or last while none is drawn.
pub(crate) fn spare_positions(
    off: &Offer, drawn: &[(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)],
    listed: &[(&str, &'static crate::terminal_strips::terminal_blocks::BlockType)],
) -> Vec<(String, &'static crate::terminal_strips::terminal_blocks::BlockType)> {
    use crate::terminal_strips::terminal_blocks as tt;
    let mut taken: BTreeSet<&str> = drawn.iter().map(|(l, _)| *l).collect();
    let of_type = |ty: &tt::BlockType| drawn.iter().filter(|(_, t)| std::ptr::eq(*t, ty)).count();
    let (ft, pe) = (tt::feedthrough(), tt::by_key(crate::symbols::StarterKey::TerminalBlockPe).unwrap_or_else(tt::feedthrough));
    let together = off.counts_together(drawn.iter().map(|(_, t)| *t));
    let mut want: Vec<(&'static tt::BlockType, usize)> = if together {
        let spare = (off.positions as usize).saturating_sub(drawn.len());
        let of_pe = (off.pe as usize).saturating_sub(of_type(pe)).min(spare);
        vec![(ft, spare - of_pe), (pe, of_pe)]
    } else {
        tt::TYPES.iter().map(|ty| (ty, (off.of(ty) as usize).saturating_sub(of_type(ty)))).collect()
    };
    let mut out = Vec::with_capacity(want.iter().map(|(_, n)| n).sum());
    for (label, ty) in listed {
        if let Some((_, left)) = want.iter_mut().find(|(t, left)| *left > 0 && std::ptr::eq(*t, *ty))
            && taken.insert(label)
        {
            *left -= 1;
            out.push(((*label).to_string(), *ty));
        }
    }
    let new: Vec<u32> = (1..).filter(|n: &u32| !taken.contains(n.to_string().as_str())).take(want.iter().map(|(_, n)| n).sum()).collect();
    if together {
        let of_pe = want.get(1).map_or(0, |(_, n)| *n);
        let last_pe = drawn.iter().filter(|(_, t)| std::ptr::eq(*t, pe)).filter_map(|(l, _)| l.parse::<u32>().ok()).max().unwrap_or(0);
        let pe_set: BTreeSet<u32> = {
            let after = new.iter().filter(|n| last_pe > 0 && **n > last_pe);
            let mut set = BTreeSet::new();
            for n in after.chain(new.iter().rev()) {
                if set.len() >= of_pe {
                    break;
                }
                set.insert(*n);
            }
            set
        };
        out.extend(new.into_iter().map(|n| (n.to_string(), if pe_set.contains(&n) { pe } else { ft })));
    } else {
        let given = want.into_iter().flat_map(|(ty, left)| std::iter::repeat_n(ty, left));
        out.extend(new.into_iter().map(|n| n.to_string()).zip(given));
    }
    out.sort_by_key(|(_, ty)| tt::index_of(ty));
    out
}
