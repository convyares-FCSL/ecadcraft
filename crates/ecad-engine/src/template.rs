//! Use as template: a new project that starts from what another one, or a sample, has drawn and set.
//!
//! # Semantics
//! - [`start_from`] only reads the other project, also while it is open elsewhere. Work of its that is not in its file yet is
//!   read from its recovery journal, which stays as it is.
//! - The new project has an ID of its own and one step in its history. The other project's steps, branches, checkpoints and
//!   revisions stay behind, and the next numbers follow from what is drawn.
//! - [`emptied`] says what the new project holds: everything drawn and set, without what was true of the other job only. Every
//!   stored field has its place in one table, `tests/all/project/template_fields.rs`; a field that is not in it fails a test.
//!
//! Excluded: what the new project is called and told of itself, which New project asks.

use std::collections::BTreeSet;

use ecad_canvas::Session;
use ecad_file::binding::Binding;
use ecad_model::document::diff::ops_between;
use ecad_model::objects::underlay::{Asset, AssetHash};
use ecad_model::{Aid, Author, Document, DocumentParts, Form, IdAllocator, Ledger, PageId, Project as Info, ProjectInfo, Subject};

use crate::cables::views::Settings;
use crate::project::{Fresh, journal, now_ms, writer};
use crate::{Persistence, Project, ProjectError, ProjectFileError, ProjectHandle};

/// The one step in the history of a project just made.
const STEP: &str = "New project from a template";

/// Make a project named `name` from the one at `path`, a sample or a person's own, open in `s`. It has no file yet.
/// `settings`: where work is kept of projects whose folder takes none.
///
/// # Errors
/// The file does not open whole, some of its kept work cannot be read, or the project could not be made.
pub fn start_from(s: &mut Session, path: &str, name: &str, seed: u64, settings: &Settings) -> Result<ProjectHandle, ProjectError> {
    let refused = |e: String| ProjectError::refused(e);
    let path = crate::file::normalize(path).map_err(|e| refused(e.to_string()))?;
    let mut from = Binding::open_read_only(&path, seed, &writer()).map_err(|e| refused(ProjectFileError::from(e).to_string()))?;
    if from.report.damage.is_some() {
        return Err(refused(format!("The project {path} is damaged, so no project was made from it.")));
    }
    let back = journal::bring_back(&from.binding, settings.dir(), &mut from.ledger, seed.rotate_left(32));
    if !back.problems.is_empty() {
        let why = back.problems.join(" ");
        return Err(refused(format!("Not all the work kept of {path} can be read, so no project was made from it. Open it first. {why}")));
    }
    let doc = emptied(from.ledger.document());
    let mut ledger = Ledger::new(seed.rotate_left(32));
    let kept = |hash: &AssetHash| {
        let stored = || from.binding.project()?.history().asset(hash).ok().flatten();
        let sound = |a: &Asset| ecad_file::schema::asset_hash(&a.bytes) == hash.0;
        from.ledger.asset(hash).filter(sound).or_else(|| stored().filter(sound))
    };
    for hash in doc.underlays().values().map(|u| u.dxf).chain(doc.pictures()) {
        let asset = kept(&hash).ok_or_else(|| refused(format!("A picture of the project {path} is lost, so no project was made from it.")))?;
        ledger.keep_asset(hash, asset);
    }
    ledger.commit_at(Author::User, STEP, ops_between(&Document::default(), &doc, &|_| true), now_ms())?;
    let doc = ledger.document();
    let layer = doc.drawing_layer().ok_or(ProjectError::refused("no layer 0"))?;
    let pages: Vec<PageId> = doc.page_order().to_vec();
    // Away from every ID the other project holds, and another stream each time.
    let mut ids = IdAllocator::seeded_after(seed, from.project.0);
    let id = ids.fresh();
    let baseline = ledger.head();
    Project::assemble(s, name, Fresh { ledger, ids, id, layer, baseline }, Persistence::File, &pages)
}

/// What a project made from `doc` holds: `doc` without what was true of its own job only.
pub fn emptied(doc: &Document) -> Document {
    let mut p = doc.clone().into_parts();
    p.versions.clear();
    p.ignored.clear();
    p.bom_orders.clear();
    let ProjectInfo { company, notes, .. } = std::mem::take(&mut p.project.info);
    p.project =
        Info { info: ProjectInfo { company, notes, ..Default::default() }, revisions: Vec::new(), numbering_high: Default::default(), ..p.project };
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
