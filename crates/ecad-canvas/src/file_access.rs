// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The folders automation may read and write.
//!
//! `ecad-mcp --automation-read-root <dir> --automation-write-root <dir>` confines the files
//! an agent's commands reach. [`AutomationRoots`] holds the two folders. While they are in force,
//! every path a command reads goes through [`check_read`] and every path it writes through
//! [`check_write`]:
//!
//! - The path is made absolute against the working directory, as the file system reads it. Its
//!   links are followed: for a file that doesn't exist yet, the links of its nearest existing
//!   folder, the rest of the path being plain names (`..` below a missing folder is refused, and so
//!   is a link that leads nowhere).
//! - On Windows a network path (`\\server\share`, `\\?\UNC\...`), a device path (`\\.\...`) or a
//!   verbatim path that isn't a disk is refused before anything opens it, unless a root is already
//!   on that same server and share (or that same device or prefix). A link whose target is one of
//!   those is refused from the target text, before the link is followed. Opening such a path would
//!   contact a host the agent named.
//! - The result must lie inside the root, compared by whole components (`/work2` isn't inside
//!   `/work`) and exactly: both sides have been through the file system, which gives each folder
//!   its real name, and a Windows folder can be case sensitive, with `Root` beside `root`.
//! - Reads may lie under either root; writes only under the write root, and never at the write
//!   root itself (its save-style temporary file would be outside). A root given alone grants
//!   reads under it even when it is the write root; a read root grants no writes.
//!
//! Roots are in force on a thread inside [`confine`]. The MCP headless backend runs every call in
//! it; without roots nothing is checked, so the app and the command line keep working everywhere.
//! Scopes nest, and a path has to pass every one: an inner scope never opens what an outer one shuts.
//!
//! [`AutomationRoots::folders`] is the same check for a list of folders a person chose, refused in the
//! caller's own words.
//!
//! A path is checked, then opened: a process that can change the folders in between (swapping in
//! a link) can still win that race. A network, device or non-disk verbatim path is not opened at
//! all. The roots keep an agent to the files it was given; they don't guard against other
//! programs on the computer.

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// Read access or write access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

impl std::fmt::Display for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Access::Read => "read",
            Access::Write => "write",
        })
    }
}

/// Why a folder can't be a root, or a file can't be read or written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    #[error("cannot open the automation {kind} root `{}`: {why}", path.display())]
    Root { kind: Access, path: PathBuf, why: String },
    #[error("automation filesystem access is not granted: {kind} authority is absent: {}", path.display())]
    NotGranted { kind: Access, path: PathBuf },
    #[error("automation path rejected: path is empty")]
    Empty,
    #[error("automation path rejected: {why}: {}", path.display())]
    Rejected { path: PathBuf, why: String },
    #[error("automation path rejected: cannot resolve {}: {why}", path.display())]
    Unresolved { path: PathBuf, why: String },
    /// Outside the folders of [`AutomationRoots::folders`], in its caller's words.
    #[error("{} {said}", path.display())]
    Outside { path: PathBuf, said: String },
}

impl AccessError {
    fn rejected(path: &Path, why: impl Into<String>) -> Self {
        AccessError::Rejected { path: path.into(), why: why.into() }
    }

    fn unresolved(path: &Path, why: &std::io::Error) -> Self {
        AccessError::Unresolved { path: path.into(), why: why.to_string() }
    }
}

/// The folders automation may read and write; a root left out grants no access of its kind.
#[derive(Debug)]
pub struct AutomationRoots {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
    /// What a refusal says after the path, in place of this module's own words.
    said: Option<String>,
}

/// The folder at `path`, which must exist, made absolute with its links followed: what paths are
/// compared with.
fn open_root(path: &Path, access: Access) -> Result<PathBuf, AccessError> {
    std::fs::canonicalize(path)
        .and_then(|p| if p.is_dir() { Ok(p) } else { Err(std::io::ErrorKind::NotADirectory.into()) })
        .map_err(|e| AccessError::Root { kind: access, path: path.into(), why: e.to_string() })
}

impl AutomationRoots {
    /// The roots `read` and `write`, which must be existing folders; `None` when neither is given
    /// (nothing is confined then).
    pub fn new(read: Option<&Path>, write: Option<&Path>) -> Result<Option<Arc<Self>>, AccessError> {
        if read.is_none() && write.is_none() {
            return Ok(None);
        }
        let read = read.map(|p| open_root(p, Access::Read)).transpose()?;
        let write = write.map(|p| open_root(p, Access::Write)).transpose()?;
        Ok(Some(Arc::new(Self { read: read.into_iter().collect(), write: write.into_iter().collect(), said: None })))
    }

    /// Reading and writing inside `folders`, their links followed now, and nowhere else. One that is not a folder, or not there,
    /// grants nothing; with none at all every path is refused. A refusal is the path and then `said`.
    pub fn folders(folders: &[PathBuf], said: impl Into<String>) -> Arc<Self> {
        let open: Vec<PathBuf> = folders.iter().filter(|f| f.is_absolute()).filter_map(|f| open_root(f, Access::Read).ok()).collect();
        Arc::new(Self { read: Vec::new(), write: open, said: Some(said.into()) })
    }

