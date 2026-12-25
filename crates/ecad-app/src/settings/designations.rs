//! The project's locations and functions with their counts, as Devices ▸ Structure and Settings ▸ Project info
//! read them.
//!
//! # Update map
//! The rows (`Project::designation_rows`) are read when first asked for, and again only after a transaction
//! that `ecad_electrical::locations::commands::designations::rows_changed_since` names: an op on the list, on a
//! function or location value, or a component or page made or deleted. Every other commit leaves them as they are.

use std::sync::Arc;

use ecad_electrical::locations::commands::designations::DesignationsReply;
use eframe::egui;

use crate::shell::app::App;

/// The kept rows: the log length read, and the `designations` answer.
#[derive(Clone, Default)]
struct Kept {
    seen: usize,
    rows: Arc<DesignationsReply>,
}

fn kept_id() -> egui::Id {
    egui::Id::unique("settings.designations.kept")
}

/// The rows to show: the kept ones, read again only when a commit could have changed them, so the same rows are the same
/// `Arc`.
pub fn rows(t: &mut App, ctx: &egui::Context) -> Arc<DesignationsReply> {
    let kept: Option<Kept> = ctx.data(|d| d.get_temp(kept_id()));
    let Some(p) = t.project.clone() else { return Arc::default() };
    let seen = kept.as_ref().map(|k| k.seen);
    let fresh = p
        .configure(&mut t.cad.session, |p| {
            let n = p.ledger.log().len();
            match seen {
                Some(s) if !ecad_electrical::locations::commands::designations::rows_changed_since(&p.ledger, s) => (n, None),
                _ => (n, Some(p.designation_rows())),
            }
        })
        .ok();
    let out = match (fresh, kept) {
        (Some((n, Some(rows))), _) => Kept { seen: n, rows: Arc::new(rows) },
        (Some((n, None)), Some(k)) => Kept { seen: n, rows: k.rows },
        (_, Some(k)) => k,
        _ => Kept::default(),
    };
    let rows = Arc::clone(&out.rows);
    ctx.data_mut(|d| d.insert_temp(kept_id(), out));
    rows
}
