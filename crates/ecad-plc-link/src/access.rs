//! How a connection to an OPC UA server is protected, who logs in, and the certificate a server shows.
//!
//! # Semantics
//! - An [`Access`] is made in one way only, [`Access::new`], which refuses a password over a connection that is not encrypted. So no way to a PLC
//!   can be handed one to send in the open.
//! - A [`Password`] is never shown: its `Debug` has no letter of it, and it has no `Display`. Nothing here stores it.
//! - A server is known by the whole of its certificate ([`ServerCertificate::sha256`]). What a person compares is its shorter fingerprint, the one
//!   that the tools of the PLCs show.
//! - A TwinCAT needs none of this: it is reached by its address alone.

use std::fmt;

/// How the connection is protected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Security {
    /// Nobody can read or change what goes over.
    #[default]
    SignedAndEncrypted,
    /// Nobody can change it. Anybody on the way can read it.
    Signed,
    /// Anybody on the way can read and change it.
    Open,
}

/// A password, in memory alone.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    /// The password as it was typed.
    pub fn new(typed: impl Into<String>) -> Password {
        Password(typed.into())
    }

    /// Whether none was typed.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Its letters, for the way to the server.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(hidden)")
    }
}

/// Who logs in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Login {
    /// Nobody.
    #[default]
    Nobody,
    /// A user of the server.
    User {
        /// The name.
        name: String,
        /// The password.
        password: Password,
    },
}

/// What a person sets for an OPC UA server beside its address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    security: Security,
    login: Login,
    shows_run: Option<String>,
}

/// A password would go over a connection that others can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a password is sent over a signed and encrypted connection only: choose that, or no login")]
pub struct PasswordInTheOpen;

impl Access {
    /// How to connect. `shows_run`: a variable that the program keeps changing, by which it is seen to run.
    ///
    /// # Errors
    /// [`PasswordInTheOpen`] for a user on a connection that is not encrypted.
    pub fn new(security: Security, login: Login, shows_run: Option<String>) -> Result<Access, PasswordInTheOpen> {
        match (security, &login) {
            (Security::Signed | Security::Open, Login::User { .. }) => Err(PasswordInTheOpen),
            (Security::SignedAndEncrypted, _) | (_, Login::Nobody) => Ok(Access { security, login, shows_run }),
        }
    }

    /// How the connection is protected.
    pub fn security(&self) -> Security {
        self.security
    }

    /// Who logs in.
    pub fn login(&self) -> &Login {
        &self.login
    }

    /// The variable that shows that the program runs. `None`: nothing tells.
    pub fn shows_run(&self) -> Option<&str> {
        self.shows_run.as_deref()
    }
}

/// Why a certificate, or the trust in one, can't be kept on this computer or read back.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NotKept(pub String);

/// The certificate a server shows, as a person can judge it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCertificate {
    /// The name in it.
    pub name: String,
    /// Who made it. `None`: the server itself.
    pub made_by: Option<String>,
    /// The last day it is valid: year, month and day.
    pub valid_to: Option<(i32, u32, u32)>,
    /// The fingerprint that tools show (SHA-1).
    pub fingerprint: [u8; 20],
    /// What it is known by here (SHA-256).
    pub sha256: [u8; 32],
}

impl ServerCertificate {
    /// The fingerprint in pairs of digits, in two lines of ten.
    pub fn fingerprint_lines(&self) -> [String; 2] {
        let line = |part: &[u8]| part.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join(":");
        let (first, second) = self.fingerprint.split_at(10);
        [line(first), line(second)]
    }
}