    /// Roots that grant nothing: every read and write is refused. For agents whose folders can't
    /// be used, where leaving the roots out would confine nothing.
    pub fn none() -> Arc<Self> {
        Arc::new(Self { read: Vec::new(), write: Vec::new(), said: None })
    }

    /// The read root, absolute with its links followed.
    pub fn read_root(&self) -> Option<&Path> {
        self.read.first().map(PathBuf::as_path)
    }

    /// The write root, absolute with its links followed.
    pub fn write_root(&self) -> Option<&Path> {
        self.write.first().map(PathBuf::as_path)
    }

    /// May the file or folder at `path` be read (or written)? `Err` says why not.
    ///
    /// A read may lie under either root: the read root, or the write root (files the agent may
    /// write it may also read back). A write may lie only under the write root, and not at the
    /// root itself, whose save-style temporary file would sit beside it. Its name must stand there
    /// too: a link outside pointing in is refused, since what is written beside the name (a
    /// drawing's `.bak`) or done to it (a delete) happens in the folder that holds it.
    ///
    /// A path is taken as it is: turned into text on the way, a name that isn't text would name a
    /// different file.
    pub fn check(&self, given: impl AsRef<Path>, access: Access) -> Result<(), AccessError> {
        let given = given.as_ref();
        self.judge(given, access).map_err(|e| match &self.said {
            Some(said) => AccessError::Outside { path: given.into(), said: said.clone() },
            None => e,
        })
    }

    fn judge(&self, given: &Path, access: Access) -> Result<(), AccessError> {
        let target = resolve(given, self)?;
        if access == Access::Read {
            if self.all().any(|r| inside(&target, r)) {
                return Ok(());
            }
            if self.all().next().is_none() {
                return Err(AccessError::NotGranted { kind: Access::Read, path: given.into() });
            }
            return Err(AccessError::rejected(given, "outside the read root (or the write root)"));
        }
        let Some(first) = self.write.first() else {
            return Err(AccessError::NotGranted { kind: Access::Write, path: given.into() });
        };
        let holding: Vec<&PathBuf> = self.write.iter().filter(|f| inside(&target, f)).collect();
        if holding.is_empty() {
            return Err(AccessError::rejected(given, format!("outside the write root {}", first.display())));
        }
        // A write to the root itself would put its temporary file beside the root, outside it.
        let below: Vec<&PathBuf> = holding.into_iter().filter(|f| !same(&target, f)).collect();
        if below.is_empty() {
            return Err(AccessError::rejected(given, "the write root itself cannot be written"));
        }
        let stands = resolve(given.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), self)?;
        if !self.write.iter().any(|f| inside(&stands, f)) {
            return Err(AccessError::rejected(given, format!("stands outside the write root {}", first.display())));
        }
        Ok(())
    }

    /// Every root, whatever it grants.
    fn all(&self) -> impl Iterator<Item = &PathBuf> {
        self.read.iter().chain(&self.write)
    }
}

thread_local! {
    /// The roots in force on this thread, the outermost first.
    static ROOTS: RefCell<Vec<Arc<AutomationRoots>>> = const { RefCell::new(Vec::new()) };
}

/// Puts the roots back as they were when dropped (also when `f` panics).
struct Restore(Vec<Arc<AutomationRoots>>);

impl Drop for Restore {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        ROOTS.with(|r| *r.borrow_mut() = before);
    }
}

/// Run `f` with `roots` in force on this thread, beside those already in force (`None`: as things stand).
pub fn confine<T>(roots: Option<&Arc<AutomationRoots>>, f: impl FnOnce() -> T) -> T {
    let before = current();
    ROOTS.with(|r| r.borrow_mut().extend(roots.cloned()));
    let _restore = Restore(before);
    f()
}

/// This thread's roots, the outermost first; none: nothing is confined.
pub fn current() -> Vec<Arc<AutomationRoots>> {
    ROOTS.with(|r| r.borrow().clone())
}

/// May `path` be read here? Always, without roots in force.
pub fn check_read(path: impl AsRef<Path>) -> Result<(), AccessError> {
    current().iter().try_for_each(|r| r.check(&path, Access::Read))
}

/// May `path` be written here? Always, without roots in force.
pub fn check_write(path: impl AsRef<Path>) -> Result<(), AccessError> {
    current().iter().try_for_each(|r| r.check(&path, Access::Write))
}

