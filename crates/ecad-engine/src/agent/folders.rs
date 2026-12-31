//! Which folders an agent may use, as the person sets them in the window, and running an agent's call within them.
//!
//! # Semantics
//! - [`Folders::OpenProject`] (nothing set): an agent has the project that is open, wherever it lies, and names no other file: the
//!   policy refuses every parameter that is a path ([`super::policy`]).
//! - [`Folders::Only`]: the project has to lie in one of the folders too, and so does every file a command reads or writes. An empty
//!   list grants nothing, and neither does a folder that is gone.
//! - [`within`] is where both are held: the project's own file is looked at first, then the call runs with the folders in force
//!   where files are opened, `ecad_store::disk` ([`ecad_store::limit`]) and the canvas's writer ([`ecad_canvas::file_access`]). A
//!   command added later needs nothing of its own.
//! - Several limits (the window's, those `ecad-mcp` was started with) all count, so the narrower wins.
//! - Links and `..` are followed before a path is compared.
//! - ECAD's own files in the settings folder are kept while an agent works too: no command names them.
//!
//! Excluded: where the list is stored ([`super::access`]), and the threads that write a project's file and its journal, which carry on
//! work already accepted.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ecad_canvas::Session;
use ecad_canvas::file_access::{self, AutomationRoots};
use ecad_electrical::ErrorKind;
use ecad_store::limit::{self, Access};
use serde_json::{Value, json};

use crate::ProjectHandle;
use crate::agent::{Refused, UNREADABLE};

/// What a refusal says after the path.
const OUTSIDE: &str = "is outside the folders an agent may use, which the person sets in ECAD under Settings ▸ Agent.";
/// Most folders in the list.
pub const MOST: usize = 32;

/// The folders an agent may use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Folders {
    /// None set: the project that is open, wherever it lies, and nothing else.
    #[default]
    OpenProject,
    /// Only what lies in one of these.
    Only(Vec<PathBuf>),
}

impl Folders {
    /// Nothing at all: a setting that cannot be read.
    #[must_use]
    pub fn nothing() -> Folders {
        Folders::Only(Vec::new())
    }

    /// As stored and sent: `null`, or the list.
    #[must_use]
    pub fn json(&self) -> Value {
        match self {
            Folders::OpenProject => Value::Null,
            Folders::Only(list) => json!(list.iter().map(|f| f.to_string_lossy()).collect::<Vec<_>>()),
        }
    }

    /// [`Self::json`] read back; `None` when it is neither, or a folder is not given whole.
    #[must_use]
    pub fn from_json(v: &Value) -> Option<Folders> {
        if v.is_null() {
            return Some(Folders::OpenProject);
        }
        let list = v.as_array().filter(|l| l.len() <= MOST)?;
        let folder = |f: &Value| f.as_str().map(PathBuf::from).filter(|f| f.is_absolute());
        list.iter().map(folder).collect::<Option<Vec<_>>>().map(Folders::Only)
    }

    fn roots(&self) -> Option<Arc<AutomationRoots>> {
        match self {
            Folders::OpenProject => None,
            Folders::Only(list) => Some(AutomationRoots::folders(list, OUTSIDE)),
        }
    }

    /// Whether an agent may use the project file at `path`.
    ///
    /// # Errors
    /// It is outside the folders.
    pub fn check(&self, path: &Path) -> Result<(), Refused> {
        // Saving writes beside the file, so the folder it stands in counts as well as where a link leads.
        self.roots().map_or(Ok(()), |r| r.check(path, file_access::Access::Write)).map_err(|e| refused(&e.to_string()))
    }

    /// Whether nothing is set.
    #[must_use]
    pub fn open(&self) -> bool {
        *self == Folders::OpenProject
    }
}

fn refused(why: &str) -> Refused {
    Refused::new(ErrorKind::NotAllowed, format!("Refused: {why}"))
}

/// Said when the open project is outside the folders: not where it is, which is the person's to say.
const PROJECT_OUTSIDE: &str =
    "Refused: the project that is open is outside the folders an agent may use, which the person sets in ECAD under Settings ▸ Agent.";
/// Said when folders are set and no project is open to look at.
const NO_PROJECT: &str = "Refused: no project is open in the folders an agent may use, which the person sets in ECAD under Settings ▸ Agent.";

