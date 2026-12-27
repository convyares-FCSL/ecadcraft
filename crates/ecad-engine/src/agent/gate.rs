//! The write gate: the policy check, the per-call
//! transaction cap and its roll-back, the agent-undo rule and the agent's author, on whatever
//! session and project the caller passes.
//!
//! Two hosts use it: the headless server (`ecad_mcp::EcadMcp`, one session of its own) and the
//! desktop app's live bridge (the person's own session, one call between two frames). The same project
//! state gives the same reply text in both.
//!
//! # Semantics
//! - [`execute`] runs one command through `Session::execute` (never `CadApp::run`, so UI-only
//!   commands stay unknown) after [`crate::agent::policy::check`], with the project told how many
//!   transactions the call may still record; a call that records more is taken back and refused.
//!   A name that is no command is refused as such, naming up to three offered commands it may mean
//!   ([`crate::agent::policy::near_commands`]).
//! - With `dry_run`, [`execute`] runs a generic command as a dry run: it answers what the command
//!   would record and records nothing, so it runs with writes off too (the allowlist and the file
//!   refusals still apply). A session command refuses it ([`dry_run_refused`]).
//! - [`Call::refusal`] replaces [`crate::agent::policy::WRITES_OFF`] when the host refuses writes for a
//!   reason of its own (the desktop app's Read only).
//! - A command that may change the project takes control of it first ([`crate::agent::control`]), or is refused unrun.
//! - With [`Call::owned`] (the bridge), `u` and `redo` act only on the session's own steps, and
//!   every transaction the call keeps is added to them.
//! - [`as_agent`] records the agent as the author for one call and restores the person after it,
//!   also when the call fails or panics.
//!
//! Excluded: anything egui, the transport, and what a host shows.

use crate::ProjectError;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::ProjectHandle;
use ecad_canvas::Session;
use ecad_electrical::ErrorKind;
use ecad_model::{Author, Transaction, TxId, TxKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::control::Control;
use crate::agent::{MAX_TRANSACTIONS_PER_CALL, Refused, UNREADABLE, policy, run};

/// The transactions one bridge session recorded (its own steps, for the agent-undo rule and
/// Undo session), oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnedSteps {
    ids: BTreeSet<TxId>,
    order: Vec<TxId>,
}

/// Most steps remembered per bridge session; older ones are forgotten (the agent cannot undo
/// them any more, which only narrows what it may do).
pub(crate) const MAX_OWNED_STEPS: usize = 100_000;

impl OwnedSteps {
    /// Remember `id` as the session's.
    pub fn add(&mut self, id: TxId) {
        if self.ids.insert(id) {
            self.order.push(id);
            if self.order.len() > MAX_OWNED_STEPS {
                let old = self.order.remove(0);
                self.ids.remove(&old);
            }
        }
    }

    /// Whether `id` is one of the session's.
    pub fn contains(&self, id: &TxId) -> bool {
        self.ids.contains(id)
    }

    /// How many the session recorded.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether the session recorded none.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The session's transactions, oldest first.
    pub fn ids(&self) -> &[TxId] {
        &self.order
    }
}

/// One call through the gate.
pub struct Call<'a> {
    /// The agent's session and name: who has control of the project once this call writes.
    pub session: &'a str,
    pub name: &'a str,
    /// Whether writes are allowed for this call (`--write`, and on the bridge the window's own
    /// conditions).
    pub write: bool,
    /// Said instead of [`policy::WRITES_OFF`] when `write` is off for a reason of the host's.
    pub refusal: Option<&'a Refused>,
    /// Transactions already recorded by the request line this call belongs to (one request line
    /// is one call for [`MAX_TRANSACTIONS_PER_CALL`], batches included). Updated by the call.
    pub line_transactions: &'a mut usize,
    /// The bridge session's own steps: `u`/`redo` are limited to them and the call's transactions
    /// are added. `None` headless (only the agent edits there).
    pub owned: Option<&'a mut OwnedSteps>,
}

