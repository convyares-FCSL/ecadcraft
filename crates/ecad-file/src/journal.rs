//! The recovery journal: a side file that holds a project's newest transactions until they are written
//! to the `.ecadproj` file, so a session that stops before that loses nothing.
//!
//! # Semantics
//! - **Where.** Beside the project file, `<name>.ecadproj.journal` ([`beside`]); for a project with no
//!   file, or whose file is not where it was, `<settings folder>/recovery/<project ID>.journal` ([`untitled`]). Only the session
//!   holding the project's writer lock writes or reads it.
//! - **Header.** One line: `ecad-journal/3`, the project ID, the branch ID, and the base (the
//!   `seq` and chain value of the file's head when the journal started; seq 0 and the project's
//!   chain seed with no file).
//! - **Frames.** One per transaction after the base, in order: the record's length (`u32`, little
//!   endian), the transaction record exactly as it is written to the file ([`crate::compact`]), its chain
//!   value (32 bytes), and CRC-32C over the three (`u32`, little endian). No record type, field or
//!   op of its own: a journal holds `.ecadproj` transaction records and nothing else.
//! - **Names.** A record uses the names and sessions of the steps before it by number. Those up to the base are in the
//!   file; each one after comes with the first record that uses it, so a journal needs nothing of the file but that.
//! - **Reading** ([`read`]) checks the header against the file, then each frame: its size, its
//!   CRC, its chain value over the one before it and the record, the record's `seq`, and the record's own
//!   decoding limits. The first frame that fails ends the read; what came before it is the valid
//!   prefix. A torn last frame (the session ended in the middle of a write) is the normal crash
//!   case and is not called damage; a frame whose length reaches past the end while a whole frame
//!   follows its record is damage.
//!   What was written and never flushed can be lost in a power cut, and some systems leave zeros for it: a last frame
//!   that reaches into zeros up to the journal's end is torn too, and a journal of nothing but zeros is empty.
//! - **Writing** ([`Writer`]) hands frames to the operating system, which keeps them if this program ends; a flush
//!   ([`Writer::flush`]), on any thread and while more is written, puts them on the disk. Frames are only ever added at
//!   the end, so whatever reaches the disk first, reading gives a run of them from the first: at least those flushed.
//! - A journal written to is never emptied: a refused batch ([`JournalError::Full`], [`JournalError::Encode`]) leaves
//!   the frames before it, and after a failed write or flush [`Writer::reopen`] writes the same bytes again over those
//!   after the last flush.
//! - **Caps.** Header [`MAX_HEADER`] bytes, one record [`MAX_RECORD`] bytes, [`MAX_FRAMES`] frames,
//!   the whole journal [`MAX_JOURNAL`] bytes; a larger journal is refused without being read.
//!
//! The chain is the file's unkeyed SHA-256: it catches damage, mix-ups and journals of another
//! project, branch or base, not deliberate forgery. What a journal holds is checked again by the
//! ledger when it is put back, as any commit is.
//!
//! Excludes: when to write, and putting the work back (the engine).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_store::disk::{self, AppendFile, FlushFile};

use ecad_model::{ProjectId, RecordedTx, Transaction};

use crate::chain::{self, Hash};
use crate::compact::{self, Names};
use crate::record;

/// The header's first word, naming the journal's format.
pub const MAGIC: &str = "ecad-journal/3";
/// Appended to the project file's name for its journal.
pub const SUFFIX: &str = ".journal";
/// Appended to a journal's name when it cannot be read; the open says why.
pub const REFUSED: &str = ".refused";
/// Appended to a journal's name when the person wants its work offered no more.
pub const LET_GO: &str = ".let-go";
/// Most bytes of the header line, its line feed included.
pub const MAX_HEADER: usize = 4096;
/// Most bytes of one transaction record.
pub const MAX_RECORD: u32 = 16 << 20;
/// Most frames a journal holds.
pub const MAX_FRAMES: u64 = 1_000_000;
/// Most bytes of a whole journal.
pub const MAX_JOURNAL: u64 = 256 << 20;

/// Bytes of a frame around its record: length, chain value, CRC.
const FRAME_OVERHEAD: usize = 4 + 32 + 4;

/// The journal beside the project file at `file`.
pub fn beside(file: &Path) -> PathBuf {
    disk::sibling(file, SUFFIX)
}

