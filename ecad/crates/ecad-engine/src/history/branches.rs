//! Branch actions: create, rename, switch, archive, reopen.

use super::points::point_at;
use super::replies::{BranchChanged, BranchListRow, BranchReply, BranchesReply, StepAt, SwitchbranchReply};
use super::*;
use crate::ProjectError;
use crate::file::ProjectFileError;

/// The branch list. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct BranchesParams {}

/// `branches`: every branch.
pub enum Branches {}
impl Request for Branches {
    const ID: &'static str = "branches";
    type Params = BranchesParams;
    type Reply = BranchesReply;
}

impl Command for Branches {
    fn run(_: BranchesParams, s: &mut Session) -> Result<BranchesReply, CmdError> {
        in_any_page(s, |p, _| {
            let cur = current(p);
            let rows = branch_rows(p).map_err(CmdError::from)?;
            let branches = rows
                .iter()
                .map(|(id, b)| BranchListRow {
                    id: *id,
                    name: b.name.clone(),
                    status: b.status.clone(),
                    current: *id == cur,
                    parent: b.parent,
                    fork: b.fork_point.as_ref().map(|f| f.seq),
                    head: if *id == cur { p.ledger.head() } else { b.head.seq },
                })
                .collect();
            Ok(BranchesReply { current: cur, branches })
        })
    }
}

/// Branch actions with no version 2 file yet.
const SAVE_FIRST: &str = "Branches live in the project file. Save it first.";
/// The file went away under a branch action.
const NO_FILE: &str = "no file";

/// Why branch actions cannot run: unsaved work from the last session waits to be recovered or
/// discarded, no version 2 file yet, or read-only.
pub(crate) fn branch_file(p: &Project) -> Result<(), ProjectError> {
    if let Some(r) = p.recovery_refusal() {
        return Err(ProjectError::refused(r));
    }
    match p.storage.file.project() {
        None => Err(ProjectError::refused("Branches live in the project file. Save it first.")),
        Some(v) => match v.read_only() {
            Some(r) => Err(ProjectError::refused(format!("The project is read-only ({r}); branches cannot be changed."))),
            None => Ok(()),
        },
    }
}

/// Where a new branch starts: the point `from` names, or the head of the branch shown.
fn fork_of(p: &Project, from: Option<&PointQuery>) -> Result<Point, CmdError> {
    match from {
        None => Ok(Point { branch: current(p), seq: p.ledger.head(), title: "Now".into(), kind: NodeKind::Now }),
        Some(q) => {
            let mut pt = point_at(p, q)?;
            if q.checkpoint.is_none() && q.revision.is_none() && q.seq.is_none() {
                let head =
                    if pt.branch == current(p) { p.ledger.head() } else { find_branch(p, &pt.branch.hex()).map_err(CmdError::from)?.1.head.seq };
                pt.seq = head;
            }
            Ok(pt)
        }
    }
}

/// How a new branch's start reads (`Rev A`, `main, step 640`).
fn from_text(p: &Project, pt: &Point) -> String {
    let bname = find_branch(p, &pt.branch.hex()).map(|b| b.1.name).unwrap_or_else(|_| "main".into());
    match pt.kind {
        NodeKind::Version => pt.title.trim_start_matches("Checkpoint ").to_string(),
        NodeKind::Revision => pt.title.clone(),
        _ => format!("{bname}, step {}", pt.seq),
    }
}

/// A new branch, saving first (it is written at once); shown unless `switch` is false.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchParams {
    /// The new branch's name.
    pub name: String,
    /// Where it starts (default: the head of the branch shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PointQuery>,
    /// Show it (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch: Option<bool>,
}

/// `branch`: a new branch.
pub enum Branch {}
impl Request for Branch {
    const ID: &'static str = "branch";
    type Params = BranchParams;
    type Reply = BranchReply;
}