impl Call<'_> {
    fn writes_off(&self) -> ProjectError {
        self.refusal.map_or(ProjectError::Agent(policy::Refusal::WritesOff), |r| r.clone().into())
    }
}

/// Why the project cannot be written, if it cannot (damaged, or another session edits it).
///
/// # Errors
/// [`UNREADABLE`] when the project cannot be read (callers refuse: fail closed).
pub fn read_only(s: &mut Session, p: &ProjectHandle) -> Result<Option<String>, ProjectError> {
    p.read(s, |p, _| p.file_status().read_only).map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))
}

/// Refuse a write when writes are off for `call`, or the project is read-only.
///
/// # Errors
/// The refusal in words.
pub(crate) fn may_write(s: &mut Session, p: &ProjectHandle, call: &Call<'_>) -> Result<(), ProjectError> {
    if !call.write {
        return Err(call.writes_off());
    }
    if let Some(why) = read_only(s, p)? {
        return Err(policy::Refusal::ReadOnly(why).into());
    }
    control(s, p)?.agent_refusal(call.session).map_or(Ok(()), |why| Err(why.into()))
}

/// Who has control of the project.
///
/// # Errors
/// [`UNREADABLE`] when the project cannot be read (callers refuse: fail closed).
pub(crate) fn control(s: &mut Session, p: &ProjectHandle) -> Result<Control, ProjectError> {
    p.read(s, |p, _| p.caller.control.clone()).map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))
}

/// The branch shown and the length of its log in memory: where a call's transactions start.
fn log_len(s: &mut Session, p: &ProjectHandle) -> Result<(String, usize), ProjectError> {
    p.read(s, |p, _| (crate::history::current(p).hex(), p.ledger.log().len())).map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))
}

/// The transactions recorded since `from`. A call that switched branch saved the
/// branch it left first and switching is not a step, so what it recorded is the new branch's
/// unsaved steps (a merge into the parent switches, then records one merge).
fn log_since(s: &mut Session, p: &ProjectHandle, from: &(String, usize)) -> Result<Vec<Transaction>, ProjectError> {
    p.read(s, |p, _| {
        if crate::history::current(p).hex() != from.0 {
            let saved = p.ledger.persisted();
            return p.ledger.log().iter().filter(|t| t.seq > saved).cloned().collect();
        }
        p.ledger.log().get(from.1..).map(<[Transaction]>::to_vec).unwrap_or_default()
    })
}

/// Make a page of the project the active document, as the desktop app does before saving.
///
/// # Errors
/// No ECAD page is open, or switching failed.
pub fn focus_project(s: &mut Session) -> Result<(), ProjectError> {
    let owned = |s: &Session, uid: u64| s.ext.owner_of(uid).is_some();
    if s.state().is_ok_and(|st| owned(s, st.uid)) {
        return Ok(());
    }
    let i = s.docs.iter().position(|d| owned(s, d.uid)).ok_or(ProjectError::not_found("page", "no ECAD page is open"))?;
    run(s, "document.switch", &json!({ "index": i })).map(drop)
}

/// The command that takes back `t`: an undo is redone, a merge or an issue is undone with its
/// confirming form, anything else is undone.
pub fn undo_step_for(ledger: &ecad_model::Ledger, t: &Transaction) -> &'static str {
    match t.kind {
        TxKind::Undo { .. } => "redo",
        // Undoing a merge asks first; `undomerge` is that confirmation.
        _ if matches!(ledger.first_kind(t), Ok(TxKind::Merge { .. })) => "undomerge",
        // Undoing an issue asks first too; `undoissue` confirms it.
        _ if ecad_electrical::releases::revisions::issue_in(&t.ops).is_some() => "undoissue",
        _ => "u",
    }
}

/// Take back `txs` (oldest first), newest first. Returns how many were taken back, or how many
/// were before the first failure and that failure.
///
/// # Errors
/// The count taken back before the failure, and the failure in words.
pub fn roll_back(s: &mut Session, p: &ProjectHandle, txs: &[Transaction]) -> Result<usize, (usize, String)> {
    let steps: Vec<&'static str> =
        p.read(s, |p, _| txs.iter().rev().map(|t| undo_step_for(&p.ledger, t)).collect()).map_err(|e| (0, e.to_string()))?;
    for (done, step) in steps.into_iter().enumerate() {
        if let Err(e) = s.execute(step, &json!({})) {
            return Err((done, format!("{} failed: {e}", step.to_ascii_uppercase())));
        }
    }
    Ok(txs.len())
}

