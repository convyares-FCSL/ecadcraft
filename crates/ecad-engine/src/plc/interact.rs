//! Placing a PLC slot: the Node and Slot questions Place Symbol asks before a new slot's
//! insertion point, and the words the insertion prompt shows for them. Place Symbol owns the
//! command; this holds the slot's answers and reads them.

use crate::ProjectError;
use ecad_canvas::{Accept, Input, Prompt, Session};
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::plc::node;
use ecad_electrical::symbols::Starter;
use ecad_model::DeviceId;

use crate::pointer::pick::read;
use crate::properties::forms::{R, other};

/// A new slot's node and slot number as Place Symbol's questions answer them.
#[derive(Debug, Default)]
pub(crate) struct SlotPlace {
    /// The node the next slot goes in, once answered (`Some(None)`: no node).
    pub(crate) node: Option<Option<DeviceId>>,
    /// The slot answered for it (`None`: the next free one).
    pub(crate) slot_number: Option<u32>,
}

impl SlotPlace {
    /// Whether a new slot of `symbol` still needs its node answered: it joins no device, has no
    /// typed tag, no node was answered, and the project has a node.
    pub(crate) fn needs_node(&self, s: &Session, symbol: &Starter, joins: bool, tagged: bool) -> bool {
        node::SlotKind::new_slot(symbol, joins)
            && !tagged
            && self.node.is_none()
            && read(s, |p, _| Ok(!node::nodes(p.ledger.document()).is_empty())).unwrap_or(false)
    }

    /// The tag a new slot gets from the slot answered for it, where the project names slots by their slot number.
    pub(crate) fn slot_tag(&self, doc: &ecad_model::Document) -> Option<String> {
        let node = self.node??;
        let slot_number = self.slot_number.or_else(|| node::next_free_slot(doc, node, None, None))?;
        ecad_electrical::plc::slot_tag_at(doc, node, slot_number)
    }

    /// ` in -N01 slot 2` (or ` in no node`) for a new slot whose node was answered.
    pub(crate) fn slot_number_words(&self, s: &Session, slot: bool) -> String {
        if !slot {
            return String::new();
        }
        match self.node {
            Some(Some(r)) => read(s, |p, _| {
                let doc = p.ledger.document();
                let slot_number = self.slot_number.or_else(|| node::next_free_slot(doc, r, None, None));
                Ok(match slot_number {
                    Some(n) => format!(" in {} slot {n}", ecad_electrical::devices::tags::tag_words(doc, r)),
                    None => format!(" in {}", ecad_electrical::devices::tags::tag_words(doc, r)),
                })
            })
            .unwrap_or_default(),
            Some(None) => " in no node".into(),
            None => String::new(),
        }
    }

    /// The `node` and `slot_number` of Place's JSON form: the answered node (`null` for none) and the number.
    pub(crate) fn params(&self) -> (Option<Option<String>>, Option<TextOrNumber>) {
        let node = match self.node {
            Some(Some(r)) => Some(Some(r.hex())),
            Some(None) => Some(None),
            None => None,
        };
        let slot_number = match self.node {
            Some(Some(_)) => self.slot_number.map(|n| TextOrNumber::Number(n.into())),
            _ => None,
        };
        (node, slot_number)
    }

    /// An answer to "Node": Enter takes the default, `None` no node, else a node's tag. `Some(true)`
    /// when a node was answered (Slot comes next), `Some(false)` for no node, `None` for no answer.
    ///
    /// # Errors
    /// A typed tag that names no node, in words.
    pub(crate) fn answer_node(&mut self, s: &Session, i: Input, last: Option<DeviceId>) -> R<Option<bool>> {
        let answer = match i {
            Input::Enter => Some(default_node(s, last)),
            Input::Keyword(k) | Input::Text(k) if k.trim().eq_ignore_ascii_case("none") => Some(None),
            Input::Keyword(k) | Input::Text(k) => {
                let r = read(s, |p, _| node::node_named(p.ledger.document(), &k).map_err(ProjectError::from)).map_err(other)?;
                Some(Some(r))
            }
            _ => None,
        };
        Ok(answer.map(|a| {
            self.node = Some(a);
            self.slot_number = None;
            a.is_some()
        }))
    }

    /// An answer to "Slot": Enter takes the next free one, else a slot number. `false` when the
    /// input is no answer (the question stays).
    ///
    /// # Errors
    /// A slot that is not free or not in the node, in words.
    pub(crate) fn answer_slot(&mut self, s: &Session, i: Input) -> R<bool> {
        let typed = match i {
            Input::Enter => None,
            Input::Text(t) | Input::Keyword(t) => Some(t),
            _ => return Ok(false),
        };
        let Some(Some(r)) = self.node else { return Ok(true) };
        let node = r.hex();
        let slot_number = typed.as_deref().map(str::trim);
        let at = read(s, |p, _| node::place_target(p.ledger.document(), None, Some(Some(&node)), slot_number, None).map_err(ProjectError::from))
            .map_err(other)?;
        self.slot_number = at.map(|(_, n)| n);
        Ok(true)
    }

    /// The "Node" question: the project's nodes (eight at most) and `None`, the default node first.
    pub(crate) fn node_prompt(&self, s: &Session, last: Option<DeviceId>) -> Prompt {
        let tags: Vec<String> = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(node::nodes(doc).into_iter().take(8).map(|c| ecad_electrical::devices::tags::tag_words(doc, c)).collect())
        })
        .unwrap_or_default();
        let default = default_node(s, last)
            .and_then(|c| read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).ok())
            .unwrap_or_else(|| "None".into());
        let mut keywords: Vec<&str> = tags.iter().map(String::as_str).collect();
        keywords.push("None");
        prompt("Node", &keywords, Some(default))
    }

    /// The "Slot" question, the node's next free slot as default.
    pub(crate) fn slot_prompt(&self, s: &Session) -> Prompt {
        let next = match self.node {
            Some(Some(r)) => read(s, |p, _| Ok(node::next_free_slot(p.ledger.document(), r, None, None))).ok().flatten(),
            _ => None,
        };
        prompt("Slot", &[], next.map(|n| n.to_string()))
    }
}

/// The node offered by default: the node of `last` (this command's last device, else the last
/// placed), else the only node.
pub(crate) fn default_node(s: &Session, last: Option<DeviceId>) -> Option<DeviceId> {
    read(s, |p, _| {
        let doc = p.ledger.document();
        let last = last.or_else(|| p.defaults.last_placed.map(|l| l.device));
        let of_last = last.and_then(|c| match node::node_ref(doc, c) {
            node::NodeRef::Node(r) => Some(r),
            _ => None,
        });
        Ok(of_last.or_else(|| node::default_node(doc, None).ok()))
    })
    .ok()
    .flatten()
}

fn prompt(message: &str, keywords: &[&str], default: Option<String>) -> Prompt {
    let mut p = Prompt::new(message, Accept::TEXT).kw(keywords);
    p.default = default;
    p
}