impl Command for Branch {
    fn run(params: BranchParams, s: &mut Session) -> Result<BranchReply, CmdError> {
        let switch = params.switch.unwrap_or(true);
        let from = params.from;
        let name = params.name;
        in_any_page(s, |p, pg| {
            branch_file(p).map_err(CmdError::from)?;
            let from = fork_of(p, from.as_ref())?;
            if from.branch == main_of(p) && from.seq == 0 {
                return Err(CmdError::refused(from.before_creation()));
            }
            ecad_file::project::check_branch_name(&name).map_err(|e| CmdError::refused(e.to_string()))?;
            // Saved first: the fork point and the branch row are in the file.
            p.save_pending(pg).map_err(|e| CmdError::refused(e.to_string()))?;
            let by = Some(author_text(&p.caller.author));
            let v = p.storage.file.project_mut().ok_or(CmdError::refused(SAVE_FIRST))?;
            let (id, rec) =
                v.create_branch(&name, from.branch, from.seq, crate::project::now_ms(), by).map_err(|e| CmdError::refused(e.to_string()))?;
            p.note_branch_change();
            let mut line = format!("Branch \"{}\" created from {}.", rec.name, from_text(p, &from));
            if switch {
                switch_to(p, pg, id).map_err(|e| CmdError::refused(e.to_string()))?;
                line.push_str(&format!(" Now on branch \"{}\".", rec.name));
            }
            pg.echo(line.clone());
            Ok(BranchReply { branch: id, name: rec.name, from: StepAt { branch: from.branch, seq: from.seq }, switched: switch, message: line })
        })
    }
}

/// Show branch `id` (saved already), and say so.
///
/// # Errors
/// [`ProjectFileError`]: unsaved work from the last session waits, the project has no file yet, the branch does not read (damaged, or a storage failure),
/// or its state cannot be shown.
pub(crate) fn switch_to(p: &mut Project, pg: &mut Pages<'_>, id: BranchId) -> Result<(), ProjectFileError> {
    // The journal offered on open continues the branch it was opened on.
    if let Some(r) = p.recovery_refusal() {
        return Err(ProjectFileError::Refused(r.into()));
    }
    let seed = crate::project::session_seed();
    let ledger = p.ledger.clone();
    let v = p.storage.file.project_mut().ok_or_else(|| ProjectFileError::NoFileYet("Branches live in the project file. Save it first.".into()))?;
    let (mut l, report) = v.switch_to(&ledger, id, seed)?;
    // A branch started before the project had a page to draw on.
    let head = l.head();
    if report.damage.is_none() {
        l.with_drawing_layer(|| v.point_state(BranchId::main_of(v.project_id().0), 1).ok(), crate::project::now_ms())
            .map_err(|e| ProjectFileError::Other(e.to_string()))?;
    }
    if l.head() != head {
        pg.echo(crate::project::open::PUT_BACK);
    }
    let high = v.base_tag_high().clone();
    p.adopt_branch(pg, l, high).map_err(|e| ProjectFileError::Other(e.to_string()))?;
    if let Some(d) = report.damage {
        pg.echo(format!("This branch is damaged ({}); it is shown read-only.", d.detail));
    }
    Ok(())
}

/// Renames a branch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenamebranchParams {
    /// The branch: its ID or name.
    pub branch: String,
    /// Its new name.
    pub name: String,
}

/// `renamebranch`: a branch's new name.
pub enum Renamebranch {}
impl Request for Renamebranch {
    const ID: &'static str = "renamebranch";
    type Params = RenamebranchParams;
    type Reply = BranchChanged;
}

impl Command for Renamebranch {
    fn run(params: RenamebranchParams, s: &mut Session) -> Result<BranchChanged, CmdError> {
        in_any_page(s, |p, pg| {
            branch_file(p).map_err(CmdError::from)?;
            let (id, old) = find_branch(p, &params.branch).map_err(CmdError::from)?;
            let v = p.storage.file.project_mut().ok_or(CmdError::refused(NO_FILE))?;
            let rec = v.rename_branch(id, &params.name).map_err(|e| CmdError::refused(e.to_string()))?;
            p.note_branch_change();
            let line = format!("Branch \"{}\" renamed \"{}\".", old.name, rec.name);
            pg.echo(line.clone());
            Ok(BranchChanged { branch: id, name: rec.name, message: line })
        })
    }
}

/// The refusal of a switch with unsaved changes on a file that cannot be written:
/// Save As or Cancel, never a silent loss.
pub(crate) fn read_only_refusal(p: &Project) -> String {
    let n = p.unsaved_transactions();
    format!(
        "{} has {n} unsaved change{} and the file is read-only. Use Save As to keep them; the branch was not switched.",
        current_name(p),
        if n == 1 { "" } else { "s" }
    )
}