/// Tell the project how many transactions the call about to run may record (`None` after it). The
/// call records for real: a dry-run flag left on by a dry run that could not reset it is cleared
/// here, so a write never answers without recording.
fn set_budget(s: &mut Session, p: &ProjectHandle, budget: Option<usize>) -> Result<(), ProjectError> {
    p.configure(s, |p| {
        p.caller.tx_budget = budget;
        p.caller.dry_run = false;
    })
}

/// Said when an agent on the bridge would undo or redo a step that is not its own.
pub fn not_own_step(seq: u64, label: &str) -> String {
    format!("Refused: the last step (#{seq} \"{label}\") is the designer's; an agent undoes only its own steps.")
}

/// Said when an agent on the bridge would restore a point of another branch.
pub(crate) const RESTORE_OTHER_BRANCH: &str =
    "Refused: restoring a point of another branch would take back steps that are not this agent's; an agent undoes only its own steps.";

/// The agent-undo rule for `restore`: the step it records takes back every
/// step after the target, so every step after it on the branch shown must be the session's own.
/// A target that does not read or cannot be found is refused here, with the reason; a preview records nothing.
fn check_restore(s: &mut Session, p: &ProjectHandle, params: &Value, owned: &OwnedSteps) -> Result<(), ProjectError> {
    if params.get("preview").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    p.read(s, |p, _| {
        let pt = crate::history::points::restore_point(p, params)?;
        if pt.branch != crate::history::current(p) {
            return Err(ProjectError::refused(RESTORE_OTHER_BRANCH));
        }
        let log = p.ledger.log();
        // Steps after the target that are no longer held in memory cannot be shown to be its own.
        if log.first().is_some_and(|t| t.seq > pt.seq.saturating_add(1)) {
            let first = log.first().map_or((pt.seq.saturating_add(1), String::new()), |t| (t.seq, t.label.to_string()));
            return Err(ProjectError::refused(not_own_step(first.0, &first.1)));
        }
        match log.iter().rev().take_while(|t| t.seq > pt.seq).find(|t| !owned.contains(&t.id)) {
            Some(t) => Err(ProjectError::refused(not_own_step(t.seq, &t.label))),
            None => Ok(()),
        }
    })
    .map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))?
}

/// The agent-undo rule: `u` (and its confirming forms) only when the step it
/// would take back is the session's; `redo` only when the undo it would redo is; `restore` only
/// when every step it takes back is.
fn check_own_step(s: &mut Session, p: &ProjectHandle, id: &str, params: &Value, owned: &OwnedSteps) -> Result<(), ProjectError> {
    if id == "restore" {
        return check_restore(s, p, params, owned);
    }
    let undo = matches!(id, "undo" | "u" | "undomerge" | "undoissue");
    let redo = matches!(id, "redo" | "mredo");
    if !undo && !redo {
        return Ok(());
    }
    let top = p
        .read(s, |p, _| {
            let t = if undo { p.ledger.undo_top() } else { p.ledger.redo_top() };
            t.map(|t| (t.id, t.seq, t.label.clone()))
        })
        .map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))?;
    match top {
        // Nothing to undo or redo: the engine says so in its own words.
        None => Ok(()),
        Some((tx, _, _)) if owned.contains(&tx) => Ok(()),
        Some((_, seq, label)) => Err(ProjectError::refused(not_own_step(seq, &label))),
    }
}

/// A transaction as the tools report it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TxSummary {
    pub seq: u64,
    pub id: String,
    pub label: String,
    /// `user`, or `agent <name>`.
    pub author: String,
    /// How many ops it holds.
    pub ops: usize,
}

