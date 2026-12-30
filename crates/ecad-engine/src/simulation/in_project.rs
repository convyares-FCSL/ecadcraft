//! Tests kept in the project: `tests`, `addtest` and `removetest`.
//!
//! # Semantics
//! - A test, and the setup that all of them share, are each a file of their own in the project ([`ecad_model::objects::attachment`]): JSON of
//!   the format `ecad-tests/1`, with one test in it or with the setup and none. The name is the item's and is blank in the file, so that it
//!   stands once and a test that is called otherwise keeps its file. The history has the name and a hash.
//! - What is taken in is read first, and refused with all that is not known in it. Each thing has its id from then on, beside the name it has.
//! - A thing that this project does not have is told and stays as it was given: it is never replaced by another of its name.
//! - Adding, saving a changed one and taking one out are one step each. The run, what was worked by hand and what came of it are no part of it.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::checks::images::Lost;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_file::schema::asset_hash;
use ecad_model::objects::attachment::{AssetHash, Attachment, AttachmentKind, AttachmentName, MEDIA};
use ecad_model::objects::underlay::Asset;
use ecad_model::{AttachmentId, Document, Op};
use ecad_simulation::script::{Given, Refusal, Script, TestSet};
use ecad_simulation::setup::Setup;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::drawn::Drawn;
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::project::Project;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Tests>(), Typed::of::<Addtest>(), Typed::of::<Removetest>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Tests::ID, "Tests", typed::<Tests>).noundo(),
        CommandSpec::new(Addtest::ID, "Add Test", typed::<Addtest>),
        CommandSpec::new(Removetest::ID, "Take Test Out", typed::<Removetest>),
    ]
}

/// The name of the shared setup's entry.
const SETUP: &str = "Simulation setup";

fn refused(why: &Refusal) -> CmdError {
    let all = why.sentences().iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
    CmdError::input(format!("Nothing was stored: {all}"))
}

/// The file of one test, or of the setup they share.
fn file_of(set: &TestSet) -> Result<Vec<u8>, CmdError> {
    set.to_json().map(String::into_bytes).map_err(|e| CmdError::refused(format!("The test cannot be written: {e}.")))
}

/// A test as its file has it: with no name, as the item in the project has that.
fn one(test: &Script) -> TestSet {
    TestSet { setup: Setup::default(), tests: vec![Script { test: String::new(), ..test.clone() }] }
}

impl Project {
    /// The tests the project keeps, by name, each with its place in it.
    pub fn kept_tests(&self) -> Vec<(AttachmentId, Attachment)> {
        let doc = self.ledger.document();
        let mut out: Vec<_> = doc.attachments().iter().filter(|(_, x)| x.kind == AttachmentKind::Test).map(|(id, x)| (*id, x.clone())).collect();
        out.sort_by_key(|(_, x)| x.name.to_lowercase());
        out
    }

    /// The item that is the setup the tests share.
    pub fn kept_setup(&self) -> Option<(AttachmentId, Attachment)> {
        shared_setup(self.ledger.document()).map(|(id, x)| (id, x.clone()))
    }

    /// The test that `kept` is, under the name it has in the project.
    ///
    /// # Errors
    /// In words: its file is lost or damaged, or holds no test.
    pub fn read_test(&self, kept: &Attachment) -> Result<Script, CmdError> {
        let set = self.read_kept(kept)?;
        let test = set.tests.into_iter().next().ok_or_else(|| CmdError::refused(format!("The file of {} holds no test.", kept.name)))?;
        Ok(Script { test: kept.name.to_string(), ..test })
    }

    /// The setup that the project's tests share. `None`: none is kept.
    ///
    /// # Errors
    /// As [`Project::read_test`].
    pub fn read_shared_setup(&self) -> Option<Result<(AttachmentId, Setup), CmdError>> {
        let (id, kept) = shared_setup(self.ledger.document())?;
        Some(self.read_kept(kept).map(|set| (id, set.setup)))
    }

    fn read_kept(&self, kept: &Attachment) -> Result<TestSet, CmdError> {
        let lost = || CmdError::refused(format!("The file of {} is missing from the project, or damaged. Add it again.", kept.name));
        let bytes = self.image_bytes(&kept.hash).ok_or_else(lost)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| lost())?;
        TestSet::from_json(text).map_err(|why| {
            let all = why.sentences().iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
            CmdError::refused(format!("The file of {} cannot be read: {all}", kept.name))
        })
    }
}

fn shared_setup(doc: &Document) -> Option<(AttachmentId, &Attachment)> {
    doc.attachments().iter().find(|(_, x)| x.kind == AttachmentKind::SimulationSetup).map(|(id, x)| (*id, x))
}

// ---------------------------------------------------------------------------------------------
// tests

/// Lists the tests of the simulation that the project keeps, by name. With `read` the answer has one of them whole, to run with `simulate`
/// or to change and give back to `addtest`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct TestsParams {
    /// One of them, by its id or its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<AttachmentId>,
}

