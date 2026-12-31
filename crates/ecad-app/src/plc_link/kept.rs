//! What is kept of the PLC link of a project, on this computer and never in the project's file.
//!
//! # Semantics
//! - **The approval is for one address.** It is kept as the address the person said yes to, and holds only while that is the address that is
//!   set. Any change of the address takes it away, also when the old one is typed again.
//! - Only the tick in Setup gives it ([`Kept::approve`]). No command does, so an agent can't.

use std::fmt::Display;

use ecad_engine::simulation::plc::Own;
use ecad_engine::simulation::plc::scale::Scale;
use ecad_engine::simulation::things::Kept as Id;
use ecad_plc_link::address::{Address, Approved};
use serde::{Deserialize, Serialize};

/// The port of the first PLC program in a TwinCAT.
const FIRST_PORT: &str = "851";

/// The address, the person's yes to it, the scales of a person's own, and the channels that are off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The program runs on another PLC or computer.
    pub is_elsewhere: bool,
    /// The AMS NetId as typed.
    pub net_id: String,
    /// The port as typed.
    pub port: String,
    /// The address that a person allowed ECADCraft to write to.
    #[serde(skip_serializing_if = "Option::is_none")]
    approved: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scales: Vec<(Id, Scale)>,
    /// The channels that a person switched off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<Id>,
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { is_elsewhere: false, net_id: String::new(), port: FIRST_PORT.to_owned(), approved: None, scales: Vec::new(), off: Vec::new() }
    }
}

impl Kept {
    /// The address that is set. `None`: it is not whole yet.
    pub fn address(&self) -> Option<Address> {
        format!("{}:{}", self.net_id.trim(), self.port.trim()).parse().ok()
    }

    /// Sets the address. Another one is not approved.
    pub(super) fn set_address(&mut self, net_id: impl Display, port: impl Display) {
        let was = self.address();
        (self.net_id, self.port) = (net_id.to_string(), port.to_string());
        if self.address() != was {
            self.approved = None;
        }
    }

    /// The person's yes to the address that is set, or its end.
    pub(super) fn approve(&mut self, is_allowed: bool) {
        self.approved = self.address().filter(|_| is_allowed).map(|address| address.to_string());
    }

    /// The address, where the person said yes to it.
    pub fn approved(&self) -> Option<Approved> {
        Approved::by_person(self.address()?, self.approved.as_deref()?).ok()
    }

    /// Switches channels on or off.
    pub(super) fn switch(&mut self, ids: &[Id], is_on: bool) {
        self.off.retain(|off| !ids.contains(off));
        if !is_on {
            self.off.extend_from_slice(ids);
        }
    }

    /// What a trial is joined with.
    pub(super) fn own(&self) -> Own {
        Own { off: self.off.iter().cloned().collect(), scales: self.scales.iter().cloned().collect() }
    }

    /// Gives a channel a scale of its own. `None`: the usual one.
    pub(super) fn set_scale(&mut self, id: &Id, scale: Option<Scale>) {
        self.scales.retain(|(of, _)| of != id);
        self.scales.extend(scale.map(|scale| (id.clone(), scale)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_holds_for_one_address_and_ends_with_any_change_of_it() {
        let mut kept = Kept::default();
        assert_eq!((kept.address(), kept.approved()), (None, None));
        kept.approve(true);
        assert_eq!(kept.approved(), None, "there is nothing to say yes to");
        kept.set_address("10.0.0.1.1.1", "851");
        kept.approve(true);
        assert_eq!(kept.approved().map(|a| a.address()), kept.address());
        let read: Kept = serde_json::from_value(serde_json::to_value(&kept).unwrap()).unwrap();
        assert_eq!(read, kept);
        kept.set_address(" 10.0.0.1.1.1 ", "851");
        assert!(kept.approved().is_some(), "it is the same address");
        kept.set_address("10.0.0.1.1.1", "852");
        assert_eq!(kept.approved(), None);
        kept.set_address("10.0.0.1.1.1", "851");
        assert_eq!(kept.approved(), None, "it has to be said again");
    }
}
