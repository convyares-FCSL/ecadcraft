//! Which files may be opened while somebody else's command runs: a rule in force on one thread, asked by every function of
//! [`crate::disk`] before it touches the disk.
//!
//! # Semantics
//! - [`within`] puts a rule in force while a closure runs. Rules nest and every one has to agree, so an inner one never opens
//!   what an outer one shuts. Without a rule nothing is asked.
//! - [`own`] sets the rules aside for a file ECAD keeps for itself, whose path it works out alone (the settings folder). It is never used
//!   for a path that came with a command.
//! - A path refused reads as missing where a function answers yes or no, and fails with `PermissionDenied` elsewhere.
//! - A rule holds on its own thread. The threads that write a project's file and its journal carry on work already accepted, on files
//!   opened before.
//!
//! Excluded: what a rule says, and how links and `..` in a path are followed: the caller of [`within`] decides both.

use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;

/// What is to be done with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    /// Made, written, renamed or deleted.
    Write,
}

/// Whether a path may be used; the error says why not.
pub type Rule = Rc<dyn Fn(&Path, Access) -> io::Result<()>>;

thread_local! {
    static RULES: RefCell<Vec<Rule>> = const { RefCell::new(Vec::new()) };
}

/// Puts the rules back as they were, also after a panic.
struct Restore(Vec<Rule>);

impl Drop for Restore {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        RULES.with(|r| *r.borrow_mut() = before);
    }
}

fn with_rules<T>(rules: Vec<Rule>, f: impl FnOnce() -> T) -> T {
    let _restore = Restore(RULES.with(|r| r.replace(rules)));
    f()
}

/// Run `f` with `rule` in force on this thread, beside those already in force.
pub fn within<T>(rule: Rule, f: impl FnOnce() -> T) -> T {
    let mut rules = RULES.with(|r| r.borrow().clone());
    rules.push(rule);
    with_rules(rules, f)
}

/// Run `f`, which opens only files ECAD keeps for itself, with no rule in force.
pub fn own<T>(f: impl FnOnce() -> T) -> T {
    with_rules(Vec::new(), f)
}

fn ask(path: &Path, access: Access) -> io::Result<()> {
    // Copied first: a rule may look at the disk itself.
    let rules = RULES.with(|r| r.borrow().clone());
    rules.iter().try_for_each(|rule| rule(path, access))
}

pub(crate) fn read(path: &Path) -> io::Result<()> {
    ask(path, Access::Read)
}

pub(crate) fn write(path: &Path) -> io::Result<()> {
    ask(path, Access::Write)
}

/// A folder to be made: one that is there is only looked at.
pub(crate) fn make_folder(path: &Path) -> io::Result<()> {
    if path.is_dir() { read(path) } else { write(path) }
}
