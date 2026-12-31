//! The pins of a connector type: how many there can be, how a pin symbol is drawn, and the names a pin may have.

use crate::CmdError;
use crate::symbols::{Starter, StarterKey};
use std::collections::BTreeSet;

/// Most pins a connector has: a guard, not a preference.
pub const MAX_PINS: usize = 64;

/// How far a pin symbol's connection point lies from the middle of the pin, along its wire (mm).
pub const PIN_REACH: f64 = 5.0;

/// Most characters of a pin name.
pub const MAX_NAME_CHARS: usize = 8;

/// Most characters of a typed pin-name list that are read.
pub(crate) const MAX_LIST_CHARS: usize = 1_000;

/// The keys of the pin starters.
pub(crate) const PIN_KEYS: [StarterKey; 3] = [StarterKey::Pinpair, StarterKey::Pins, StarterKey::Pinp];

/// Whether `s` is one of the pin starters (`pinpair`, `pins`, `pinp`).
pub fn is_pin_starter(s: &Starter) -> bool {
    PIN_KEYS.contains(&s.key)
}

/// Whether `name` is a valid pin name.
///
/// # Errors
/// Empty, too long, a space, comma, colon or control character.
pub fn check_name(name: &str) -> Result<(), CmdError> {
    let shown: String = name.chars().take(16).filter(|c| !c.is_control()).collect();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(CmdError::refused(format!("A pin name is 1 to {MAX_NAME_CHARS} characters: \"{shown}\".")));
    }
    if name.chars().any(|c| c.is_whitespace() || c == ',' || c == ':' || c.is_control()) {
        return Err(CmdError::refused(format!("Pin names cannot contain spaces, commas or colons: \"{shown}\".")));
    }
    Ok(())
}

/// Parse a typed list of pin names (`L,N,PE`).
///
/// # Errors
/// Too long, a bad name, a repeated name, more than [`MAX_PINS`].
pub fn parse_list(text: &str) -> Result<Vec<String>, CmdError> {
    if text.chars().count() > MAX_LIST_CHARS {
        return Err(CmdError::refused(format!("A pin name list is at most {MAX_LIST_CHARS} characters.")));
    }
    let names: Vec<String> = text.split(',').map(|n| n.trim().to_string()).collect();
    check_list(&names)?;
    Ok(names)
}

/// Check a list of pin names: each valid, all different, at most [`MAX_PINS`].
///
/// # Errors
/// As [`parse_list`].
pub(crate) fn check_list(names: &[String]) -> Result<(), CmdError> {
    if names.len() > MAX_PINS {
        return Err(CmdError::refused(format!("A connector has at most {MAX_PINS} pins; got {}.", names.len())));
    }
    let mut seen = BTreeSet::new();
    for n in names {
        check_name(n)?;
        if !seen.insert(n.to_ascii_lowercase()) {
            return Err(CmdError::refused(format!("Pin {n} is named twice. Give each pin its own name.")));
        }
    }
    Ok(())
}