/// The folder in the settings folder that holds the journals of projects with no file yet. It is
/// made with the first such journal and removed when its last file goes.
pub const RECOVERY_FOLDER: &str = "recovery";

/// The journal of a project with no file yet, in the settings folder `settings`.
pub fn untitled(settings: &Path, project: ProjectId) -> PathBuf {
    settings.join(RECOVERY_FOLDER).join(format!("{:032x}{SUFFIX}", project.0))
}

/// What a journal continues: the project, the branch, and the step of the branch it starts after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub project: ProjectId,
    pub branch: [u8; 16],
    pub base_seq: u64,
    pub base_chain: Hash,
}

impl Header {
    /// The header a journal of project `id` with no file yet starts from: its main branch, before
    /// any transaction, at the project's chain seed.
    pub fn untitled(id: ProjectId) -> Self {
        Header {
            project: id,
            branch: crate::schema::BranchId::main_of(id.0).0,
            base_seq: 0,
            base_chain: chain::seed(chain::ChainKind::Project, id.0),
        }
    }

    fn line(&self) -> String {
        let branch: String = self.branch.iter().map(|b| format!("{b:02x}")).collect();
        format!("{MAGIC} {:032x} {branch} {} {}\n", self.project.0, self.base_seq, chain::hex(&self.base_chain))
    }

    fn parse(line: &str) -> Option<Header> {
        let mut words = line.split(' ');
        if words.next()? != MAGIC {
            return None;
        }
        let project = ProjectId(ecad_model::hex_id(words.next()?)?);
        let branch = ecad_model::hex_id(words.next()?)?.to_be_bytes();
        let base_seq: u64 = words.next()?.parse().ok()?;
        let base_chain = chain::parse_hex(words.next()?)?;
        if words.next().is_some() || base_seq > crate::canonical::MAX_SAFE_INTEGER {
            return None;
        }
        Some(Header { project, branch, base_seq, base_chain })
    }
}

/// The file's side of the check: what a journal must continue to be recovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHead {
    pub project: ProjectId,
    pub branch: [u8; 16],
    pub seq: u64,
    pub chain: Hash,
    /// The names and sessions the branch's steps use up to there.
    pub names: Names,
}

/// Why a journal could not be written or is refused.
///
/// # Semantics
/// The `Display` text is what a person reads. Nothing in the project file was changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JournalError {
    /// The system refused a read or write.
    #[error("the journal could not be read or written: {0}")]
    Io(String),
    /// Larger than [`MAX_JOURNAL`]; not read.
    #[error("the journal is larger than {MAX_JOURNAL} bytes")]
    TooLarge,
    /// The journal is full (frames or bytes); Save empties it.
    #[error("the journal is full; save the project to go on keeping unsaved work safe")]
    Full,
    /// No valid header line.
    #[error("the journal does not start with an {MAGIC} header")]
    Header,
    /// Another project's journal.
    #[error("the journal belongs to another project")]
    OtherProject,
    /// Another branch's journal.
    #[error("the journal belongs to another branch of the project")]
    OtherBranch,
    /// The journal starts after the file's head: the file is older than the work it holds.
    #[error("the journal starts at transaction {base}, after the file's last saved transaction {head}")]
    Ahead { base: u64, head: u64 },
    /// The journal and the file differ at this transaction.
    #[error("the journal does not continue the file at transaction {0}")]
    Diverged(u64),
    /// A transaction that does not follow the last one written.
    #[error("transaction {got} does not follow transaction {after} in the journal")]
    Gap { after: u64, got: u64 },
    /// A transaction that could not be encoded.
    #[error("a transaction could not be written to the journal: {0}")]
    Encode(String),
}

impl From<std::io::Error> for JournalError {
    fn from(e: std::io::Error) -> Self {
        JournalError::Io(e.to_string())
    }
}

/// Writes a journal: frames appended in batches, the header in one write with the first.
#[derive(Debug)]
pub struct Writer {
    file: AppendFile,
    path: PathBuf,
    header: Header,
    /// The names known after the last frame written.
    names: Names,
    /// Where the journal ends, as written.
    at: Mark,
    /// How much of it is flushed.
    safe: Mark,
    /// Most frames this journal may hold ([`MAX_FRAMES`] unless lowered for a test).
    max_frames: u64,
}