/// What the gate adds to the reply of a command that recorded something, beside the command's own fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Recorded {
    /// The transaction it recorded.
    #[serde(rename = "ecadTransactions")]
    pub transactions: Vec<TxSummary>,
    /// The errors and warnings in Checks that were not there before it, one line each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_checks: Vec<String>,
    /// Said when the checks are not worked out yet, so `new_checks` cannot name any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_pending: Option<String>,
}

/// A transaction, summed up.
pub(crate) fn tx_summary(t: &Transaction) -> TxSummary {
    TxSummary { seq: t.seq, id: t.id.hex(), label: t.label.to_string(), author: ecad_file::history::logged_author_text(&t.author), ops: t.ops.len() }
}

/// Said when `dry_run` is asked of a command that is not generic.
pub fn dry_run_refused(id: &str) -> String {
    format!(
        "Refused: `{id}` needs the drawing session and cannot be dry-run; generic commands can (describe_command marks them `dry_run: true`). Nothing was changed."
    )
}

/// The `dry_run` argument of an `execute` request (absent or `null`: false).
fn dry_run_of(req: &Value) -> Result<bool, ProjectError> {
    match req.get("dry_run") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ProjectError::of(ErrorKind::NeedsValue, "`dry_run` must be true or false")),
    }
}

/// Tell the project whether the call about to run is a dry run.
fn set_dry_run(s: &mut Session, p: &ProjectHandle, dry: bool) -> Result<(), ProjectError> {
    p.configure(s, |p| p.caller.dry_run = dry)
}

