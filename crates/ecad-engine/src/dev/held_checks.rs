//! With `ECAD_HOLD_CHECKS=1`, the kept Checks list is held against one made afresh after every commit. Built only with the
//! `test-ops` feature, so only tests have it; off unless the variable says so, as it goes through the whole project each time.
//!
//! It keeps views of its own beside the project's, told of each commit as those are. When the project's own list is built
//! stays as it is, and so does what is counted meanwhile: the work is done on another thread, and the counts are a thread's own.

use std::cell::RefCell;
use std::collections::BTreeMap;

use ecad_electrical::checks::{Check, Listed};
use ecad_electrical::views::{Pending, Views};
use ecad_model::{Document, Op, ProjectId};

use crate::project::Project;

/// The views beside a project's.
struct Beside {
    views: Views,
    /// The state they are of: where the project is in another, they are made again.
    of: Document,
    /// What the commit in progress reaches.
    pending: Option<Pending>,
}

thread_local! {
    static BESIDE: RefCell<BTreeMap<ProjectId, Beside>> = const { RefCell::new(BTreeMap::new()) };
}

/// Do `work` on a thread of its own.
fn apart<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(work).join()).unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// Whether `doc` is the state `of`, its nets under the same keys: a project opened again has the same wires and may have others.
fn is_still(of: &Document, doc: &Document) -> bool {
    of == doc && of.connectivity().nets().eq(doc.connectivity().nets())
}

/// Before a commit: what `ops` reach on the document before them.
pub(crate) fn begin(p: &Project, ops: &[Op]) {
    if std::env::var_os("ECAD_HOLD_CHECKS").is_none_or(|v| v != "1") {
        return;
    }
    let (doc, tol, lost) = (p.ledger.document(), p.tolerance, p.derived().inputs().lost_images.clone());
    let kept = BESIDE.with_borrow_mut(|b| b.remove(&p.id)).filter(|b| is_still(&b.of, doc));
    let beside = apart(|| {
        let (mut views, of) = match kept {
            Some(b) => (b.views, b.of),
            None => {
                let mut views = crate::project::views_for(doc);
                views.checks(doc, tol);
                (views, doc.clone())
            }
        };
        views.set_lost_images(doc, (*lost).clone());
        let pending = Some(views.begin(doc, ops));
        Beside { views, of, pending }
    });
    BESIDE.with_borrow_mut(|b| b.insert(p.id, beside));
}

/// After the commit of `ops`: bring the list up to date with it, and hold it against one made afresh. `renewed`: the nets
/// were found wrong and made again, as what is kept by net then is.
///
/// # Panics
/// The two differ: a change was not told to the list.
#[allow(clippy::panic)]
pub(crate) fn finish(p: &Project, ops: &[Op], renewed: bool) {
    let Some(mut beside) = BESIDE.with_borrow_mut(|b| b.remove(&p.id)).filter(|_| !renewed) else { return };
    let Some(pending) = beside.pending.take() else { return };
    let (doc, tol) = (p.ledger.document(), p.tolerance);
    // Asked on this thread: a long test says for its own which commits are checked in full.
    let in_full = ecad_model::document::ledger::verify_mode();
    let (beside, said) = apart(|| {
        beside.views.finish(doc, ops, pending);
        beside.of = doc.clone();
        let said = in_full.then(|| differs(&mut beside.views, doc, tol)).flatten();
        (beside, said)
    });
    if let Some(said) = said {
        panic!("the kept Checks list is not the one made afresh. {said}");
    }
    BESIDE.with_borrow_mut(|b| b.insert(p.id, beside));
}

/// The rows, open or ignored, that only one of the two lists has, in words; none where they hold the same rows.
fn differs(views: &mut Views, doc: &Document, tol: f64) -> Option<String> {
    let all = |l: Listed| -> Vec<Check> { l.open.into_iter().chain(l.ignored.into_iter().map(|r| r.check)).collect() };
    let kept = views.checks(doc, tol);
    let mut kept = Listed { open: kept.rows().cloned().collect(), ignored: kept.ignored().collect() };
    kept.sort(doc);
    let (kept, built) = (all(kept), all(views.detached().listed_checks(doc, tol)));
    if kept == built {
        return None;
    }
    let only = |a: &[Check], b: &[Check]| a.iter().filter(|c| !b.contains(c)).map(|c| format!("{c:?}")).collect::<Vec<_>>();
    let (stale, missing) = (only(&kept, &built), only(&built, &kept));
    (!stale.is_empty() || !missing.is_empty() || kept.len() != built.len())
        .then(|| format!("Only in the kept one: {stale:#?}. Only in the one made afresh: {missing:#?}"))
}