/// A test, or the setup they share, as it is kept.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TestRow {
    pub test: AttachmentId,
    pub name: String,
    /// The size of its file.
    pub bytes: u64,
}

/// The tests of the project.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
pub struct TestsReply {
    pub tests: Vec<TestRow>,
    /// The setup they share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<TestRow>,
    /// The one that was asked for, with the setup they share, in the format `ecad-tests/1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
}
impl Reply for TestsReply {}

/// `tests`: the tests the project keeps.
pub enum Tests {}
impl Request for Tests {
    const ID: &'static str = "tests";
    type Params = TestsParams;
    type Reply = TestsReply;
}

fn row(id: AttachmentId, x: &Attachment) -> TestRow {
    TestRow { test: id, name: x.name.to_string(), bytes: x.bytes }
}

impl Command for Tests {
    fn run(params: TestsParams, s: &mut Session) -> Result<TestsReply, CmdError> {
        in_any_page(s, |p, _| {
            let doc = p.ledger.document();
            let content = params.read.map(|id| {
                let kept = doc.attachments().get(&id).ok_or_else(not_there)?;
                let setup = p.read_shared_setup().transpose()?.map(|(_, setup)| setup).unwrap_or_default();
                let tests = if kept.kind == AttachmentKind::Test { vec![p.read_test(kept)?] } else { Vec::new() };
                let text = file_of(&TestSet { setup, tests })?;
                serde_json::from_slice(&text).map_err(|e| CmdError::refused(e.to_string()))
            });
            let tests = p.kept_tests().iter().map(|(id, x)| row(*id, x)).collect();
            Ok(TestsReply { tests, setup: shared_setup(doc).map(|(id, x)| row(id, x)), content: content.transpose()? })
        })
    }
}

fn not_there() -> CmdError {
    CmdError::not_found("test", "That test is not in the project; `tests` lists them.")
}

// ---------------------------------------------------------------------------------------------
// addtest

/// Keeps a test of the simulation in the project, or saves a changed one there. One undo takes it back, and an older revision still has the
/// test it had. What came of a run is never kept.
///
/// `test` is one test (`ecad-test/1`) or several (`ecad-tests/1`), as `simulate` takes them; the setup of several is the one that all tests of
/// the project share. A test takes the place of the one with its name, or of `replace`. It is refused as a whole when something in it is not
/// known. What it names that the drawing does not have is told in `wrong`, and kept as it was given.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddtestParams {
    /// The test, or several.
    pub test: Given,
    /// The test that a single one takes the place of, by its id or name: so it can have another name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<AttachmentId>,
}

/// What became of a test.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Became {
    Added,
    Changed,
    /// The project had it like this.
    AsItWas,
}

/// A test as it is kept now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct AddedTest {
    #[serde(flatten)]
    pub kept: TestRow,
    pub is: Became,
    /// What in it does not fit the drawing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrong: Vec<String>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct AddtestReply {
    pub tests: Vec<AddedTest>,
    /// The setup they share, where it was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<AddedTest>,
}
impl Reply for AddtestReply {}

/// `addtest`: a test into the project.
pub enum Addtest {}
impl Request for Addtest {
    const ID: &'static str = "addtest";
    type Params = AddtestParams;
    type Reply = AddtestReply;
}

/// One file on its way into the project.
struct Coming {
    name: AttachmentName,
    kind: AttachmentKind,
    replace: Option<AttachmentId>,
    bytes: Vec<u8>,
    wrong: Vec<String>,
}

/// The ops and the assets of a step, as they are gathered.
#[derive(Default)]
struct Step {
    ops: Vec<Op>,
    assets: Vec<(AssetHash, Asset)>,
}

impl Step {
    fn put(&mut self, p: &mut Project, new: Coming) -> AddedTest {
        let hash = AssetHash(asset_hash(&new.bytes));
        let after = Attachment { name: new.name, kind: new.kind, hash, bytes: new.bytes.len() as u64 };
        let doc = p.ledger.document();
        let is_it = |x: &Attachment| {
            x.kind == after.kind && (x.kind == AttachmentKind::SimulationSetup || x.name.to_lowercase() == after.name.to_lowercase())
        };
        let there = new.replace.or_else(|| doc.attachments().iter().find(|(_, x)| is_it(x)).map(|(id, _)| *id));
        let there = there.and_then(|id| Some((id, doc.attachments().get(&id)?.clone())));
        self.assets.push((hash, Asset { media: MEDIA.to_string(), bytes: new.bytes.into() }));
        let (id, is) = match there {
            Some((id, before)) if before == after => (id, Became::AsItWas),
            Some((id, before)) => {
                self.ops.push(Op::ModifyAttachment { id, before: Box::new(before), after: Box::new(after.clone()) });
                (id, Became::Changed)
            }
            None => {
                let id: AttachmentId = p.ids.fresh();
                self.ops.push(Op::CreateAttachment { id, attachment: Box::new(after.clone()) });
                (id, Became::Added)
            }
        };
        AddedTest { kept: row(id, &after), is, wrong: new.wrong }
    }
}