/// Whether an agent may use the project `p` open in `s`: its file lies in every one of `folders`. A project with no file has nothing
/// on the disk to keep an agent from.
///
/// # Errors
/// It is outside them, or it could not be asked.
pub fn check_project(folders: &[&Folders], s: &mut Session, p: Option<&ProjectHandle>) -> Result<(), Refused> {
    if folders.iter().all(|f| f.open()) {
        return Ok(());
    }
    let Some(p) = p else { return Err(Refused::new(ErrorKind::NotAllowed, NO_PROJECT)) };
    let path = p.read(s, |p, _| p.file_status().path.clone()).map_err(|_| Refused::new(ErrorKind::Busy, UNREADABLE))?;
    let within = path.is_none_or(|path| folders.iter().all(|f| f.check(Path::new(&path)).is_ok()));
    if within { Ok(()) } else { Err(Refused::new(ErrorKind::NotAllowed, PROJECT_OUTSIDE)) }
}

/// Run `f` with only what lies in `folders` and in `roots` to be read or written on this thread.
pub fn confined<T>(folders: &[&Folders], roots: Option<&Arc<AutomationRoots>>, f: impl FnOnce() -> T) -> T {
    let mut limits: Vec<Arc<AutomationRoots>> = folders.iter().filter_map(|f| f.roots()).collect();
    limits.extend(roots.cloned());
    if limits.is_empty() {
        return f();
    }
    let rule = |path: &Path, access: Access| {
        match access {
            Access::Read => file_access::check_read(path),
            Access::Write => file_access::check_write(path),
        }
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e.to_string()))
    };
    let nested = limits.iter().fold(Box::new(f) as Box<dyn FnOnce() -> T + '_>, |f, roots| Box::new(move || file_access::confine(Some(roots), f)));
    limit::within(Rc::new(rule), nested)
}

/// Run an agent's call on the project `p` open in `s`, when it lies in `folders`, with only what lies in them and in `roots` in reach.
///
/// # Errors
/// The project is outside the folders: nothing ran.
pub fn within<T>(
    folders: &[&Folders], roots: Option<&Arc<AutomationRoots>>, s: &mut Session, p: Option<&ProjectHandle>, f: impl FnOnce(&mut Session) -> T,
) -> Result<T, Refused> {
    check_project(folders, s, p)?;
    Ok(confined(folders, roots, || f(s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_reads_back_and_one_that_is_not_whole_does_not() {
        let whole = if cfg!(windows) { "C:\\a" } else { "/a" };
        for f in [Folders::OpenProject, Folders::nothing(), Folders::Only(vec![whole.into()])] {
            assert_eq!(Folders::from_json(&f.json()), Some(f));
        }
        for bad in [json!("/a"), json!(["a"]), json!([1]), json!({}), json!(vec![whole; MOST + 1])] {
            assert_eq!(Folders::from_json(&bad), None, "{bad}");
        }
    }

    /// The disk and the canvas's writer refuse alike, for every limit at once, and again allow all when the call is over.
    #[test]
    fn every_limit_counts_where_files_are_opened() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        for d in ["a/b", "c"] {
            std::fs::create_dir_all(base.join(d)).unwrap();
        }
        for f in ["a/1.txt", "a/b/2.txt", "c/3.txt"] {
            std::fs::write(base.join(f), "x").unwrap();
        }
        let wide = Folders::Only(vec![base.join("a"), base.join("c")]);
        let narrow = Folders::Only(vec![base.join("a/b")]);
        let read = |f: &str| ecad_store::disk::read(&base.join(f));
        confined(&[&wide, &narrow], None, || {
            assert!(read("a/b/2.txt").is_ok());
            for f in ["a/1.txt", "c/3.txt", "a/b/../1.txt"] {
                let e = read(f).unwrap_err();
                assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
                assert!(e.to_string().ends_with(OUTSIDE), "{e}");
                assert!(!ecad_store::disk::exists(&base.join(f)), "{f}: not told that it is there");
            }
            assert!(ecad_canvas::atomic_write::write_atomic_making_folders(&base.join("c/4.pdf"), b"x").is_err());
            assert!(ecad_canvas::atomic_write::write_atomic_making_folders(&base.join("a/b/4.pdf"), b"x").is_ok());
        });
        assert!(read("c/3.txt").is_ok() && !base.join("c/4.pdf").exists());
        let roots = AutomationRoots::new(Some(&base.join("a")), Some(&base.join("a"))).unwrap();
        confined(&[&wide], roots.as_ref(), || assert!(read("a/1.txt").is_ok() && read("c/3.txt").is_err()));
        confined(&[&Folders::nothing()], None, || assert!(read("a/1.txt").is_err()));
    }
}
