// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The table of commands.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde_json::Value;

use super::prompt::Interactive;
use super::{EngineError, Result, Session};

/// Runs a command from its parameters.
pub type Run = fn(&mut Session, &Value) -> Result<Value>;
/// Why the command can't run now, in words.
pub type Enabled = fn(&Session) -> Result<()>;
/// Makes the command that asks for what it needs.
pub type Factory = fn(&Session) -> Result<Box<dyn Interactive>>;

/// A command: its name, how it is found, and how it runs, from parameters or by asking.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// Its place in the menus; empty: in none.
    pub menu: &'static [&'static str],
    pub shortcut: Option<&'static str>,
    pub aliases: &'static [&'static str],
    /// The parameters `run` takes, in words.
    pub params: &'static str,
    pub enabled: Enabled,
    pub run: Run,
    /// A change it makes is an undo step.
    pub undoable: bool,
    pub interactive: Option<Factory>,
    /// It can run while another command waits, typed with an apostrophe.
    pub transparent: bool,
}

impl CommandSpec {
    pub const fn new(id: &'static str, label: &'static str, run: Run) -> Self {
        CommandSpec {
            id,
            label,
            menu: &[],
            shortcut: None,
            aliases: &[],
            params: "",
            enabled: has_doc,
            run,
            undoable: true,
            interactive: None,
            transparent: false,
        }
    }
    pub const fn menu(mut self, m: &'static [&'static str]) -> Self {
        self.menu = m;
        self
    }
    pub const fn key(mut self, k: &'static str) -> Self {
        self.shortcut = Some(k);
        self
    }
    pub const fn alias(mut self, a: &'static [&'static str]) -> Self {
        self.aliases = a;
        self
    }
    pub const fn params(mut self, p: &'static str) -> Self {
        self.params = p;
        self
    }
    pub const fn enabled(mut self, e: Enabled) -> Self {
        self.enabled = e;
        self
    }
    pub const fn noundo(mut self) -> Self {
        self.undoable = false;
        self
    }
    pub const fn interactive(mut self, f: Factory) -> Self {
        self.interactive = Some(f);
        self
    }
    pub const fn transparent(mut self) -> Self {
        self.transparent = true;
        self
    }
    /// What a list of commands says of it now.
    pub fn info(&self, s: &Session) -> CommandInfo {
        let disabled_reason = (self.enabled)(s).err().map(|e| e.to_string());
        CommandInfo {
            id: self.id,
            label: self.label,
            menu: self.menu,
            shortcut: self.shortcut,
            aliases: self.aliases,
            params: self.params,
            interactive: self.interactive.is_some(),
            enabled: disabled_reason.is_none(),
            disabled_reason,
        }
    }
}

/// A command as a list shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub menu: &'static [&'static str],
    pub shortcut: Option<&'static str>,
    pub aliases: &'static [&'static str],
    pub params: &'static str,
    pub interactive: bool,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

fn not_now(why: &str) -> EngineError {
    EngineError::Other(why.into())
}

/// [`CommandSpec::enabled`]: at any time.
pub fn always(_: &Session) -> Result<()> {
    Ok(())
}
/// [`CommandSpec::enabled`]: with a drawing open.
pub fn has_doc(s: &Session) -> Result<()> {
    s.state().map(|_| ()).map_err(|_| not_now("no drawing open"))
}
/// [`CommandSpec::enabled`]: with something selected.
pub fn has_selection(s: &Session) -> Result<()> {
    has_doc(s)?;
    if s.selection().is_empty() { Err(not_now("nothing selected")) } else { Ok(()) }
}

static ADDED: OnceLock<fn() -> Vec<CommandSpec>> = OnceLock::new();
static LISTED: AtomicBool = AtomicBool::new(false);

/// Adds the program's own commands to the canvas's. Once, before the list is first used: `false` when it comes too late or
/// twice, and does nothing then. The canvas's own command wins a name both have.
pub fn set_extension_commands(f: fn() -> Vec<CommandSpec>) -> bool {
    !LISTED.load(Ordering::Acquire) && ADDED.set(f).is_ok()
}

/// Every command, the canvas's own first.
pub fn command_specs() -> &'static [CommandSpec] {
    static ALL: OnceLock<Vec<CommandSpec>> = OnceLock::new();
    ALL.get_or_init(|| {
        LISTED.store(true, Ordering::Release);
        let mut all = crate::own::cmd::specs();
        all.extend(ADDED.get().into_iter().flat_map(|f| f()));
        all
    })
}

/// The command with this name, in any case.
pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    // A dash asks CAD programs for prompts instead of a window: ours always prompt.
    let id = id.trim_start_matches('-');
    command_specs().iter().find(|c| c.id.eq_ignore_ascii_case(id))
}

/// The name of the command `name` is short for, or `name` itself in small letters. A command's name comes before a short form.
pub fn resolve_alias(name: &str) -> String {
    let named = |c: &&CommandSpec| c.id.eq_ignore_ascii_case(name);
    let short = |c: &&CommandSpec| c.aliases.iter().any(|a| a.eq_ignore_ascii_case(name));
    let all = command_specs();
    all.iter().find(named).or_else(|| all.iter().find(short)).map_or_else(|| name.to_ascii_lowercase(), |c| c.id.to_string())
}