/// A flush of what a [`Writer`] had written when it was made, to be run on any thread and then told to
/// [`Writer::flushed`].
#[derive(Debug)]
pub struct Flush {
    file: Arc<FlushFile>,
    to: Mark,
}

impl Flush {
    /// Put it on the disk.
    ///
    /// # Errors
    /// [`JournalError::Io`]: [`Writer::reopen`] writes it again.
    pub fn run(&self) -> Result<(), JournalError> {
        Ok(self.file.flush()?)
    }

    /// The last transaction it covers.
    pub fn head(&self) -> u64 {
        self.to.seq
    }
}

impl Writer {
    /// Create (or replace) the journal at `path`, empty until the first [`Writer::write`] writes `header` and its
    /// frames in one write. `names` are those known at its base. Its folder is made if needed.
    ///
    /// # Errors
    /// [`JournalError::Io`].
    pub fn create(path: &Path, header: &Header, names: Names) -> Result<Writer, JournalError> {
        let start = Mark { end: 0, seq: header.base_seq, chain: header.base_chain, frames: 0, names: names.len() };
        Ok(Writer {
            file: AppendFile::create(path)?,
            path: path.to_path_buf(),
            header: *header,
            names,
            at: start,
            safe: start,
            max_frames: MAX_FRAMES,
        })
    }

    /// Hold at most `frames` transactions (never more than [`MAX_FRAMES`]): a test of a full
    /// journal.
    pub fn limit(&mut self, frames: u64) {
        self.max_frames = frames.min(MAX_FRAMES);
    }

    /// After a failed write or flush: open the journal again and go back to the last flush. The transactions after it
    /// are to be written again; their bytes are the same, and those there already stay until they are written over.
    ///
    /// # Errors
    /// [`JournalError::Io`]; the writer stays as it was, to try again.
    pub fn reopen(&mut self) -> Result<(), JournalError> {
        self.file = AppendFile::again(&self.path, self.safe.end)?;
        self.at = self.safe;
        self.names.truncate(self.at.names);
        Ok(())
    }

    /// The journal's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How long the journal is, as far as its writes went well.
    pub fn written_bytes(&self) -> u64 {
        self.at.end
    }

    /// The last transaction written (the base when none).
    pub fn head(&self) -> u64 {
        self.at.seq
    }

    /// Append the transactions of `txs` after [`Writer::head`] (those at or before it are skipped),
    /// in one write, without a flush. Returns how many were written.
    ///
    /// # Errors
    /// A gap in `seq`, a record that does not encode, or [`JournalError::Full`]: nothing of the
    /// batch is written and the journal is as before. [`JournalError::Io`]: the write failed and how
    /// much of it reached the file is unknown; [`Writer::reopen`] goes on after what was flushed.
    pub fn write(&mut self, txs: &[Transaction]) -> Result<usize, JournalError> {
        let written = self.write_frames(txs);
        // A batch that was not written brought no names.
        self.names.truncate(self.at.names);
        written
    }

    fn write_frames(&mut self, txs: &[Transaction]) -> Result<usize, JournalError> {
        let mut buf = if self.at.end == 0 { self.header.line().into_bytes() } else { Vec::new() };
        let mut to = self.at;
        for tx in txs.iter().filter(|t| t.seq > self.at.seq) {
            if Some(tx.seq) != to.seq.checked_add(1) {
                return Err(JournalError::Gap { after: to.seq, got: tx.seq });
            }
            let rec = record::bytes(tx, &mut self.names).map_err(|e| JournalError::Encode(e.to_string()))?;
            let len = u32::try_from(rec.len()).ok().filter(|n| *n <= MAX_RECORD).ok_or(JournalError::Full)?;
            let hash = chain::tx_hash(&to.chain, &rec);
            let start = buf.len();
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(&rec);
            buf.extend_from_slice(&hash);
            let crc = crate::crc32c(buf.get(start..).unwrap_or_default());
            buf.extend_from_slice(&crc.to_le_bytes());
            to = Mark { end: 0, seq: tx.seq, chain: hash, frames: to.frames + 1, names: self.names.len() };
        }
        let written = usize::try_from(to.frames - self.at.frames).unwrap_or(usize::MAX);
        if written == 0 {
            return Ok(0);
        }
        to.end = self.at.end.saturating_add(buf.len() as u64);
        if to.frames > self.max_frames || to.end > MAX_JOURNAL {
            return Err(JournalError::Full);
        }
        self.file.write(&buf)?;
        self.at = to;
        Ok(written)
    }

