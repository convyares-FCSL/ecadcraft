//! What came of the tests that were run, kept for a project on this computer.
//!
//! # Semantics
//! - They are in a folder of ECAD's own, a file a project, and never in the project.
//! - The last [`MOST_RESULTS`] of a project are kept, and no more of them than [`MOST_BYTES`]: the oldest go first. One that is larger
//!   alone is there until the program ends.
//! - One thread reads and writes, in the order asked, so that no frame waits for the disk ([`Store`]).
//! - A result says which drawing it is of ([`DrawingAt`]), so that one can tell whether it was changed since.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use ecad_electrical::circuits::simulation::script::{Outcome, SetOutcome};
use ecad_electrical::releases::revisions;
use ecad_store::disk;
use serde::{Deserialize, Serialize};

use crate::project::Project;
use crate::recents::pictures::Keep;

/// The most results kept for a project.
pub const MOST_RESULTS: usize = 50;
/// The most bytes of a project's file.
pub const MOST_BYTES: usize = 16 << 20;
/// The most projects with a file: that of the one longest untouched goes first.
const MOST_FILES: usize = 100;
const ENDING: &str = ".json";

/// What came of what was run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Came {
    One(Outcome),
    Set(SetOutcome),
}

impl Came {
    /// What came of each test.
    pub fn tests(&self) -> &[Outcome] {
        match self {
            Came::One(outcome) => std::slice::from_ref(outcome),
            Came::Set(set) => &set.tests,
        }
    }

    /// Whether every test passed.
    pub fn passed(&self) -> bool {
        self.tests().iter().all(|t| t.passed)
    }

    /// It as a person reads it, in a file.
    ///
    /// # Errors
    /// None that a result can cause; it is passed on as `serde_json` gives it.
    pub fn to_json(&self) -> serde_json::Result<String> {
        match self {
            Came::One(outcome) => serde_json::to_string_pretty(outcome),
            Came::Set(set) => serde_json::to_string_pretty(set),
        }
    }
}

/// A drawing at a moment: its branch, and how many changes that had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingAt {
    pub branch: String,
    pub head: u64,
}

/// A run of one test or several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ran {
    /// When it was over, in milliseconds since 1970.
    pub when_ms: u64,
    /// The revision, as the title block has it.
    pub revision: String,
    pub drawing: DrawingAt,
    pub came: Came,
}

impl Project {
    /// The drawing as it is now.
    pub fn drawing_at(&self) -> DrawingAt {
        DrawingAt { branch: crate::history::current(self).0.iter().map(|b| format!("{b:02x}")).collect(), head: self.ledger.head() }
    }

    /// The revision the drawing has now, as its title block shows it.
    pub fn revision_shown(&self) -> String {
        revisions::rev_box(self.ledger.document(), revisions::is_pending(&self.ledger))
    }
}

/// `text` of a file as results, the newest first. One that cannot be read is none.
fn read(text: &[u8]) -> Vec<Ran> {
    serde_json::from_slice(text).unwrap_or_default()
}

/// The file of `all`, the newest first: as many of them as are kept.
fn written(all: &[Arc<Ran>]) -> Vec<u8> {
    let mut out = vec![b'['];
    for ran in all.iter().take(MOST_RESULTS) {
        let Ok(text) = serde_json::to_vec(ran.as_ref()) else { continue };
        if out.len() + text.len() + 2 > MOST_BYTES {
            // An older one is not kept in place of it.
            if out.len() > 1 {
                break;
            }
            continue;
        }
        if out.len() > 1 {
            out.push(b',');
        }
        out.extend(text);
    }
    out.push(b']');
    out
}

enum Ask {
    Read(String),
    Write(String, Vec<Arc<Ran>>),
    Settle(Sender<()>),
}

/// What the thread has to say.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// The results of a project, the newest first.
    Read(String, Vec<Ran>),
    /// Those of a project were not written, and why.
    NotWritten(String, String),
}

/// The folder of the results and the thread that works in it. It ends when this is dropped and all asked is done.
#[derive(Debug)]
pub struct Store {
    asks: Sender<Ask>,
    news: Receiver<News>,
}

