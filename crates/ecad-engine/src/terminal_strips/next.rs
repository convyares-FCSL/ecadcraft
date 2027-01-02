//! What Terminal places next: the strip, the terminal type, its level and number, and whether a click places one
//! terminal or begins a line across wires.
//!
//! The choice is a session default of the project. The running tool reads it at every click and preview, its prompts
//! change it, and so does the window's card. An agent's `terminalblocks` names everything itself and never reads it.

use ecad_electrical::CmdError;
use ecad_electrical::symbols::{Starter, catalogue};
use ecad_electrical::terminal_strips;
use ecad_electrical::terminal_strips::terminal_blocks::{self as tt, BlockType};
use ecad_model::naming::tag;
use ecad_model::{DeviceId, Document};

use crate::project::Project;

/// The strip a terminal goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Onto {
    Strip(DeviceId),
    /// A strip made with its first terminal, by the tag typed (`None`: the next free one).
    New(Option<String>),
}

/// What Terminal places next.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub strip: Onto,
    pub ty: &'static BlockType,
    /// The level of a multi-level type; `None`: the whole terminal.
    pub level: Option<u32>,
    /// The number typed for the next terminal; `None`: the next free one.
    pub position: Option<String>,
    /// A line across wires, one terminal on each; else one terminal at each click.
    pub across: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { strip: Onto::New(None), ty: tt::feedthrough(), level: Some(1), position: None, across: true }
    }
}

impl Choice {
    /// The strip it goes on; `None`: a new one, also where the strip chosen is no longer in the project.
    pub fn on(&self, doc: &Document) -> Option<DeviceId> {
        match self.strip {
            Onto::Strip(c) => Some(c).filter(|c| terminal_strips::strip_of(doc, *c).is_some()),
            Onto::New(_) => None,
        }
    }

    /// Its type, as `doc` has it now.
    pub fn block_type(&self, doc: &Document) -> &'static BlockType {
        tt::as_kept(doc, self.ty)
    }

    /// The tag typed for a new strip.
    pub fn typed_tag(&self) -> Option<&str> {
        match &self.strip {
            Onto::New(t) => t.as_deref(),
            Onto::Strip(_) => None,
        }
    }

    /// The tag of the strip it goes on, or that a new one gets.
    pub fn tag(&self, p: &Project) -> String {
        let doc = p.ledger.document();
        match (self.on(doc), self.typed_tag()) {
            (Some(c), _) => ecad_electrical::devices::tags::tag_words(doc, c),
            (None, Some(t)) => t.to_string(),
            (None, None) => {
                p.indexes.tag_high.peek_auto(doc, &ecad_electrical::devices::prefix_for(doc, self.starter())).unwrap_or_else(|_| "-X?".into())
            }
        }
    }

    /// Another type: its first level, and the number is the next free one again.
    pub fn take_type(&mut self, ty: &'static BlockType) {
        self.ty = ty;
        self.level = Some(1);
        self.position = None;
    }

    /// The strip typed as `text`: the one with that tag, or a new one.
    ///
    /// # Errors
    /// A tag that does not read, or that is another device's or a cable's.
    pub fn read_strip(doc: &Document, text: &str) -> Result<Onto, CmdError> {
        let (held, typed) = ecad_electrical::devices::commands::place::strip_target(doc, None, Some(text.trim()))?;
        Ok(match (held, typed) {
            (Some(c), _) => Onto::Strip(c),
            (None, Some(tag::Entry::Tag(given))) => Onto::New(Some(given.shown())),
            (None, _) => Onto::New(Some(text.trim().to_string())),
        })
    }

    /// The number the next terminal gets, read from the strip.
    ///
    /// # Errors
    /// The number typed is taken, or is another type's.
    pub fn next(&self, doc: &Document) -> Result<String, CmdError> {
        tt::Chooser::new(doc, self.on(doc)).choose(doc, self.block_type(doc), self.level, self.position.as_deref())
    }

    /// What a terminal at `position` is called on the page (`7`, `7.N`).
    pub(crate) fn label(&self, doc: &Document, position: &str) -> String {
        match (self.on(doc), self.level) {
            (Some(c), Some(n)) => tt::derived_label(doc, c, self.block_type(doc), position, n),
            (None, Some(n)) if self.ty.multi() => {
                let names = self.block_type(doc).builtin_level_names();
                format!("{position}.{}", usize::try_from(n).ok().and_then(|n| names.get(n.checked_sub(1)?)).map_or("?", String::as_str))
            }
            _ => position.to_string(),
        }
    }

    /// The symbol it is drawn with.
    pub(crate) fn starter(&self) -> &'static Starter {
        catalogue::starter(self.ty.starter_key(self.level))
    }

    /// `position` was placed on `strip`: the next one follows it, counting on from a number that was typed while the
    /// one after it is free.
    pub(crate) fn placed(&mut self, doc: &Document, strip: DeviceId, position: &str) {
        self.strip = Onto::Strip(strip);
        let after = self.position.take().and_then(|_| position.parse::<u64>().ok()).and_then(|n| n.checked_add(1)).map(|n| n.to_string());
        self.position = after.filter(|n| tt::Chooser::new(doc, Some(strip)).choose(doc, self.block_type(doc), self.level, Some(n)).is_ok());
    }
}

/// The strip and the terminal type this session placed last, by any tool.
pub fn placed_last(p: &Project) -> (Option<DeviceId>, Option<&'static BlockType>) {
    let last = p.defaults.last_placed;
    let strip = last.map(|l| l.device).filter(|c| terminal_strips::strip_of(p.ledger.document(), *c).is_some());
    (strip, last.and_then(|l| tt::of_starter(l.starter?)).map(|(t, _)| t))
}