fn name_of(name: &str) -> Result<AttachmentName, CmdError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CmdError::input("A test in the project has a name. Give it one."));
    }
    name.parse().map_err(|_| CmdError::input("The name of the test is too long, or has a line break in it."))
}

impl Command for Addtest {
    fn run(params: AddtestParams, s: &mut Session) -> Result<AddtestReply, CmdError> {
        let text = serde_json::to_string(&params.test).map_err(|e| CmdError::input(e.to_string()))?;
        let is_set = params.test.is_set();
        let set =
            if is_set { TestSet::from_json(&text) } else { Script::from_json(&text).map(|t| TestSet { setup: Setup::default(), tests: vec![t] }) }
                .map_err(|why| refused(&why))?;
        if set.tests.is_empty() && set.setup.is_usual() {
            return Err(CmdError::input("There is no test in it, and no setup."));
        }
        if params.replace.is_some() && set.tests.len() != 1 {
            return Err(CmdError::input("`replace` goes with one test."));
        }
        in_any_page(s, |p, pg| {
            let doc = p.ledger.shared();
            if let Some(id) = params.replace
                && doc.attachments().get(&id).is_none_or(|x| x.kind != AttachmentKind::Test)
            {
                return Err(not_there());
            }
            let settings = match p.read_shared_setup() {
                Some(Ok((_, kept))) if set.setup.is_usual() => kept,
                _ => set.setup.clone(),
            };
            let drawn = Drawn::new(doc, settings.supply, &settings.kinds);
            let setup = drawn.held_setup(&set.setup);
            let mut step = Step::default();
            let mut tests = Vec::new();
            for test in drawn.held(&set.tests, &settings) {
                let whole = drawn.over(&test, &settings);
                let wrong = drawn.check_test(&whole, &settings).err().map(|why| why.sentences().iter().map(ToString::to_string).collect());
                let coming = Coming {
                    name: name_of(&test.test)?,
                    kind: AttachmentKind::Test,
                    replace: params.replace,
                    bytes: file_of(&one(&test))?,
                    wrong: wrong.unwrap_or_default(),
                };
                tests.push(step.put(p, coming));
            }
            let setup = if setup.is_usual() {
                None
            } else {
                let bytes = file_of(&TestSet { setup, tests: Vec::new() })?;
                Some(step.put(p, Coming { name: name_of(SETUP)?, kind: AttachmentKind::SimulationSetup, replace: None, bytes, wrong: Vec::new() }))
            };
            // What the project should have already, and its file has not or has damaged.
            let is_named = |hash: &AssetHash| p.ledger.document().attachments().values().any(|x| x.hash == *hash);
            let is_lost = |hash: &AssetHash| match p.read_picture(hash) {
                Ok(_) => false,
                Err(Lost::Damaged) => true,
                Err(Lost::Missing) => is_named(hash),
            };
            let lost: Vec<Asset> = step.assets.iter().filter(|(hash, _)| is_lost(hash)).map(|(_, asset)| asset.clone()).collect();
            for (hash, asset) in &step.assets {
                p.ledger.keep_asset(*hash, asset.clone());
            }
            if !step.ops.is_empty() {
                let label = match tests.as_slice() {
                    [] => "Save the simulation setup".to_string(),
                    [only] if only.is == Became::Changed => format!("Save test {}", only.kept.name),
                    [only] => format!("Add test {}", only.kept.name),
                    all => format!("Save {} tests", all.len()),
                };
                p.apply_edit(pg, Addtest::ID, &label, std::mem::take(&mut step.ops))?;
            }
            // It is there again, also where the test is the one it was.
            if let Some(file) = p.file_mut(pg) {
                for asset in &lost {
                    file.mend_asset(asset).map_err(|e| CmdError::refused(e.to_string()))?;
                }
            }
            p.write_bytes_now(pg);
            Ok(AddtestReply { tests, setup })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// removetest

/// Takes a test, or the setup that the tests share, out of the project. One undo brings it back.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovetestParams {
    /// The test, by its id or its name.
    pub test: AttachmentId,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RemovetestReply {
    pub name: String,
}
impl Reply for RemovetestReply {}

/// `removetest`: a test out of the project.
pub enum Removetest {}
impl Request for Removetest {
    const ID: &'static str = "removetest";
    type Params = RemovetestParams;
    type Reply = RemovetestReply;
}

impl Command for Removetest {
    fn run(params: RemovetestParams, s: &mut Session) -> Result<RemovetestReply, CmdError> {
        in_any_page(s, |p, pg| {
            let kept = p.ledger.document().attachments().get(&params.test).ok_or_else(not_there)?.clone();
            let name = kept.name.to_string();
            let op = Op::DeleteAttachment { id: params.test, attachment: Box::new(kept) };
            p.apply_edit(pg, Removetest::ID, &format!("Take test {name} out of the project"), vec![op])?;
            Ok(RemovetestReply { name })
        })
    }
}
