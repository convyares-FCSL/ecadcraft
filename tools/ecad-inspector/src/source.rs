//! Where the protocol reads from: a [`Source`]. Today a
//! [`FileSource`], a `.ecadproj` file opened read-only by path or from dropped bytes. A live app
//! session can be another source later.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use ecad_file::verify::{VerifyReport, verify_chain, verify_stoppable};
use ecad_file::{Project, Report, Store};
use ecad_library::file::Shown;
use ecad_model::Document;
use serde_json::{Value, json};

use crate::sizes::{self, JournalSteps, Sizes};

/// A refusal in words: a stable `what`, a sentence `why` and a `way_out`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub what: &'static str,
    pub why: String,
    pub way_out: String,
}

impl Problem {
    pub fn new(what: &'static str, why: impl Into<String>, way_out: impl Into<String>) -> Self {
        Self { what, why: why.into(), way_out: way_out.into() }
    }

    /// The protocol's `error` object.
    pub fn json(&self) -> Value {
        json!({"what": self.what, "why": self.why, "way_out": self.way_out})
    }
}

/// What a source is (`hello`'s `source`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInfo {
    /// `file` (served by path) or `bytes` (dropped on the page).
    pub kind: &'static str,
    pub name: String,
    pub size: u64,
}

/// The project as the app opens it (model views).
pub struct Opened {
    pub doc: Document,
    pub report: Report,
    /// The branch it opened on.
    pub branch: String,
}

/// The Verify started on load.
#[derive(Debug, Clone, PartialEq)]
pub enum VerifyState {
    /// Not run: the file has no store this build reads.
    NotRun,
    Running {
        elapsed_ms: u64,
    },
    Done {
        elapsed_ms: u64,
        report: VerifyReport,
    },
}

/// The sizes of what the file is made of, worked out when they are first asked for.
#[derive(Debug, Clone)]
pub enum SizesState {
    NotRun,
    Running { elapsed_ms: u64 },
    Done { elapsed_ms: u64, sizes: Arc<Sizes> },
    Failed(String),
}

/// A source of everything the protocol shows.
pub trait Source: Send + Sync {
    fn describe(&self) -> SourceInfo;
    /// The file's own problem, if any: what still works is decided by
    /// [`Source::store`] and [`Source::opened`].
    fn problem(&self) -> Option<&Problem>;
    /// Raw views, history, chain and Verify; `None` when the bytes are not a database this build
    /// reads.
    fn store(&self) -> Option<&Store>;
    /// Model views.
    ///
    /// # Errors
    /// Why the project did not open.
    fn opened(&self) -> Result<&Opened, &Problem>;
    /// The chain check, computed once on load.
    fn chain(&self) -> Option<&VerifyReport>;
    fn verify(&self) -> VerifyState;
    /// The sizes of what the file is made of. The first call starts working them out on a thread of its own; none waits for them.
    fn sizes(&self) -> SizesState;
    /// The recovery journal beside the file, read now; `None` when there is none, or the file was not opened by path.
    ///
    /// # Errors
    /// It does not read, in words.
    fn journal(&self) -> Result<Option<JournalSteps>, String>;
    /// The first bytes of the file (shown for unreadable files).
    fn head(&self) -> &[u8];
    /// The file changed on disk since it was opened (served by path only).
    fn changed(&self) -> bool;
}

/// How many bytes of a file are kept to show and to classify it.
const HEAD: usize = 4_096;

/// The meta names this build reads, and what it reads (`summary`).
const CONTAINER_VERSION: u64 = 2;
const CODEC: &str = "bin/1";

/// A `.ecadproj` file, read-only.
pub struct FileSource {
    info: SourceInfo,
    head: Vec<u8>,
    problem: Option<Problem>,
    store: Option<Arc<Store>>,
    opened: Result<Opened, Problem>,
    chain: Option<VerifyReport>,
    verify: Arc<Mutex<(Instant, VerifyState)>>,
    sizes: Arc<Mutex<(Instant, SizesState)>>,
    /// Set when this source is dropped (replaced by a dropped file or a reload): its threads stop at their next check.
    stop: Arc<AtomicBool>,
    /// The path, length and modified time it was read with (served by path).
    identity: Option<(PathBuf, u64, Option<SystemTime>)>,
}