/// `engine.execute` through the gate (`{command, params, dry_run?}`), with the caps and the
/// transactions it recorded (`ecadTransactions`). With `dry_run`, a generic command answers what it
/// would record and records nothing.
///
/// # Errors
/// The refusal or the command's error, in words.
pub fn execute(s: &mut Session, p: &ProjectHandle, call: &mut Call<'_>, req: &Value) -> Result<Value, ProjectError> {
    let given = req.get("command").and_then(Value::as_str).ok_or(ProjectError::of(ErrorKind::NeedsValue, "missing `command`"))?.to_string();
    let params = req.get("params").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({}));
    let Some(id) = ecad_canvas::find_command(&given).map(|c| c.id.to_string()) else {
        let near = policy::near_commands(&given, ecad_canvas::command_specs().iter().map(|c| c.id));
        return Err(ProjectError::not_found("command", policy::no_such_command(&given, &near)));
    };
    let dry = dry_run_of(req)?;
    if dry && policy::offered(&id).is_some() && !crate::commands::is_generic(&id) {
        return Err(ProjectError::refused(dry_run_refused(&id)));
    }
    let ro = read_only(s, p)?;
    // A dry run records nothing: it runs with writes off and on a read-only project.
    let (write, ro) = if dry { (true, None) } else { (call.write, ro) };
    policy::check(&id, &params, write, ro.as_deref()).map_err(|e| if e == policy::Refusal::WritesOff { call.writes_off() } else { e.into() })?;
    if dry {
        return dry_run(s, p, &given, &params);
    }
    if let Some(owned) = call.owned.as_deref() {
        check_own_step(s, p, &id, &params, owned)?;
    }
    // A command that may change the project: the check rows are marked as they are before it, so its reply can name
    // the errors and warnings it leaves (an agent does not otherwise read Checks back).
    let writes = policy::edits(&id, Some(&params));
    if writes {
        control(s, p)?.begin_write(call.session, call.name)?;
    }
    // One that reads may read the drawing.
    if !writes {
        p.follow_reports(s, true);
    }
    // Fail closed: a call whose transactions cannot be counted does not run.
    let before = log_len(s, p)?;
    // What this call may still record, told to the project before it runs: a command that
    // writes files (a release) refuses up front rather than write what the cap
    // below would take back.
    let line_used = *call.line_transactions;
    set_budget(s, p, Some(MAX_TRANSACTIONS_PER_CALL.saturating_sub(line_used)))?;
    // Only what the command changed is read: a list not built yet is built off the thread, and the reply says so.
    let marked = writes && p.configure(s, |p| p.pump_checks() && p.mark_checks()).unwrap_or(false);
    let r = run(s, &given, &params);
    // Read at once, so the rows are never left marked.
    let moved = if marked { p.configure(s, crate::project::Project::moved_checks).ok().flatten() } else { None };
    set_budget(s, p, None)?;
    let name = id.to_ascii_uppercase();
    let new = log_since(s, p, &before)
        .map_err(|e| format!("{name} ran, but its transactions could not be read back ({e}); check ecad_history."))
        .map_err(|said| ProjectError::of(ErrorKind::Failed, said))?;
    let used = *call.line_transactions;
    // One call records at most one transaction: `issuerevision` and `release` record Finalise and
    // the issue together.
    let allowed = MAX_TRANSACTIONS_PER_CALL;
    if used.saturating_add(new.len()) > allowed {
        let what = if used > 0 {
            format!("this request line had already recorded {used}, and {name} recorded {}", new.len())
        } else {
            format!("{name} recorded {}", new.len())
        };
        let seqs: Vec<String> = new.iter().map(|t| format!("#{}", t.seq)).collect();
        let seqs = seqs.join(", ");
        return Err(ProjectError::refused(match roll_back(s, p, &new) {
            Ok(n) => format!(
                "Refused: one call (one request line, batches included) may record at most \
                 {allowed} transaction(s); {what} ({seqs}). They were taken back by {n} \
                 undo/redo transaction(s) recorded after them, so the design is as before {name}; the history \
                 keeps both."
            ),
            Err((done, e)) => format!(
                "Refused: one call (one request line, batches included) may record at most \
                 {allowed} transaction(s); {what} ({seqs}). Taking them back stopped after {done} \
                 of {}: {e}. The project is NOT as before {name}; check ecad_history.",
                new.len()
            ),
        }));
    }
    *call.line_transactions = used.saturating_add(new.len());
    if let Some(owned) = call.owned.as_deref_mut() {
        for t in &new {
            owned.add(t.id);
        }
    }
    let v = r?;
    if new.is_empty() {
        return Ok(v);
    }
    let mut left = moved.and_then(|m| new_checks(s, p, m).ok()).unwrap_or_default();
    // Only a bounded few are named; the Checks list has them all.
    if left.len() > MAX_NEW_CHECKS {
        let more = left.len() - MAX_NEW_CHECKS;
        left.truncate(MAX_NEW_CHECKS);
        left.push(format!("+{more} more: run checks"));
    }
    let mut o = match v {
        Value::Object(o) => o,
        other => serde_json::Map::from_iter([("result".to_string(), other)]),
    };
    let recorded = Recorded {
        transactions: new.iter().map(tx_summary).collect(),
        new_checks: left,
        checks_pending: (writes && !marked).then(|| CHECKS_PENDING.to_string()),
    };
    if let Ok(Value::Object(more)) = serde_json::to_value(recorded) {
        o.extend(more);
    }
    Ok(Value::Object(o))
}

/// Said in a reply that cannot name the problems its command made.
pub const CHECKS_PENDING: &str =
    "The project's checks are still being worked out, so this reply cannot name the problems this change made: run checks to read them all.";

/// The most new Checks rows one reply names.
const MAX_NEW_CHECKS: usize = 20;

/// The errors and warnings among the rows a command changed (`moved`) that were not there before it, one line each
/// (`Warning: -X1: Terminal strip with one position`), in list order. A row that says what one of the changed rows said
/// before is not new.
fn new_checks(s: &mut Session, p: &ProjectHandle, moved: ecad_electrical::checks::kept::Moved) -> Result<Vec<String>, ProjectError> {
    use ecad_electrical::checks::{Check, Severity, sort};
    p.read(s, |proj, _| {
        let shown = |c: &Check| matches!(c.severity(), Severity::Error | Severity::Warning);
        let mut said: BTreeSet<String> = moved.before.iter().filter(|c| shown(c)).map(line).collect();
        let now = moved.now.into_iter().filter(shown).collect();
        // Each line once.
        sort(proj.ledger.document(), now).iter().map(line).filter(|l| said.insert(l.clone())).collect()
    })
}