/// The unsaved-steps refusal of `switchbranch` without `save`.
pub(crate) fn unsaved_refusal(p: &Project) -> String {
    let n = p.unsaved_transactions();
    format!("{} has {n} unsaved change{}; add \"save\": true to save them and switch.", current_name(p), if n == 1 { "" } else { "s" })
}

/// Shows another branch. Refused with unsaved changes unless `save` is true.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwitchbranchParams {
    /// The branch: its ID or name.
    pub branch: String,
    /// Save unsaved changes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save: Option<bool>,
}

/// `switchbranch`: show another branch.
pub enum Switchbranch {}
impl Request for Switchbranch {
    const ID: &'static str = "switchbranch";
    type Params = SwitchbranchParams;
    type Reply = SwitchbranchReply;
}

impl Command for Switchbranch {
    fn run(params: SwitchbranchParams, s: &mut Session) -> Result<SwitchbranchReply, CmdError> {
        let save = params.save.unwrap_or(false);
        in_any_page(s, |p, pg| switch_branch(p, pg, &params.branch, save))
    }
}

/// `switchbranch`'s work.
fn switch_branch(p: &mut Project, pg: &mut Pages<'_>, which: &str, save: bool) -> Result<SwitchbranchReply, CmdError> {
    if p.storage.file.project().is_none() {
        return Err(CmdError::refused(SAVE_FIRST));
    }
    let (id, rec) = find_branch(p, which).map_err(CmdError::from)?;
    if id == current(p) {
        let message = format!("Already on branch \"{}\".", rec.name);
        return Ok(SwitchbranchReply { branch: id, name: rec.name, switched: false, message });
    }
    let read_only = p.storage.file.project().and_then(|v| v.read_only()).is_some();
    if p.unsaved() && read_only {
        // Never a silent loss: the edits can only be kept by Save As.
        return Err(CmdError::refused(read_only_refusal(p)));
    }
    if p.unsaved() {
        if !save {
            return Err(CmdError::refused(unsaved_refusal(p)));
        }
        p.save_pending(pg).map_err(|e| CmdError::refused(e.to_string()))?;
    }
    switch_to(p, pg, id).map_err(|e| CmdError::refused(e.to_string()))?;
    let from = match rec.fork_point.as_ref() {
        Some(f) => {
            let parent = rec.parent.unwrap_or_else(|| main_of(p));
            let named = named_points(p, parent).unwrap_or_default();
            match named.iter().find(|n| n.branch == parent && n.seq == f.seq) {
                Some(n) => format!(" (from {})", n.name),
                None => String::new(),
            }
        }
        None => String::new(),
    };
    let line = format!("Now on branch \"{}\"{from}. Undo works on this branch's own steps.", rec.name);
    pg.echo(line.clone());
    Ok(SwitchbranchReply { branch: id, name: rec.name, switched: true, message: line })
}

/// Archives a branch; when it is the branch shown, its parent is shown instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchivebranchParams {
    /// The branch: its ID or name.
    pub branch: String,
}

/// `archivebranch`: put a branch away.
pub enum Archivebranch {}
impl Request for Archivebranch {
    const ID: &'static str = "archivebranch";
    type Params = ArchivebranchParams;
    type Reply = BranchChanged;
}

impl Command for Archivebranch {
    fn run(params: ArchivebranchParams, s: &mut Session) -> Result<BranchChanged, CmdError> {
        in_any_page(s, |p, pg| archive_branch(p, pg, &params.branch))
    }
}