impl Store {
    /// The results in `folder`, written with `keep`. `None` when no thread can be started.
    pub fn new(folder: PathBuf, keep: Keep) -> Option<Store> {
        let ((asks, asked), (tell, news)) = (channel(), channel());
        std::thread::Builder::new().name("ecad-results".into()).spawn(move || work(&folder, keep, &asked, &tell)).ok()?;
        Some(Store { asks, news })
    }

    /// Reads those of `project`, by its id: [`Store::take`] has them later.
    pub fn read(&self, project: &str) {
        let _ = self.asks.send(Ask::Read(project.to_string()));
    }

    /// Keeps `all` for `project`, the newest first, in place of what is kept.
    pub fn write(&self, project: &str, all: Vec<Arc<Ran>>) {
        let _ = self.asks.send(Ask::Write(project.to_string(), all));
    }

    /// What it has to say since the last call.
    pub fn take(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }

    /// Waits until all asked is done, at most `most`: as the program ends. Whether it is.
    pub fn settle(&self, most: Duration) -> bool {
        let (done, wait) = channel();
        let _ = self.asks.send(Ask::Settle(done));
        wait.recv_timeout(most).is_ok()
    }
}

fn work(folder: &Path, keep: Keep, asked: &Receiver<Ask>, tell: &Sender<News>) {
    // A project's id is its number in letters and digits.
    let at = |project: &str| folder.join(format!("{project}{ENDING}"));
    for ask in asked {
        match ask {
            Ask::Read(project) => {
                let all = disk::read_all(&at(&project), MOST_BYTES as u64).map(|bytes| read(&bytes)).unwrap_or_default();
                let _ = tell.send(News::Read(project, all));
            }
            Ask::Write(project, all) => {
                if let Err(why) = keep(&at(&project), &written(&all)) {
                    let _ = tell.send(News::NotWritten(project, why.to_string()));
                }
                for old in disk::files_newest_first(folder, ENDING).unwrap_or_default().into_iter().skip(MOST_FILES) {
                    let _ = disk::remove_file(&old);
                }
            }
            Ask::Settle(done) => _ = done.send(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use ecad_electrical::circuits::simulation::script::OutcomeFormat;

    use super::*;

    fn ran(when_ms: u64, name: &str) -> Arc<Ran> {
        let outcome =
            Outcome { format: OutcomeFormat::One, test: name.into(), passed: true, took_ms: 1, setup: None, steps: Vec::new(), notices: Vec::new() };
        Arc::new(Ran { when_ms, revision: "A".into(), drawing: DrawingAt { branch: "main".into(), head: 7 }, came: Came::One(outcome) })
    }

    #[test]
    fn the_last_ones_are_there_again_and_the_file_stays_bounded() {
        let folder = tempfile::tempdir().unwrap();
        let keep: Keep = |path, bytes| {
            disk::create_dir_all(path.parent().unwrap())?;
            disk::write_replacing(path, bytes)
        };
        let store = Store::new(folder.path().join("results"), keep).unwrap();
        let all: Vec<_> = (0..60).rev().map(|i| ran(i, "start")).collect();
        store.write("ab12", all.clone());
        store.read("ab12");
        store.read("none");
        assert!(store.settle(Duration::from_secs(10)));
        let [News::Read(of, back), News::Read(_, none)] = &store.take()[..] else { panic!("two were read") };
        assert_eq!((of.as_str(), back.len(), none.len()), ("ab12", MOST_RESULTS, 0));
        assert!(back.iter().zip(&all).all(|(b, a)| b == a.as_ref()), "the newest, in their order");

        let large = "x".repeat(MOST_BYTES / 2);
        let kept = read(&written(&[ran(3, "small"), ran(2, &large), ran(1, &large), ran(0, "old")]));
        assert_eq!(kept.iter().map(|r| r.when_ms).collect::<Vec<_>>(), [3, 2]);
        assert_eq!(read(b"no results at all"), []);
    }
}
