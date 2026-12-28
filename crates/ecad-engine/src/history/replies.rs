//! What the history commands answer: the graph, steps, branches, points, restores, versions and
//! merges, each as its own type. Branch IDs are written as their 32 hex digits.

use ecad_electrical::commands::request::Reply;
use ecad_file::history::{BranchRow, Node, NodeKind};
use ecad_file::schema::{BranchId, BranchStatus};
use ecad_model::merge::state::ConflictKind;
use ecad_model::{PageId, TxKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A step of a branch.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepAt {
    /// The branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// The step.
    pub seq: u64,
}

impl StepAt {
    /// The step `seq` of `branch`.
    pub fn of((branch, seq): (BranchId, u64)) -> StepAt {
        StepAt { branch, seq }
    }
}

/// A branch as the History graph draws it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct GraphBranch {
    /// Its ID.
    #[schemars(with = "String")]
    pub id: BranchId,
    /// Its name.
    pub name: String,
    /// `open`, `merged` or `archived`.
    #[schemars(with = "String")]
    pub status: BranchStatus,
    /// Whether it is the branch shown.
    pub current: bool,
    /// The parent's step it starts after (none for main).
    pub fork: Option<StepAt>,
    /// Its last step.
    pub head: u64,
    /// Unsaved steps (the branch shown only).
    pub unsaved: u64,
}

impl From<&BranchRow> for GraphBranch {
    fn from(b: &BranchRow) -> GraphBranch {
        GraphBranch {
            id: b.id,
            name: b.name.clone(),
            status: b.status.clone(),
            current: b.current,
            fork: b.fork.map(StepAt::of),
            head: b.head,
            unsaved: b.unsaved,
        }
    }
}

/// A row of the History graph.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    /// Its branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// Its step.
    pub seq: u64,
    /// `now`, `revision`, `version`, `merge`, `fork`, `auto` or `root`.
    #[schemars(with = "String")]
    pub kind: NodeKind,
    /// A version's or revision's name.
    pub name: Option<String>,
    /// What the row says.
    pub label: String,
    /// When, in ms since 1970.
    pub time: Option<u64>,
    /// Who.
    pub author: String,
    /// A version's description.
    pub description: Option<String>,
    /// Branches that start at this row.
    #[schemars(with = "Vec<String>")]
    pub forks: Vec<BranchId>,
    /// A merge row: the source branch's step that was merged.
    pub from: Option<StepAt>,
}

impl From<&Node> for GraphNode {
    fn from(n: &Node) -> GraphNode {
        GraphNode {
            branch: n.branch,
            seq: n.seq,
            kind: n.kind,
            name: n.name.clone(),
            label: n.label.clone(),
            time: n.time_ms,
            author: n.author.clone(),
            description: n.description.clone(),
            forks: n.forks.clone(),
            from: n.from.map(StepAt::of),
        }
    }
}

/// What `history` answers: the graph, newest first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct HistoryReply {
    /// The branch shown.
    #[schemars(with = "Option<String>")]
    pub current: Option<BranchId>,
    /// The branches drawn.
    pub branches: Vec<GraphBranch>,
    /// The rows.
    pub nodes: Vec<GraphNode>,
    /// Whether there are more rows than were read.
    pub more: bool,
}

impl Reply for HistoryReply {}

/// What a step is.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    /// An edit.
    Edit,
    /// The project put back as it was at an earlier point.
    Restore,
    /// An undo.
    Undo,
    /// A redo.
    Redo,
    /// A merge.
    Merge,
}

impl From<TxKind> for StepKind {
    fn from(k: TxKind) -> StepKind {
        match k {
            TxKind::Edit => StepKind::Edit,
            TxKind::Restore => StepKind::Restore,
            TxKind::Undo { .. } => StepKind::Undo,
            TxKind::Redo { .. } => StepKind::Redo,
            TxKind::Merge { .. } => StepKind::Merge,
        }
    }
}

/// One step of a branch.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    /// Its number.
    pub seq: u64,
    /// What it did.
    pub label: String,
    /// Who.
    pub author: String,
    /// When, in ms since 1970.
    pub time: Option<u64>,
    /// What it is.
    pub kind: StepKind,
}

/// What `steps` answers: steps newest first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct StepsReply {
    /// The steps.
    pub steps: Vec<StepRow>,
}

impl Reply for StepsReply {}

