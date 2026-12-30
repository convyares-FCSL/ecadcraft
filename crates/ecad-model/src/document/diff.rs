//! The ops that turn one document into another (Restore): computed from the two
//! states, so their number follows what differs, not the history between them.
//!
//! # Semantics
//! - Ops are ordinary ops with `before` values from `from`, so [`crate::Ledger::commit`] checks
//!   them as any edit. Each op's local precondition holds where it is placed: removals come
//!   first, then additions, then changes in place; pages and folders are removed and inserted at
//!   indices valid at that point. Invariants hold at the end because `to` is a valid document.
//! - An object present in both with a different value is changed in place where an op can
//!   (`ModifyItem`, `ModifyDevice`, `ModifyRepresentation`, `ModifyFolder`, `SetProperty`,
//!   `AttachEnd`), else
//!   removed and added again.
//! - Pages and folders keep the longest run already in the target's order; only the others move.
//! - Named versions are never touched (they are history). `keep_project_key` says which project
//!   properties are compared (Restore leaves the revision rows as they are now: the filter is
//!   asked about [`crate::document::project::REVISIONS_KEY`]).
//!
//! Excluded: version names; the derived index and nets (rebuilt by applying the ops).

use std::collections::{BTreeMap, BTreeSet};

use crate::document::invariant::Touched;
use crate::document::op::{ObjectRef, Op};
use crate::naming::id::{FolderId, PageId};
use crate::objects::bom::BomOrders;
use crate::objects::checks::{CheckSwitches, Ignored};
use crate::objects::fields::{FieldRules, RuleLevel};
use crate::objects::output_set::OutputSets;
use crate::objects::report::Reports;
use crate::objects::styles::{StyleCatalogue, StyleCatalogues, StyleLayer, StyleRef};
use crate::{Document, Properties, Wire};

/// `SetProperty` ops turning `a` into `b` on `object`, for the keys `keep` accepts.
fn props(object: ObjectRef, a: &Properties, b: &Properties, keep: &dyn Fn(&str) -> bool, out: &mut Vec<Op>) {
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        if !keep(k) {
            continue;
        }
        let (before, after) = (a.get(k).cloned(), b.get(k).cloned());
        if before != after {
            out.push(Op::SetProperty { object, key: k.clone(), before, after });
        }
    }
}

/// The longest common subsequence of `a` and `b` (as a set of the elements kept). Page and folder IDs are unique in
/// each order, so it is the longest increasing run of `b`-positions taken in `a`'s order: O(n log n) time and O(n)
/// memory, whatever the orders' lengths. A repeated element (only in a damaged or hostile order) counts once, at its
/// first place in each.
fn kept<T: Copy + Ord>(a: &[T], b: &[T]) -> BTreeSet<T> {
    let mut at: BTreeMap<T, usize> = BTreeMap::new();
    for (j, x) in b.iter().enumerate() {
        at.entry(*x).or_insert(j);
    }
    let mut seen = BTreeSet::new();
    // `a`'s elements that `b` holds, each once, with their place in `b`.
    let seq: Vec<(T, usize)> = a.iter().filter(|x| seen.insert(**x)).filter_map(|x| at.get(x).map(|j| (*x, *j))).collect();
    // Patience sorting: `tails[k]` is the index in `seq` of the smallest last position of an increasing run of
    // length k + 1; `prev` links each element to the one before it in its run.
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];
    for (i, &(_, pos)) in seq.iter().enumerate() {
        let k = tails.partition_point(|&t| seq.get(t).is_some_and(|&(_, p)| p < pos));
        prev[i] = k.checked_sub(1).and_then(|k| tails.get(k).copied());
        if k == tails.len() {
            tails.push(i);
        } else if let Some(t) = tails.get_mut(k) {
            *t = i;
        }
    }
    let mut out = BTreeSet::new();
    let mut cur = tails.last().copied();
    while let Some(i) = cur {
        if let Some(&(x, _)) = seq.get(i) {
            out.insert(x);
        }
        cur = prev.get(i).copied().flatten();
    }
    out
}

/// The ops that turn `from` into `to` (module docs). `keep_project_key` filters the project's
/// own properties.
pub fn ops_between(from: &Document, to: &Document, keep_project_key: &dyn Fn(&str) -> bool) -> Vec<Op> {
    ops_between_in(from, to, keep_project_key, None, true)
}