/// `path` made absolute with its links followed; for a path that doesn't exist (yet), its nearest
/// existing folder's links followed and the rest appended.
///
/// A Windows network, device or non-disk verbatim prefix is refused before any of that, unless
/// `roots` already stands on the same server and share (or the same device or prefix).
fn resolve(path: &Path, roots: &AutomationRoots) -> Result<PathBuf, AccessError> {
    if path.as_os_str().is_empty() {
        return Err(AccessError::Empty);
    }
    // Checked as given: making `…\NUL` absolute gives the device path `\\.\NUL` on Windows.
    if cfg!(windows) && path.components().any(|c| matches!(c, Component::Normal(n) if n.to_str().is_some_and(is_device_name))) {
        return Err(AccessError::rejected(path, "reserved device names are not allowed"));
    }
    // Before `absolute` too: on Windows that call asks the system about the path.
    if let Some(why) = refused_prefix(path, roots) {
        return Err(AccessError::rejected(path, why));
    }
    let absolute = std::path::absolute(path).map_err(|e| AccessError::unresolved(path, &e))?;
    if let Some(why) = refused_prefix(&absolute, roots) {
        return Err(AccessError::rejected(path, why));
    }
    // The names below the nearest existing folder, last first.
    let mut missing: Vec<OsString> = vec![];
    let mut at = absolute.as_path();
    loop {
        // A link to a network path is judged from the target text. Canonicalizing it would follow
        // the link and contact that host. Only Windows has those prefixes, so other targets skip
        // the walk.
        #[cfg(windows)]
        if let Some(why) = link_leads_to_refused_prefix(at, roots) {
            return Err(AccessError::rejected(path, why));
        }
        match std::fs::canonicalize(at) {
            Ok(mut found) => {
                found.extend(missing.iter().rev());
                return Ok(found);
            }
            Err(e) => match std::fs::symlink_metadata(at) {
                Ok(m) if m.file_type().is_symlink() => return Err(AccessError::rejected(path, "a link that leads nowhere")),
                // There, yet its real path can't be had (no permission): nothing to compare.
                Ok(_) => return Err(AccessError::unresolved(path, &e)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(AccessError::unresolved(path, &e)),
            },
        }
        let parent = at.parent();
        match (at.components().next_back(), parent) {
            (Some(Component::Normal(name)), Some(parent)) => {
                missing.push(name.to_os_string());
                at = parent;
            }
            (Some(Component::ParentDir), _) => {
                return Err(AccessError::rejected(path, "parent traversal below a folder that doesn't exist"));
            }
            // Down to the root (or drive) and it doesn't exist either.
            _ => {
                let e = std::io::Error::from(std::io::ErrorKind::NotFound);
                return Err(AccessError::unresolved(path, &e));
            }
        }
    }
}

/// Why `path` must not be opened: it is a Windows network, device or non-disk verbatim path, and
/// no root already uses that prefix. A local disk path returns `None`.
///
/// The comparison is ASCII case only, so `FileServer` matches `fileserver` and U+212A does not
/// match `k`. Matching only decides whether that host may be contacted; [`inside`] still decides
/// the folder.
fn refused_prefix(path: &Path, roots: &AutomationRoots) -> Option<&'static str> {
    #[cfg(windows)]
    {
        let key = windows_prefix(path)?;
        let allowed = roots.all().any(|root| windows_prefix(root).is_some_and(|root_key| prefixes_match(&root_key, &key)));
        if allowed { None } else { Some(key.refusal()) }
    }
    #[cfg(not(windows))]
    {
        let _ = (path, roots);
        None
    }
}

/// The refusal for a link in `path`, taken from the link's own text.
///
/// Folders are inspected from the root downward with [`std::fs::symlink_metadata`], which does not
/// follow a link, and the target is read with [`std::fs::read_link`]. A link to a network path is
/// therefore refused before [`std::fs::canonicalize`] would open that host, including when the
/// link is only an ancestor of the name. At most [`MAX_LINK_HOPS`] links are followed; one more,
/// or a link whose target cannot be read, is refused instead of being opened.
#[cfg(windows)]
fn link_leads_to_refused_prefix(path: &Path, roots: &AutomationRoots) -> Option<&'static str> {
    follow_links(path, roots, MAX_LINK_HOPS)
}

/// [`link_leads_to_refused_prefix`], with `hops_left` links still allowed.
#[cfg(windows)]
fn follow_links(path: &Path, roots: &AutomationRoots, hops_left: usize) -> Option<&'static str> {
    if let Some(why) = refused_prefix(path, roots) {
        return Some(why);
    }
    let mut ancestors: Vec<&Path> = path.ancestors().collect();
    ancestors.reverse();
    for prefix in ancestors {
        // A relative path's ancestor list ends at an empty name. Absolute paths, which are all
        // this is called with, have no empty ancestor; skip it rather than treating it as missing.
        if prefix.as_os_str().is_empty() {
            continue;
        }
        if let Some(why) = refused_prefix(prefix, roots) {
            return Some(why);
        }
        let Ok(meta) = std::fs::symlink_metadata(prefix) else { return None };
        if !meta.file_type().is_symlink() {
            continue;
        }
        if hops_left == 0 {
            return Some("too many links");
        }
        let Ok(target) = std::fs::read_link(prefix) else { return Some("a link that leads nowhere") };
        let joined = if target.is_absolute() {
            target
        } else {
            match prefix.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => parent.join(target),
                _ => target,
            }
        };
        let rest = match path.strip_prefix(prefix) {
            Ok(rest) if !rest.as_os_str().is_empty() => rest,
            _ => Path::new(""),
        };
        let next = if rest.as_os_str().is_empty() { joined } else { joined.join(rest) };
        if let Some(why) = refused_prefix(&next, roots) {
            return Some(why);
        }
        return follow_links(&next, roots, hops_left - 1);
    }
    None
}

