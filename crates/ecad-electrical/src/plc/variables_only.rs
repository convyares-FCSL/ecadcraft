//! Which changes only say which variable of its program each PLC channel is. That is what the drawing says to a program, and no part of the
//! circuit, so a circuit that is being tried takes such a change.

use ecad_model::objects::devices::DeviceType;
use ecad_model::{Device, Op};

/// Whether `ops` change the variables of PLC channels, and nothing besides.
pub fn changes_only_variables(ops: &[Op]) -> bool {
    let is_so = |op: &Op| matches!(op, Op::ModifyDevice { before, after, .. } if nameless(before) == nameless(after));
    !ops.is_empty() && ops.iter().all(is_so)
}

/// `device` as if its channels had no variables.
fn nameless(device: &Device) -> Device {
    let mut device = device.clone();
    if let DeviceType::PlcSlot(slot) = &mut device.device_type {
        for group in &mut slot.groups {
            group.channels.values_mut().for_each(|channel| channel.plc_variable = None);
            // A channel with nothing of its own is not listed.
            group.channels.retain(|_, channel| !channel.is_empty());
        }
    }
    device
}
