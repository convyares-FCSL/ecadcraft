//! The names that **Connect** gives to channels by itself, and how a variable is stored.
//!
//! # Semantics
//! - A channel with no variable, or with one that the PLC does not have, gets the one that is suggested. In Simulation those are the channels of the
//!   circuit, in the PLC workspace all that its lists have, drawn or not. One that is switched off, and a safety channel, is left as it is.
//! - They go in as a list does (`importlist`), in one step to undo, but for the channels of a slot that is in no node, which take a step each.
//! - What was given is told until the project changes or a person has read it, with **Undo** for all of it.

use ecad_electrical::CmdError;
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::lists::columns::{ListField, ListKind};
use ecad_electrical::lists::commands::{Importlist, ImportlistParams};
use ecad_electrical::plc::commands::channel::{Plcchannel, PlcchannelParams};
use ecad_electrical::plc::{channels, node};
use ecad_engine::simulation::plc::channels::{PlcChannel, listed, rows};
use ecad_engine::simulation::things::Kept as Id;
use ecad_model::Document;
use ecad_text_macros::tr;

use super::listed::{Key, key_of};
use crate::shell::app::App;

/// The variable that a channel is given.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Given {
    pub(super) id: Id,
    /// What the channel is called.
    pub(super) called: String,
    pub(super) variable: String,
}

/// What **Connect** matched.
pub(super) struct Notice {
    pub(super) given: Vec<Given>,
    /// How many steps that took, and the state of the project after them. It is told as long as that is the state.
    steps: u64,
    head: u64,
    /// Which of them **Show** goes to next.
    pub(super) next: usize,
}

/// What a channel is called: its address, else its text.
pub(super) fn called(channel: &PlcChannel) -> String {
    channel.address.clone().or_else(|| channel.text.clone()).unwrap_or_default()
}

/// The names `given` to channels as an I/O list. `None`: a slot of one is in no node, where a list can't say which it is.
fn as_list(doc: &Document, given: &[Given]) -> Option<String> {
    let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    let line = |given: &Given| {
        let (slot, index) = key_of(&given.id)?;
        let node::NodeRef::Node(of) = node::node_ref(doc, slot) else { return None };
        let number = node::slots_naming(doc, of).into_iter().find(|(other, _)| *other == slot)?.1?;
        let channel = index.saturating_add(channels::first_number(doc, slot));
        Some(format!("{},{number},{channel},{}\n", quoted(&ecad_electrical::devices::tags::tag_words(doc, of)), quoted(&given.variable)))
    };
    let lines: String = given.iter().map(line).collect::<Option<_>>()?;
    let headings = [ListField::Node, ListField::Slot, ListField::Channel, ListField::PlcVariable].map(ListField::label);
    Some(format!("{}\n{lines}", headings.join(",")))
}

impl App {
    /// Matches the names once those of the PLC are there after **Connect**.
    pub(super) fn match_names(&mut self) {
        let head = |app: &mut App| app.read_doc_head();
        if let Some(notice) = &self.plc_link.notice {
            let told = notice.head;
            if head(self).is_some_and(|now| now != told) {
                self.plc_link.notice = None;
            }
        }
        // A command that waits for a click on the page holds the project: it is matched once that has ended.
        if !self.plc_link.is_matching() || self.cad.session.running.is_some() {
            return;
        }
        let Some(names) = self.plc_names() else { return };
        let off = self.plc_link.kept.own().off;
        let give = |channel: &PlcChannel, variable: String| Given { id: channel.id.clone(), called: called(channel), variable };
        let given = if self.simulation_shown() {
            self.circuit(|p, t| {
                let rows = rows(&t.plc_channels(p), Some(&names), &off);
                rows.into_iter().filter_map(|row| Some(give(&row.channel, row.suggestion?.variable))).collect::<Vec<_>>()
            })
        } else {
            self.read_doc(|doc| {
                let channels = listed(doc);
                let suggested = names.suggested(&channels, &off);
                suggested.into_iter().filter_map(|(place, one)| Some(give(channels.get(place)?, one.variable))).collect()
            })
        };
        let Some(given) = given else { return };
        if let Some(connection) = &mut self.plc_link.connection {
            connection.is_to_match = false;
        }
        let before = head(self);
        self.name_channels(&given);
        if let (Some(before), Some(after)) = (before, head(self))
            && after > before
        {
            self.plc_link.notice = Some(Notice { given, steps: after - before, head: after, next: 0 });
        }
    }

    fn read_doc_head(&mut self) -> Option<u64> {
        let project = self.project.clone()?;
        project.read(&mut self.cad.session, |p, _| p.ledger.head()).ok()
    }

    /// Takes back what **Connect** matched.
    pub(super) fn undo_matching(&mut self) {
        let Some(notice) = self.plc_link.notice.take() else { return };
        for _ in 0..notice.steps {
            if let Err(why) = self.run_value("u", serde_json::json!({})) {
                self.refuse(tr!("simulation.plc.link"), why.to_string(), None);
                return;
            }
        }
        self.follow_names();
    }

    /// Stores the variable of a channel. A blank one takes it away.
    ///
    /// # Errors
    /// It was not taken.
    pub(super) fn store_variable(&mut self, id: &Id, variable: &str) -> Result<(), CmdError> {
        key_of(id).map_or(Ok(()), |key| self.name_channel_at(key, variable))
    }

    /// The same for the channel at `key`.
    ///
    /// # Errors
    /// It was not taken.
    pub(super) fn name_channel_at(&mut self, (slot, index): Key, variable: &str) -> Result<(), CmdError> {
        let given = Some(variable.trim().to_owned()).filter(|name| !name.is_empty());
        let index = Some(TextOrNumber::Number(index.into()));
        let params = PlcchannelParams { slot: slot.hex(), index, plc_variable: Some(given), ..PlcchannelParams::default() };
        self.call::<Plcchannel>(params).map(|_| ())
    }

    /// Stores the variables `given` to channels.
    pub(super) fn name_channels(&mut self, given: &[Given]) {
        self.end_command();
        let list = self.read_doc(|doc| as_list(doc, given)).flatten().filter(|_| given.len() > 1);
        let refused = if let Some(text) = list {
            let params = ImportlistParams { text: Some(text), kind: Some(ListKind::Io), ..ImportlistParams::default() };
            match self.call::<Importlist>(params) {
                Ok(done) => done.rows.iter().flat_map(|row| &row.problems).map(|problem| problem.words.clone()).collect::<Vec<_>>().join(" "),
                Err(why) => why.to_string(),
            }
        } else {
            given.iter().filter_map(|one| self.store_variable(&one.id, &one.variable).err().map(|why| why.to_string())).collect::<Vec<_>>().join(" ")
        };
        if !refused.is_empty() {
            self.refuse(tr!("simulation.plc.link"), refused, None);
        }
    }
}