    /// The flush of everything written so far; `None` when all of it is flushed.
    pub fn flush(&self) -> Option<Flush> {
        (self.safe != self.at).then(|| Flush { file: self.file.flusher(), to: self.at })
    }

    /// `f`, made since the last [`Writer::reopen`], went well.
    pub fn flushed(&mut self, f: &Flush) {
        self.safe = f.to;
    }

    /// [`Writer::write`], then the flush, in one.
    ///
    /// # Errors
    /// As [`Writer::write`]; [`JournalError::Io`] when the flush failed too.
    pub fn append(&mut self, txs: &[Transaction]) -> Result<usize, JournalError> {
        let written = self.write(txs)?;
        if let Some(f) = self.flush() {
            f.run()?;
            self.flushed(&f);
        }
        Ok(written)
    }
}

/// What a journal holds that the file does not: the transactions to recover, and where each
/// ends in the journal, so writing can resume after the ones kept ([`Writer::resume`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Recoverable {
    pub header: Header,
    /// The transactions after the file's head, in order (the valid prefix).
    pub txs: Vec<RecordedTx>,
    /// Why reading stopped before the journal's end, when a frame was damaged; `None` when the
    /// journal read to its end or ended in a torn frame.
    pub cut: Option<String>,
    /// Where the journal stands at the file's head: byte offset, chain value and frames before.
    start: Mark,
    /// Where the journal stands after each of [`Recoverable::txs`].
    marks: Vec<Mark>,
    /// The names known after the last of them, and how many of them at the journal's base.
    names: Names,
    at_base: (usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Mark {
    end: u64,
    seq: u64,
    chain: Hash,
    frames: u64,
    /// How many names and sessions are known there.
    names: (usize, usize),
}

/// Read and check the journal at `path` against the file's head `file`. `Ok(None)` when there is
/// no journal there, or an empty one: its writer ended before the first change was written, or the power went before it was
/// flushed.
///
/// # Errors
/// [`JournalError`] when nothing can be offered: the journal cannot be read, is too large, has no
/// valid header, belongs to another project or branch, starts after the file's head, or does not
/// continue the file. Damage after a valid prefix is not an error: [`Recoverable::cut`] says why
/// the prefix ends.
pub fn read(path: &Path, file: &FileHead) -> Result<Option<Recoverable>, JournalError> {
    whole(path)?.map(|bytes| check(&bytes, file)).transpose()
}

/// [`read`] the journal at `path` of `project`, which has no file: from its first step.
///
/// # Errors
/// As [`read`].
pub fn read_untitled(path: &Path, project: ProjectId) -> Result<Option<Recoverable>, JournalError> {
    let start = Header::untitled(project);
    read(path, &FileHead { project, branch: start.branch, seq: 0, chain: start.base_chain, names: Names::default() })
}

/// The bytes of the journal at `path`; `None` when there is none, or an empty one.
pub(crate) fn whole(path: &Path) -> Result<Option<Vec<u8>>, JournalError> {
    let len = match disk::len(path) {
        Ok(0) => return Ok(None),
        Ok(n) => n,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if len > MAX_JOURNAL {
        return Err(JournalError::TooLarge);
    }
    // Read through the cap, so a journal that grew since is refused, never read whole.
    let bytes = disk::retry_transient(|| disk::read_up_to(path, MAX_JOURNAL.saturating_add(1)))?;
    if bytes.len() as u64 > MAX_JOURNAL {
        return Err(JournalError::TooLarge);
    }
    if bytes.iter().all(|b| *b == 0) {
        return Ok(None);
    }
    Ok(Some(bytes))
}

/// The header of a journal's bytes, and where its first frame begins.
fn header_of(bytes: &[u8]) -> Result<(Header, usize), JournalError> {
    let end = bytes.iter().take(MAX_HEADER).position(|b| *b == b'\n').ok_or(JournalError::Header)?;
    let line = std::str::from_utf8(bytes.get(..end).unwrap_or_default()).map_err(|_| JournalError::Header)?;
    Ok((Header::parse(line).ok_or(JournalError::Header)?, end + 1))
}

/// One transaction of a journal, as it is stored.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub seq: u64,
    /// The frame's bytes: the record with its length, chain value and checksum.
    pub frame: Vec<u8>,
    pub chain: Hash,
    /// The record as JSON.
    pub record: serde_json::Value,
}

/// Every transaction the journal at `path` holds, saved to the file since or not, up to the first that does not read, and why that one does
/// not (`None` at the journal's end, or a torn last frame). `names` gives the names of a branch of the file. `Ok(None)` as [`read`].
/// It does not check that the journal continues the file.
///
/// # Errors
/// The journal cannot be read, is too large, or has no valid header; or `names` failed.
pub fn list(
    path: &Path, names: impl FnOnce([u8; 16]) -> Result<Names, crate::StoreError>,
) -> Result<Option<(Vec<Listed>, Option<String>)>, JournalError> {
    let Some(bytes) = whole(path)? else { return Ok(None) };
    let (header, mut at) = header_of(&bytes)?;
    let mut names = names(header.branch).map_err(|e| JournalError::Io(e.to_string()))?.at(header.base_seq);
    let (mut chain, mut seq) = (header.base_chain, header.base_seq);
    let mut out = Vec::new();
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        match frame(rest, &chain, seq, &mut names, &decoded) {
            Frame::Torn => break,
            Frame::Bad(_) if ends_in_zeros(rest) => break,
            Frame::Bad(why) => return Ok(Some((out, Some(format!("transaction {}: {why}", seq.saturating_add(1)))))),
            Frame::Good { seq: own_seq, chain: own, used, .. } => {
                let stored = rest.get(..used).unwrap_or_default();
                let record = stored.get(4..used.saturating_sub(FRAME_OVERHEAD - 4)).unwrap_or_default();
                let record = record::value(record, &names).map_err(|e| JournalError::Io(e.to_string()))?;
                (chain, seq) = (own, own_seq);
                out.push(Listed { seq, frame: stored.to_vec(), chain, record });
                at = at.saturating_add(used);
            }
        }
    }
    Ok(Some((out, None)))
}