/// The IDs to compare: those of `scope` when given, else every key of either map.
fn ids<K: Ord + Copy, A, B>(a: &BTreeMap<K, A>, b: &BTreeMap<K, B>, scope: Option<&BTreeSet<K>>) -> Vec<K> {
    match scope {
        Some(s) => s.iter().copied().collect(),
        None => a.keys().chain(b.keys()).copied().collect::<BTreeSet<K>>().into_iter().collect(),
    }
}

/// [`ops_between`] over the objects `scope` names only (used by merge: its cost follows
/// the touched set, not the project). Objects outside it are assumed equal in both states. The
/// page and folder orders are compared whole when the scope says they changed; the project's
/// own properties and settings only with `project`.
pub fn ops_between_in(from: &Document, to: &Document, keep_project_key: &dyn Fn(&str) -> bool, scope: Option<&Touched>, project: bool) -> Vec<Op> {
    let all = |_: &str| true;
    let mut removes = Vec::new();
    let mut adds = Vec::new();
    let mut changes = Vec::new();

    // Cables: compared whole; a changed cable is one ModifyCable.
    for id in ids(&from.cables, &to.cables, scope.map(|s| &s.cables)) {
        match (from.cables.get(&id), to.cables.get(&id)) {
            (Some(a), Some(b)) => changes.extend(Op::modify_cable(id, a, b.clone())),
            (Some(a), None) => removes.push(Op::DeleteCable { id, cable: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateCable { id, cable: b.clone() }),
            (None, None) => {}
        }
    }
    // Wires: values, net and order change in place; a wire between other points is another wire.
    for id in ids(&from.wires, &to.wires, scope.map(|s| &s.wires)) {
        match (from.wires.get(&id), to.wires.get(&id)) {
            (Some(a), Some(b)) if !a.same_wire(b) => {
                removes.push(Op::DeleteWire { id, wire: a.clone() });
                adds.push(Op::CreateWire { id, wire: b.clone() });
            }
            (Some(a), Some(b)) => {
                props(ObjectRef::Wire(id), &a.display, &b.display, &all, &mut changes);
                let values = Wire { display: a.display.clone(), ..b.clone() };
                if values != *a {
                    changes.push(Op::ModifyWire { id, before: a.clone(), after: values });
                }
            }
            (Some(a), None) => removes.push(Op::DeleteWire { id, wire: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateWire { id, wire: b.clone() }),
            (None, None) => {}
        }
    }
    // Routes change in place.
    for id in ids(&from.routes, &to.routes, scope.map(|s| &s.routes)) {
        match (from.routes.get(&id), to.routes.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyRoute { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::RemoveRoute { id, route: a.clone() }),
            (None, Some(b)) => adds.push(Op::AddRoute { id, route: b.clone() }),
        }
    }
    // Drawing aids change in place.
    for id in ids(&from.aids, &to.aids, scope.map(|s| &s.aids)) {
        match (from.aids.get(&id), to.aids.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyAid { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteAid { id, aid: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateAid { id, aid: b.clone() }),
        }
    }
    // Loose parts change in place.
    for id in ids(&from.loose_parts, &to.loose_parts, scope.map(|s| &s.loose_parts)) {
        match (from.loose_parts.get(&id), to.loose_parts.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyLoosePart { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteLoosePart { id, part: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateLoosePart { id, part: b.clone() }),
        }
    }
    // Enclosures and panel items change in place.
    for id in ids(&from.enclosures, &to.enclosures, scope.map(|s| &s.enclosures)) {
        match (from.enclosures.get(&id), to.enclosures.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyEnclosure { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteEnclosure { id, enclosure: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateEnclosure { id, enclosure: b.clone() }),
        }
    }
    for id in ids(&from.panel_items, &to.panel_items, scope.map(|s| &s.panel_items)) {
        match (from.panel_items.get(&id), to.panel_items.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyPanelItem { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeletePanelItem { id, item: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreatePanelItem { id, item: b.clone() }),
        }
    }
    for id in ids(&from.underlays, &to.underlays, scope.map(|s| &s.underlays)) {
        match (from.underlays.get(&id), to.underlays.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyUnderlay { id, before: Box::new(a.clone()), after: Box::new(b.clone()) }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteUnderlay { id, underlay: Box::new(a.clone()) }),
            (None, Some(b)) => adds.push(Op::CreateUnderlay { id, underlay: Box::new(b.clone()) }),
        }
    }
    for id in ids(&from.images, &to.images, scope.map(|s| &s.images)) {
        match (from.images.get(&id), to.images.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyImage { id, before: Box::new(a.clone()), after: Box::new(b.clone()) }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteImage { id, image: Box::new(a.clone()) }),
            (None, Some(b)) => adds.push(Op::CreateImage { id, image: Box::new(b.clone()) }),
        }
    }
    for id in ids(&from.attachments, &to.attachments, scope.map(|s| &s.attachments)) {
        match (from.attachments.get(&id), to.attachments.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyAttachment { id, before: Box::new(a.clone()), after: Box::new(b.clone()) }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeleteAttachment { id, attachment: Box::new(a.clone()) }),
            (None, Some(b)) => adds.push(Op::CreateAttachment { id, attachment: Box::new(b.clone()) }),
        }
    }
    for id in ids(&from.placed_images, &to.placed_images, scope.map(|s| &s.placed_images)) {
        match (from.placed_images.get(&id), to.placed_images.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyPlacedImage { id, before: Box::new(a.clone()), after: Box::new(b.clone()) }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::DeletePlacedImage { id, placed: Box::new(a.clone()) }),
            (None, Some(b)) => adds.push(Op::CreatePlacedImage { id, placed: Box::new(b.clone()) }),
        }
    }
    // Representations change in place.
    for id in ids(&from.representations, &to.representations, scope.map(|s| &s.representations)) {
        match (from.representations.get(&id), to.representations.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyRepresentation { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::UnlinkRepresentation { id, rep: a.clone() }),
            (None, Some(b)) => adds.push(Op::LinkRepresentation { id, rep: b.clone() }),
        }
    }
    // Connection points: only a role changes in place; any other difference removes and adds.
    for id in ids(&from.connection_points, &to.connection_points, scope.map(|s| &s.connection_points)) {
        let (a, b) = (from.connection_points.get(&id), to.connection_points.get(&id));
        if let (Some(a), Some(b)) = (a, b)
            && a != b
            && a.same_point(b)
        {
            changes.push(Op::ModifyConnectionPoint { id, before: a.clone(), after: b.clone() });
        } else if a != b {
            if let Some(a) = a {
                removes.push(Op::RemoveConnectionPoint { id, connection_point: a.clone() });
            }
            if let Some(b) = b {
                adds.push(Op::AddConnectionPoint { id, connection_point: b.clone() });
            }
        }
    }
    // Devices: properties in place; another definition is `SetDeviceDefinition`, after the
    // definitions are embedded; another type makes it one `ModifyDevice`.
    for id in ids(&from.devices, &to.devices, scope.map(|s| &s.devices)) {
        match (from.devices.get(&id), to.devices.get(&id)) {
            (Some(a), Some(b)) if a.fields_differ(b) => {
                changes.push(Op::ModifyDevice { id, before: a.clone(), after: b.clone() });
            }
            (Some(a), Some(b)) => {
                props(ObjectRef::Device(id), &a.properties, &b.properties, &all, &mut changes);
                if a.definition != b.definition {
                    changes.push(Op::SetDeviceDefinition { id, before: a.definition, after: b.definition });
                }
            }
            (Some(a), None) => removes.push(Op::DeleteDevice { id, device: a.clone() }),
            (None, Some(b)) => adds.push(Op::CreateDevice { id, device: b.clone() }),
            (None, None) => {}
        }
    }
    // Items change in place.
    for id in ids(&from.items, &to.items, scope.map(|s| &s.items)) {
        match (from.items.get(&id), to.items.get(&id)) {
            (Some(a), Some(b)) if a != b => changes.push(Op::ModifyItem { id, before: a.clone(), after: b.clone() }),
            (Some(_), Some(_)) | (None, None) => {}
            (Some(a), None) => removes.push(Op::RemoveItem { id, item: a.clone() }),
            (None, Some(b)) => adds.push(Op::AddItem { id, item: b.clone() }),
        }
    }
    // Definitions and layers: removed and added when they differ.
    for id in ids(&from.definitions, &to.definitions, scope.map(|s| &s.definitions)) {
        let (a, b) = (from.definitions.get(&id), to.definitions.get(&id));
        if a != b {
            if let Some(a) = a {
                removes.push(Op::RemoveDefinition { id, definition: a.clone() });
            }
            if let Some(b) = b {
                adds.push(Op::EmbedDefinition { id, definition: b.clone() });
            }
        }
    }
    for id in ids(&from.layers, &to.layers, scope.map(|s| &s.layers)) {
        let (a, b) = (from.layers.get(&id), to.layers.get(&id));
        if a != b {
            if let Some(a) = a {
                removes.push(Op::RemoveLayer { id, layer: a.clone() });
            }
            if let Some(b) = b {
                adds.push(Op::AddLayer { id, layer: b.clone() });
            }
        }
    }

    // Pages: those kept in place change in place (`ModifyPage`); the others, and a page whose kind
    // changed, are removed (from the highest index down) and inserted in the target's order.
    let scoped_pages: Option<BTreeSet<PageId>> = scope.map(|s| s.pages.iter().chain(&s.page_properties).copied().collect());
    let page_changed = |p: &PageId| scoped_pages.as_ref().is_none_or(|s| s.contains(p));
    let same_kind: Vec<PageId> = from
        .page_order
        .iter()
        .copied()
        .filter(|p| !page_changed(p) || to.pages.get(p).zip(from.pages.get(p)).is_some_and(|(b, a)| a.kind == b.kind))
        .collect();
    let stay: BTreeSet<PageId> = if same_kind == to.page_order { same_kind.iter().copied().collect() } else { kept(&same_kind, &to.page_order) };
    let mut order = from.page_order.clone();
    let mut page_removes = Vec::new();
    for i in (0..order.len()).rev() {
        let id = order[i];
        if !stay.contains(&id)
            && let Some(page) = from.pages.get(&id)
        {
            page_removes.push(Op::RemovePage { id, page: page.clone(), index: i });
            order.remove(i);
        }
    }
    let mut page_adds = Vec::new();
    for (i, id) in to.page_order.iter().enumerate() {
        if stay.contains(id) {
            if page_changed(id)
                && let (Some(a), Some(b)) = (from.pages.get(id), to.pages.get(id))
                && a != b
            {
                changes.push(Op::ModifyPage { id: *id, before: a.clone(), after: b.clone() });
            }
        } else if let Some(page) = to.pages.get(id) {
            page_adds.push(Op::AddPage { id: *id, page: page.clone(), index: i });
        }
    }

    // Folders: as pages; a kept folder's name or parent changes in place.
    let present: Vec<FolderId> = from.folder_order.iter().copied().filter(|f| to.folders.contains_key(f)).collect();
    let stay: BTreeSet<FolderId> = if present == to.folder_order { present.iter().copied().collect() } else { kept(&present, &to.folder_order) };
    let mut order = from.folder_order.clone();
    let mut folder_removes = Vec::new();
    for i in (0..order.len()).rev() {
        let id = order[i];
        if !stay.contains(&id)
            && let Some(folder) = from.folders.get(&id)
        {
            folder_removes.push(Op::RemoveFolder { id, folder: folder.clone(), index: i });
            order.remove(i);
        }
    }
    let mut folder_adds = Vec::new();
    for (i, id) in to.folder_order.iter().enumerate() {
        match (stay.contains(id), from.folders.get(id), to.folders.get(id)) {
            (true, Some(a), Some(b)) if a != b => changes.push(Op::ModifyFolder { id: *id, before: a.clone(), after: b.clone() }),
            (true, _, _) => {}
            (false, _, Some(b)) => folder_adds.push(Op::AddFolder { id: *id, folder: b.clone(), index: i }),
            (false, _, None) => {}
        }
    }

    // Device links: removed before any device goes, added after every device
    // is made.
    let (mut link_removes, mut link_adds) = (Vec::new(), Vec::new());
    if project {
        for (id, l) in &from.device_links {
            if to.device_links.get(id) != Some(l) {
                link_removes.push(Op::RemoveDeviceLink { id: *id, link: *l });
            }
        }
        for (id, l) in &to.device_links {
            if from.device_links.get(id) != Some(l) {
                link_adds.push(Op::AddDeviceLink { id: *id, link: *l });
            }
        }
        ignores(&from.ignored, &to.ignored, &mut link_adds);
        orders(&from.bom_orders, &to.bom_orders, &mut link_adds);
        item_order(from, to, &mut link_adds);
        output_sets(&from.output_sets, &to.output_sets, &mut link_adds);
        reports(&from.reports, &to.reports, &mut link_adds);
    }

    // The project.
    if project {
        props(ObjectRef::Project, &from.display, &to.display, keep_project_key, &mut changes);
        // Revision rows are history: kept as they are now unless the filter accepts them.
        let mut target = to.project.clone();
        if !keep_project_key(crate::document::project::REVISIONS_KEY) {
            target.revisions = from.project.revisions.clone();
        }
        changes.extend(Op::of_project(&from.project, &target));
        if from.settings != to.settings {
            changes.push(Op::SetProjectSettings { before: from.settings.clone(), after: to.settings.clone() });
        }
        styles(from, to, &mut changes);
    }

    let mut out = Vec::with_capacity(link_removes.len() + removes.len() + adds.len() + changes.len() + link_adds.len());
    out.extend(link_removes);
    out.extend(removes);
    out.extend(page_removes);
    out.extend(folder_removes);
    out.extend(page_adds);
    out.extend(folder_adds);
    out.extend(adds);
    out.extend(changes);
    out.extend(link_adds);
    out
}

/// `SetStyle` ops turning `a`'s records into `b`'s, for `layer`.
fn style_records(layer: StyleLayer, a: &StyleCatalogues, b: &StyleCatalogues, out: &mut Vec<Op>) {
    let cats: BTreeSet<StyleCatalogue> = a.keys().chain(b.keys()).copied().collect();
    for cat in cats {
        let (ra, rb) = (a.get(&cat), b.get(&cat));
        let ids: BTreeSet<&StyleRef> = ra.into_iter().flat_map(|m| m.keys()).chain(rb.into_iter().flat_map(|m| m.keys())).collect();
        for id in ids {
            let (before, after) = (ra.and_then(|m| m.get(id)).cloned(), rb.and_then(|m| m.get(id)).cloned());
            if before != after {
                out.push(Op::SetStyle { layer, catalogue: cat, id: id.clone(), before, after });
            }
        }
    }
}

/// The standard and the style records, in an order each op's precondition holds:
/// a new standard's header before its contents, a removed one's contents before its header.
fn styles(from: &Document, to: &Document, out: &mut Vec<Op>) {
    let all = |_: &str| true;
    let empty_props = Properties::new();
    let empty_cats = StyleCatalogues::new();
    let (fs, ts) = (from.standard.as_ref(), to.standard.as_ref());
    let (fh, th) = (fs.map(|s| s.header.clone()), ts.map(|s| s.header.clone()));
    let contents = |out: &mut Vec<Op>| {
        props(ObjectRef::Standard, fs.map_or(&empty_props, |s| &s.values), ts.map_or(&empty_props, |s| &s.values), &all, out);
        style_records(StyleLayer::Standard, fs.map_or(&empty_cats, |s| &s.styles), ts.map_or(&empty_cats, |s| &s.styles), out);
        field_rules(fs.map(|s| &s.fields), ts.map(|s| &s.fields), out);
        check_switches(fs.map(|s| &s.checks), ts.map(|s| &s.checks), out);
    };
    match (fs, ts) {
        (Some(_), None) => {
            contents(out);
            out.push(Op::SetStandard { before: fh, after: None });
        }
        _ => {
            if fh != th {
                out.push(Op::SetStandard { before: fh, after: th });
            }
            contents(out);
        }
    }
    style_records(StyleLayer::Project, &from.styles, &to.styles, out);
}

/// The standard's field rules from `from` to `to` (`None`: no standard).
fn field_rules(from: Option<&FieldRules>, to: Option<&FieldRules>, out: &mut Vec<Op>) {
    let none = FieldRules::new();
    let (f, t) = (from.unwrap_or(&none), to.unwrap_or(&none));
    for id in f.keys().chain(t.keys()).copied().collect::<BTreeSet<_>>() {
        let (b, a) = (f.get(&id).cloned(), t.get(&id).cloned());
        if b != a {
            out.push(Op::SetFieldRule { at: RuleLevel::Standard, field: id, before: b, after: a });
        }
    }
}

/// The standard's check switches from `from` to `to` (`None`: no standard).
fn check_switches(from: Option<&CheckSwitches>, to: Option<&CheckSwitches>, out: &mut Vec<Op>) {
    let none = CheckSwitches::new();
    let (f, t) = (from.unwrap_or(&none), to.unwrap_or(&none));
    for check in f.keys().chain(t.keys()).copied().collect::<BTreeSet<_>>() {
        let (before, after) = (f.get(&check).copied(), t.get(&check).copied());
        if before != after {
            out.push(Op::SetCheckSwitch { at: RuleLevel::Standard, check, before, after });
        }
    }
}

/// The ignored findings from `from` to `to`.
fn ignores(from: &Ignored, to: &Ignored, out: &mut Vec<Op>) {
    for finding in from.keys().chain(to.keys()).collect::<BTreeSet<_>>() {
        let (before, after) = (from.get(finding).cloned(), to.get(finding).cloned());
        if before != after {
            out.push(Op::SetIgnore { finding: finding.clone(), before, after });
        }
    }
}

/// The typed BOM orders from `from` to `to`.
fn orders(from: &BomOrders, to: &BomOrders, out: &mut Vec<Op>) {
    for row in from.keys().chain(to.keys()).collect::<BTreeSet<_>>() {
        let (before, after) = (from.get(row).cloned(), to.get(row).cloned());
        if before != after {
            out.push(Op::SetBomOrder { row: Box::new(row.clone()), before, after });
        }
    }
}

/// The groups and places of the parts list from `from` to `to`.
fn item_order(from: &Document, to: &Document, out: &mut Vec<Op>) {
    for id in from.bom_groups.keys().chain(to.bom_groups.keys()).copied().collect::<BTreeSet<_>>() {
        let (before, after) = (from.bom_groups.get(&id), to.bom_groups.get(&id));
        if before != after {
            out.push(Op::SetBomGroup { id, before: before.cloned().map(Box::new), after: after.cloned().map(Box::new) });
        }
    }
    for part in from.bom_places.keys().chain(to.bom_places.keys()).collect::<BTreeSet<_>>() {
        let (before, after) = (from.bom_places.get(part), to.bom_places.get(part));
        if before != after {
            out.push(Op::SetBomPlace { part: Box::new(part.clone()), before: before.cloned().map(Box::new), after: after.cloned().map(Box::new) });
        }
    }
}

/// The output sets from `from` to `to`.
fn output_sets(from: &OutputSets, to: &OutputSets, out: &mut Vec<Op>) {
    for (id, a) in from {
        let id = *id;
        let Some(b) = to.get(&id) else {
            out.push(Op::DeleteOutputSet { id, set: a.clone() });
            continue;
        };
        if a.settings != b.settings {
            out.push(Op::ModifyOutputSet { id, before: a.settings.clone(), after: b.settings.clone() });
        }
        for page in a.left_out.keys().chain(b.left_out.keys()).copied().collect::<BTreeSet<_>>() {
            let (before, after) = (a.left_out.get(&page).cloned(), b.left_out.get(&page).cloned());
            if before != after {
                out.push(Op::SetOutputPage { id, page, before, after });
            }
        }
    }
    out.extend(to.iter().filter(|(id, _)| !from.contains_key(id)).map(|(id, set)| Op::CreateOutputSet { id: *id, set: set.clone() }));
}

/// The reports from `from` to `to`.
fn reports(from: &Reports, to: &Reports, out: &mut Vec<Op>) {
    for (id, a) in from {
        match to.get(id) {
            None => out.push(Op::DeleteReport { id: *id, report: a.clone() }),
            Some(b) if a != b => out.push(Op::ModifyReport { id: *id, before: a.clone(), after: b.clone() }),
            Some(_) => {}
        }
    }
    out.extend(to.iter().filter(|(id, _)| !from.contains_key(id)).map(|(id, report)| Op::CreateReport { id: *id, report: report.clone() }));
}

/// The objects `ops` name, by kind and ID (for counting what a restore changes).
pub fn objects(ops: &[Op]) -> BTreeMap<(&'static str, u128), usize> {
    let mut out = BTreeMap::new();
    for op in ops {
        let key = match op {
            Op::AddPage { id, .. } | Op::RemovePage { id, .. } | Op::ModifyPage { id, .. } => ("page", id.0),
            Op::AddLayer { id, .. } | Op::RemoveLayer { id, .. } => ("layer", id.0),
            Op::AddItem { id, .. } | Op::ModifyItem { id, .. } | Op::RemoveItem { id, .. } => ("item", id.0),
            Op::CreateDevice { id, .. } | Op::DeleteDevice { id, .. } | Op::ModifyDevice { id, .. } | Op::SetDeviceDefinition { id, .. } => {
                ("device", id.0)
            }
            Op::AddConnectionPoint { id, .. } | Op::RemoveConnectionPoint { id, .. } | Op::ModifyConnectionPoint { id, .. } => {
                ("connection_point", id.0)
            }
            Op::LinkRepresentation { id, .. } | Op::ModifyRepresentation { id, .. } | Op::UnlinkRepresentation { id, .. } => ("representation", id.0),
            Op::CreateWire { id, .. } | Op::DeleteWire { id, .. } | Op::ModifyWire { id, .. } => ("wire", id.0),
            Op::AddRoute { id, .. } | Op::RemoveRoute { id, .. } | Op::ModifyRoute { id, .. } => ("route", id.0),
            Op::CreateAid { id, .. } | Op::DeleteAid { id, .. } | Op::ModifyAid { id, .. } => ("aid", id.0),
            Op::CreateLoosePart { id, .. } | Op::DeleteLoosePart { id, .. } | Op::ModifyLoosePart { id, .. } => ("loose part", id.0),
            Op::CreateEnclosure { id, .. } | Op::DeleteEnclosure { id, .. } | Op::ModifyEnclosure { id, .. } => ("enclosure", id.0),
            Op::CreatePanelItem { id, .. } | Op::DeletePanelItem { id, .. } | Op::ModifyPanelItem { id, .. } => ("panel item", id.0),
            Op::CreateUnderlay { id, .. } | Op::DeleteUnderlay { id, .. } | Op::ModifyUnderlay { id, .. } => ("underlay", id.0),
            Op::CreateImage { id, .. } | Op::DeleteImage { id, .. } | Op::ModifyImage { id, .. } => ("image", id.0),
            Op::CreateAttachment { id, .. } | Op::DeleteAttachment { id, .. } | Op::ModifyAttachment { id, .. } => ("attachment", id.0),
            Op::CreatePlacedImage { id, .. } | Op::DeletePlacedImage { id, .. } | Op::ModifyPlacedImage { id, .. } => ("placed image", id.0),
            Op::CreateCable { id, .. } | Op::DeleteCable { id, .. } | Op::ModifyCable { id, .. } => ("cable", id.0),
            Op::EmbedDefinition { id, .. } | Op::RemoveDefinition { id, .. } => ("definition", id.0),
            Op::AddFolder { id, .. } | Op::RemoveFolder { id, .. } | Op::ModifyFolder { id, .. } => ("folder", id.0),
            Op::SetProperty { object, .. } => match object {
                ObjectRef::Device(c) => ("device", c.0),
                ObjectRef::Wire(c) => ("wire", c.0),
                ObjectRef::Cable(c) => ("cable", c.0),
                ObjectRef::Page(c) => ("page", c.0),
                ObjectRef::Project => ("project", 0),
                ObjectRef::Standard => ("standard", 0),
            },
            Op::SetStandard { .. } => ("standard", 0),
            Op::SetFieldRule { .. } => ("field_rule", 0),
            Op::SetCheckSwitch { check, .. } => ("check_switch", *check as u128),
            Op::SetIgnore { .. } => ("ignored_check", 0),
            Op::SetBomOrder { .. } => ("bom_order", 0),
            Op::SetBomGroup { id, .. } => ("bom_group", id.0),
            Op::SetBomPlace { .. } => ("bom_place", 0),
            Op::CreateOutputSet { id, .. } | Op::DeleteOutputSet { id, .. } | Op::ModifyOutputSet { id, .. } | Op::SetOutputPage { id, .. } => {
                ("output_set", id.0)
            }
            Op::CreateReport { id, .. } | Op::DeleteReport { id, .. } | Op::ModifyReport { id, .. } => ("report", id.0),
            Op::SetStyle { id, .. } => match id {
                StyleRef::Own(n) => ("style", *n),
                StyleRef::Builtin(w) => ("style", w.bytes().fold(0u128, |h, b| h.wrapping_mul(31).wrapping_add(u128::from(b)))),
            },
            Op::SetProjectSettings { .. } => ("settings", 0),
            Op::AddDesignation(e) | Op::RemoveDesignation(e) | Op::ModifyDesignation { after: e, .. } => ("designation", e.raw_id()),
            Op::ModifyProject { .. } => ("project", 0),
            Op::AddDeviceLink { id, .. } | Op::RemoveDeviceLink { id, .. } => ("device link", id.0),
            Op::NameVersion { .. } | Op::UnnameVersion { .. } => continue,
        };
        *out.entry(key).or_insert(0) += 1;
    }
    out
}
