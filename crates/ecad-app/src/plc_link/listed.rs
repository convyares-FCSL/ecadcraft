//! The channels of the PLC workspace's lists beside the names of the PLC, while one is connected: what the column **PLC variable** offers, and which
//! names the PLC does not have.
//!
//! # Semantics
//! - It is no check of the drawing: it is known only while a PLC is connected, and is on no page, in no release and in no count of checks.
//! - Digital and analogue channels are held against the names, drawn or not. A safety channel has a program of its own and is not.
//! - It is made again when the project or the names change.

use std::collections::HashMap;
use std::sync::Arc;

use ecad_engine::simulation::plc::channels::{Direction, PlcChannel, PlcNames, Stands, listed};
use ecad_engine::simulation::things::Kept as Id;
use ecad_model::{DeviceId, Document};
use ecad_widgets::pick::PickList;

use super::{offers, words};

/// A channel as the lists have it: its slot, and its place there from 0.
pub type Key = (DeviceId, u32);

/// The channel that `id` is.
pub(crate) fn key_of(id: &Id) -> Option<Key> {
    match id {
        Id::Input { device, channel } | Id::Output { device, channel } => Some((*device, *channel)),
        Id::Device { .. } | Id::Wire(_) | Id::Mains(_) => None,
    }
}

/// How many channels the names fit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// Those with a variable.
    pub(super) named: usize,
    /// Those whose variable the PLC does not have.
    pub(super) missing: usize,
    /// Those whose variable has a type they can't take.
    pub(super) unfit: usize,
    /// Those whose variable is a constant.
    pub(super) constant: usize,
    /// Those of an input whose variable the PLC lets be read alone.
    pub(super) read_only: usize,
}

/// The channels beside the names of a PLC.
#[derive(Debug)]
pub struct Listed {
    names: Arc<PlcNames>,
    /// The project, and its change count.
    of: (Option<String>, u64),
    channels: Vec<PlcChannel>,
    places: HashMap<Key, usize>,
    /// Those whose variable is not right, in the order of the slots.
    wrong: Vec<Key>,
    /// Why, in words.
    why: HashMap<Key, String>,
    pub(super) tally: Tally,
}

impl Listed {
    pub(super) fn new(names: Arc<PlcNames>, of: (Option<String>, u64), doc: &Document) -> Listed {
        let channels = listed(doc);
        let places = channels.iter().enumerate().filter_map(|(place, channel)| Some((key_of(&channel.id)?, place))).collect();
        let (mut wrong, mut why, mut tally) = (Vec::new(), HashMap::new(), Tally::default());
        for channel in &channels {
            let stands = names.stands(channel);
            match &stands {
                Stands::Missing => tally.missing += 1,
                Stands::DoesNotFit { .. } => tally.unfit += 1,
                Stands::Constant => tally.constant += 1,
                Stands::ReadOnly => tally.read_only += 1,
                Stands::Matched(_) => {}
                Stands::Safety | Stands::NotTried | Stands::Off | Stands::NoName | Stands::SameName(_) | Stands::NotChecked => continue,
            }
            tally.named += 1;
            if !matches!(stands, Stands::Matched(_)) {
                let Some(key) = key_of(&channel.id) else { continue };
                wrong.push(key);
                why.insert(key, words::stands(&stands, channel.direction == Direction::ToPlc, |_| None));
            }
        }
        Listed { names, of, channels, places, wrong, why, tally }
    }

    /// Whether it is of these names and this state of the project.
    pub(super) fn is_of(&self, names: &Arc<PlcNames>, of: &(Option<String>, u64)) -> bool {
        Arc::ptr_eq(&self.names, names) && self.of == *of
    }

    /// Why the variable of `key` is not right. `None`: it is, or there is none.
    pub(crate) fn wrong(&self, key: Key) -> Option<&str> {
        self.why.get(&key).map(String::as_str)
    }

    /// The next channel whose variable is not right, after `last` and then from the first.
    pub(super) fn next_wrong(&self, last: Option<Key>) -> Option<Key> {
        let after = last.and_then(|last| self.wrong.iter().position(|key| *key == last)).map_or(0, |at| at + 1);
        self.wrong.get(after).or(self.wrong.first()).copied()
    }

    /// What the list of `key` offers. `now`: the variable it has.
    pub(crate) fn offers(&self, key: Key, now: &str) -> PickList {
        let Some(channel) = self.places.get(&key).and_then(|place| self.channels.get(*place)) else {
            // A channel whose type is not compared, as an IO-Link port: its name is typed.
            return offers::typed_only(now.to_owned());
        };
        let called = |id: &Id| self.channels.iter().find(|other| other.id == *id).map(super::matching::called);
        offers::offered(channel, &self.channels, Some(&self.names), called)
    }
}
