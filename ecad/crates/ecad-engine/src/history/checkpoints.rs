//! Checkpoint names and the `checkpoint` command.

use super::replies::CheckpointReply;
use super::*;
use crate::ProjectError;

// ---------------------------------------------------------------- checkpoints

/// Check a new checkpoint's name.
///
/// # Errors
/// In words.
pub(crate) fn check_checkpoint_name(p: &Project, name: &str) -> Result<VersionName, ProjectError> {
    let n = name.trim();
    let len = n.chars().count();
    if len == 0 || len > MAX_VERSION_NAME {
        return Err(ProjectError::refused(format!("A checkpoint name is 1 to {MAX_VERSION_NAME} characters.")));
    }
    if n.chars().any(char::is_control) {
        return Err(ProjectError::refused("A checkpoint name cannot hold control characters."));
    }
    // Checkpoints and revisions are told apart by kind: a checkpoint may be named `B` or `Rev B`.
    let lower = n.to_lowercase();
    if p.ledger.document().versions().keys().any(|k| matches!(k, PointName::Version(v) if v.as_str().to_lowercase() == lower)) {
        return Err(ProjectError::refused(format!("There is already a checkpoint \"{n}\" on {}.", current_name(p))));
    }
    VersionName::new(n).map_err(ProjectError::from)
}

/// The New checkpoint dialog's default name: `Checkpoint <n>`, n = this branch's checkpoint count + 1.
pub fn default_checkpoint_name(p: &Project) -> String {
    let own = named_points(p, current(p)).map(|v| v.iter().filter(|n| !n.is_revision() && n.branch == current(p)).count()).unwrap_or(0);
    let mut n = own + 1;
    loop {
        let name = format!("Checkpoint {n}");
        if check_checkpoint_name(p, &name).is_ok() {
            return name;
        }
        n += 1;
    }
}

/// The New branch dialog's default name: `Branch <n>`.
pub fn default_branch_name(p: &Project) -> String {
    let taken: BTreeSet<String> =
        branch_rows(p).unwrap_or_default().into_iter().filter(|(_, b)| b.status == BranchStatus::Open).map(|(_, b)| b.name.to_lowercase()).collect();
    (1..).map(|n| format!("Branch {n}")).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or_else(|| "Branch".into())
}

/// Keeps the project as it is now under this name: one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckpointParams {
    /// The checkpoint's name.
    pub name: String,
    /// What it is (at most 1 000 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// `checkpoint`: keep the project as it is now under a name.
pub enum Checkpoint {}
impl Request for Checkpoint {
    const ID: &'static str = "checkpoint";
    type Params = CheckpointParams;
    type Reply = CheckpointReply;
}

impl Command for Checkpoint {
    fn run(params: CheckpointParams, s: &mut Session) -> Result<CheckpointReply, CmdError> {
        let description = params.description.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        in_project(s, |p, pg, _| {
            let head = p.ledger.head();
            if head == 0 {
                return Err(CmdError::refused("Nothing to keep yet: draw or change something first."));
            }
            let name = check_checkpoint_name(p, &params.name).map_err(CmdError::from)?;
            if description.as_ref().is_some_and(|d| d.chars().count() > 1_000 || d.chars().any(|c| c.is_control() && c != '\n')) {
                return Err(CmdError::refused("A description is at most 1 000 characters."));
            }
            let ops = vec![Op::NameVersion { name: PointName::Version(name.clone()), at: head, description: description.clone() }];
            p.apply_edit(pg, Checkpoint::ID, &format!("Mark checkpoint \"{name}\""), ops)?;
            let line = format!("Checkpoint \"{name}\" marked. Save to keep it.");
            pg.echo(line.clone());
            Ok(CheckpointReply { name: name.to_string(), at: head, transaction: p.ledger.head(), message: line })
        })
    }
}
