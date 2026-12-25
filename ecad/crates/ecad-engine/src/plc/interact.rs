//! Placing a PLC card: the Rack and Slot questions Place Symbol asks before a new card's
//! insertion point, and the words the insertion prompt shows for them. Place Symbol owns the
//! command; this holds the card's answers and reads them.

use crate::ProjectError;
use ecad_canvas::{Accept, Input, Prompt, Session};
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::plc::rack;
use ecad_electrical::symbols::Starter;
use ecad_model::DeviceId;

use crate::pointer::pick::read;
use crate::properties::forms::{R, other};

/// A new card's rack and slot as Place Symbol's questions answer them.
#[derive(Debug, Default)]
pub(crate) struct CardPlace {
    /// The rack the next card goes in, once answered (`Some(None)`: no rack).
    pub(crate) rack: Option<Option<DeviceId>>,
    /// The slot answered for it (`None`: the next free one).
    pub(crate) slot: Option<u32>,
}

impl CardPlace {
    /// Whether a new card of `symbol` still needs its rack answered: it joins no device, has no
    /// typed tag, no rack was answered, and the project has a rack.
    pub(crate) fn needs_rack(&self, s: &Session, symbol: &Starter, joins: bool, tagged: bool) -> bool {
        rack::CardType::new_card(symbol, joins)
            && !tagged
            && self.rack.is_none()
            && read(s, |p, _| Ok(!rack::racks(p.ledger.document()).is_empty())).unwrap_or(false)
    }

    /// The tag a new card gets from the slot answered for it, where the project names cards by their slot.
    pub(crate) fn slot_tag(&self, doc: &ecad_model::Document) -> Option<String> {
        let rack = self.rack??;
        let slot = self.slot.or_else(|| rack::next_free_slot(doc, rack, None))?;
        ecad_electrical::plc::slot_tag_at(doc, rack, slot)
    }

    /// ` in -N01 slot 2` (or ` in no rack`) for a new card whose rack was answered.
    pub(crate) fn slot_words(&self, s: &Session, card: bool) -> String {
        if !card {
            return String::new();
        }
        match self.rack {
            Some(Some(r)) => read(s, |p, _| {
                let doc = p.ledger.document();
                let slot = self.slot.or_else(|| rack::next_free_slot(doc, r, None));
                Ok(match slot {
                    Some(n) => format!(" in {} slot {n}", ecad_electrical::devices::tags::tag_words(doc, r)),
                    None => format!(" in {}", ecad_electrical::devices::tags::tag_words(doc, r)),
                })
            })
            .unwrap_or_default(),
            Some(None) => " in no node".into(),
            None => String::new(),
        }
    }

    /// The `rack` and `slot` of Place's JSON form: the answered rack (`null` for none) and its slot.
    pub(crate) fn params(&self) -> (Option<Option<String>>, Option<TextOrNumber>) {
        let rack = match self.rack {
            Some(Some(r)) => Some(Some(r.hex())),
            Some(None) => Some(None),
            None => None,
        };
        let slot = match self.rack {
            Some(Some(_)) => self.slot.map(|n| TextOrNumber::Number(n.into())),
            _ => None,
        };
        (rack, slot)
    }

    /// An answer to "Node": Enter takes the default, `None` no rack, else a rack's tag. `Some(true)`
    /// when a rack was answered (Slot comes next), `Some(false)` for no rack, `None` for no answer.
    ///
    /// # Errors
    /// A typed tag that names no rack, in words.
    pub(crate) fn answer_rack(&mut self, s: &Session, i: Input, last: Option<DeviceId>) -> R<Option<bool>> {
        let answer = match i {
            Input::Enter => Some(default_rack(s, last)),
            Input::Keyword(k) | Input::Text(k) if k.trim().eq_ignore_ascii_case("none") => Some(None),
            Input::Keyword(k) | Input::Text(k) => {
                let r = read(s, |p, _| rack::rack_named(p.ledger.document(), &k).map_err(ProjectError::from)).map_err(other)?;
                Some(Some(r))
            }
            _ => None,
        };
        Ok(answer.map(|a| {
            self.rack = Some(a);
            self.slot = None;
            a.is_some()
        }))
    }

    /// An answer to "Slot": Enter takes the next free one, else a slot number. `false` when the
    /// input is no answer (the question stays).
    ///
    /// # Errors
    /// A slot that is not free or not in the rack, in words.
    pub(crate) fn answer_slot(&mut self, s: &Session, i: Input) -> R<bool> {
        let typed = match i {
            Input::Enter => None,
            Input::Text(t) | Input::Keyword(t) => Some(t),
            _ => return Ok(false),
        };
        let Some(Some(r)) = self.rack else { return Ok(true) };
        let rack = r.hex();
        let slot = typed.as_deref().map(str::trim);
        let at = read(s, |p, _| rack::place_target(p.ledger.document(), Some(Some(&rack)), slot, None).map_err(ProjectError::from)).map_err(other)?;
        self.slot = at.map(|(_, n)| n);
        Ok(true)
    }

    /// The "Node" question: the project's racks (eight at most) and `None`, the default rack first.
    pub(crate) fn rack_prompt(&self, s: &Session, last: Option<DeviceId>) -> Prompt {
        let tags: Vec<String> = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(rack::racks(doc).into_iter().take(8).map(|c| ecad_electrical::devices::tags::tag_words(doc, c)).collect())
        })
        .unwrap_or_default();
        let default = default_rack(s, last)
            .and_then(|c| read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).ok())
            .unwrap_or_else(|| "None".into());
        let mut keywords: Vec<&str> = tags.iter().map(String::as_str).collect();
        keywords.push("None");
        prompt("Node", &keywords, Some(default))
    }

    /// The "Slot" question, the rack's next free slot as default.
    pub(crate) fn slot_prompt(&self, s: &Session) -> Prompt {
        let next = match self.rack {
            Some(Some(r)) => read(s, |p, _| Ok(rack::next_free_slot(p.ledger.document(), r, None))).ok().flatten(),
            _ => None,
        };
        prompt("Slot", &[], next.map(|n| n.to_string()))
    }
}

/// The rack offered by default: the rack of `last` (this command's last device, else the last
/// placed), else the only rack.
pub(crate) fn default_rack(s: &Session, last: Option<DeviceId>) -> Option<DeviceId> {
    read(s, |p, _| {
        let doc = p.ledger.document();
        let last = last.or_else(|| p.defaults.last_placed.map(|l| l.device));
        let of_last = last.and_then(|c| match rack::rack_ref(doc, c) {
            rack::RackRef::Rack(r) => Some(r),
            _ => None,
        });
        Ok(of_last.or_else(|| rack::default_rack(doc, None).ok()))
    })
    .ok()
    .flatten()
}

fn prompt(message: &str, keywords: &[&str], default: Option<String>) -> Prompt {
    let mut p = Prompt::new(message, Accept::TEXT).kw(keywords);
    p.default = default;
    p
}
