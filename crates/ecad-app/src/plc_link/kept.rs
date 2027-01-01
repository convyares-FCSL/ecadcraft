//! What is kept of the PLC link of a project, on this computer and never in the project's file.
//!
//! # Semantics
//! - **The approval is for one address.** It is kept as the address the person said yes to, and holds only while that is the address that is
//!   set. Any change of the address takes it away, also when the old one is typed again.
//! - Only the tick in Setup gives it ([`Kept::approve`]). No command does, so an agent can't.
//! - **A password is not kept,** nor whether there was one: only the name of the user is.

use std::fmt::Display;

use ecad_engine::simulation::plc::Own;
use ecad_engine::simulation::plc::scale::Scale;
use ecad_engine::simulation::things::Kept as Id;
use ecad_plc_link::access::{Access, Login, Password, Security};
use ecad_plc_link::address::{Address, Approved, OpcUaAddress};
use serde::{Deserialize, Serialize};

/// The port of the first PLC program in a TwinCAT.
const FIRST_PORT: &str = "851";

/// How the PLC is reached.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protocol {
    #[default]
    Ads,
    OpcUa,
}

/// How an OPC UA connection is protected, as it is kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protection {
    #[default]
    SignedAndEncrypted,
    Signed,
    Open,
}

impl Protection {
    pub(super) const ALL: [Protection; 3] = [Protection::SignedAndEncrypted, Protection::Signed, Protection::Open];
}

impl From<Protection> for Security {
    fn from(of: Protection) -> Security {
        match of {
            Protection::SignedAndEncrypted => Security::SignedAndEncrypted,
            Protection::Signed => Security::Signed,
            Protection::Open => Security::Open,
        }
    }
}

/// What is set for an OPC UA server.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpcUa {
    /// The address as typed.
    pub url: String,
    pub protection: Protection,
    pub has_login: bool,
    /// The name of the user.
    pub user: String,
    /// The variable that shows that the program runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shows_run: Option<String>,
}

/// What a login lacks before it can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lacks {
    /// The connection is not encrypted.
    Encryption,
    User,
    Password,
}

/// The address, the person's yes to it, the scales of a person's own, and the channels that are off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    #[serde(skip_serializing_if = "is_usual")]
    pub protocol: Protocol,
    #[serde(skip_serializing_if = "is_usual")]
    pub opc_ua: OpcUa,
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
        Kept {
            protocol: Protocol::Ads,
            opc_ua: OpcUa::default(),
            is_elsewhere: false,
            net_id: String::new(),
            port: FIRST_PORT.to_owned(),
            approved: None,
            scales: Vec::new(),
            off: Vec::new(),
        }
    }
}

fn is_usual<T: Default + PartialEq>(of: &T) -> bool {
    *of == T::default()
}

impl Kept {
    /// The address that is set. `None`: it is not whole yet.
    pub fn address(&self) -> Option<Address> {
        self.address_by(self.protocol)
    }

    /// The address that is set for `protocol`, whether that is the one in use or not.
    pub(super) fn address_by(&self, protocol: Protocol) -> Option<Address> {
        let found = match protocol {
            Protocol::Ads => format!("{}:{}", self.net_id.trim(), self.port.trim()).parse(),
            Protocol::OpcUa => OpcUaAddress::typed(&self.opc_ua.url).map(Address::OpcUa),
        };
        found.ok().filter(|address| match address {
            Address::Ads(_) => protocol == Protocol::Ads,
            Address::OpcUa(_) => protocol == Protocol::OpcUa,
        })
    }

    /// Changes where or how the PLC is reached. Another address is not approved.
    fn readdress(&mut self, change: impl FnOnce(&mut Kept)) {
        let was = self.address();
        change(self);
        if self.address() != was {
            self.approved = None;
        }
    }

    /// Sets the address of a TwinCAT, which is the PLC from now on.
    pub(super) fn set_address(&mut self, net_id: impl Display, port: impl Display) {
        self.readdress(|kept| (kept.protocol, kept.net_id, kept.port) = (Protocol::Ads, net_id.to_string(), port.to_string()));
    }

    /// Sets the address of an OPC UA server, which is the PLC from now on.
    pub(super) fn set_url(&mut self, url: &str) {
        self.readdress(|kept| (kept.protocol, kept.opc_ua.url) = (Protocol::OpcUa, url.to_owned()));
    }

    pub(super) fn set_protocol(&mut self, protocol: Protocol) {
        self.readdress(|kept| kept.protocol = protocol);
    }

    /// How an OPC UA server is connected to.
    pub(super) fn access(&self, password: Password) -> Result<Access, Lacks> {
        let OpcUa { protection, has_login, user, shows_run, .. } = &self.opc_ua;
        let login = if *has_login {
            if *protection != Protection::SignedAndEncrypted {
                return Err(Lacks::Encryption);
            }
            if user.trim().is_empty() {
                return Err(Lacks::User);
            }
            if password.is_empty() {
                return Err(Lacks::Password);
            }
            Login::User { name: user.trim().to_owned(), password }
        } else {
            Login::Nobody
        };
        Access::new((*protection).into(), login, shows_run.clone()).map_err(|_| Lacks::Encryption)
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
    fn a_login_waits_for_all_it_takes_and_a_password_is_never_kept() {
        let mut kept = Kept::default();
        kept.set_url("opc.tcp://plc:4840");
        assert!(kept.access(Password::default()).is_ok(), "nobody logs in");
        kept.opc_ua.has_login = true;
        assert_eq!(kept.access(Password::new("secret")), Err(Lacks::User));
        kept.opc_ua.user = "operator".into();
        assert_eq!(kept.access(Password::default()), Err(Lacks::Password));
        assert!(kept.access(Password::new("secret")).is_ok());
        for protection in [Protection::Signed, Protection::Open] {
            kept.opc_ua.protection = protection;
            assert_eq!(kept.access(Password::new("secret")), Err(Lacks::Encryption));
        }
        let text = serde_json::to_string(&kept).unwrap();
        assert!(!text.contains("secret") && !text.contains("password") && text.contains("operator"), "{text}");
    }

    #[test]
    fn a_yes_ends_with_another_way_to_the_plc() {
        let mut kept = Kept::default();
        kept.set_url("opc.tcp://plc:4840");
        kept.approve(true);
        kept.set_url("opc.tcp://PLC:4840");
        assert!(kept.approved().is_some(), "it is the same address");
        let read: Kept = serde_json::from_value(serde_json::to_value(&kept).unwrap()).unwrap();
        assert_eq!(read, kept);
        kept.set_protocol(Protocol::Ads);
        kept.set_protocol(Protocol::OpcUa);
        assert_eq!(kept.approved(), None, "it has to be said again");
        assert_eq!(serde_json::to_value(Kept::default()).unwrap().get("protocol"), None);
        // An address of the one is none of the other.
        kept.set_url("10.0.0.1.1.1:851");
        assert_eq!(kept.address(), None);
    }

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