/// The header of the journal at `path`, read alone (at most [`MAX_HEADER`] bytes): what a journal of
/// a project with no file continues.
///
/// # Errors
/// The journal cannot be read or has no valid header.
pub fn read_header(path: &Path) -> Result<Header, JournalError> {
    let buf = disk::read_up_to(path, MAX_HEADER as u64)?;
    let end = buf.iter().position(|b| *b == b'\n').ok_or(JournalError::Header)?;
    let line = std::str::from_utf8(buf.get(..end).unwrap_or_default()).map_err(|_| JournalError::Header)?;
    Header::parse(line).ok_or(JournalError::Header)
}

/// What of a journal comes after the file's head, each transaction as `T`.
struct Followed<T> {
    header: Header,
    txs: Vec<T>,
    cut: Option<String>,
    start: Mark,
    marks: Vec<Mark>,
    names: Names,
    at_base: (usize, usize),
}

/// [`read`] on a journal's bytes.
///
/// # Errors
/// As [`read`].
pub fn check(bytes: &[u8], file: &FileHead) -> Result<Recoverable, JournalError> {
    let Followed { header, txs, cut, start, marks, names, at_base } = follow(bytes, file, decoded)?;
    Ok(Recoverable { header, txs, cut, start, marks, names, at_base })
}

/// The records after the file's head in a journal's bytes, each with its `seq`, as they were written and whatever they say; and why
/// reading stopped before the journal's end, if it did. `file` is the head of a file whose records are written as the journal's are.
///
/// # Errors
/// As [`read`].
pub(crate) fn pending(bytes: &[u8], file: &FileHead) -> Result<(Vec<(u64, serde_json::Value)>, Option<String>), JournalError> {
    let found = follow(bytes, file, Ok)?;
    Ok((found.marks.iter().map(|m| m.seq).zip(found.txs).collect(), found.cut))
}

