//! Use as template: a new project that starts from what another one, or a sample, has drawn and set.
//!
//! # Semantics
//! - [`make`] needs no session, so it can run beside the window; [`Progress`] is how far it is, and stops it. [`start_from`]
//!   makes the project and shows it, and waits.
//! - Both only read the other project, also while it is open elsewhere. Work of its that is not in its file yet is
//!   read from its recovery journal, which stays as it is.
//! - The new project has an ID of its own and one step in its history. The other project's steps, branches, checkpoints and
//!   revisions stay behind, and the next numbers follow from what is drawn.
//! - What it holds of the other project is decided in [`ecad_electrical::template`].
//!
//! Excluded: what the new project is called and told of itself, which New project asks.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use ecad_canvas::Session;
use ecad_electrical::template::emptied;
use ecad_file::binding::Binding;
use ecad_model::document::diff::ops_between;
use ecad_model::objects::underlay::{Asset, AssetHash};
use ecad_model::{Author, Document, IdAllocator, Ledger, PageId};

use crate::cables::views::Settings;
use crate::project::{Fresh, Opening, journal, now_ms, writer};
use crate::{Persistence, Project, ProjectError, ProjectFileError, ProjectHandle};

/// The one step in the history of a project just made.
const STEP: &str = "New project from a template";

/// What is being done for the new project, in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The other project is read.
    Reading,
    /// What is kept of it goes into the new project.
    Taking,
    /// The new project's lists are worked out.
    Listing,
}

/// How far making a project is, read by the window that asked for it.
#[derive(Debug, Default)]
pub struct Progress {
    stop: AtomicBool,
    part: AtomicU8,
}

impl Progress {
    /// Stop at the end of the part under way: no project comes of it.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// What is being done now.
    pub fn part(&self) -> Part {
        match self.part.load(Ordering::Relaxed) {
            0 => Part::Reading,
            1 => Part::Taking,
            _ => Part::Listing,
        }
    }

    fn goes_on_with(&self, part: Part) -> Result<(), ProjectError> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(ProjectError::refused("No project was made: it was cancelled."));
        }
        self.part.store(part as u8, Ordering::Relaxed);
        Ok(())
    }
}

/// [`make`] a project and open it in `s`.
///
/// # Errors
/// As [`make`], or its first page cannot be shown.
pub fn start_from(s: &mut Session, path: &str, name: &str, seed: u64, settings: &Settings) -> Result<ProjectHandle, ProjectError> {
    Ok(make(path, name, seed, settings, &Progress::default())?.attach(s)?.0)
}

/// Make a project named `name` from the one at `path`, a sample or a person's own. It has no file yet.
/// `settings`: where work is kept of projects whose folder takes none.
///
/// # Errors
/// The file does not open whole, some of its kept work cannot be read, the project could not be made, or it was stopped.
pub fn make(path: &str, name: &str, seed: u64, settings: &Settings, progress: &Progress) -> Result<Opening, ProjectError> {
    progress.goes_on_with(Part::Reading)?;
    let refused = |e: String| ProjectError::refused(e);
    let path = crate::file::normalize(path).map_err(|e| refused(e.to_string()))?;
    let mut from = Binding::open_read_only(&path, seed, &writer()).map_err(|e| refused(ProjectFileError::from(e).to_string()))?;
    if from.report.damage.is_some() {
        return Err(refused(format!("The project {path} is damaged, so no project was made from it.")));
    }
    let back = journal::bring_back(&from.binding, from.updated.as_ref(), settings.dir(), &mut from.ledger, seed.rotate_left(32));
    if !back.problems.is_empty() {
        let why = back.problems.join(" ");
        return Err(refused(format!("Not all the work kept of {path} can be read, so no project was made from it. Open it first. {why}")));
    }
    progress.goes_on_with(Part::Taking)?;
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
    progress.goes_on_with(Part::Listing)?;
    Project::gather(name, Fresh { ledger, ids, id, layer, baseline }, Persistence::File, &pages)
}
