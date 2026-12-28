//! What it costs to write changes to a project's file, by how many are written at once, beside what the recovery
//! journal's append of the same changes costs. The autosave's times are chosen from these rows.

use std::path::Path;
use std::time::Instant;

use ecad_file::journal::{Header, Writer};
use ecad_model::{Author, IdAllocator, Transaction};

use crate::measure::{median, remove};

/// Changes written at once, one row each.
pub const BATCHES: [usize; 4] = [1, 10, 100, 1000];

/// The median times of one batch size, in ms.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveRow {
    /// Changes in the batch.
    pub changes: usize,
    /// The whole write to the file, as one step.
    pub file_ms: f64,
    /// The slowest of the runs' whole writes (one with a snapshot, whose steps are packed with it).
    pub file_worst_ms: f64,
    /// Of it, the part the owner's thread does (the records and any snapshot), the rest being the disk's.
    pub prepare_ms: f64,
    /// The slowest of the runs' prepare parts (a run that wrote a snapshot).
    pub prepare_worst_ms: f64,
    /// The same changes appended to a journal in one flush.
    pub journal_ms: f64,
}

/// Measure on a copy of `path` in `scratch`, `runs` times each.
///
/// # Errors
/// The copy not opened, or a write that failed.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<Vec<SaveRow>, String> {
    let copy = scratch.join("saves.ecadproj");
    let journal = scratch.join("saves.journal");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let mut o = ecad_file::disk::DiskProject::open(&copy, 1, "ecad-bench").map_err(|e| e.to_string())?;
    let mut ids = IdAllocator::seeded(0x5a7e);
    let mut out = Vec::new();
    for changes in BATCHES {
        let (mut file, mut prepare, mut appended) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..runs {
            let (base_seq, base_chain) = o.project.project().head();
            for _ in 0..changes {
                let ops = crate::generate::added_wire(o.ledger.document(), &mut ids)?;
                o.ledger.commit(Author::User, "Wire", ops).map_err(|e| e.to_string())?;
            }
            let txs: Vec<Transaction> = (base_seq + 1..=o.ledger.head()).filter_map(|s| o.ledger.transaction(s).cloned()).collect();
            let header = Header { project: o.project.project().project_id(), branch: o.project.project().branch().0, base_seq, base_chain };
            remove(&journal);
            let mut w = Writer::create(&journal, &header, o.project.project().names().clone()).map_err(|e| e.to_string())?;
            let t = Instant::now();
            w.append(&txs).map_err(|e| e.to_string())?;
            appended.push(ms(t));
            let t = Instant::now();
            let save = o.project.prepare_save(&mut o.ledger).map_err(|e| e.to_string())?;
            prepare.push(ms(t));
            let written = save.write().map_err(|e| e.to_string())?;
            o.project.finish_save(&mut o.ledger, written).map_err(|e| e.to_string())?;
            file.push(ms(t));
        }
        let prepare_worst_ms = prepare.iter().copied().fold(0.0, f64::max);
        let file_worst_ms = file.iter().copied().fold(0.0, f64::max);
        out.push(SaveRow {
            changes,
            file_worst_ms,
            file_ms: median(&mut file),
            prepare_ms: median(&mut prepare),
            prepare_worst_ms,
            journal_ms: median(&mut appended),
        });
    }
    drop(o);
    remove(&copy);
    remove(&journal);
    Ok(out)
}