fn follow<T>(bytes: &[u8], file: &FileHead, take: impl Fn(serde_json::Value) -> Result<T, crate::FileError>) -> Result<Followed<T>, JournalError> {
    let (header, mut at) = header_of(bytes)?;
    if header.project != file.project {
        return Err(JournalError::OtherProject);
    }
    if header.branch != file.branch {
        return Err(JournalError::OtherBranch);
    }
    if header.base_seq > file.seq {
        return Err(JournalError::Ahead { base: header.base_seq, head: file.seq });
    }
    if header.base_seq == file.seq && header.base_chain != file.chain {
        return Err(JournalError::Diverged(file.seq));
    }
    let mut names = file.names.clone().at(header.base_seq);
    let mut mark = Mark { end: at as u64, seq: header.base_seq, chain: header.base_chain, frames: 0, names: names.len() };
    let mut start = mark;
    let at_base = mark.names;
    let mut txs = Vec::new();
    let mut marks = Vec::new();
    let mut cut = None;
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        match frame(rest, &mark.chain, mark.seq, &mut names, &take) {
            Frame::Torn => break,
            Frame::Bad(_) if ends_in_zeros(rest) => break,
            Frame::Bad(why) => {
                cut = Some(format!("the journal is damaged at transaction {}: {why}", mark.seq.saturating_add(1)));
                break;
            }
            Frame::Good { seq, tx, chain: hash, used } => {
                if mark.frames >= MAX_FRAMES {
                    cut = Some(format!("the journal holds more than {MAX_FRAMES} transactions"));
                    break;
                }
                at = at.saturating_add(used);
                mark = Mark { end: at as u64, seq, chain: hash, frames: mark.frames + 1, names: names.len() };
                if mark.seq == file.seq && hash != file.chain {
                    return Err(JournalError::Diverged(mark.seq));
                }
                if mark.seq > file.seq {
                    txs.push(tx);
                    marks.push(mark);
                } else {
                    start = mark;
                }
            }
        }
    }
    // Work saved after the journal started that the journal never reached: nothing to recover.
    if mark.seq < file.seq {
        txs.clear();
        marks.clear();
    }
    Ok(Followed { header, txs, cut, start, marks, names, at_base })
}

impl Recoverable {
    /// When the last change here, read from the journal at `path`, was made, in milliseconds since 1970; 0 when that is not
    /// known. The file's own time is when the disk took it, which can be seconds later, so it counts only for a change that
    /// has no time.
    pub fn changed_ms(&self, path: &Path) -> u64 {
        let written = || disk::modified(path).ok()?.duration_since(std::time::UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_millis()).ok());
        self.txs.last().and_then(|t| t.time_ms).or_else(written).unwrap_or_default()
    }

    /// The names known at the journal's base, to begin it again.
    pub fn names_at_base(&self) -> Names {
        let mut names = self.names.clone();
        names.truncate(self.at_base);
        names
    }
}

impl Writer {
    /// Go on writing the journal at `path` that `r` was read from, after its first `kept`
    /// transactions (those the ledger accepted): what follows them is cut off first.
    ///
    /// # Errors
    /// [`JournalError::Io`].
    pub fn resume(path: &Path, r: &Recoverable, kept: usize) -> Result<Writer, JournalError> {
        let m = match kept.checked_sub(1) {
            Some(i) => r.marks.get(i).copied().unwrap_or(r.start),
            None => r.start,
        };
        let mut names = r.names.clone();
        names.truncate(m.names);
        let file = AppendFile::resume(path, m.end)?;
        Ok(Writer { file, path: path.to_path_buf(), header: r.header, names, at: m, safe: m, max_frames: MAX_FRAMES })
    }
}

/// Whether the frame at the start of `rest` reaches into zeros that go on to the journal's end: the power went before its
/// bytes were on the disk. As many zeros as follow a whole frame by chance do not count.
fn ends_in_zeros(rest: &[u8]) -> bool {
    let zeros = rest.iter().rev().take_while(|b| **b == 0).count();
    let used = le32(rest, 0).map_or(0, |n| n as usize).saturating_add(FRAME_OVERHEAD);
    zeros >= 8 && used > rest.len() - zeros
}

/// Whether the record at the start of the frame `rest` (after its length) ends well before the
/// bytes do, leaving room for its chain value, CRC and at least one more frame's length: then the
/// session did not end while writing this frame, and a length past the end is damage.
fn whole_frame_follows(rest: &[u8]) -> bool {
    let Some(body) = rest.get(4..) else { return false };
    compact::first_value(body).is_ok_and(|n| n.saturating_add(FRAME_OVERHEAD) < body.len())
}