fn identity_of(path: &Path) -> (u64, Option<SystemTime>) {
    match std::fs::metadata(path) {
        Ok(m) => (m.len(), m.modified().ok()),
        Err(_) => (u64::MAX, None),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

/// A JSON meta value of `store`.
fn meta(store: &Store, name: &str) -> Option<Value> {
    store.reader().ok()?.meta(name).ok().flatten().and_then(|b| serde_json::from_slice(&b).ok())
}

/// A readable size: `1.4 GB`, `323 KB`.
pub fn size_text(n: u64) -> String {
    let f = n as f64;
    if f >= 1e9 {
        format!("{:.1} GB", f / 1e9)
    } else if f >= 1e6 {
        format!("{:.1} MB", f / 1e6)
    } else if f >= 1e3 {
        format!("{:.0} KB", f / 1e3)
    } else {
        format!("{n} bytes")
    }
}

/// What the first bytes say, before any database is opened.
fn classify_head(name: &str, size: u64, head: &[u8]) -> Option<Problem> {
    if size == 0 || name.to_ascii_lowercase().ends_with(".lock") {
        let open = name.strip_suffix(".lock").unwrap_or(name);
        return Some(Problem::new(
            "empty",
            format!("This is an empty file (`{name}` is the app's lock file when it ends in .lock)."),
            format!("Open `{open}` instead."),
        ));
    }
    if head.starts_with(ecad_file::disk::MAGIC) {
        return None;
    }
    if head.first() == Some(&b'{') && String::from_utf8_lossy(head).contains("\"ecad-inspect/") {
        return Some(Problem::new("snapshot", "This is an inspector snapshot, not a project file.", "The page opens it in Snapshots mode itself."));
    }
    Some(Problem::new(
        "not-ecad",
        format!("Not an ECAD project file (it starts with `{}`).", hex(head.get(..4).unwrap_or(head))),
        "Open a `.ecadproj` file.",
    ))
}

/// The `what` of a library file: its tables are shown, and nothing that only a project has.
pub const LIBRARY: &str = "library";

/// What the meta rows say.
fn classify_meta(store: &Store) -> Option<Problem> {
    let writer = meta(store, "writer").and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| "unknown".into());
    let format = meta(store, "format");
    if store.reader().is_ok_and(|r| Shown::of(&r).is_some()) {
        let name = meta(store, "header").and_then(|h| h.get("name")?.as_str().map(String::from)).unwrap_or_else(|| "without a name".into());
        return Some(Problem::new(LIBRARY, format!("A library, not a project: {name}."), "The Tables tab shows its rows, raw and readable."));
    }
    if format.as_ref().and_then(Value::as_str) != Some("ecad-project") {
        let f = format.as_ref().and_then(Value::as_str).unwrap_or("none");
        return Some(Problem::new("not-project", format!("An ECAD database, but its format is `{f}`."), "The inspector reads projects only."));
    }
    let cv = meta(store, "container_version").and_then(|v| v.as_u64());
    if cv != Some(CONTAINER_VERSION) {
        let shown = cv.map_or("unknown".into(), |v| v.to_string());
        return Some(Problem::new(
            "container-version",
            format!("Container version {shown}; this inspector reads {CONTAINER_VERSION}."),
            format!("Run the `ecadinspect` from the ECAD version that wrote it (writer: `{writer}`)."),
        ));
    }
    let file = meta(store, "schema_version").and_then(|v| v.as_u64()).unwrap_or(0);
    if file != ecad_file::SCHEMA_VERSION {
        return Some(Problem::new(
            "schema-version",
            format!("Not opened: {}.", ecad_file::project::OtherVersion::new(file, Some(&writer))),
            format!("The Tables tab shows its stored rows. Run the `ecadinspect` from the ECAD version that wrote it (writer: `{writer}`)."),
        ));
    }
    let codec = meta(store, "codec");
    if codec.as_ref().and_then(Value::as_str) != Some(CODEC) {
        let c = codec.as_ref().and_then(Value::as_str).unwrap_or("none");
        return Some(Problem::new(
            "schema-version",
            format!("Its rows are in the codec {c}; this inspector reads {CODEC}: rows shown raw, model not opened."),
            format!("Run the `ecadinspect` from the ECAD version that wrote it (writer: `{writer}`)."),
        ));
    }
    None
}

/// The way out when the model did not open.
const OPEN_WAY_OUT: &str = "The Tables and History tabs still show the stored rows; the Checks tab has the chain check.";

impl FileSource {
    /// Open `path` read-only (`Store::open(path, false)`), as `ecadinspect serve <file>` does.
    pub fn from_path(path: &Path) -> Self {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        let (size, modified) = identity_of(path);
        let mut head = vec![0u8; HEAD];
        let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
        head.truncate(n);
        let info = SourceInfo { kind: "file", name, size: if size == u64::MAX { 0 } else { size } };
        let mut me = Self::empty(info, head);
        me.identity = Some((path.to_path_buf(), size, modified));
        if size == u64::MAX {
            me.problem = Some(Problem::new("unreadable", format!("The file could not be read: {}.", path.display()), "Check the path."));
            return me;
        }
        if let Some(p) = classify_head(&me.info.name, size, &me.head) {
            me.problem = Some(p);
            return me;
        }
        let open = || Store::open(path, false);
        me.load(open, &|| Store::unwritable(path, false));
        me
    }

    /// Bytes dropped on the page, held in memory only.
    pub fn from_bytes(name: &str, bytes: Vec<u8>) -> Self {
        let size = bytes.len() as u64;
        let head = bytes.get(..HEAD.min(bytes.len())).unwrap_or_default().to_vec();
        let mut me = Self::empty(SourceInfo { kind: "bytes", name: name.to_string(), size }, head);
        if let Some(p) = classify_head(name, size, &me.head) {
            me.problem = Some(p);
            return me;
        }
        // One copy into the database; a second only if the project does not open (below).
        let bytes = Arc::new(bytes);
        me.load(|| Store::from_bytes(bytes.as_ref().clone()), &|| None);
        me
    }

    fn empty(info: SourceInfo, head: Vec<u8>) -> Self {
        let no = Problem::new("unavailable", "The project was not opened.", OPEN_WAY_OUT);
        Self {
            info,
            head,
            problem: None,
            store: None,
            opened: Err(no),
            chain: None,
            verify: Arc::new(Mutex::new((Instant::now(), VerifyState::NotRun))),
            sizes: Arc::new(Mutex::new((Instant::now(), SizesState::NotRun))),
            stop: Arc::new(AtomicBool::new(false)),
            identity: None,
        }
    }

    /// Open the store, classify its meta, run the chain check, open the project on the same store
    /// (a second handle only when the project does not open whole, for the raw views), and start
    /// Verify. `unwritable` says why the app could not write to the file ([`Store::unwritable`]).
    fn load(&mut self, open: impl Fn() -> Result<Store, ecad_file::StoreError>, unwritable: &dyn Fn() -> Option<ecad_file::StoreError>) {
        let first = match open() {
            Ok(s) => s,
            Err(e) => {
                self.problem = Some(Problem::new(
                    "unreadable",
                    format!("The database could not be read: {e}."),
                    "Check the app opens it; otherwise report the file.",
                ));
                return;
            }
        };
        if let Some(p) = classify_meta(&first) {
            self.problem = Some(p);
            self.store = Some(Arc::new(first));
            return;
        }
        self.chain = Some(verify_chain(&first));
        let store = match Project::open_sound(first, &open, unwritable, 0x1A5_EC7, "ecadinspect") {
            Ok(o) => {
                let branch = o.project.branch_record().name.clone();
                self.opened = Ok(Opened { doc: o.ledger.document().clone(), report: o.report, branch });
                if o.project.salvaged() {
                    // The raw views and Verify are of the file as it is, not of what was read from it.
                    match open() {
                        Ok(s) => Arc::new(s),
                        Err(_) => return,
                    }
                } else {
                    o.project.store().clone()
                }
            }
            Err(e) => {
                self.opened = Err(Problem::new("unavailable", format!("The project did not open: {e}."), OPEN_WAY_OUT));
                match open() {
                    Ok(s) => Arc::new(s),
                    Err(_) => return,
                }
            }
        };
        self.store = Some(store.clone());
        // Verify on its own thread: nothing waits for it. A replaced source drops
        // its result with it.
        let slot = self.verify.clone();
        let stop = self.stop.clone();
        if let Ok(mut g) = slot.lock() {
            *g = (Instant::now(), VerifyState::Running { elapsed_ms: 0 });
        }
        let spawned = std::thread::Builder::new().name("ecadinspect-verify".into()).spawn(move || {
            let started = Instant::now();
            // Stopped when the source is dropped: nobody reads the result any more.
            let Some(report) = verify_stoppable(&store, &|| stop.load(Ordering::Relaxed)) else { return };
            let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            if let Ok(mut g) = slot.lock() {
                g.1 = VerifyState::Done { elapsed_ms, report };
            }
        });
        if spawned.is_err()
            && let Ok(mut g) = self.verify.lock()
        {
            g.1 = VerifyState::NotRun;
        }
    }

    /// Wait for Verify to finish (tests and `ecadinspect verify`-like callers), at most `limit`.
    pub fn wait_verified(&self, limit: std::time::Duration) -> VerifyState {
        // A limit too far ahead to add is no limit.
        let until = Instant::now().checked_add(limit);
        loop {
            let s = self.verify();
            if !matches!(s, VerifyState::Running { .. }) || until.is_some_and(|u| Instant::now() >= u) {
                return s;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Start working out the sizes, on a thread of its own.
    fn start_sizes(&self, store: Arc<Store>) -> SizesState {
        let (path, len) = (self.path().map(Path::to_path_buf), self.info.size);
        let (slot, stop) = (self.sizes.clone(), self.stop.clone());
        let spawned = std::thread::Builder::new().name("ecadinspect-sizes".into()).spawn(move || {
            let started = Instant::now();
            let stop = || stop.load(Ordering::Relaxed);
            let found = match &path {
                Some(path) => sizes::of_file(path, false, &stop),
                // Dropped bytes are in the one database in memory: there is nothing to open again.
                None => store.reader().map(|r| {
                    let again = || Err(ecad_file::StoreError::Engine("the file is in memory only and cannot be opened again".into()));
                    sizes::of(Some((r, store)), &again, len, false, &stop)
                }),
            };
            let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let state = match found {
                // Stopped: nobody reads the result any more.
                Ok(None) => return,
                Ok(Some(sizes)) => SizesState::Done { elapsed_ms, sizes: Arc::new(sizes) },
                Err(e) => SizesState::Failed(e.to_string()),
            };
            if let Ok(mut g) = slot.lock() {
                g.1 = state;
            }
        });
        match spawned {
            Ok(_) => SizesState::Running { elapsed_ms: 0 },
            Err(e) => SizesState::Failed(e.to_string()),
        }
    }

    /// Whether this source asked its Verify thread to stop (tests).
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// The path it was opened from, when served by path.
    pub fn path(&self) -> Option<&Path> {
        self.identity.as_ref().map(|(p, _, _)| p.as_path())
    }
}

impl Drop for FileSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Source for FileSource {
    fn describe(&self) -> SourceInfo {
        self.info.clone()
    }

    fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    fn store(&self) -> Option<&Store> {
        self.store.as_deref()
    }

    fn opened(&self) -> Result<&Opened, &Problem> {
        if let Some(p) = &self.problem {
            return Err(p);
        }
        self.opened.as_ref()
    }

    fn chain(&self) -> Option<&VerifyReport> {
        self.chain.as_ref()
    }

    fn verify(&self) -> VerifyState {
        match self.verify.lock() {
            Ok(g) => match &g.1 {
                VerifyState::Running { .. } => VerifyState::Running { elapsed_ms: u64::try_from(g.0.elapsed().as_millis()).unwrap_or(u64::MAX) },
                other => other.clone(),
            },
            Err(_) => VerifyState::NotRun,
        }
    }

    fn sizes(&self) -> SizesState {
        let (Ok(mut g), Some(store)) = (self.sizes.lock(), &self.store) else { return SizesState::NotRun };
        match &g.1 {
            SizesState::NotRun => {
                // The thread takes the lock only once it is done, so it waits for this.
                *g = (Instant::now(), self.start_sizes(store.clone()));
                g.1.clone()
            }
            SizesState::Running { .. } => SizesState::Running { elapsed_ms: u64::try_from(g.0.elapsed().as_millis()).unwrap_or(u64::MAX) },
            done => done.clone(),
        }
    }

    fn journal(&self) -> Result<Option<JournalSteps>, String> {
        self.path().map_or(Ok(None), sizes::journal_of)
    }

    fn head(&self) -> &[u8] {
        &self.head
    }

    fn changed(&self) -> bool {
        match &self.identity {
            Some((path, len, modified)) => identity_of(path) != (*len, *modified),
            None => false,
        }
    }
}
