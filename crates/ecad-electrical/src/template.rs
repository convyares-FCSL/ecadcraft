//! What a project made from another one, or from a sample, holds of it.
//!
//! # Semantics
//! - [`emptied`] keeps everything drawn and set, and empties what was true of the other job only: its history, revisions, title,
//!   numbers, customer, site, status, order quantities, ignored checks, its link to a 3D model and the values of a person's own
//!   fields.
//! - Every stored field has its place in one table, `ecad-engine/tests/all/project/template_fields.rs`; a field that is not in
//!   it fails a test.
//!
//! Excluded: reading the other project and making the new one (`ecad_engine::template`).

use std::collections::BTreeSet;

use ecad_model::{Aid, DeviceType, Document, DocumentParts, Form, Project, ProjectInfo, Subject};

/// What a project made from `doc` holds: `doc` without what was true of its own job only.
pub fn emptied(doc: &Document) -> Document {
    let mut p = doc.clone().into_parts();
    p.versions.clear();
    p.ignored.clear();
    p.bom_orders.clear();
    let ProjectInfo { company, notice, notes, .. } = std::mem::take(&mut p.project.info);
    p.project = Project {
        info: ProjectInfo { company, notice, notes, ..Default::default() },
        revisions: Vec::new(),
        numbering_high: Default::default(),
        ..p.project
    };
    without_clouds(&mut p);
    own_fields(&mut p);
    without_3d(&mut p);
    for u in p.underlays.values_mut() {
        u.source = None;
    }
    Document::from_parts(p)
}

/// Take the revision clouds off the pages: each marks a row of the revision table, which starts empty.
fn without_clouds(p: &mut DocumentParts) {
    let clouds: BTreeSet<_> = p.aids.iter().filter(|(_, a)| matches!(a, Aid::Cloud(_))).map(|(id, _)| *id).collect();
    p.aids.retain(|id, _| !clouds.contains(id));
    let mut drawn = BTreeSet::new();
    p.representations.retain(|_, r| {
        let cloud = matches!(&r.subject, Subject::Aid(a) if clouds.contains(a));
        if cloud {
            drawn.extend(r.items.iter().copied());
        }
        !cloud
    });
    p.items.retain(|id, _| !drawn.contains(id));
}

/// Empty the values of the person's own fields, on every kind of object that has them. Their names stay: a user field's is in
/// the settings, and a project field's is its key, kept with a blank value.
fn own_fields(p: &mut DocumentParts) {
    p.pages.values_mut().for_each(|x| x.user.clear());
    p.devices.values_mut().for_each(|x| x.user.clear());
    p.cables.values_mut().for_each(|x| x.user.clear());
    p.wires.values_mut().for_each(|x| x.user.clear());
    p.project.locations.iter_mut().for_each(|x| x.user.clear());
    for d in p.devices.values_mut() {
        if let DeviceType::TerminalStrip(s) = &mut d.device_type {
            s.blocks_mut().for_each(|b| b.user.clear());
        }
    }
    p.loose_parts.values_mut().for_each(|x| x.user.clear());
    p.enclosures.values_mut().for_each(|x| x.user.clear());
    p.display.iter_mut().filter(|(key, _)| is_own_field(key)).for_each(|(_, value)| value.clear());
}

/// Whether the project's property `key` is a field a person made, for a title block to print. A setting's key names its area
/// before a dot, which no field of a person's has.
pub fn is_own_field(key: &str) -> bool {
    !key.contains('.')
}

/// Forget what a 3D program said of the panels: the layout stays, the link to the model does not.
fn without_3d(p: &mut DocumentParts) {
    p.enclosures.values_mut().for_each(|x| x.in_3d = None);
    p.panel_items.values_mut().for_each(|x| x.in_3d = None);
    for r in p.representations.values_mut() {
        if let Form::Footprint(place) = &mut r.form {
            place.in_3d = None;
        }
    }
}