enum Frame<T> {
    Good {
        seq: u64,
        tx: T,
        chain: Hash,
        used: usize,
    },
    /// Shorter than its own length says: the session ended while writing it.
    Torn,
    Bad(String),
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    let b: [u8; 4] = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(b))
}

/// The transaction a record holds.
fn decoded(v: serde_json::Value) -> Result<RecordedTx, crate::FileError> {
    record::decode_tx(&v).map_err(crate::FileError::Decode)
}

/// The frame at the start of `rest`, after step `seq` with chain value `prev`, its record read by `take`. `names` gets those its record
/// brings.
fn frame<T>(rest: &[u8], prev: &Hash, seq: u64, names: &mut Names, take: &impl Fn(serde_json::Value) -> Result<T, crate::FileError>) -> Frame<T> {
    let Some(len) = le32(rest, 0) else { return Frame::Torn };
    if len > MAX_RECORD {
        return Frame::Bad(format!("a record is longer than {MAX_RECORD} bytes"));
    }
    let len = len as usize;
    let Some(used) = len.checked_add(FRAME_OVERHEAD) else { return Frame::Bad("a record's length does not fit".into()) };
    if rest.len() < used {
        return if whole_frame_follows(rest) { Frame::Bad("its length is damaged".into()) } else { Frame::Torn };
    }
    let body_end = 4 + len + 32;
    let (Some(body), Some(crc)) = (rest.get(..body_end), le32(rest, body_end)) else { return Frame::Torn };
    if crate::crc32c(body) != crc {
        return Frame::Bad("its checksum does not match".into());
    }
    let (Some(rec), Some(stored)) = (body.get(4..4 + len), body.get(4 + len..).and_then(|c| <Hash>::try_from(c).ok())) else {
        return Frame::Torn;
    };
    let value = match record::value(rec, names) {
        Ok(v) => v,
        Err(e) => return Frame::Bad(e.to_string()),
    };
    if let Err(e) = record::check_limits(&value) {
        return Frame::Bad(e.to_string());
    }
    let Some(own) = record::seq_of(&value).filter(|own| Some(*own) == seq.checked_add(1)) else {
        return Frame::Bad("it does not follow the transaction before".into());
    };
    if chain::tx_hash(prev, rec) != stored {
        return Frame::Bad("its chain value does not match its record and the transaction before".into());
    }
    if let Err(e) = compact::carried(rec).and_then(|c| names.take_in(c, seq.saturating_add(1))) {
        return Frame::Bad(e.to_string());
    }
    match take(value) {
        Ok(tx) => Frame::Good { seq: own, tx, chain: stored, used },
        Err(why) => Frame::Bad(why.to_string()),
    }
}

/// Set the journal at `path` aside by appending `suffix` ([`REFUSED`] or [`LET_GO`]) to its
/// name, replacing an earlier one. Returns the new path.
///
/// # Errors
/// The rename failed; the journal is where it was.
pub fn set_aside(path: &Path, suffix: &str) -> std::io::Result<PathBuf> {
    let to = disk::sibling(path, suffix);
    disk::replace(path, &to)?;
    Ok(to)
}

/// What to say of the journal at `path` that could not be read now (`e`): it is left as it is, for
/// the next open.
pub fn left_unread(path: &Path, e: &JournalError) -> String {
    format!(
        "A recovery journal was found but could not be read now ({e}); it was left as it is at {} and is read again when the project is next opened.",
        path.display()
    )
}

/// Copy the journal at `path` beside it with `suffix` added (replacing an earlier copy), keeping
/// it as it is. Returns the copy's path.
///
/// # Errors
/// The copy could not be written.
pub fn keep_copy(path: &Path, suffix: &str) -> std::io::Result<PathBuf> {
    let to = disk::sibling(path, suffix);
    disk::copy(path, &to)?;
    Ok(to)
}

/// Delete the journal (or its lock file) at `path`; nothing there is not an error. When it was the
/// last file in the settings folder's [`RECOVERY_FOLDER`], that folder goes too.
///
/// # Errors
/// The journal could not be removed.
pub fn remove(path: &Path) -> std::io::Result<()> {
    match disk::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    if let Some(dir) = path.parent().filter(|d| d.file_name().is_some_and(|n| n == RECOVERY_FOLDER)) {
        disk::remove_dir_if_empty(dir);
    }
    Ok(())
}
