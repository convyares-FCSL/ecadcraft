//! What goes with a device that is deleted: its symbols, its connection points, its links, the slots of a node and its place on a panel.

use std::collections::BTreeSet;

use ecad_model::{DeviceId, Document, Op, RepresentationId, Subject};

/// The `RemoveDeviceLink`s of every link naming one of the devices `ds`: deleting them goes after them.
pub(crate) fn unlink_ops(doc: &Document, ds: &std::collections::BTreeSet<DeviceId>) -> Vec<Op> {
    // A link between two of them is found from both.
    let links: std::collections::BTreeMap<_, _> = ds.iter().flat_map(|d| doc.links_of(*d)).collect();
    links.into_iter().map(|(id, l)| Op::RemoveDeviceLink { id, link: *l }).collect()
}

/// The ops deleting devices `cs` with their symbols (but those in `gone`, which the edit already
/// unlinks) and connection points; their links go and a node's slots leave it. Their routes are
/// the caller's: it frees every doomed point in one pass, so no route is edited twice. Also how many
/// slots were released.
pub(crate) fn delete_devices_ops(doc: &Document, cs: &[DeviceId], gone: &BTreeSet<RepresentationId>) -> (Vec<Op>, usize) {
    let doomed: BTreeSet<DeviceId> = cs.iter().copied().collect();
    let mut ops = unlink_ops(doc, &doomed);
    let mut released = 0;
    for c in cs {
        let Some(component) = doc.devices().get(c) else { continue };
        for (rid, r) in doc.representations_of(Subject::Device(*c)).filter(|(rid, _)| !gone.contains(rid)) {
            ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
            ops.extend(r.items.iter().filter_map(|i| doc.items().get(i).map(|item| Op::RemoveItem { id: *i, item: item.clone() })));
        }
        for (t, term) in doc.connection_points_of(*c) {
            ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
        }
        if crate::plc::edit::node_of(doc, *c).is_some() {
            let (r, n) = crate::plc::node::release_slots(doc, *c, &doomed);
            ops.extend(r);
            released += n;
            ops.extend(crate::plc::drawn_overview::remove_ops(doc, *c, gone));
        }
        ops.extend(off_the_panel(doc, *c));
        ops.push(Op::DeleteDevice { id: *c, device: component.clone() });
    }
    (ops, released)
}

/// The op that takes busbar `c`'s place on a panel with it, if it lies on one.
pub(crate) fn off_the_panel(doc: &Document, c: DeviceId) -> Option<Op> {
    crate::panel::busbar_place(doc, c).map(|(id, item)| Op::DeletePanelItem { id, item: item.clone() })
}