/// One branch as `branches` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct BranchListRow {
    /// Its ID.
    #[schemars(with = "String")]
    pub id: BranchId,
    /// Its name.
    pub name: String,
    /// `open`, `merged` or `archived`.
    #[schemars(with = "String")]
    pub status: BranchStatus,
    /// Whether it is the branch shown.
    pub current: bool,
    /// Its parent (none for main).
    #[schemars(with = "Option<String>")]
    pub parent: Option<BranchId>,
    /// The parent's step it starts after.
    pub fork: Option<u64>,
    /// Its last step.
    pub head: u64,
}

/// What `branches` answers: every branch.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct BranchesReply {
    /// The branch shown.
    #[schemars(with = "String")]
    pub current: BranchId,
    /// The branches.
    pub branches: Vec<BranchListRow>,
}

impl Reply for BranchesReply {}

/// What `branch` answers: the new branch, where it starts, and whether it is shown now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct BranchReply {
    /// The new branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// Its name.
    pub name: String,
    /// Where it starts.
    pub from: StepAt,
    /// Whether it is shown now.
    pub switched: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BranchReply {}

/// What `renamebranch`, `archivebranch` and `reopenbranch` answer: the branch and its name now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct BranchChanged {
    /// The branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// Its name now.
    pub name: String,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BranchChanged {}

/// What `switchbranch` answers: the branch, and whether it is newly shown.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct SwitchbranchReply {
    /// The branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// Its name.
    pub name: String,
    /// False when it was shown already.
    pub switched: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for SwitchbranchReply {}

/// What `pointinfo` answers: the details box of a point.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct PointinfoReply {
    /// The point's title.
    pub title: String,
    /// `now`, `revision`, `version`, `merge`, `fork`, `auto` or `root`.
    #[schemars(with = "String")]
    pub kind: NodeKind,
    /// Its branch's name.
    pub branch: String,
    /// Its branch.
    #[schemars(with = "String")]
    pub branch_id: BranchId,
    /// Its step.
    pub seq: u64,
    /// The first line: what it is and where.
    pub line1: String,
    /// The second line: when and who.
    pub line2: String,
    /// What changed since the point before it.
    pub summary: String,
    /// A version's description.
    pub description: Option<String>,
    /// Whether the project can be restored to it.
    pub restore: bool,
    /// The label of the step that named it.
    pub label: Option<String>,
}

impl Reply for PointinfoReply {}

/// A page of a point shown.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ShownPage {
    /// The page.
    pub page: PageId,
    /// Its number then.
    pub number: String,
    /// Its title then.
    pub title: Option<String>,
}

/// What `showpoint` answers: the point shown, its bar and its pages.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ShowpointReply {
    /// The point's title.
    pub title: String,
    /// Its branch.
    #[schemars(with = "String")]
    pub branch: BranchId,
    /// Its step.
    pub seq: u64,
    /// The point bar's text.
    pub bar: String,
    /// Its pages.
    pub pages: Vec<ShownPage>,
}

impl Reply for ShowpointReply {}

/// What `closepoint` answers: the point that was shown, if any.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ClosepointReply {
    /// The title of the point closed (null: none was shown).
    pub closed: Option<String>,
}

impl Reply for ClosepointReply {}

/// What `restore` answers: the Restore dialog's question (`preview`), or what was restored.
///
/// The two shapes keep the keys agents have always read: untagged, `Restored` tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum RestoreReply {
    /// The point was restored: one step.
    Restored {
        /// The point's title.
        restored: String,
        /// How many objects changed.
        objects: usize,
        /// The pages they are on.
        pages: Vec<String>,
        /// The step recorded.
        transaction: u64,
        /// What was done, in words.
        message: String,
    },
    /// Only the question; nothing was recorded.
    Preview {
        /// The question.
        question: String,
        /// How many objects would change.
        objects: usize,
        /// The pages they are on.
        pages: Vec<String>,
    },
}

impl Reply for RestoreReply {}

/// What `version` answers: the version made.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct CheckpointReply {
    /// Its name.
    pub name: String,
    /// The step it names.
    pub at: u64,
    /// The step recorded.
    pub transaction: u64,
    /// What was done, in words.
    pub message: String,
}

impl Reply for CheckpointReply {}

/// A merge choice's word, as a preview offers it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceWord {
    /// Keep main's (the parent's) side.
    Main,
    /// Keep the branch's side.
    Branch,
    /// Leave it out, or unconnected.
    Loose,
    /// Bring a removed object back.
    Bringback,
    /// Renumber the branch's.
    RenumberBranch,
    /// Renumber main's.
    RenumberMain,
    /// Make the two one device or cable.
    One,
}