/// How many links [`link_leads_to_refused_prefix`] follows before it stops.
#[cfg(windows)]
const MAX_LINK_HOPS: usize = 40;

/// A Windows prefix that is not a local disk.
#[cfg(windows)]
enum WindowsPrefix {
    /// `\\server\share` or `\\?\UNC\server\share`.
    Unc(OsString, OsString),
    /// `\\.\device`.
    Device(OsString),
    /// `\\?\` that is neither a disk nor `UNC`.
    Verbatim(OsString),
}

#[cfg(windows)]
impl WindowsPrefix {
    /// The error text for a path with this prefix.
    fn refusal(&self) -> &'static str {
        match self {
            Self::Unc(_, _) => "UNC paths are refused unless a root is on the same server and share",
            Self::Device(_) => "device paths are refused unless a root uses the same device",
            Self::Verbatim(_) => "verbatim paths are refused unless a root uses the same prefix",
        }
    }
}

/// `path`'s Windows prefix when it is not a local disk.
#[cfg(windows)]
fn windows_prefix(path: &Path) -> Option<WindowsPrefix> {
    use std::path::Prefix;
    let Component::Prefix(prefix) = path.components().next()? else { return None };
    match prefix.kind() {
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) => None,
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => Some(WindowsPrefix::Unc(server.to_os_string(), share.to_os_string())),
        Prefix::DeviceNS(device) => Some(WindowsPrefix::Device(device.to_os_string())),
        Prefix::Verbatim(rest) => Some(WindowsPrefix::Verbatim(rest.to_os_string())),
    }
}

/// Whether `path` may be opened because `root` already stands on the same server and share,
/// device or verbatim prefix. ASCII case only.
#[cfg(windows)]
fn prefixes_match(root: &WindowsPrefix, path: &WindowsPrefix) -> bool {
    let same = |a: &std::ffi::OsStr, b: &std::ffi::OsStr| a.eq_ignore_ascii_case(b);
    match (root, path) {
        (WindowsPrefix::Unc(server, share), WindowsPrefix::Unc(path_server, path_share)) => same(server, path_server) && same(share, path_share),
        (WindowsPrefix::Device(root_device), WindowsPrefix::Device(path_device)) => same(root_device, path_device),
        (WindowsPrefix::Verbatim(root_prefix), WindowsPrefix::Verbatim(path_prefix)) => same(root_prefix, path_prefix),
        _ => false,
    }
}

/// Is `path` (resolved) `root` or inside it, component by component?
fn inside(path: &Path, root: &Path) -> bool {
    let mut path = path.components();
    root.components().all(|r| path.next() == Some(r))
}

/// Is `path` (resolved) exactly `root`, compared like [`inside`] does?
fn same(path: &Path, root: &Path) -> bool {
    path.components().eq(root.components())
}

