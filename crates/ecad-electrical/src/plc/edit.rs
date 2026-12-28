//! Changing a PLC device's typed data inside a transaction being built: every
//! change of a node's or slot's fields is one [`Op::ModifyDevice`] recording the whole device
//! before and after.
//!
//! # Semantics
//! - [`current`] is the device as the ops built so far leave it, so a later change's `before` is
//!   always what the store will hold when it applies.
//! - [`modify`] adds the change: into the device's own `CreateDevice` or `ModifyDevice` when that
//!   is the last op changing its record, else as a new `ModifyDevice`. Nothing is added when
//!   nothing changes.
//!
//! Excludes: what a change means (the commands and `setprop` rows decide that).

use ecad_model::{Device, DeviceId, DeviceType, Document, ObjectRef, Op};

use ecad_model::objects::plc::{PlcNode, PlcSlot};

/// Whether `op` changes device `c`'s record.
fn changes(op: &Op, c: DeviceId) -> bool {
    match op {
        Op::CreateDevice { id, .. } | Op::DeleteDevice { id, .. } | Op::ModifyDevice { id, .. } | Op::SetDeviceDefinition { id, .. } => *id == c,
        Op::SetProperty { object: ObjectRef::Device(x), .. } => *x == c,
        _ => false,
    }
}

/// Device `c` as `doc` with `ops` applied would hold it; `None` when it does not exist then.
pub fn current(doc: &Document, ops: &[Op], c: DeviceId) -> Option<Device> {
    let mut d = doc.devices().get(&c).cloned();
    for op in ops.iter().filter(|op| changes(op, c)) {
        match op {
            Op::CreateDevice { device, .. } => d = Some(device.clone()),
            Op::DeleteDevice { .. } => d = None,
            Op::ModifyDevice { after, .. } => d = Some(after.clone()),
            Op::SetDeviceDefinition { after, .. } => {
                if let Some(x) = d.as_mut() {
                    x.definition = *after;
                }
            }
            Op::SetProperty { key, after, .. } => {
                if let Some(x) = d.as_mut() {
                    match after {
                        Some(v) => x.properties.insert(key.clone(), v.clone()),
                        None => x.properties.remove(key),
                    };
                }
            }
            _ => {}
        }
    }
    d
}

/// Change device `c`'s type data with `f`, adding the change to `ops`. `false` when `c` does not
/// exist (as `ops` leave it).
pub fn modify(doc: &Document, ops: &mut Vec<Op>, c: DeviceId, f: impl FnOnce(&mut DeviceType)) -> bool {
    let Some(before) = current(doc, ops, c) else { return false };
    let mut after = before.clone();
    f(&mut after.device_type);
    if after == before {
        return true;
    }
    match ops.iter_mut().rev().find(|op| changes(op, c)) {
        Some(Op::CreateDevice { device, .. }) => *device = after,
        Some(Op::ModifyDevice { before: b, after: a, .. }) => {
            if *b == after {
                // Back where it was: the change undoes itself.
                if let Some(i) = ops.iter().rposition(|op| changes(op, c)) {
                    ops.remove(i);
                }
            } else {
                *a = after;
            }
        }
        _ => ops.push(Op::ModifyDevice { id: c, before, after }),
    }
    true
}

/// Change slot `c`'s data with `f`; `false` when `c` is not a slot.
pub fn slot(doc: &Document, ops: &mut Vec<Op>, c: DeviceId, f: impl FnOnce(&mut PlcSlot)) -> bool {
    if !current(doc, ops, c).is_some_and(|d| matches!(d.device_type, DeviceType::PlcSlot(_))) {
        return false;
    }
    modify(doc, ops, c, |t| {
        if let DeviceType::PlcSlot(m) = t {
            f(m);
        }
    })
}

/// Change node `c`'s data with `f`; `false` when `c` is not a node.
pub fn node(doc: &Document, ops: &mut Vec<Op>, c: DeviceId, f: impl FnOnce(&mut PlcNode)) -> bool {
    if !current(doc, ops, c).is_some_and(|d| matches!(d.device_type, DeviceType::PlcNode(_))) {
        return false;
    }
    modify(doc, ops, c, |t| {
        if let DeviceType::PlcNode(r) = t {
            f(r);
        }
    })
}

/// Device `c`'s slot data, if it is a slot.
pub fn slot_of(doc: &Document, c: DeviceId) -> Option<&PlcSlot> {
    match &doc.devices().get(&c)?.device_type {
        DeviceType::PlcSlot(m) => Some(m),
        _ => None,
    }
}

/// Device `c`'s node data, if it is a node.
pub fn node_of(doc: &Document, c: DeviceId) -> Option<&PlcNode> {
    match &doc.devices().get(&c)?.device_type {
        DeviceType::PlcNode(r) => Some(r),
        _ => None,
    }
}