/// A row as one line: its severity, what it is about and what it says.
fn line(c: &ecad_electrical::checks::Check) -> String {
    let (which, text) = (c.which(), c.what());
    // `Warning`, `Error`: the severity word, capitalised.
    let mut sev = c.severity().name().to_string();
    if let Some(first) = sev.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if which.is_empty() || text.contains(&which) { format!("{sev}: {text}") } else { format!("{sev}: {which}: {text}") }
}

/// Run generic command `given` as a dry run. A dry run that recorded anything (never expected) is
/// taken back and refused.
fn dry_run(s: &mut Session, p: &ProjectHandle, given: &str, params: &Value) -> Result<Value, ProjectError> {
    let before = log_len(s, p)?;
    set_dry_run(s, p, true)?;
    let r = run(s, given, params);
    // Reset whatever the result; should the reset fail, the next real call clears it (`set_budget`).
    set_dry_run(s, p, false)?;
    let new = log_since(s, p, &before)?;
    if !new.is_empty() {
        let back =
            roll_back(s, p, &new).map_or_else(|(_, e)| format!("Taking it back failed: {e}; check ecad_history."), |_| "It was taken back.".into());
        return Err(ProjectError::refused(format!("Refused: the dry run of {} recorded a transaction. {back}", given.to_ascii_uppercase())));
    }
    r
}

/// What [`as_agent`] found.
#[derive(Debug)]
pub struct Scoped<R> {
    /// The call's result; `None` when it panicked (the panic was caught).
    pub result: Option<R>,
    /// Whether the person was recorded as the author again after the call. `false` (the project
    /// stayed busy through every attempt) means the host must keep trying before the person's next
    /// edit, and refuse agent calls until it has.
    pub restored: bool,
}

/// The answer to a call that panicked.
pub fn caught() -> ProjectError {
    ProjectError::of(ErrorKind::Failed, "Refused: the call failed unexpectedly inside ECAD (the failure was caught); check ecad_history.")
}

/// Run `f` with `Author::Agent(name)` as the author of the project's transactions, then restore
/// `Author::User` and no transaction budget, also when `f` returns an error or panics.
///
/// # Errors
/// The author could not be set (the project is busy or not attached): nothing ran (fail closed,
/// [`UNREADABLE`]).
pub fn as_agent<R>(s: &mut Session, p: &ProjectHandle, name: &str, f: impl FnOnce(&mut Session) -> R) -> Result<Scoped<R>, ProjectError> {
    p.configure(s, |p| p.caller.author = Author::Agent(name.to_string())).map_err(|_| ProjectError::of(ErrorKind::Busy, UNREADABLE))?;
    let result = catch_unwind(AssertUnwindSafe(|| f(s))).ok();
    let restored = restore_user_retrying(s, p);
    Ok(Scoped { result, restored })
}

/// Record the person as the author again and clear any budget. Returns whether it worked.
pub fn restore_user(s: &mut Session, p: &ProjectHandle) -> bool {
    p.configure(s, |p| {
        p.caller.author = Author::User;
        p.caller.tx_budget = None;
        p.caller.dry_run = false;
    })
    .is_ok()
}

/// How many times [`restore_user_retrying`] tries.
pub(crate) const RESTORE_ATTEMPTS: usize = 3;

/// [`restore_user`], tried up to [`RESTORE_ATTEMPTS`] times: the project lock can be held for a
/// moment (the read-only debugger copies under `try_lock`), and a busy lock must not leave the
/// agent as the author.
pub fn restore_user_retrying(s: &mut Session, p: &ProjectHandle) -> bool {
    for _ in 0..RESTORE_ATTEMPTS {
        if restore_user(s, p) {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

/// Whether the project records the person as the author with no budget and no dry run (the desktop app checks it at
/// the top of every frame). `None` when the project cannot be read just now.
pub fn author_is_user(s: &mut Session, p: &ProjectHandle) -> Option<bool> {
    p.read(s, |p, _| p.caller.author == Author::User && p.caller.tx_budget.is_none() && !p.caller.dry_run).ok()
}