/// A Windows device name (`CON`, `NUL`, `COM1`, `LPT¹`… also with an extension or a `:`), which
/// names no file.
fn is_device_name(component: &str) -> bool {
    let stem = component.split(['.', ':']).next().unwrap_or(component).trim_end_matches(' ').to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|n| matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
    };
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of a test's own, removed when the test ends, also when it fails.
    struct TestDir(PathBuf);

    impl std::ops::Deref for TestDir {
        type Target = Path;
        /// The folder itself.
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        /// Removes the folder and all it holds; a failure here must not hide the test's own.
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A new folder of this test's own: made here, so nothing else put it there first.
    fn fresh_dir(tag: &str) -> TestDir {
        let mut n = 0u32;
        loop {
            let dir = std::env::temp_dir().join(format!("cc-file-access-{tag}-{}-{n}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return TestDir(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => panic!("{}: {e}", dir.display()),
            }
        }
    }

    /// A fresh folder holding `in` (read root), `out` (write root) and `outside`.
    fn folders(name: &str) -> (TestDir, Arc<AutomationRoots>) {
        let base = fresh_dir(name);
        for d in ["in/sub", "out", "outside", "in2"] {
            std::fs::create_dir_all(base.join(d)).unwrap();
        }
        std::fs::write(base.join("in/a.dxf"), "0\nEOF\n").unwrap();
        std::fs::write(base.join("outside/secret.dxf"), "0\nEOF\n").unwrap();
        let roots = AutomationRoots::new(Some(&base.join("in")), Some(&base.join("out"))).unwrap().unwrap();
        (base, roots)
    }

    /// `p` as a string a command would pass.
    fn s(p: PathBuf) -> String {
        p.to_string_lossy().into_owned()
    }

    /// Paths under either root may be read; writes stay inside the write root.
    #[test]
    fn paths_inside_the_roots_pass_and_others_dont() {
        let (base, roots) = folders("inside");
        assert_eq!(roots.check(s(base.join("in/a.dxf")), Access::Read), Ok(()));
        assert_eq!(roots.check(s(base.join("in")), Access::Read), Ok(()), "the root itself");
        assert_eq!(roots.check(s(base.join("in/sub/new.dxf")), Access::Read), Ok(()), "missing files are checked by their folder");
        assert_eq!(roots.check(s(base.join("out/new/deeper/x.png")), Access::Write), Ok(()), "and by their nearest folder");
        let e = roots.check(s(base.join("outside/secret.dxf")), Access::Read).unwrap_err().to_string();
        assert!(e.starts_with("automation path rejected: outside the read root"), "{e}");
        // Reads are allowed under the write root too; writes are not allowed under the read root.
        assert_eq!(roots.check(s(base.join("out/x.png")), Access::Read), Ok(()), "the write root also grants reads");
        let e = roots.check(s(base.join("in/a.dxf")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("outside the write root"), "{e}");
    }

    /// A write-only root still permits reads inside it; reads outside both roots are refused.
    #[test]
    fn reads_are_allowed_under_either_root() {
        let (base, _) = folders("either");
        let write_only = AutomationRoots::new(None, Some(&base.join("out"))).unwrap().unwrap();
        assert_eq!(write_only.check(s(base.join("out/new.dxf")), Access::Read), Ok(()), "a file to read back");
        let e = write_only.check(s(base.join("in/a.dxf")), Access::Read).unwrap_err().to_string();
        assert!(e.contains("outside the read root (or the write root)"), "{e}");
        let read_only = AutomationRoots::new(Some(&base.join("in")), None).unwrap().unwrap();
        assert_eq!(read_only.check(s(base.join("in/a.dxf")), Access::Read), Ok(()));
        assert!(read_only.check(s(base.join("out/new.dxf")), Access::Read).is_err(), "a read root alone grants no read of another folder");
    }

    /// A write to the write root itself would put its temporary file beside the root: refused.
    #[test]
    fn writing_to_the_write_root_itself_is_refused() {
        let (base, roots) = folders("write-root");
        let out = s(base.join("out"));
        let sep = std::path::MAIN_SEPARATOR;
        for p in [out.clone(), format!("{out}{sep}."), format!("{out}{sep}..{sep}out")] {
            let e = roots.check(&p, Access::Write).unwrap_err().to_string();
            assert!(e.contains("the write root itself cannot be written"), "{p}: {e}");
        }
        assert_eq!(roots.check(&out, Access::Read), Ok(()), "reading the root stays allowed");
        assert_eq!(roots.check(s(base.join("out/new/x.png")), Access::Write), Ok(()), "a normal save inside still works");
    }

    /// `in2` starts like `in` and isn't inside it.
    #[test]
    fn a_sibling_with_the_same_prefix_is_outside() {
        let (base, roots) = folders("prefix");
        std::fs::write(base.join("in2/b.dxf"), "0\nEOF\n").unwrap();
        assert!(roots.check(s(base.join("in2/b.dxf")), Access::Read).is_err(), "in2 is not inside in");
        assert!(roots.check(format!("{}2/c.dxf", s(base.join("in"))), Access::Read).is_err());
    }

    /// `..` is followed where it can be, and refused below a missing folder.
    #[test]
    fn parent_traversal_is_resolved_or_refused() {
        let (base, roots) = folders("dotdot");
        let sep = std::path::MAIN_SEPARATOR;
        let up = format!("{}{sep}..{sep}outside{sep}secret.dxf", s(base.join("in")));
        assert!(roots.check(&up, Access::Read).unwrap_err().to_string().contains("outside the read root"), "`..` out of the root");
        let back = format!("{}{sep}..{sep}a.dxf", s(base.join("in/sub")));
        assert_eq!(roots.check(&back, Access::Read), Ok(()), "`..` that stays inside");
        let missing = format!("{}{sep}nope{sep}..{sep}..{sep}outside{sep}x.dxf", s(base.join("out")));
        let e = roots.check(&missing, Access::Write).unwrap_err().to_string();
        // Windows resolves `..` by name first (so does opening the file there): then it's outside.
        assert!(e.contains("parent traversal below a folder that doesn't exist") || e.contains("outside the write root"), "{e}");
    }

    /// A relative path means the working directory, and an empty one is refused.
    #[test]
    fn relative_paths_resolve_against_the_working_directory() {
        let (_base, roots) = folders("relative");
        // The tests' working directory is the crate's folder: not inside the roots.
        assert!(roots.check("a.dxf", Access::Read).unwrap_err().to_string().contains("outside the read root"));
        assert!(roots.check("", Access::Read).unwrap_err().to_string().contains("path is empty"));
    }

    /// A root must be a folder that exists; no roots at all confines nothing.
    #[test]
    fn a_missing_root_is_an_error_and_none_is_no_confinement() {
        let (base, _) = folders("missing");
        let e = AutomationRoots::new(Some(&base.join("nope")), None).unwrap_err().to_string();
        assert!(e.starts_with("cannot open the automation read root"), "{e}");
        let e = AutomationRoots::new(None, Some(&base.join("in/a.dxf"))).unwrap_err().to_string();
        assert!(
            e.starts_with("cannot open the automation write root")
                && e.ends_with(&std::io::Error::from(std::io::ErrorKind::NotADirectory).to_string()),
            "{e}"
        );
        assert!(AutomationRoots::new(Some(Path::new("")), None).unwrap_err().to_string().starts_with("cannot open the automation read root ``"));
        assert!(AutomationRoots::new(None, None).unwrap().is_none());
        // One root alone grants only its own access.
        let read_only = AutomationRoots::new(Some(&base.join("in")), None).unwrap().unwrap();
        let e = read_only.check(s(base.join("in/x.dxf")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("write authority is absent"), "{e}");
    }

    /// Links are judged by where they lead, so a link out is refused and one inside is fine.
    #[test]
    fn links_are_followed_before_comparing() {
        let (base, roots) = folders("links");
        #[cfg(unix)]
        let made = |target: &Path, link: &Path| std::os::unix::fs::symlink(target, link).is_ok();
        #[cfg(windows)]
        let made = |target: &Path, link: &Path| {
            let made =
                if target.is_dir() { std::os::windows::fs::symlink_dir(target, link) } else { std::os::windows::fs::symlink_file(target, link) };
            made.is_ok()
        };
        #[cfg(not(any(unix, windows)))]
        let made = |_: &Path, _: &Path| false;
        // Windows needs Developer Mode or elevation to make links: nothing to test without them.
        if !made(&base.join("outside/secret.dxf"), &base.join("in/leak.dxf")) {
            eprintln!("skipped: symbolic links can't be made here");
            return;
        }
        assert!(roots.check(s(base.join("in/leak.dxf")), Access::Read).unwrap_err().to_string().contains("outside the read root"), "a file link out");
        assert!(made(&base.join("outside"), &base.join("out/away")));
        let e = roots.check(s(base.join("out/away/new.png")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("outside the write root"), "a folder link out: {e}");
        assert!(made(&base.join("outside/gone.dxf"), &base.join("out/dangling.png")));
        let e = roots.check(s(base.join("out/dangling.png")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("a link that leads nowhere"), "writing would create the file outside: {e}");
        // A link to a folder inside the root stays inside.
        assert!(made(&base.join("in/sub"), &base.join("in/alias")));
        assert_eq!(roots.check(s(base.join("in/alias/x.dxf")), Access::Read), Ok(()));
        // A root given through a link is the folder it leads to.
        assert!(made(&base.join("in"), &base.join("in-link")));
        let linked = AutomationRoots::new(Some(&base.join("in-link")), None).unwrap().unwrap();
        assert_eq!(linked.check(s(base.join("in/a.dxf")), Access::Read), Ok(()));
    }

    /// Names are compared exactly: `Root` isn't `root`, which a case-sensitive folder can hold beside it.
    #[test]
    fn a_name_differing_only_in_case_is_not_the_root() {
        assert!(!inside(Path::new("/w/Root/x"), Path::new("/w/root")));
        assert!(!same(Path::new("/w/Root"), Path::new("/w/root")));
        assert!(inside(Path::new("/w/root/x"), Path::new("/w/root")));
        assert!(same(Path::new("/w/root"), Path::new("/w/root")));
    }

    /// The superscript ports, `COM0`, `LPT0` and the `:` form are device names.
    #[test]
    fn device_names_include_the_superscript_ports() {
        for d in ["CON", "nul", "Com1", "LPT9.txt", "aux.dxf", "NUL ", "COM¹", "lpt³.txt", "com²", "NUL:", "con:stream", "COM0", "lpt0.txt"] {
            assert!(is_device_name(d), "{d}");
        }
        for d in ["console.txt", "COM", "COM10", "LPT⁴", "a.nul", "nullable"] {
            assert!(!is_device_name(d), "{d}");
        }
    }

    /// A name that isn't text is checked as itself: the text of it names a file that isn't there,
    /// which would pass, when the name itself is a link leading out.
    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_text_is_judged_as_itself() {
        use std::os::unix::ffi::OsStrExt;
        let (base, roots) = folders("not-text");
        let name = std::ffi::OsStr::from_bytes(b"a\xff.dxf");
        let link = base.join("in").join(name);
        // APFS and others refuse such a name: nothing to test there.
        if std::os::unix::fs::symlink(base.join("outside/secret.dxf"), &link).is_err() {
            eprintln!("skipped: this file system refuses a name that isn't text");
            return;
        }
        assert!(roots.check(&link, Access::Read).is_err());
        assert_eq!(roots.check(&*link.to_string_lossy(), Access::Read), Ok(()), "as text it is another file, which isn't there");
    }

    /// A name is judged by the folder it stands in as well as by where it leads.
    #[cfg(unix)]
    #[test]
    fn a_link_standing_outside_the_write_root_is_refused() {
        let (base, roots) = folders("entry");
        std::fs::write(base.join("out/t.dxf"), "x").unwrap();
        let link = base.join("outside/link.dxf");
        std::os::unix::fs::symlink(base.join("out/t.dxf"), &link).unwrap();
        assert!(roots.check(&link, Access::Write).unwrap_err().to_string().contains("stands outside the write root"));
        assert_eq!(roots.check(&link, Access::Read), Ok(()), "reading it reads what is inside");
        let inner = base.join("out/link.dxf");
        std::os::unix::fs::symlink(base.join("out/t.dxf"), &inner).unwrap();
        assert_eq!(roots.check(&inner, Access::Write), Ok(()));
        assert_eq!(roots.check(base.join("out/new/deep/x.dxf"), Access::Write), Ok(()));
    }

    /// On a real case-sensitive folder, `Root` beside the root `root` is outside it.
    #[cfg(windows)]
    #[test]
    fn a_case_sensitive_windows_folder_can_hold_a_sibling_of_the_root() {
        let base = fresh_dir("sensitive");
        let sensitive = std::process::Command::new("fsutil").args(["file", "setCaseSensitiveInfo"]).arg(&*base).arg("enable").output();
        if !sensitive.is_ok_and(|o| o.status.success()) {
            eprintln!("this runner can't make a case-sensitive folder: skipped");
            return;
        }
        std::fs::create_dir(base.join("root")).unwrap();
        std::fs::create_dir(base.join("Root")).unwrap();
        std::fs::write(base.join("Root/secret.dxf"), "x").unwrap();
        let roots = AutomationRoots::new(Some(&base.join("root")), Some(&base.join("root"))).unwrap().unwrap();
        for p in ["Root/secret.dxf", "Root/new.dxf"] {
            assert!(roots.check(s(base.join(p)), Access::Read).is_err(), "{p}");
            assert!(roots.check(s(base.join(p)), Access::Write).is_err(), "{p}");
        }
        assert_eq!(roots.check(s(base.join("root/new.dxf")), Access::Write), Ok(()));
    }

    /// On an ordinary Windows folder any case finds the root, and device names are refused.
    #[cfg(windows)]
    #[test]
    fn windows_gives_a_root_its_real_spelling_and_refuses_devices() {
        let (base, roots) = folders("case");
        let upper = s(base.join("IN/A.DXF"));
        assert_eq!(roots.check(upper.as_str(), Access::Read), Ok(()), "{upper}");
        assert_eq!(roots.check(s(base.join("In/Sub/New.dxf")), Access::Read), Ok(()));
        let e = roots.check(s(base.join("out/NUL")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("reserved device names"), "{e}");
        assert!(roots.check(s(base.join("out/com1.txt")), Access::Write).is_err());
        assert!(roots.check(s(base.join("out/COM¹")), Access::Write).is_err());
        assert_eq!(roots.check(s(base.join("out/console.txt")), Access::Write), Ok(()));
    }

    /// A network, device or non-disk verbatim path is refused before the file system is asked.
    /// The error names the prefix. It is not the error canonicalize would return.
    #[cfg(windows)]
    #[test]
    fn a_network_path_is_refused_before_it_is_opened() {
        let (base, roots) = folders("unc");
        let paths = [
            (r"\\203.0.113.5\s\x.dwg", "UNC"),
            (r"\\?\UNC\203.0.113.5\s\x.dwg", "UNC"),
            (r"//203.0.113.5/s/x.dwg", "UNC"),
            (r"\\host@SSL\share\x.dwg", "UNC"),
            (r"\\host@SSL@443\share\x.dwg", "UNC"),
            (r"\\.\PhysicalDrive0", "device path"),
            (r"\\?\Volume{00000000-0000-0000-0000-000000000000}\x.dwg", "verbatim path"),
        ];
        for (p, kind) in paths {
            for access in [Access::Read, Access::Write] {
                let e = roots.check(p, access).unwrap_err().to_string();
                assert!(e.starts_with("automation path rejected:"), "{p}: {e}");
                assert!(e.contains(kind), "{p}: {e}");
                assert!(!e.contains("cannot resolve") && !e.to_ascii_lowercase().contains("os error"), "{p}: {e}");
            }
        }
        let e = roots.check(s(base.join("outside/secret.dxf")), Access::Read).unwrap_err().to_string();
        assert!(e.contains("outside the read root"), "{e}");

        let root = windows_prefix(Path::new(r"\\?\UNC\FileServer\Projects\work")).unwrap();
        let same = windows_prefix(Path::new(r"\\fileserver\projects\a.dwg")).unwrap();
        let other_share = windows_prefix(Path::new(r"\\fileserver\secret\a.dwg")).unwrap();
        let other_host = windows_prefix(Path::new(r"\\203.0.113.5\Projects\a.dwg")).unwrap();
        let kelvin = windows_prefix(Path::new("\\\\wor\u{212a}\\Projects\\a.dwg")).unwrap();
        assert!(prefixes_match(&root, &same), "the same server and share, in either spelling");
        assert!(!prefixes_match(&root, &other_share));
        assert!(!prefixes_match(&root, &other_host));
        assert!(!prefixes_match(&root, &kelvin), "U+212A is not k");
        assert!(windows_prefix(Path::new(r"C:\Projects\a.dwg")).is_none());
        assert!(windows_prefix(Path::new(r"\\?\C:\Projects\a.dwg")).is_none());
    }

    /// U+212A is a different folder from `k`, so a write there is outside the root and creates nothing.
    #[cfg(windows)]
    #[test]
    fn a_kelvin_sign_is_not_a_way_out_of_the_write_root() {
        let base = fresh_dir("kelvin");
        let root = base.join("work");
        std::fs::create_dir(&root).unwrap();
        let roots = AutomationRoots::new(Some(&root), Some(&root)).unwrap().unwrap();
        let sibling = base.join("wor\u{212a}").join("x.dwg");
        let e = roots.check(s(sibling), Access::Write).unwrap_err().to_string();
        assert!(e.contains("outside the write root"), "{e}");
        assert!(!base.join("wor\u{212a}").exists(), "the check must not create the folder");
        assert_eq!(roots.check(s(root.join("new.dxf")), Access::Write), Ok(()));
    }

    /// A junction needs no extra privilege. One that leads out of the write root is outside it.
    #[cfg(windows)]
    #[test]
    fn a_junction_out_of_the_write_root_is_refused() {
        let (base, roots) = folders("junction");
        let link = base.join("out").join("away");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(base.join("outside")).status();
        if !made.is_ok_and(|s| s.success()) {
            eprintln!("skipped: junctions can't be made here");
            return;
        }
        let e = roots.check(s(link.join("new.png")), Access::Write).unwrap_err().to_string();
        assert!(e.contains("outside the write root"), "{e}");
        assert!(!base.join("outside/new.png").exists());
    }

    /// A link whose text names a network path is refused before that path is opened.
    #[cfg(windows)]
    #[test]
    fn a_link_to_a_network_path_is_refused_before_it_is_followed() {
        let (base, roots) = folders("unc-link");
        let link = base.join("in/leak.dxf");
        if std::os::windows::fs::symlink_file(r"\\203.0.113.5\s\x.dwg", &link).is_err() {
            eprintln!("skipped: symbolic links can't be made here");
            return;
        }
        let e = roots.check(link.as_path(), Access::Read).unwrap_err().to_string();
        assert!(e.contains("UNC"), "{e}");
        assert!(!e.contains("cannot resolve") && !e.to_ascii_lowercase().contains("os error"), "{e}");
    }

    /// An alternate data stream is still the file it hangs off: outside the roots it is refused.
    #[cfg(windows)]
    #[test]
    fn an_alternate_stream_outside_the_roots_is_refused() {
        let (base, roots) = folders("ads");
        let e = roots.check(s(base.join("outside/secret.dxf:zone")), Access::Read).unwrap_err().to_string();
        assert!(e.contains("outside the read root"), "{e}");
        assert_eq!(roots.check(s(base.join("out/new.dxf:zone")), Access::Write), Ok(()));
    }

    /// Roots end with their scope, also when a nested scope or a panic ends it.
    #[test]
    fn scopes_nest_and_restore_after_a_panic() {
        let (base, roots) = folders("scopes");
        let outside = s(base.join("outside/secret.dxf"));
        assert_eq!(check_read(&outside), Ok(()), "nothing is confined by default");
        confine(Some(&roots), || {
            assert!(check_read(&outside).is_err());
            // A nested scope never opens what the outer one shuts: with no roots, or with others.
            confine(None, || assert!(check_read(&outside).is_err()));
            let other = AutomationRoots::folders(&[base.join("outside")], "is outside");
            confine(Some(&other), || {
                assert!(check_read(&outside).is_err());
                assert!(check_read(base.join("in/a.dxf")).is_err(), "inside one of the two only");
            });
            assert_eq!(check_read(base.join("in/a.dxf")), Ok(()), "restored after the inner scope");
        });
        assert_eq!(check_read(&outside), Ok(()), "restored after confine");
        let r = std::panic::catch_unwind(|| confine(Some(&roots), || panic!("boom")));
        assert!(r.is_err());
        assert_eq!(check_read(&outside), Ok(()), "restored after a panic");
        assert_eq!(confine(None, || check_read(&outside)), Ok(()));
    }

    /// A list of folders is one limit: each may be read and written in, one that is missing or not given whole grants nothing,
    /// and a refusal is in the words given.
    #[test]
    fn a_list_of_folders_grants_each_and_nothing_else() {
        let (base, _) = folders("list");
        let roots = AutomationRoots::folders(&[base.join("in"), base.join("out"), base.join("gone"), PathBuf::from("outside")], "is outside.");
        for ok in ["in/a.dxf", "out/new/b.pdf", "in/../out/c.pdf"] {
            std::fs::create_dir_all(base.join("out/new")).unwrap();
            assert_eq!(roots.check(base.join(ok), Access::Write), Ok(()), "{ok}");
        }
        for no in ["outside/secret.dxf", "in2/a.dxf", "gone/a.dxf", "in/../outside/secret.dxf", "in"] {
            let said = roots.check(base.join(no), Access::Write).unwrap_err().to_string();
            assert_eq!(said, format!("{} is outside.", base.join(no).display()));
        }
        assert_eq!(roots.check(base.join("in"), Access::Read), Ok(()), "a folder may be looked into");
        assert!(AutomationRoots::folders(&[], "").check(base.join("in/a.dxf"), Access::Read).is_err(), "no folder: nothing");
    }

    /// The plain device names, and names that only look like them.
    #[test]
    fn device_names() {
        for d in ["CON", "nul", "Com1", "LPT9.txt", "aux.svg", "NUL "] {
            assert!(is_device_name(d), "{d}");
        }
        for f in ["console", "com10", "lpt", "a.svg", "nul-x"] {
            assert!(!is_device_name(f), "{f}");
        }
    }
}
