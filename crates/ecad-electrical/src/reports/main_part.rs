//! An accessory made a device's main part, the main part taking its place among the accessories, in one step.

use ecad_model::objects::loose_part::{MAX_QTY_MILLI, Qty};
use ecad_model::objects::parts::{Accessory, PartLine};
use ecad_model::{Device, DeviceId, Document, Noun};

use crate::error::CmdError;

/// What the change did, for the command's answer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Swapped {
    pub after: Device,
    /// Whether the old main part is now part line `line`; else that line is gone, as there was no main part.
    pub kept: bool,
    /// What only an accessory has, and the new main part therefore lost, by its shown name.
    pub lost: Vec<&'static str>,
}

/// Device `c` with its accessory `line` (1 for the first) as its main part. The old main part takes that place in the list,
/// so the same call on the same line puts both back; one with no words of its own takes the device's description, which is
/// what the BOM called it. An accessory counted per fuse or position keeps the quantity it had in all.
///
/// # Errors
/// No such device or line; a terminal strip, whose main part is its terminals; a quantity in all that one line cannot hold.
pub(crate) fn planned(doc: &Document, c: DeviceId, line: u8) -> Result<Swapped, CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Device))?;
    let tag = crate::devices::tags::tag_words(doc, c);
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        return Err(CmdError::refused(format!("{tag} is a terminal strip: its terminals are its main part.")));
    }
    node_takes_no_part(doc, c)?;
    let at = usize::from(line).checked_sub(1);
    let mut after = d.clone();
    let slot = at.and_then(|i| after.accessories.get_mut(i)).ok_or_else(|| CmdError::refused(format!("{tag} has no part line {line}.")))?;
    let old = d.main.as_deref().filter(|m| m.is_bought() || m.description.is_some() || !m.contacts.is_empty()).map(|m| {
        let words = || d.description.as_ref().and_then(|t| t.as_str().parse().ok());
        Accessory::of(PartLine { description: m.description.clone().or_else(words), ..m.clone() })
    });
    let kept = old.is_some();
    let new = match old {
        Some(old) => std::mem::replace(slot, old),
        None => after.accessories.remove(usize::from(line) - 1),
    };
    let mut main = new.line;
    if !new.applies_to.is_empty() {
        let all = u64::try_from(new.applies_to.len()).ok().and_then(|n| main.count().0.checked_mul(n)).filter(|q| *q <= MAX_QTY_MILLI);
        main.qty = Some(all.map(Qty).ok_or_else(|| CmdError::refused("Together they are more than 9999, the most one line holds."))?);
    }
    let had = [(new.part_type.is_some(), "Part type"), (new.kit.is_some(), "Kit"), (!new.applies_to.is_empty(), "For"), (new.half.is_some(), "Half")];
    after.main = Some(Box::new(main));
    Ok(Swapped { after, kept, lost: had.into_iter().filter(|(has, _)| *has).map(|(_, name)| name).collect() })
}

/// Refuses a part for a node, which is a collection of slots and is not bought.
///
/// # Errors
/// `c` is a PLC node.
pub(crate) fn node_takes_no_part(doc: &Document, c: DeviceId) -> Result<(), CmdError> {
    if crate::plc::edit::node_of(doc, c).is_none() {
        return Ok(());
    }
    let who = crate::devices::tags::tag_words(doc, c);
    Err(CmdError::refused(format!("{who} is a PLC node, which has no part of its own. Set the part on the slot: the CPU, the coupler or the I/O.")))
}