impl ChoiceWord {
    /// The word a merge's `choices` takes for it.
    pub fn word(self) -> &'static str {
        match self {
            ChoiceWord::Main => "main",
            ChoiceWord::Branch => "branch",
            ChoiceWord::Loose => "loose",
            ChoiceWord::Bringback => "bringback",
            ChoiceWord::RenumberBranch => "renumber_branch",
            ChoiceWord::RenumberMain => "renumber_main",
            ChoiceWord::One => "one",
        }
    }
}

/// A value typed for a conflict.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TypedChoice {
    /// The value.
    pub value: String,
}

/// A choice a conflict offers or has: a word, or a value typed for it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum ConflictChoice {
    /// A word.
    Word(ChoiceWord),
    /// A typed value.
    Value(TypedChoice),
}

/// Why a conflict's choice cannot be taken.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    /// The choice.
    pub choice: ChoiceWord,
    /// Why not, in words.
    pub why: String,
}

/// One conflict of a merge preview.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MergeConflict {
    /// Its ID (the key of `choices`).
    pub id: String,
    /// What it is about.
    pub kind: ConflictKind,
    /// What it is, in words.
    pub text: String,
    /// Main's side, in words.
    pub main: String,
    /// The branch's side, in words.
    pub branch: String,
    /// The choices it offers.
    pub choices: Vec<ConflictChoice>,
    /// Whether a value may be typed for it.
    pub editable: bool,
    /// The choice given so far.
    pub chosen: Option<ConflictChoice>,
    /// A choice it cannot take, and why.
    pub unavailable: Option<Unavailable>,
    /// The object, by name.
    pub object: String,
    /// The object is a cable: Make them one joins two cables, not two devices.
    pub cable: bool,
    /// Leaving it out only leaves wire ends unconnected.
    pub drop_unconnects: bool,
}

/// One change a merge brings.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MergeChange {
    /// `+` added, `-` removed, `~` changed.
    pub sign: String,
    /// What changed, in words.
    pub text: String,
    /// The page's number, when it is on one.
    pub page: Option<String>,
}

/// What `merge {preview: true}` answers: what the merge would do.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MergePreview {
    /// The branch merged.
    pub from: String,
    /// The branch it goes into.
    pub into: String,
    /// Whether it updates a branch from its parent.
    pub update: bool,
    /// The dialog's title.
    pub title: String,
    /// The common ancestor, in words.
    pub ancestor: String,
    /// The common ancestor.
    pub ancestor_point: StepAt,
    /// The revisions issued on the target since the ancestor.
    pub crossing: Vec<String>,
    /// The dialog's header line.
    pub header: String,
    /// The counts line.
    pub counts: String,
    /// The changes it brings.
    pub changes: Vec<MergeChange>,
    /// Its conflicts.
    pub conflicts: Vec<MergeConflict>,
    /// The conflicts with no choice yet.
    pub unanswered: Vec<String>,
    /// How many ops it records.
    pub ops: usize,
    /// Whether it brings nothing.
    pub nothing: bool,
    /// Why it cannot run, if it cannot.
    pub problem: Option<String>,
    /// What it leaves out.
    pub ignored: Vec<String>,
    /// What happens after it, in words.
    pub after: String,
    /// How many provisional tags it renumbers.
    pub provisional_renumbered: usize,
}

/// What `merge` answers: the preview, the merge made, or that there was nothing to merge.
///
/// The three shapes keep the keys agents have always read: untagged, `Merged` tried first, then
/// `Preview`, then `Nothing` (whose keys the others also have).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum MergeReply {
    /// The merge was made: one step on the target.
    Merged {
        /// Always true.
        merged: bool,
        /// The step recorded.
        transaction: u64,
        /// The branch merged.
        from: String,
        /// The branch it went into.
        into: String,
        /// How many changes it brought.
        changes: usize,
        /// How many conflicts were resolved.
        conflicts: usize,
        /// Whether the merged branch closes on save.
        closes: bool,
        /// What was done, in words.
        message: String,
    },
    /// Only the preview; nothing was recorded.
    Preview(Box<MergePreview>),
    /// The branch changed nothing.
    Nothing {
        /// Always false.
        merged: bool,
        /// What was found, in words.
        message: String,
    },
}

impl Reply for MergeReply {}

/// What `undomerge` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct UndomergeReply {
    /// Always true.
    pub undone: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for UndomergeReply {}