/// `archivebranch`'s work.
fn archive_branch(p: &mut Project, pg: &mut Pages<'_>, which: &str) -> Result<BranchChanged, CmdError> {
    branch_file(p).map_err(CmdError::from)?;
    let (id, rec) = find_branch(p, which).map_err(CmdError::from)?;
    if id == main_of(p) {
        return Err(CmdError::refused("main is the release line and cannot be archived."));
    }
    let mut line = String::new();
    if id == current(p) {
        // Archiving the branch shown first switches to its parent, saving first; a parent that
        // is not open itself gives main instead, saying so (never a refusal after the save).
        let parent = rec.parent.unwrap_or_else(|| main_of(p));
        let rows = branch_rows(p).map_err(CmdError::from)?;
        let parent_row = rows.iter().find(|(i, _)| *i == parent).map(|(_, b)| b.clone());
        let (to, why) = match parent_row {
            Some(b) if b.status == BranchStatus::Open => (parent, String::new()),
            Some(b) => (main_of(p), format!("Its parent \"{}\" is {}, so the project shows main. ", b.name, status_word(&b.status))),
            None => (main_of(p), String::new()),
        };
        p.save_pending(pg).map_err(|e| CmdError::refused(e.to_string()))?;
        switch_to(p, pg, to).map_err(|e| CmdError::refused(e.to_string()))?;
        line.push_str(&format!("{why}Now on branch \"{}\". ", current_name(p)));
    }
    let v = p.storage.file.project_mut().ok_or(CmdError::refused(NO_FILE))?;
    v.set_branch_open(id, false).map_err(|e| CmdError::refused(e.to_string()))?;
    p.note_branch_change();
    line.push_str(&format!("Branch \"{}\" archived; reopen it from \"Show merged and archived\".", rec.name));
    pg.echo(line.clone());
    Ok(BranchChanged { branch: id, name: rec.name, message: line })
}

/// A name no open branch has: `base`, else `base (2)`, `base (3)`… (a reopen whose name was
/// taken).
pub(crate) fn free_branch_name(p: &Project, base: &str, except: Option<BranchId>) -> String {
    let taken: BTreeSet<String> = branch_rows(p)
        .unwrap_or_default()
        .into_iter()
        .filter(|(id, b)| b.status == BranchStatus::Open && Some(*id) != except)
        .map(|(_, b)| b.name.to_lowercase())
        .collect();
    if !taken.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} ({n})")).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or_else(|| base.to_string())
}

/// Opens an archived or merged branch again; `name` reopens it under that name, in one step, when another open
/// branch has its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReopenbranchParams {
    /// The branch: its ID or name.
    pub branch: String,
    /// A new name for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// `reopenbranch`: open a branch again.
pub enum Reopenbranch {}
impl Request for Reopenbranch {
    const ID: &'static str = "reopenbranch";
    type Params = ReopenbranchParams;
    type Reply = BranchChanged;
}

impl Command for Reopenbranch {
    fn run(params: ReopenbranchParams, s: &mut Session) -> Result<BranchChanged, CmdError> {
        in_any_page(s, |p, pg| reopen_branch(p, pg, &params.branch, params.name.as_deref()))
    }
}

/// `reopenbranch`'s work.
fn reopen_branch(p: &mut Project, pg: &mut Pages<'_>, which: &str, name: Option<&str>) -> Result<BranchChanged, CmdError> {
    branch_file(p).map_err(CmdError::from)?;
    let (id, rec) = find_branch(p, which).map_err(CmdError::from)?;
    if rec.status == BranchStatus::Open {
        let line = format!("Branch \"{}\" is already open.", rec.name);
        return Ok(BranchChanged { branch: id, name: rec.name, message: line });
    }
    let free = free_branch_name(p, &rec.name, Some(id));
    let v = p.storage.file.project_mut().ok_or(CmdError::refused(NO_FILE))?;
    let reopened = match name {
        Some(n) => v.reopen_as(id, n),
        None => v.set_branch_open(id, true),
    };
    let rec2 = match reopened {
        Ok(r) => r,
        Err(ecad_file::BranchError::NameTaken(other)) => {
            return Err(CmdError::refused(format!(
                "Another open branch is called \"{other}\"; reopen this one under a new name, for example {{\"branch\": \"{}\", \"name\": \"{free}\"}}.",
                id.hex()
            )));
        }
        Err(e) => return Err(CmdError::refused(e.to_string())),
    };
    p.note_branch_change();
    let line = if rec2.name == rec.name {
        format!("Branch \"{}\" is open again.", rec.name)
    } else {
        format!("Branch \"{}\" is open again as \"{}\".", rec.name, rec2.name)
    };
    pg.echo(line.clone());
    Ok(BranchChanged { branch: id, name: rec2.name, message: line })
}
